//! `uw lsp`: a minimal Language Server over stdio (ROADMAP L1, diagnostics half).
//!
//! Hand-rolled JSON-RPC with `Content-Length` framing — no async runtime and no new
//! dependency (the tower-lsp design in ROADMAP L-K1 stays a possible later swap; the
//! surface here is what every editor needs first). Implemented: `initialize`,
//! `initialized`, `shutdown`, `exit`, `textDocument/hover` (explain docs, kit traps,
//! std/keyword/record-field/workspace-symbol/local docs, model cached per project folder),
//! `textDocument/completion` (project words, the `uw words --core` vocabulary, workspace
//! symbols, record fields, std modules/functions, keywords, import bindings),
//! `textDocument/signatureHelp`, `textDocument/semanticTokens/full`,
//! `textDocument/definition`, `textDocument/documentSymbol`, `textDocument/references`,
//! `textDocument/rename`, `workspace/symbol`, `textDocument/codeAction` (unused-import
//! quickfix plus `uw fix imports` missing-import source action), and
//! `textDocument/didOpen` / `didChange` / `didSave` / `didClose` publishing diagnostics.
//!
//! Diagnostics reuse the one checker path: open/save run `uw check --json` on the
//! document's project folder (through this same binary, `UW_NO_SELF_UPDATE=1` so the
//! child never tries to rebuild itself) and filter to the document's file; change runs
//! the parser over the buffer in memory (fast, parse errors only — semantic errors
//! return on the next save). Documents are never written to disk by the server.

mod actions;
mod catalog;
mod docs;
mod intel;
mod semantic;

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

/// One diagnostic in LSP terms (1-based line/column as the checker reports them;
/// converted to 0-based at the wire).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diag {
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
    /// LSP severity: 1 = Error, 2 = Warning.
    pub severity: u8,
    pub code: String,
    pub message: String,
}

/// Where a document's diagnostics come from: the file path, plus its open buffer when
/// the server has one (unsaved text). The default provider runs `uw check --json`;
/// tests substitute a canned one.
type Provider = Box<dyn Fn(&Path, Option<&str>) -> Vec<Diag>>;

/// Where a hover's text comes from: the word under the cursor and the document's
/// project folder. The default provider caches an explain model per folder and asks
/// `crate::explain::explain` (the `uw explain` text path); tests substitute a fake.
type HoverProvider = Box<dyn Fn(&Path, &str) -> Option<String>>;

/// One completion candidate: the label inserted, its LSP kind, and a one-line detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionCandidate {
    pub label: String,
    /// LSP CompletionItemKind (3 Function, 5 Field, 6 Variable, 14 Keyword).
    pub kind: u32,
    pub detail: String,
}

/// Where completion candidates come from: the document's project folder and the
/// fragment typed at the cursor (the provider filters). The default provider merges
/// the project's words (`words::collect`, cached per folder) with the core vocabulary
/// (`uw words --core` through this binary, loaded once).
type CompletionProvider = Box<dyn Fn(&Path, &str) -> Vec<CompletionCandidate>>;

fn project_word_kind(kind: &str) -> u32 {
    match kind {
        "word" => 3,
        "field" => 5,
        "keyword" => 14,
        _ => 6,
    }
}

fn completion_matches(label: &str, fragment: &str) -> bool {
    fragment.is_empty()
        || label.starts_with(fragment)
        || label.to_lowercase().starts_with(&fragment.to_lowercase())
}

/// One LSP `CompletionItem` replacing the fragment `start..character` on `line`. When the
/// insertion text differs from the label (`name = ""`), `filterText` keeps prefix matching on
/// the label so editors do not hide the item while typing.
#[allow(clippy::too_many_arguments)]
fn completion_item_json(
    line: usize,
    character: usize,
    start: usize,
    label: &str,
    kind: u32,
    detail: &str,
    insert_text: Option<String>,
    documentation: Option<String>,
    sort_text: Option<String>,
) -> Value {
    let new_text = insert_text.unwrap_or_else(|| label.to_owned());
    let mut item = json!({
        "label": label,
        "kind": kind,
        "textEdit": {
            "range": {
                "start": { "line": line, "character": start },
                "end": { "line": line, "character": character },
            },
            "newText": new_text,
        },
    });
    if new_text != label {
        item["filterText"] = Value::String(label.to_owned());
    }
    if !detail.is_empty() {
        item["detail"] = Value::String(detail.to_owned());
    }
    if let Some(doc) = documentation {
        item["documentation"] = json!({ "kind": "markdown", "value": doc });
    }
    if let Some(sort) = sort_text {
        item["sortText"] = Value::String(sort);
    }
    item
}

/// The default completion provider (see [`CompletionProvider`]).
fn words_completion_provider() -> CompletionProvider {
    use std::cell::RefCell;
    use std::sync::OnceLock;
    static CORE: OnceLock<Vec<CompletionCandidate>> = OnceLock::new();
    let cache: RefCell<BTreeMap<PathBuf, Vec<CompletionCandidate>>> = RefCell::new(BTreeMap::new());
    Box::new(move |folder: &Path, fragment: &str| {
        // One candidate per label (a core word and a project word can name the same
        // thing — `display.message` arrived twice): the core entry wins for the detail,
        // the merged list comes back in label order.
        let mut by_label: BTreeMap<String, CompletionCandidate> = BTreeMap::new();
        {
            let mut cache = cache.borrow_mut();
            let words = cache.entry(folder.to_path_buf()).or_insert_with(|| {
                // The atlas through the normal resolution (cache/env), not only a
                // repo-relative one: a project outside the repo still completes.
                let atlas = crate::atlas_path(None).ok();
                crate::words::collect(folder, atlas)
                    .map(|words| {
                        // Game names also complete in their written kind form
                        // (`party.town_6`, `party.praven`): the bare label alone
                        // never matches a `kind.` fragment, which is how the
                        // language is actually written.
                        let mut out = Vec::new();
                        for w in &words {
                            out.push(CompletionCandidate {
                                label: w.label.clone(),
                                kind: project_word_kind(w.kind),
                                detail: w.detail.clone(),
                            });
                            if w.kind == "name" {
                                if let Some(table) = &w.table {
                                    out.push(CompletionCandidate {
                                        label: format!("{}.{}", uw_core::lower::singular(table), w.label),
                                        kind: project_word_kind(w.kind),
                                        detail: w.detail.clone(),
                                    });
                                }
                                // And the written kit form (`party.town_6` for the game
                                // name `praven`) — what core code actually carries.
                                if let Some(reference) = &w.reference {
                                    out.push(CompletionCandidate {
                                        label: reference.clone(),
                                        kind: project_word_kind(w.kind),
                                        detail: w.detail.clone(),
                                    });
                                }
                            }
                        }
                        out
                    })
                    .unwrap_or_default()
            });
            for c in words.iter().filter(|c| completion_matches(&c.label, fragment)) {
                by_label.insert(c.label.clone(), c.clone());
            }
        }
        let core = CORE.get_or_init(load_core_candidates);
        for c in core.iter().filter(|c| completion_matches(&c.label, fragment)) {
            by_label.insert(c.label.clone(), c.clone());
        }
        by_label.into_values().collect()
    })
}

/// The core vocabulary (`uw words --core` through this binary, once per process):
/// each line's `path` minus its parameter list is the label, `note`/`long` the detail.
fn load_core_candidates() -> Vec<CompletionCandidate> {
    catalog::core_words()
        .iter()
        .map(|word| CompletionCandidate {
            label: word.label.clone(),
            kind: word.completion_kind,
            detail: word.detail.clone(),
        })
        .collect()
}

/// The word fragment at an LSP position's left: `(fragment, start_char)` — the word
/// characters immediately before the cursor on that line (dots included, so a dotted
/// chain filters whole), or an empty fragment at a non-word position.
fn fragment_at(text: &str, line: usize, character: usize) -> (String, usize) {
    let Some(line_text) = text.lines().nth(line) else { return (String::new(), character) };
    let chars: Vec<char> = line_text.chars().collect();
    let at = character.min(chars.len());
    let is_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '$');
    let mut start = at;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    while start < at && chars[start] == '.' {
        start += 1;
    }
    (chars[start..at].iter().collect(), start)
}

/// The kit reference tag (`p_`, `fac_`, `mnu_`, ...) for a written kind (`party`, `faction`,
/// `menu`, ...), derived from the atlas tables — the same conversion Studio's
/// `KIT_PREFIX_BY_KIND` spelled out by hand.
fn kind_ref_tag(model: &crate::model::Model, kind: &str) -> Option<String> {
    for (table, info) in &model.atlas.tables {
        let kind_name = crate::model::kind_of(table).replace(' ', "_");
        let prefix_tag = info
            .id_prefix
            .as_deref()
            .map(|prefix| prefix.trim_end_matches('_').to_owned());
        let matches = kind == kind_name || kind == table || prefix_tag.as_deref() == Some(kind);
        if matches {
            if let Some(tag) = &info.ref_tag {
                return Some(tag.clone());
            }
            if let Some(tag) = prefix_tag {
                return Some(tag);
            }
        }
    }
    None
}

/// The `uw explain` queries for a word as written: itself, its game-name reference, the kit form
/// of a `kind.rest` spelling (`party.town_6` → `p_town_6`) and the bare tail (Studio's
/// `queryCandidates` list, derived from the atlas instead of a copied prefix table).
fn explain_candidates(model: &crate::model::Model, word: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut push = |candidate: String| {
        if !candidate.is_empty() && !out.contains(&candidate) {
            out.push(candidate);
        }
    };
    push(word.to_owned());
    if let Some(reference) = model.atlas.reference_for(word) {
        push(reference.to_owned());
    }
    if let Some((first, rest)) = word.split_once('.')
        && !rest.is_empty()
    {
        if first != "std" && catalog::std_module(first).is_some() {
            push(format!("std.{word}"));
        }
        if let Some(tag) = kind_ref_tag(model, first) {
            push(format!("{tag}_{rest}"));
        }
        push(rest.to_owned());
    }
    out
}

/// The default hover provider: one explain model per project folder, loaded lazily on
/// first hover in that folder (atlas + the folder's names); a folder whose model does
/// not load answers no hover instead of failing the request. The explain text is turned
/// into the structured Markdown card with kit-trap callouts; words outside `uw explain`'s
/// reach fall back to the compiler's `uw words --core` vocabulary entry.
fn explain_hover_provider() -> HoverProvider {
    use std::cell::RefCell;
    let cache: RefCell<BTreeMap<PathBuf, Option<crate::model::Model>>> = RefCell::new(BTreeMap::new());
    Box::new(move |folder: &Path, word: &str| {
        let explained = {
            let mut cache = cache.borrow_mut();
            let model = cache.entry(folder.to_path_buf()).or_insert_with(|| {
                let atlas = crate::atlas_path(None).ok()?;
                let model = crate::load_named_in(Some(atlas), folder).ok()?;
                crate::add_tr(model, None).ok()
            });
            let model = model.as_ref()?;
            let mut found = None;
            for candidate in explain_candidates(model, word) {
                if let Ok(text) = crate::explain::explain(model, &candidate, false)
                    && !text.trim().is_empty()
                {
                    found = Some(docs::format_explain_markdown(&text));
                    break;
                }
            }
            found
        };
        if explained.is_some() {
            return explained;
        }
        catalog::core_word(word).map(docs::core_word_markdown)
    })
}

pub fn cmd(args: &[String]) -> ExitCode {
    if let Some(arg) = args.first() {
        return crate::fail(&format!(
            "unknown argument '{arg}'\nusage:\n  uw lsp\n      minimal LSP server over stdio: initialize, didOpen/didChange/didSave -> publishDiagnostics"
        ));
    }
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut server = Server::new(
        std::io::BufReader::new(stdin),
        stdout,
        Box::new(check_json_provider),
        explain_hover_provider(),
        words_completion_provider(),
    );
    server.run()
}

/// The default provider: `uw check --json` over the document's project folder, filtered
/// to the document's file. No project folder (or no buffer to fall back on) degrades to
/// the in-memory parse of the buffer (or the file on disk).
fn check_json_provider(path: &Path, buffer: Option<&str>) -> Vec<Diag> {
    let Some(folder) = project_folder_for(path) else {
        return parse_only_diag(path, buffer);
    };
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("uw"));
    let output = std::process::Command::new(exe)
        .args(["check", "--json"])
        .arg(&folder)
        .env("UW_NO_SELF_UPDATE", "1")
        .output();
    let Ok(output) = output else { return parse_only_diag(path, buffer) };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut diags = Vec::new();
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else { continue };
        if value.get("summary").is_some() {
            continue;
        }
        let Some(file) = value.get("file").and_then(Value::as_str) else { continue };
        if !same_file(file, path) {
            continue;
        }
        let get = |key: &str, fallback: usize| {
            value.get(key).and_then(Value::as_u64).map(|n| n as usize).unwrap_or(fallback)
        };
        let line_no = get("line", 1).max(1);
        let column = get("column", 1).max(1);
        let end_line = get("end_line", line_no).max(line_no);
        let mut end_column = get("end_column", column).max(column);
        // A line-only warning (the checker reports it at 1..1) still needs a visible range.
        if end_line == line_no && end_column <= column {
            end_column = column + 1;
        }
        let mut message = value.get("message").and_then(Value::as_str).unwrap_or_default().to_owned();
        let help = value.get("help").and_then(Value::as_str).unwrap_or("");
        if !help.is_empty() {
            message.push('\n');
            message.push_str(help);
        }
        diags.push(Diag {
            line: line_no,
            column,
            end_line,
            end_column,
            severity: if value.get("severity").and_then(Value::as_str) == Some("warning") { 2 } else { 1 },
            code: value.get("code").and_then(Value::as_str).unwrap_or_default().to_owned(),
            message,
        });
    }
    diags
}

/// The project folder owning `path`: the nearest ancestor with its entry file (`uw.toml`'s `entry`,
/// else `main.uw`) at its root (a core project's entry — a lone `features/` folder full of `.uw`
/// files must not be mistaken for a legacy folder). Falls back to any ancestor `detect_project`
/// accepts.
fn project_folder_for(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .skip(1)
        .find(|dir| dir.join(uw_core::project::entry_file(dir)).is_file())
        .map(Path::to_path_buf)
        .or_else(|| {
            path.ancestors()
                .skip(1)
                .find(|dir| crate::detect_project(dir).is_ok())
                .map(Path::to_path_buf)
        })
}

/// Parse-only diagnostics for one text (the didChange fast path, and the no-project
/// fallback): the core parser's own errors, positioned by byte span.
fn parse_only_diag(path: &Path, buffer: Option<&str>) -> Vec<Diag> {
    let text_owned;
    let text = match buffer {
        Some(text) => text,
        None => match std::fs::read_to_string(path) {
            Ok(text) => {
                text_owned = text;
                &text_owned
            }
            Err(_) => return Vec::new(),
        },
    };
    let feature = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "main".to_owned());
    match uw_core::parse(&feature, &path.display().to_string(), text) {
        Ok(_) => Vec::new(),
        Err(errors) => errors
            .iter()
            .map(|e| {
                let (line, column, end_line, end_column) = match e.span {
                    Some((start, end)) => {
                        let (l, c) = uw_core::error::line_col(text, start);
                        let (el, ec) = uw_core::error::line_col(text, end.max(start + 1));
                        (l, c, el, ec)
                    }
                    None => (e.line.max(1) as usize, 1, e.line.max(1) as usize, 2),
                };
                Diag {
                    line,
                    column,
                    end_line,
                    end_column,
                    severity: 1,
                    code: e.code.to_owned(),
                    message: e.message.clone(),
                }
            })
            .collect(),
    }
}

/// Whether a checker-reported file path and a document path are the same file:
/// canonical equality when both exist, else a normalized string compare.
fn same_file(reported: &str, path: &Path) -> bool {
    let prefix: String = ['\\', '\\', '?', '\\'].iter().collect();
    let reported_path = Path::new(reported.strip_prefix(&prefix).unwrap_or(reported));
    if let (Ok(a), Ok(b)) = (reported_path.canonicalize(), path.canonicalize()) {
        return a == b;
    }
    let norm = |p: &Path| {
        p.display().to_string().replace('\\', "/").trim_start_matches("/").to_lowercase()
    };
    norm(reported_path) == norm(path)
}

/// A `file://` URI to a local path: percent-decoded, with the Windows drive form
/// (`file:///C:/…`) un-rooted. Non-file URIs keep what follows the scheme.
pub fn uri_to_path(uri: &str) -> PathBuf {
    let rest = uri.strip_prefix("file://").unwrap_or(uri);
    let decoded = percent_decode(rest);
    let decoded = if cfg!(windows) {
        let bytes = decoded.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
            decoded[1..].to_owned()
        } else {
            decoded
        }
    } else {
        decoded
    };
    PathBuf::from(decoded)
}

/// A local file path to a `file://` URI (percent-encoding spaces and reserved chars;
/// Windows drive paths become `file:///C:/...`).
pub fn path_to_uri(path: &Path) -> String {
    let raw = path.display().to_string().replace('\\', "/");
    let stripped = raw.strip_prefix("//?/").unwrap_or(&raw);
    let mut encoded = String::with_capacity(stripped.len() + 10);
    if stripped.starts_with('/') {
        encoded.push_str("file://");
    } else {
        encoded.push_str("file:///");
    }
    for byte in stripped.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                encoded.push(byte as char);
            }
            b => {
                use std::fmt::Write as _;
                let _ = write!(encoded, "%{b:02X}");
            }
        }
    }
    encoded
}

/// One symbol extracted from a `.uw` file (for `documentSymbol` and `definition`).
#[derive(Debug, Clone)]
struct DocSym {
    /// Display name (`buy_goods`, `party.guild_caravan`, `class Camp`, ...).
    name: String,
    /// Lookup keys that should resolve to this declaration (`["buy_goods"]`, `["party.guild_caravan", "guild_caravan"]`).
    keys: Vec<String>,
    /// LSP SymbolKind (5 Class, 6 Method, 8 Field, 12 Function, 13 Variable, 14 Constant, 23 Struct, 24 Event).
    kind: u32,
    detail: String,
    /// 0-based LSP range covering the item.
    start_line: usize,
    start_col: usize,
    end_line: usize,
    end_col: usize,
    /// 0-based LSP range covering the identifier itself.
    sel_start_line: usize,
    sel_start_col: usize,
    sel_end_line: usize,
    sel_end_col: usize,
    children: Vec<DocSym>,
}

fn span_to_lsp(text: &str, span: uw_core::ast::Span) -> (usize, usize, usize, usize) {
    let (sl, sc) = uw_core::error::line_col(text, span.start.min(text.len()));
    let end = span.end.max(span.start).min(text.len());
    let (el, ec) = uw_core::error::line_col(text, end);
    (
        sl.saturating_sub(1),
        sc.saturating_sub(1),
        el.saturating_sub(1),
        ec.saturating_sub(1),
    )
}

fn doc_sym_to_json(sym: &DocSym) -> Value {
    let mut obj = json!({
        "name": sym.name,
        "kind": sym.kind,
        "range": {
            "start": { "line": sym.start_line, "character": sym.start_col },
            "end": { "line": sym.end_line, "character": sym.end_col },
        },
        "selectionRange": {
            "start": { "line": sym.sel_start_line, "character": sym.sel_start_col },
            "end": { "line": sym.sel_end_line, "character": sym.sel_end_col },
        },
    });
    if !sym.detail.is_empty() {
        obj["detail"] = Value::String(sym.detail.clone());
    }
    if !sym.children.is_empty() {
        obj["children"] = Value::Array(sym.children.iter().map(doc_sym_to_json).collect());
    }
    obj
}

/// Extracts structured symbols from a `.uw` source buffer using `uw_core::parse`, falling back
/// to a lightweight top-level line scanner when the buffer has in-progress syntax errors.
fn extract_document_symbols(text: &str) -> Vec<DocSym> {
    if let Ok(file) = uw_core::parse("doc", "doc.uw", text) {
        let mut out = Vec::new();
        for item in &file.items {
            match item {
                uw_core::ast::Item::Fn { inline, name, params, param_kinds, ret_kind, ret_tuple, span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, name.span);
                    let pnames: Vec<String> = params
                        .iter()
                        .enumerate()
                        .map(|(index, param)| {
                            let mut text = param.text.clone();
                            if let Some(Some(kind)) = param_kinds.get(index) {
                                text.push_str(": ");
                                text.push_str(&kind.text);
                            }
                            text
                        })
                        .collect();
                    let ret = if let Some(kind) = ret_kind {
                        format!(" -> {}", kind.text)
                    } else if !ret_tuple.is_empty() {
                        let names: Vec<&str> = ret_tuple.iter().map(|r| r.text.as_str()).collect();
                        format!(" -> ({})", names.join(", "))
                    } else {
                        String::new()
                    };
                    let prefix = if *inline { "inline fn" } else { "fn" };
                    out.push(DocSym {
                        name: name.text.clone(),
                        keys: vec![name.text.clone()],
                        kind: 12,
                        detail: format!("{prefix}({}){ret}", pnames.join(", ")),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children: Vec::new(),
                    });
                }
                uw_core::ast::Item::Const { name, span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, name.span);
                    out.push(DocSym {
                        name: name.text.clone(),
                        keys: vec![name.text.clone()],
                        kind: 14,
                        detail: "const".to_owned(),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children: Vec::new(),
                    });
                }
                uw_core::ast::Item::Var(decl) => {
                    let (sl, sc, el, ec) = span_to_lsp(text, decl.span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, decl.name.span);
                    let (full_name, kind_id, keys) = match &decl.kind {
                        Some(k) => (
                            format!("{}.{}", k.text, decl.name.text),
                            8,
                            vec![format!("{}.{}", k.text, decl.name.text), decl.name.text.clone()],
                        ),
                        None => (decl.name.text.clone(), 13, vec![decl.name.text.clone()]),
                    };
                    let detail = decl
                        .ty
                        .as_ref()
                        .map(|t| format!("var: {}", t.name.text))
                        .unwrap_or_else(|| "var".to_owned());
                    out.push(DocSym {
                        name: full_name,
                        keys,
                        kind: kind_id,
                        detail,
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children: Vec::new(),
                    });
                }
                uw_core::ast::Item::Class { name, fields, span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, name.span);
                    let children = fields
                        .iter()
                        .map(|f| {
                            let (fsl, fsc, fel, fec) = span_to_lsp(text, f.span);
                            let (fssl, fssc, fsel, fsec) = span_to_lsp(text, f.name.span);
                            DocSym {
                                name: f.name.text.clone(),
                                keys: vec![format!("{}.{}", name.text, f.name.text)],
                                kind: 8,
                                detail: f.ty.as_ref().map(|t| t.text.clone()).unwrap_or_default(),
                                start_line: fsl, start_col: fsc, end_line: fel, end_col: fec,
                                sel_start_line: fssl, sel_start_col: fssc, sel_end_line: fsel, sel_end_col: fsec,
                                children: Vec::new(),
                            }
                        })
                        .collect();
                    out.push(DocSym {
                        name: name.text.clone(),
                        keys: vec![name.text.clone()],
                        kind: 5,
                        detail: "class".to_owned(),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children,
                    });
                }
                uw_core::ast::Item::Event { name, params, param_kinds, span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, name.span);
                    let pnames: Vec<String> = params
                        .iter()
                        .enumerate()
                        .map(|(index, param)| {
                            let mut text = param.text.clone();
                            if let Some(Some(kind)) = param_kinds.get(index) {
                                text.push_str(": ");
                                text.push_str(&kind.text);
                            }
                            text
                        })
                        .collect();
                    out.push(DocSym {
                        name: name.text.clone(),
                        keys: vec![name.text.clone()],
                        kind: 24,
                        detail: format!("event({})", pnames.join(", ")),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children: Vec::new(),
                    });
                }
                uw_core::ast::Item::NewRecord { kind, id, span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, id.span);
                    let qualified = format!("{}.{}", kind.text, id.text);
                    out.push(DocSym {
                        name: qualified.clone(),
                        keys: vec![qualified, id.text.clone()],
                        kind: 23,
                        detail: format!("new {}", kind.text),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children: Vec::new(),
                    });
                }
                uw_core::ast::Item::Override { target, span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, target.span);
                    let dotted: String = target
                        .parts
                        .iter()
                        .map(|p| p.text.as_str())
                        .collect::<Vec<_>>()
                        .join(".");
                    out.push(DocSym {
                        name: format!("override {dotted}"),
                        keys: vec![dotted],
                        kind: 6,
                        detail: "override".to_owned(),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children: Vec::new(),
                    });
                }
                uw_core::ast::Item::Menu { name, options, span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, name.span);
                    let children = options
                        .iter()
                        .map(|o| {
                            let (osl, osc, oel, oec) = span_to_lsp(text, o.span);
                            let (ossl, ossc, osel, osec) = span_to_lsp(text, o.id.span);
                            DocSym {
                                name: o.id.text.clone(),
                                keys: vec![format!("menu.{}.{}", name.text, o.id.text)],
                                kind: 6,
                                detail: "option".to_owned(),
                                start_line: osl, start_col: osc, end_line: oel, end_col: oec,
                                sel_start_line: ossl, sel_start_col: ossc, sel_end_line: osel, sel_end_col: osec,
                                children: Vec::new(),
                            }
                        })
                        .collect();
                    out.push(DocSym {
                        name: format!("menu.{}", name.text),
                        keys: vec![format!("menu.{}", name.text), name.text.clone()],
                        kind: 23,
                        detail: "menu".to_owned(),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children,
                    });
                }
                uw_core::ast::Item::Screen { name, span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, name.span);
                    out.push(DocSym {
                        name: format!("screen.{}", name.text),
                        keys: vec![format!("screen.{}", name.text), name.text.clone()],
                        kind: 23,
                        detail: "screen".to_owned(),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children: Vec::new(),
                    });
                }
                uw_core::ast::Item::On { event, span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, event.span);
                    let ev: String = event
                        .parts
                        .iter()
                        .map(|p| p.text.as_str())
                        .collect::<Vec<_>>()
                        .join(".");
                    out.push(DocSym {
                        name: format!("on {ev}"),
                        keys: Vec::new(),
                        kind: 24,
                        detail: "listener".to_owned(),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children: Vec::new(),
                    });
                }
                uw_core::ast::Item::Every { span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    out.push(DocSym {
                        name: "every".to_owned(),
                        keys: Vec::new(),
                        kind: 24,
                        detail: "timer".to_owned(),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: sl, sel_start_col: sc, sel_end_line: sl, sel_end_col: sc + 5,
                        children: Vec::new(),
                    });
                }
                uw_core::ast::Item::Extend { target, span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, target.span);
                    let dotted: String = target
                        .parts
                        .iter()
                        .map(|p| p.text.as_str())
                        .collect::<Vec<_>>()
                        .join(".");
                    out.push(DocSym {
                        name: format!("extend {dotted}"),
                        keys: Vec::new(),
                        kind: 6,
                        detail: "extend".to_owned(),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children: Vec::new(),
                    });
                }
                uw_core::ast::Item::Talk { player, from, to, span, .. } => {
                    let (sl, sc, el, ec) = span_to_lsp(text, *span);
                    let (ssl, ssc, sel, sec) = span_to_lsp(text, from.span);
                    let kw = if *player { "reply" } else { "talk" };
                    out.push(DocSym {
                        name: format!("{kw} {} -> {}", from.text, to.text),
                        keys: Vec::new(),
                        kind: 24,
                        detail: "dialog".to_owned(),
                        start_line: sl, start_col: sc, end_line: el, end_col: ec,
                        sel_start_line: ssl, sel_start_col: ssc, sel_end_line: sel, sel_end_col: sec,
                        children: Vec::new(),
                    });
                }
            }
        }
        return out;
    }

    // Fallback line scanner for buffers with in-progress syntax errors while typing.
    let mut out = Vec::new();
    for (line_idx, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let (kw, kind, rest) = if let Some(r) = trimmed.strip_prefix("inline fn ") {
            ("inline fn", 12u32, r)
        } else if let Some(r) = trimmed.strip_prefix("fn ") {
            ("fn", 12, r)
        } else if let Some(r) = trimmed.strip_prefix("const ") {
            ("const", 14, r)
        } else if let Some(r) = trimmed.strip_prefix("var ") {
            ("var", 13, r)
        } else if let Some(r) = trimmed.strip_prefix("class ") {
            ("class", 5, r)
        } else if let Some(r) = trimmed.strip_prefix("event ") {
            ("event", 24, r)
        } else if let Some(r) = trimmed.strip_prefix("new ") {
            ("new", 23, r)
        } else if let Some(r) = trimmed.strip_prefix("override ") {
            ("override", 6, r)
        } else {
            continue;
        };
        let token: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.'))
            .collect();
        if token.is_empty() {
            continue;
        }
        let name_col = indent + kw.len() + 1;
        let name_end = name_col + token.chars().count();
        let mut keys = vec![token.clone()];
        if let Some((_, tail)) = token.rsplit_once('.') {
            keys.push(tail.to_owned());
        }
        out.push(DocSym {
            name: token,
            keys,
            kind,
            detail: kw.to_owned(),
            start_line: line_idx,
            start_col: indent,
            end_line: line_idx,
            end_col: line.chars().count(),
            sel_start_line: line_idx,
            sel_start_col: name_col,
            sel_end_line: line_idx,
            sel_end_col: name_end,
            children: Vec::new(),
        });
    }
    out
}

/// Walks `.uw` files under `folder`, skipping heavy/unrelated directories (`target`, `.git`,
/// `node_modules`), capped at `MAX_PROJECT_UW_FILES` so huge repos stay responsive.
const MAX_PROJECT_UW_FILES: usize = 2000;

fn collect_project_uw_files(folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut children: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        children.sort();
        for path in children {
            if out.len() >= MAX_PROJECT_UW_FILES {
                return out;
            }
            if path.is_dir() {
                let skip = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| matches!(n, "target" | ".git" | "node_modules" | ".decompile"));
                if !skip {
                    stack.push(path);
                }
            } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("uw")) {
                out.push(path);
            }
        }
    }
    out
}

/// Resolves an `import a.b` target to an existing `.uw` file under `folder`, if present: the same lookup as
/// [`crate::core_build::resolve_import`] — `a/b.uw` from the project root, then the older `features/a/b.uw`.
/// `std.` imports are built into uw and have no project file (`None`).
fn resolve_import_target(folder: &Path, module_path: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = module_path.split('.').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() || parts[0] == "std" {
        return None;
    }
    let rel = parts.join("/") + ".uw";
    [folder.join(&rel), folder.join("features").join(&rel)]
        .into_iter()
        .find(|candidate| candidate.is_file())
}

/// The module path on an `import` line, with its 0-based char columns (`start..end`).
struct ImportLineInfo {
    module_path: String,
    start: usize,
    end: usize,
}

/// Parses an `import a.b` line (leading whitespace, trailing `as x` and comment allowed),
/// returning the dotted path and its char span on the line; `None` for any other line.
fn import_line_info(line_text: &str) -> Option<ImportLineInfo> {
    let chars: Vec<char> = line_text.chars().collect();
    let mut i = 0usize;
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    let keyword = ['i', 'm', 'p', 'o', 'r', 't'];
    if i + keyword.len() > chars.len() || chars[i..i + keyword.len()] != keyword[..] {
        return None;
    }
    i += keyword.len();
    if !chars.get(i).is_some_and(|c| c.is_whitespace()) {
        return None;
    }
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    if i >= chars.len() {
        return None;
    }
    let start = i;
    let mut module_path = String::new();
    let mut end = i;
    while i < chars.len() {
        let c = chars[i];
        if c.is_alphanumeric() || matches!(c, '_' | '.') {
            module_path.push(c);
            i += 1;
            end = i;
        } else {
            break;
        }
    }
    if module_path.is_empty() || module_path.starts_with('.') || module_path.ends_with('.') {
        return None;
    }
    Some(ImportLineInfo { module_path, start, end })
}

/// Hover text for an `import a.b` path: the resolved project file as `a/b.uw` (or the
/// older `features/a/b.uw`), or `standard library: std/<name>` for built-in modules.
fn import_hover_text(folder: &Path, module_path: &str) -> Option<String> {
    let parts: Vec<&str> = module_path.split('.').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }
    if parts[0] == "std" {
        let rest = parts[1..].join("/");
        return Some(if rest.is_empty() {
            "standard library: std".to_owned()
        } else {
            format!("standard library: std/{rest}")
        });
    }
    resolve_import_target(folder, module_path).map(|target| {
        target.strip_prefix(folder).unwrap_or(&target).display().to_string().replace('\\', "/")
    })
}

/// One `import` of a file as the editor sees it: the dotted module path and the project file it
/// reaches under the project folder (`None` for `std.` imports, which have no project file).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ImportBinding {
    module_path: String,
    target: Option<PathBuf>,
}

/// Reads the import lines of `text` and maps each bound name (`x` in `import a.b as x`, else the
/// last part of the path) to its resolved target. Uses the parser's `ast::File::imports` when the
/// buffer parses; otherwise scans the `import` lines directly so an in-progress edit elsewhere in
/// the file still gives hover/completion/definition the imports.
fn import_bindings(folder: &Path, text: &str) -> BTreeMap<String, ImportBinding> {
    let mut out = BTreeMap::new();
    if let Ok(file) = uw_core::parse("doc", "doc.uw", text) {
        for import in &file.imports {
            let module_path = import
                .path
                .parts
                .iter()
                .map(|part| part.text.as_str())
                .collect::<Vec<_>>()
                .join(".");
            if let Some(bound) = import.bound_name() {
                let target = resolve_import_target(folder, &module_path);
                out.insert(bound.to_owned(), ImportBinding { module_path, target });
            }
        }
        return out;
    }
    for line in text.lines() {
        let code = line.split("//").next().unwrap_or(line).trim();
        let Some(rest) = code.strip_prefix("import") else { continue };
        if !rest.chars().next().is_some_and(char::is_whitespace) {
            continue;
        }
        let mut words = rest.split_whitespace();
        let Some(module_path) = words.next() else { continue };
        let alias = if words.next() == Some("as") { words.next() } else { None };
        let Some(bound) = alias.or_else(|| module_path.rsplit('.').next()) else { continue };
        if bound.is_empty() {
            continue;
        }
        let target = resolve_import_target(folder, module_path);
        out.entry(bound.to_owned()).or_insert(ImportBinding {
            module_path: module_path.to_owned(),
            target,
        });
    }
    out
}

/// The module paths of the `import` lines in `text`, from the parser when the buffer parses and
/// from a direct line scan otherwise (the same fallback as [`import_bindings`]).
fn imported_module_paths(text: &str) -> Vec<String> {
    if let Ok(file) = uw_core::parse("doc", "doc.uw", text) {
        return file
            .imports
            .iter()
            .map(|import| {
                import
                    .path
                    .parts
                    .iter()
                    .map(|part| part.text.as_str())
                    .collect::<Vec<_>>()
                    .join(".")
            })
            .collect();
    }
    let mut out = Vec::new();
    for line in text.lines() {
        let code = line.split("//").next().unwrap_or(line).trim();
        let Some(rest) = code.strip_prefix("import") else { continue };
        if !rest.chars().next().is_some_and(char::is_whitespace) {
            continue;
        }
        if let Some(module_path) = rest.split_whitespace().next() {
            out.push(module_path.to_owned());
        }
    }
    out
}

/// When the cursor is in the module path of an `import` line, the typed prefix of that path
/// (`import oz` at the end gives `"oz"`, `import ` gives `""`); `None` outside an import path
/// (after `as`, in a comment, or on any other line).
fn import_path_at(line_text: &str, character: usize) -> Option<String> {
    let chars: Vec<char> = line_text.chars().collect();
    let at = character.min(chars.len());
    let before: String = chars[..at].iter().collect();
    let trimmed = before.trim_start();
    let rest = trimmed.strip_prefix("import")?;
    if !rest.chars().next().is_some_and(char::is_whitespace) {
        return None;
    }
    let path = rest.trim_start();
    if path.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.')) {
        Some(path.to_owned())
    } else {
        None
    }
}

/// Import path completions for an `import ` line: dotted project file paths (`a/b.uw` →
/// `a.b`; `features/a/b.uw` only as the resolved short form `a.b`), folder-level prefixes
/// (`ozellikler.`), and the standard library's `std.<name>` modules. The document itself and
/// every file or std module already imported are left out.
fn import_completion_candidates(
    folder: &Path,
    document_path: &Path,
    text: &str,
    prefix: &str,
) -> Vec<CompletionCandidate> {
    let mut out: BTreeMap<String, CompletionCandidate> = BTreeMap::new();
    let imports = imported_module_paths(text);
    let imported_targets: Vec<PathBuf> = imports
        .iter()
        .filter_map(|module_path| resolve_import_target(folder, module_path))
        .collect();
    let already_imported =
        |target: &Path| imported_targets.iter().any(|used| same_fs_path(used, target));
    let project = crate::core_build::read_project(folder).unwrap_or_default();
    let entry = uw_core::project::entry_file(folder);
    for (_, shown, _) in &project {
        if shown == &entry {
            continue;
        }
        let inner = shown.strip_prefix("features/").unwrap_or(shown);
        let Some(stem) = inner.strip_suffix(".uw") else { continue };
        let dotted = stem.replace('/', ".");
        if dotted.is_empty() {
            continue;
        }
        let parts: Vec<&str> = dotted.split('.').collect();
        for depth in 1..parts.len() {
            let label = format!("{}.", parts[..depth].join("."));
            if label.starts_with(prefix) {
                out.entry(label.clone()).or_insert(CompletionCandidate {
                    label,
                    kind: 19, // Folder
                    detail: "klasör".to_owned(),
                });
            }
        }
        let target = folder.join(shown);
        if same_fs_path(&target, document_path) || already_imported(&target) {
            continue;
        }
        if dotted.starts_with(prefix) {
            out.entry(dotted.clone()).or_insert(CompletionCandidate {
                label: dotted,
                kind: 17, // File
                detail: shown.clone(),
            });
        }
    }
    for (name, _) in uw_core::lower::std_sources() {
        let label = format!("std.{name}");
        if imports.iter().any(|module_path| module_path == &label) {
            continue;
        }
        if label.starts_with(prefix) {
            out.entry(label.clone()).or_insert(CompletionCandidate {
                label,
                kind: 9, // Module
                detail: "standart kütüphane".to_owned(),
            });
        }
    }
    out.into_values().collect()
}

/// `alias.rest` for an import of `module_path`: the canonical module word the explain provider
/// knows (`import std.math as m` → `m.clamp` reads as `math.clamp`).
fn canonical_import_word(module_path: &str, rest: &str) -> String {
    let module = module_path.rsplit('.').next().unwrap_or(module_path);
    format!("{module}.{rest}")
}

/// Whether two local paths name the same file: canonical equality when both exist, else a
/// normalized string compare (same idea as [`same_file`]).
fn same_fs_path(a: &Path, b: &Path) -> bool {
    if let (Ok(ca), Ok(cb)) = (a.canonicalize(), b.canonicalize()) {
        return ca == cb;
    }
    let norm = |p: &Path| {
        p.display().to_string().replace('\\', "/").trim_start_matches('/').to_lowercase()
    };
    norm(a) == norm(b)
}

/// Hover text for a symbol of an imported/project file: its source line, leading doc comment,
/// type and where it lives.
fn symbol_hover_markdown(sym: &DocSym, content: &str, target: &Path, folder: &Path) -> String {
    docs::symbol_markdown(sym, content, target, folder)
}

/// Completion item kind for a [`DocSym`] symbol kind (LSP SymbolKind → CompletionItemKind).
fn completion_kind_for_symbol(kind: u32) -> u32 {
    match kind {
        12 => 3,  // Function
        14 => 21, // Constant
        13 => 6,  // Variable
        8 => 5,   // Field
        5 => 7,   // Class
        6 => 2,   // Method
        23 => 22, // Struct
        24 => 23, // Event
        _ => 6,
    }
}

/// The lexical identifier a top-level symbol is declared with: the last dotted
/// segment for qualified items (`menu.campsite` → `campsite`, `troop.river_guard` →
/// `river_guard`), the whole name otherwise.
fn symbol_ident(sym: &DocSym) -> &str {
    sym.name.rsplit('.').next().unwrap_or(sym.name.as_str())
}

/// Whether a symbol is a plain top-level declaration a rename may touch (not an
/// `override ...`, `on ...`, `talk ...` listener whose display name has spaces).
fn symbol_is_renamable(sym: &DocSym) -> bool {
    !sym.name.chars().any(char::is_whitespace) && !sym.keys.is_empty()
}

fn same_symbol_decl(a: &DocSym, b: &DocSym) -> bool {
    a.name == b.name
        && a.kind == b.kind
        && a.sel_start_line == b.sel_start_line
        && a.sel_start_col == b.sel_start_col
        && a.sel_end_col == b.sel_end_col
}

/// A valid UW identifier for a new name: starts with a letter or `_`, continues with
/// letters/digits/`_`, and is not a core keyword.
fn is_valid_uw_ident(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else { return false };
    if !(first.is_alphabetic() || first == '_') {
        return false;
    }
    if !chars.all(|c| c.is_alphanumeric() || c == '_') {
        return false;
    }
    !matches!(
        name,
        "fn" | "inline"
            | "var"
            | "const"
            | "let"
            | "if"
            | "else"
            | "for"
            | "while"
            | "in"
            | "return"
            | "import"
            | "as"
            | "class"
            | "menu"
            | "screen"
            | "event"
            | "on"
            | "every"
            | "override"
            | "extend"
            | "new"
            | "talk"
            | "reply"
            | "true"
            | "false"
            | "and"
            | "or"
            | "not"
            | "when"
            | "where"
    )
}

fn lex_tokens(text: &str) -> Vec<uw_core::lex::Token> {
    let (tokens, _, _) = uw_core::lex::lex("doc", text);
    tokens
}

fn is_newline(tok: &uw_core::lex::Tok) -> bool {
    matches!(tok, uw_core::lex::Tok::Newline)
}

fn is_dot(tok: &uw_core::lex::Tok) -> bool {
    matches!(tok, uw_core::lex::Tok::Dot)
}

/// Token indices belonging to top-level `import ...` lines: the module path and alias
/// there bind names and are not uses of a top-level declaration.
fn import_line_token_indices(tokens: &[uw_core::lex::Token]) -> std::collections::BTreeSet<usize> {
    let mut out = std::collections::BTreeSet::new();
    let mut i = 0usize;
    while i < tokens.len() {
        let at_line_start = i == 0 || is_newline(&tokens[i - 1].tok);
        let is_import = matches!(&tokens[i].tok, uw_core::lex::Tok::Word(w) if w == "import");
        if at_line_start && is_import {
            let mut j = i;
            while j < tokens.len() && !is_newline(&tokens[j].tok) {
                out.insert(j);
                j += 1;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// 0-based `(line, start_col, end_col)` of a single-line token span.
fn token_lsp_range(text: &str, span: uw_core::ast::Span) -> (usize, usize, usize) {
    let (line, start, end_line, end) = span_to_lsp(text, span);
    let end_col = if end_line == line { end } else { start + 1 };
    (line, start, end_col)
}

/// Occurrences of a top-level symbol's identifier in its own declaring file: bare
/// tokens (declaration and uses), plus qualified forms (`menu.camp`, `troop.x`) when
/// that dotted form is one of the symbol's keys. `obj.name` field accesses do not match,
/// and import lines, comments and string literals are skipped (the lexer drops comments
/// and emits strings as whole `Tok::Str` tokens).
fn symbol_occurrences_in_own_file(
    text: &str,
    sym: &DocSym,
    ident: &str,
) -> Vec<(usize, usize, usize)> {
    let tokens = lex_tokens(text);
    let skip = import_line_token_indices(&tokens);
    let mut out = Vec::new();
    for i in 0..tokens.len() {
        if skip.contains(&i) {
            continue;
        }
        let uw_core::lex::Tok::Word(word) = &tokens[i].tok else { continue };
        if word != ident {
            continue;
        }
        if i >= 2 && is_dot(&tokens[i - 1].tok) {
            if let uw_core::lex::Tok::Word(prefix) = &tokens[i - 2].tok {
                let qualified = format!("{prefix}.{ident}");
                if sym.keys.iter().any(|k| k == &qualified) || sym.name == qualified {
                    out.push(token_lsp_range(text, tokens[i].span));
                }
            }
            continue;
        }
        out.push(token_lsp_range(text, tokens[i].span));
    }
    out
}

/// Occurrences of an imported top-level symbol in another file: only `alias.name` (or
/// `alias.kind.name` for a qualified declaration) where `alias` is an import binding of
/// that file resolving to the declaring file. Comments, strings and import lines are
/// skipped through the lexer tokens.
fn symbol_occurrences_in_importing_file(
    folder: &Path,
    text: &str,
    sym: &DocSym,
    ident: &str,
    target_path: &Path,
) -> Vec<(usize, usize, usize)> {
    let bindings = import_bindings(folder, text);
    let aliases: Vec<&str> = bindings
        .iter()
        .filter(|(_, b)| b.target.as_deref().is_some_and(|t| same_fs_path(t, target_path)))
        .map(|(name, _)| name.as_str())
        .collect();
    if aliases.is_empty() {
        return Vec::new();
    }
    let tokens = lex_tokens(text);
    let skip = import_line_token_indices(&tokens);
    let mut out = Vec::new();
    for i in 0..tokens.len() {
        if skip.contains(&i) {
            continue;
        }
        let uw_core::lex::Tok::Word(word) = &tokens[i].tok else { continue };
        if !aliases.contains(&word.as_str()) {
            continue;
        }
        if i + 2 >= tokens.len() || !is_dot(&tokens[i + 1].tok) {
            continue;
        }
        let uw_core::lex::Tok::Word(member) = &tokens[i + 2].tok else { continue };
        if member == ident {
            out.push(token_lsp_range(text, tokens[i + 2].span));
        } else if i + 4 < tokens.len()
            && is_dot(&tokens[i + 3].tok)
            && let uw_core::lex::Tok::Word(tail) = &tokens[i + 4].tok
        {
            let qualified = format!("{member}.{ident}");
            if tail == ident
                && (sym.keys.iter().any(|k| k == &qualified) || sym.name == qualified)
            {
                out.push(token_lsp_range(text, tokens[i + 4].span));
            }
        }
    }
    out
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| -> Option<u8> {
                match b {
                    b'0'..=b'9' => Some(b - b'0'),
                    b'a'..=b'f' => Some(b - b'a' + 10),
                    b'A'..=b'F' => Some(b - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Splices one ranged change into `text` (the server advertises Full sync, but a client
/// that sends ranges anyway gets them applied instead of dropped). Positions are LSP
/// 0-based line/character (character = char index in the line).
fn splice_range(text: &str, range: &Value, replacement: &str) -> String {
    let offset = |pos: &Value| -> usize {
        let line = pos.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
        let character = pos.get("character").and_then(Value::as_u64).unwrap_or(0) as usize;
        let mut current_line = 0usize;
        let mut line_start = 0usize;
        for (index, ch) in text.char_indices() {
            if current_line == line {
                // character counts chars from line_start.
                let mut at = index;
                for (seen, (j, c)) in text[index..].char_indices().enumerate() {
                    if seen == character {
                        at = index + j;
                        break;
                    }
                    if c == '\n' {
                        at = index + j;
                        break;
                    }
                    at = index + j + c.len_utf8();
                }
                let _ = line_start;
                return at.min(text.len());
            }
            if ch == '\n' {
                current_line += 1;
                line_start = index + 1;
            }
        }
        let _ = line_start;
        text.len()
    };
    let Some(start) = range.get("start") else { return replacement.to_owned() };
    let Some(end) = range.get("end") else { return replacement.to_owned() };
    let (s, e) = (offset(start), offset(end));
    let (s, e) = (s.min(e), e.max(s));
    let mut out = String::with_capacity(text.len() + replacement.len());
    out.push_str(&text[..s.min(text.len())]);
    out.push_str(replacement);
    out.push_str(&text[e.min(text.len())..]);
    out
}

/// The word under an LSP position: `(word, start_char, end_char)` in chars on that
/// line. Word chars are alphanumerics plus `_`, `.` and `$` (dotted core words and kit
/// globals hover whole); surrounding dots are trimmed. Cursor past the line end clamps.
fn word_at(text: &str, line: usize, character: usize) -> Option<(String, usize, usize)> {
    let line_text = text.lines().nth(line)?;
    let chars: Vec<char> = line_text.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '$');
    let at = character.min(chars.len());
    let mut start = at;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    let mut end = at;
    while end < chars.len() && is_word(chars[end]) {
        end += 1;
    }
    while start < end && chars[start] == '.' {
        start += 1;
    }
    while end > start && chars[end - 1] == '.' {
        end -= 1;
    }
    if start >= end {
        return None;
    }
    Some((chars[start..end].iter().collect(), start, end))
}

/// The phrase the checker's unused-import warning carries in every file but the entry file.
const UNUSED_IMPORT_MARKER: &str = "is never used in this file";

/// One diagnostic in LSP wire form (`range` 0-based, `source`/`code` as published).
fn diag_to_json(d: &Diag) -> Value {
    let mut diag = json!({
        "range": {
            "start": { "line": d.line.saturating_sub(1), "character": d.column.saturating_sub(1) },
            "end": { "line": d.end_line.saturating_sub(1), "character": d.end_column.saturating_sub(1) },
        },
        "severity": d.severity,
        "source": "uw",
        "message": d.message,
    });
    if !d.code.is_empty() {
        diag["code"] = Value::String(d.code.clone());
    }
    diag
}

enum RenameOutcome {
    Edit(Value, String),
    Rejected(String),
}

struct Server<R: BufRead, W: Write> {
    reader: R,
    writer: W,
    docs: BTreeMap<String, String>,
    /// Last diagnostics published per document URI, so code actions still know the
    /// compiler's unused-import lines even when a client sends an empty context.
    published: BTreeMap<String, Vec<Diag>>,
    shutdown: bool,
    exit: bool,
    provider: Provider,
    hover: HoverProvider,
    completion: CompletionProvider,
    /// Workspace roots announced by `initialize` (`rootUri`/`rootPath`/`workspaceFolders`).
    roots: Vec<PathBuf>,
}

impl<R: BufRead, W: Write> Server<R, W> {
    fn new(
        reader: R,
        writer: W,
        provider: Provider,
        hover: HoverProvider,
        completion: CompletionProvider,
    ) -> Self {
        Server {
            reader,
            writer,
            docs: BTreeMap::new(),
            published: BTreeMap::new(),
            shutdown: false,
            exit: false,
            provider,
            hover,
            completion,
            roots: Vec::new(),
        }
    }

    fn run(&mut self) -> ExitCode {
        while !self.exit {
            let Some(message) = self.read_message() else { break };
            self.handle(&message);
        }
        if self.shutdown { ExitCode::SUCCESS } else { ExitCode::FAILURE }
    }

    /// One framed message, or `None` at EOF (a torn final frame also ends the loop:
    /// the client is gone either way).
    fn read_message(&mut self) -> Option<Value> {
        let mut length: usize = 0;
        loop {
            let mut line = String::new();
            let read = self.reader.read_line(&mut line).ok()?;
            if read == 0 {
                return None;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                if length == 0 {
                    continue;
                }
                break;
            }
            let lower = trimmed.to_lowercase();
            if let Some(value) = lower.strip_prefix("content-length:") {
                length = value.trim().parse().ok()?;
            }
        }
        let mut body = vec![0u8; length];
        self.reader.read_exact(&mut body).ok()?;
        serde_json::from_slice(&body).ok()
    }

    fn write_message(&mut self, value: &Value) {
        let body = value.to_string();
        let _ = write!(self.writer, "Content-Length: {}\r\n\r\n{}", body.len(), body);
        let _ = self.writer.flush();
    }

    fn respond(&mut self, id: &Value, result: Value) {
        self.write_message(&json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    }

    fn respond_error(&mut self, id: &Value, code: i64, message: &str) {
        self.write_message(&json!({
            "jsonrpc": "2.0", "id": id,
            "error": { "code": code, "message": message },
        }));
    }

    fn publish(&mut self, uri: &str, diags: Vec<Diag>) {
        self.published.insert(uri.to_owned(), diags.clone());
        let diagnostics: Vec<Value> = diags.iter().map(diag_to_json).collect();
        self.write_message(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/publishDiagnostics",
            "params": { "uri": uri, "diagnostics": diagnostics },
        }));
    }

    /// The open buffer (URI, text) for `target` when that file is open, else its text on disk.
    fn load_path_content(&self, target: &Path) -> Option<(String, String)> {
        for (doc_uri, body) in &self.docs {
            if same_fs_path(&uri_to_path(doc_uri), target) {
                return Some((doc_uri.clone(), body.clone()));
            }
        }
        std::fs::read_to_string(target).ok().map(|body| (path_to_uri(target), body))
    }

    /// A declared symbol hover for `word` in the current buffer or anywhere in the project, in
    /// the same order Studio's workspace-symbol hover used (current file first, then project
    /// `.uw` files, exact name/key matches only). Only plain declaration names are considered.
    fn symbol_hover_for(&self, path: &Path, text: &str, folder: &Path, word: &str) -> Option<String> {
        let match_symbol = |symbols: Vec<DocSym>| -> Option<DocSym> {
            symbols.into_iter().find(|sym| {
                (!sym.name.chars().any(char::is_whitespace) && sym.name == word)
                    || sym.keys.iter().any(|key| key == word)
            })
        };
        if let Some(sym) = match_symbol(extract_document_symbols(text)) {
            return Some(symbol_hover_markdown(&sym, text, path, folder));
        }
        for (file_path, _file_uri, content) in self.project_documents(folder) {
            if same_fs_path(&file_path, path) {
                continue;
            }
            let Some(sym) = match_symbol(extract_document_symbols(&content)) else { continue };
            return Some(symbol_hover_markdown(&sym, &content, &file_path, folder));
        }
        None
    }

    /// The hover answer for one request: record fields, std functions/modules, workspace
    /// symbols, local bindings, keywords, and finally the explain/`uw words --core` provider for
    /// the word under the cursor (from the open buffer, else the file on disk); `null` when
    /// there is no word there or nothing knows it. A dotted `alias.name` resolves `alias`
    /// through the file's imports: a project target shows that file's declaration, a `std.`
    /// import is explained under its module's canonical name.
    fn hover_result(&self, params: &Value) -> Value {
        let Some(doc) = params.get("textDocument") else { return Value::Null };
        let Some(uri) = doc.get("uri").and_then(Value::as_str) else { return Value::Null };
        let position = params.get("position").cloned().unwrap_or(Value::Null);
        let line = position.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
        let character = position.get("character").and_then(Value::as_u64).unwrap_or(0) as usize;
        let path = uri_to_path(uri);
        let text = match self.docs.get(uri) {
            Some(text) => text.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(_) => return Value::Null,
            },
        };
        let folder = project_folder_for(&path)
            .unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default());
        let line_text = text.lines().nth(line).unwrap_or("").to_owned();
        // On an `import a.b` line the hover answers the resolved target file (or std module).
        if let Some(info) = import_line_info(&line_text) {
            let on_code = line_text
                .find("//")
                .map(|byte| character < line_text[..byte].chars().count())
                .unwrap_or(true);
            if on_code
                && let Some(module) = catalog::std_module(&info.module_path)
            {
                return json!({
                    "contents": { "kind": "markdown", "value": docs::std_module_markdown(module) },
                    "range": {
                        "start": { "line": line, "character": info.start },
                        "end": { "line": line, "character": info.end },
                    },
                });
            }
            if on_code
                && let Some(hover_text) = import_hover_text(&folder, &info.module_path)
            {
                return json!({
                    "contents": { "kind": "markdown", "value": hover_text },
                    "range": {
                        "start": { "line": line, "character": info.start },
                        "end": { "line": line, "character": info.end },
                    },
                });
            }
        }
        let Some((word, start, end)) = word_at(&text, line, character) else { return Value::Null };
        let card = |value: String| {
            json!({
                "contents": { "kind": "markdown", "value": value },
                "range": {
                    "start": { "line": line, "character": start },
                    "end": { "line": line, "character": end },
                },
            })
        };
        let bindings = import_bindings(&folder, &text);
        let mut canonical = word.clone();
        if let Some((prefix, rest)) = word.split_once('.')
            && let Some(binding) = bindings.get(prefix)
        {
            if let Some(target) = &binding.target
                && let Some((_, content)) = self.load_path_content(target)
                && let Some(sym) = extract_document_symbols(&content).into_iter().find(|sym| {
                    sym.keys.iter().any(|k| k == rest || k == &word) || sym.name == rest
                })
            {
                return card(symbol_hover_markdown(&sym, &content, target, &folder));
            }
            canonical = canonical_import_word(&binding.module_path, rest);
        }
        // 1. Context-aware record field inside a record/menu body.
        if !word.contains('.')
            && let Some(value) = intel::record_field_hover(&text, line, character, &word)
        {
            return card(value);
        }
        // 2. Standard-library function (aliases resolved above; `std.` prefix accepted).
        if let Some((module, function)) = catalog::std_function(&canonical) {
            return card(docs::std_fn_markdown(&module.name, function));
        }
        // 3. Declared project symbols (current file and workspace).
        if let Some(value) = self.symbol_hover_for(&path, &text, &folder, &word) {
            return card(value);
        }
        // 4. Local variable / loop variable / function or listener parameter.
        if !word.contains('.')
            && catalog::keyword(&word).is_none()
            && let Some(value) = docs::local_binding_hover(&text, line, &word)
        {
            return card(value);
        }
        // 5. Standard-library module card (`std.math` or a bare short name in module context).
        let is_import_line = line_text.trim_start().starts_with("import ");
        let char_after = line_text.chars().nth(end);
        let module_word = (word.starts_with("std.")
            || (!word.contains('.') && (is_import_line || char_after == Some('.'))))
        .then(|| word.clone());
        if let Some(module_word) = module_word
            && let Some(module) = catalog::std_module(&module_word)
        {
            return card(docs::std_module_markdown(module));
        }
        // 6. UW keyword / builtin type from the closed keyword contract.
        if !word.contains('.')
            && let Some(keyword) = catalog::keyword(&word)
        {
            return card(docs::keyword_markdown(keyword));
        }
        // 7. `uw explain` docs + kit trap notes, then the core vocabulary provider.
        match (self.hover)(&folder, &canonical) {
            Some(text) => card(text),
            None => Value::Null,
        }
    }

    /// Current-file and project top-level declarations for completion: (symbol, shown path,
    /// 1-based line of the declaration identifier).
    fn workspace_completion_symbols(
        &self,
        path: &Path,
        text: &str,
        folder: &Path,
    ) -> Vec<(DocSym, String, usize)> {
        let mut out = Vec::new();
        let rel_of = |path: &Path| {
            path.strip_prefix(folder)
                .unwrap_or(path)
                .display()
                .to_string()
                .replace('\\', "/")
        };
        let current_rel = rel_of(path);
        for sym in extract_document_symbols(text) {
            out.push((sym, current_rel.clone(), 0));
        }
        for (file_path, _file_uri, content) in self.project_documents(folder) {
            if same_fs_path(&file_path, path) {
                continue;
            }
            let rel = rel_of(&file_path);
            for sym in extract_document_symbols(&content) {
                out.push((sym, rel.clone(), 0));
            }
        }
        out.into_iter()
            .map(|(sym, rel, _)| {
                let line = sym.sel_start_line + 1;
                (sym, rel, line)
            })
            .collect()
    }

    /// The completion list for one request: candidates for the fragment at the cursor,
    /// each replacing exactly that fragment (`textEdit` range from its start to the cursor).
    /// A dotted `alias.` fragment lists the imported project file's declarations (or rewrites
    /// a `std.` alias to its canonical module name for the provider). General completion merges
    /// Studio's sources: record-schema fields, import bindings, workspace symbols, std modules and
    /// functions, the closed keyword contract, and the project/core `uw words` vocabulary.
    fn completion_result(&self, params: &Value) -> Value {
        let empty = json!({ "isIncomplete": false, "items": [] });
        let Some(doc) = params.get("textDocument") else { return empty };
        let Some(uri) = doc.get("uri").and_then(Value::as_str) else { return empty };
        let position = params.get("position").cloned().unwrap_or(Value::Null);
        let line = position.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
        let character = position.get("character").and_then(Value::as_u64).unwrap_or(0) as usize;
        let path = uri_to_path(uri);
        let text = match self.docs.get(uri) {
            Some(text) => text.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(_) => return empty,
            },
        };
        let (fragment, start) = fragment_at(&text, line, character);
        let folder = project_folder_for(&path)
            .unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default());
        let to_item = |label: &str, kind: u32, detail: &str| -> Value {
            completion_item_json(line, character, start, label, kind, detail, None, None, None)
        };

        if let Some(line_text) = text.lines().nth(line)
            && let Some(import_prefix) = import_path_at(line_text, character)
        {
            let items: Vec<Value> = import_completion_candidates(&folder, &path, &text, &import_prefix)
                .into_iter()
                .map(|c| {
                    let (label, kind, detail) = (c.label, c.kind, c.detail);
                    to_item(&label, kind, &detail)
                })
                .collect();
            return json!({ "isIncomplete": false, "items": items });
        }

        let bindings = import_bindings(&folder, &text);
        if let Some((prefix, rest)) = fragment.split_once('.')
            && let Some(binding) = bindings.get(prefix)
        {
            let mut candidates: BTreeMap<String, CompletionCandidate> = BTreeMap::new();
            if let Some(target) = &binding.target {
                if let Some((_, content)) = self.load_path_content(target) {
                    for sym in extract_document_symbols(&content) {
                        if sym.name.chars().any(char::is_whitespace) {
                            continue;
                        }
                        let label = format!("{prefix}.{}", sym.name);
                        if !completion_matches(&label, &fragment) {
                            continue;
                        }
                        candidates.entry(label.clone()).or_insert(CompletionCandidate {
                            label,
                            kind: completion_kind_for_symbol(sym.kind),
                            detail: sym.detail,
                        });
                    }
                }
            } else {
                let module = binding.module_path.rsplit('.').next().unwrap_or(&binding.module_path);
                let canonical_prefix = format!("{module}.");
                let query = format!("{canonical_prefix}{rest}");
                for c in (self.completion)(&folder, &query) {
                    let Some(suffix) = c.label.strip_prefix(&canonical_prefix) else { continue };
                    let label = format!("{prefix}.{suffix}");
                    if !completion_matches(&label, &fragment) {
                        continue;
                    }
                    candidates.entry(label.clone()).or_insert(CompletionCandidate {
                        label,
                        kind: c.kind,
                        detail: c.detail,
                    });
                }
            }
            let items: Vec<Value> = candidates
                .into_values()
                .map(|c| {
                    let (label, kind, detail) = (c.label, c.kind, c.detail);
                    to_item(&label, kind, &detail)
                })
                .collect();
            return json!({ "isIncomplete": false, "items": items });
        }

        let mut items: Vec<Value> = Vec::new();
        let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut push = |label: String,
                        kind: u32,
                        detail: &str,
                        insert_text: Option<String>,
                        documentation: Option<String>,
                        sort_text: Option<String>| {
            if label.is_empty() || !seen.insert(label.clone()) {
                return;
            }
            items.push(completion_item_json(
                line,
                character,
                start,
                &label,
                kind,
                detail,
                insert_text,
                documentation,
                sort_text,
            ));
        };

        // 0. Context-aware record fields (compiler record schemas).
        if !fragment.contains('.') {
            for candidate in intel::record_field_candidates(&text, line, character, &fragment) {
                push(
                    candidate.label,
                    candidate.kind,
                    &candidate.detail,
                    candidate.insert_text,
                    candidate.documentation,
                    candidate.sort_text,
                );
            }
        }
        // 1. Import bindings of this file, then live workspace symbols (user code first).
        for (bound, binding) in &bindings {
            if completion_matches(bound, &fragment) {
                push(
                    bound.clone(),
                    9, // Module
                    &format!("import {}", binding.module_path),
                    None,
                    None,
                    Some(format!("0_{bound}")),
                );
            }
        }
        const MAX_COMPLETION_SYMBOLS: usize = 800;
        let mut symbol_count = 0usize;
        for (sym, rel, line_no) in self.workspace_completion_symbols(&path, &text, &folder) {
            if symbol_count >= MAX_COMPLETION_SYMBOLS {
                break;
            }
            let detail = if sym.detail.is_empty() {
                format!("{rel}:{line_no}")
            } else {
                format!("{} ({rel}:{line_no})", sym.detail)
            };
            let kind = completion_kind_for_symbol(sym.kind);
            let mut labels: Vec<String> = Vec::new();
            if !sym.name.chars().any(char::is_whitespace) {
                labels.push(sym.name.clone());
            }
            for key in &sym.keys {
                if key != &sym.name && !key.chars().any(char::is_whitespace) {
                    labels.push(key.clone());
                }
            }
            for label in labels {
                if completion_matches(&label, &fragment) {
                    symbol_count += 1;
                    push(
                        label.clone(),
                        kind,
                        &detail,
                        None,
                        None,
                        Some(format!("0_{label}")),
                    );
                }
            }
        }
        // 2. Built-in `std.*` modules and `std.<module>.<fn>` functions.
        for candidate in intel::std_candidates(&fragment) {
            push(
                candidate.label,
                candidate.kind,
                &candidate.detail,
                candidate.insert_text,
                candidate.documentation,
                candidate.sort_text,
            );
        }
        // 3. UW v1 keywords and primitive types from the closed keyword contract.
        for candidate in intel::keyword_candidates(&fragment) {
            push(
                candidate.label,
                candidate.kind,
                &candidate.detail,
                candidate.insert_text,
                candidate.documentation,
                candidate.sort_text,
            );
        }
        // 4. Project words and the compiler's `uw words --core` vocabulary.
        for candidate in (self.completion)(&folder, &fragment) {
            push(candidate.label, candidate.kind, &candidate.detail, None, None, None);
        }
        json!({ "isIncomplete": false, "items": items })
    }

    /// `textDocument/signatureHelp`: parameter hints for std functions and project `fn`/`event`
    /// declarations, using the compiler's std sources and the parsed symbol signatures.
    fn signature_help_result(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return Value::Null;
        };
        let position = params.get("position").cloned().unwrap_or(Value::Null);
        let line = position.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
        let character = position.get("character").and_then(Value::as_u64).unwrap_or(0) as usize;
        let path = uri_to_path(uri);
        let text = match self.docs.get(uri) {
            Some(text) => text.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(_) => return Value::Null,
            },
        };
        let line_text = text.lines().nth(line).unwrap_or("");
        let Some((call_name, commas)) = intel::call_context(line_text, character) else {
            return Value::Null;
        };
        let folder = project_folder_for(&path)
            .unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default());
        let bindings = import_bindings(&folder, &text);
        let mut canonical = call_name.clone();
        if let Some((prefix, rest)) = call_name.split_once('.')
            && let Some(binding) = bindings.get(prefix)
            && binding.target.is_none()
        {
            canonical = canonical_import_word(&binding.module_path, rest);
        }
        if let Some((module, function)) = catalog::std_function(&canonical) {
            let doc = if function.doc.is_empty() {
                format!("*Standart Kütüphane · `std.{}`*", module.name)
            } else {
                format!("{}\n\n*Standart Kütüphane · `std.{}`*", function.doc, module.name)
            };
            return intel::signature_help_json(
                &function.signature,
                Some(doc),
                &function.params,
                commas,
            );
        }
        let callable = |sym: &DocSym| -> bool {
            sym.keys.iter().any(|key| key == &call_name)
                || sym.name == call_name
                || (sym.detail.starts_with("fn(") && sym.name == call_name)
                || (sym.detail.starts_with("event(") && sym.name == call_name)
        };
        let is_fn_or_event = |sym: &DocSym| -> bool {
            (sym.kind == 12 && sym.detail.starts_with("fn("))
                || (sym.kind == 24 && sym.detail.starts_with("event("))
        };
        let find = |symbols: Vec<DocSym>| -> Option<DocSym> {
            symbols
                .into_iter()
                .find(|sym| is_fn_or_event(sym) && callable(sym))
        };
        let mut found: Option<(DocSym, String, PathBuf)> = None;
        if let Some((prefix, rest)) = call_name.split_once('.')
            && let Some(binding) = bindings.get(prefix)
            && let Some(target) = &binding.target
            && let Some((_, content)) = self.load_path_content(target)
            && let Some(sym) = extract_document_symbols(&content).into_iter().find(|sym| {
                is_fn_or_event(sym)
                    && (sym.keys.iter().any(|key| key == rest || key == &call_name)
                        || sym.name == rest
                        || sym.name == call_name)
            })
        {
            found = Some((sym, content, target.clone()));
        }
        if found.is_none()
            && let Some(sym) = find(extract_document_symbols(&text))
        {
            found = Some((sym, text.clone(), path.clone()));
        }
        if found.is_none() {
            for (file_path, _file_uri, content) in self.project_documents(&folder) {
                if same_fs_path(&file_path, &path) {
                    continue;
                }
                if let Some(sym) = find(extract_document_symbols(&content)) {
                    found = Some((sym, content, file_path));
                    break;
                }
            }
        }
        let Some((sym, content, target)) = found else { return Value::Null };
        let Some(signature) = intel::symbol_signature(&sym.name, &sym.detail) else {
            return Value::Null;
        };
        let lines: Vec<&str> = content.lines().collect();
        let doc_line = sym.start_line.min(sym.sel_start_line);
        let mut doc = docs::leading_doc_comment(&lines, doc_line).unwrap_or_default();
        let shown = target
            .strip_prefix(&folder)
            .unwrap_or(&target)
            .display()
            .to_string()
            .replace('\\', "/");
        let location = format!("Tanım: {shown}:{}", sym.sel_start_line + 1);
        if doc.is_empty() {
            doc = location;
        } else {
            doc.push_str("\n\n");
            doc.push_str(&location);
        }
        intel::signature_help_json(&signature.label, Some(doc), &signature.params, commas)
    }

    /// `textDocument/semanticTokens/full`: the full-file semantic token stream (delta-encoded).
    fn semantic_tokens_result(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return json!({ "data": [] });
        };
        let path = uri_to_path(uri);
        let text = match self.docs.get(uri) {
            Some(text) => text.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(_) => return json!({ "data": [] }),
            },
        };
        let folder = project_folder_for(&path)
            .unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default());
        let symbols = extract_document_symbols(&text);
        let bindings = import_bindings(&folder, &text);
        let mut imported_symbols: BTreeMap<String, Vec<DocSym>> = BTreeMap::new();
        for (bound, binding) in &bindings {
            if let Some(target) = &binding.target
                && let Some((_, content)) = self.load_path_content(target)
            {
                imported_symbols.insert(bound.clone(), extract_document_symbols(&content));
            }
        }
        let data = semantic::compute(&text, &symbols, &bindings, &imported_symbols);
        json!({ "data": data })
    }

    /// All project `.uw` documents under `folder`, with open buffers preferred over the
    /// on-disk text. Sorted by URI for deterministic reference/rename/symbol answers.
    fn project_documents(&self, folder: &Path) -> Vec<(PathBuf, String, String)> {
        let mut out: Vec<(PathBuf, String, String)> = Vec::new();
        let mut seen: Vec<PathBuf> = Vec::new();
        for (doc_uri, body) in &self.docs {
            let path = uri_to_path(doc_uri);
            let in_folder = project_folder_for(&path).is_some_and(|f| same_fs_path(&f, folder))
                || path.parent().is_some_and(|parent| same_fs_path(parent, folder));
            if !in_folder {
                continue;
            }
            seen.push(path.clone());
            out.push((path, doc_uri.clone(), body.clone()));
        }
        for file_path in collect_project_uw_files(folder) {
            if seen.iter().any(|s| same_fs_path(s, &file_path)) {
                continue;
            }
            let Ok(body) = std::fs::read_to_string(&file_path) else { continue };
            seen.push(file_path.clone());
            out.push((file_path.clone(), path_to_uri(&file_path), body));
        }
        out.sort_by(|a, b| a.1.cmp(&b.1));
        out
    }

    /// Resolves the top-level symbol at a position: the declaration in the same file,
    /// the member of an `alias.name` import binding (`import a.b as x` / plain import),
    /// or — for a bare name without a local declaration — the exact key in a project file.
    /// Returns `(declaring path, declaring URI, symbol, declaration identifier)`.
    fn locate_top_level_symbol(
        &self,
        path: &Path,
        text: &str,
        line: usize,
        character: usize,
        folder: &Path,
    ) -> Option<(PathBuf, String, DocSym, String)> {
        let (word, _, _) = word_at(text, line, character)?;
        let bindings = import_bindings(folder, text);
        if let Some((prefix, rest)) = word.split_once('.')
            && let Some(binding) = bindings.get(prefix)
        {
            let target = binding.target.clone()?;
            let (file_uri, content) = self.load_path_content(&target)?;
            let sym = extract_document_symbols(&content).into_iter().find(|sym| {
                sym.keys.iter().any(|k| k == rest || k == &word) || sym.name == rest
            })?;
            let ident = symbol_ident(&sym).to_owned();
            return Some((target, file_uri, sym, ident));
        }
        if let Some(sym) = extract_document_symbols(text)
            .into_iter()
            .find(|sym| sym.keys.iter().any(|k| k == &word) || sym.name == word)
        {
            let ident = symbol_ident(&sym).to_owned();
            return Some((path.to_path_buf(), path_to_uri(path), sym, ident));
        }
        if !word.contains('.') {
            for (file_path, file_uri, content) in self.project_documents(folder) {
                if same_fs_path(&file_path, path) {
                    continue;
                }
                if let Some(sym) = extract_document_symbols(&content)
                    .into_iter()
                    .find(|sym| sym.keys.iter().any(|k| k == &word) || sym.name == word)
                {
                    let ident = symbol_ident(&sym).to_owned();
                    return Some((file_path, file_uri, sym, ident));
                }
            }
        }
        None
    }

    /// All occurrences of a top-level symbol across the project: declaration and
    /// same-file uses in its own file; imported `alias.name` uses in other files unless
    /// the identifier is private (`_` prefix), which stays inside its own file.
    fn collect_symbol_occurrences(
        &self,
        target_path: &Path,
        sym: &DocSym,
        ident: &str,
        folder: &Path,
    ) -> Vec<(String, (usize, usize, usize))> {
        let private = ident.starts_with('_');
        let mut out = Vec::new();
        for (file_path, file_uri, content) in self.project_documents(folder) {
            if same_fs_path(&file_path, target_path) {
                for range in symbol_occurrences_in_own_file(&content, sym, ident) {
                    out.push((file_uri.clone(), range));
                }
            } else if !private {
                for range in
                    symbol_occurrences_in_importing_file(folder, &content, sym, ident, target_path)
                {
                    out.push((file_uri.clone(), range));
                }
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        out.dedup();
        out
    }

    /// `workspace/symbol`: searches top-level declaration names in every project file
    /// under the initialized roots (and the folders of open documents), case-insensitively.
    fn workspace_symbol_result(&self, params: &Value) -> Value {
        let query = params.get("query").and_then(Value::as_str).unwrap_or("");
        let query_lower = query.to_lowercase();
        let mut folders: Vec<PathBuf> = Vec::new();
        let add_folder = |folder: PathBuf, folders: &mut Vec<PathBuf>| {
            if folder.as_os_str().is_empty() {
                return;
            }
            if !folders.iter().any(|f| same_fs_path(f, &folder)) {
                folders.push(folder);
            }
        };
        let root_folder = |root: &Path| -> PathBuf {
            if root.is_dir() {
                root.to_path_buf()
            } else {
                project_folder_for(root)
                    .unwrap_or_else(|| root.parent().map(Path::to_path_buf).unwrap_or_default())
            }
        };
        for root in &self.roots {
            add_folder(root_folder(root), &mut folders);
        }
        for doc_uri in self.docs.keys() {
            let path = uri_to_path(doc_uri);
            if let Some(folder) = project_folder_for(&path) {
                add_folder(folder, &mut folders);
            } else if let Some(parent) = path.parent() {
                add_folder(parent.to_path_buf(), &mut folders);
            }
        }
        const MAX_WORKSPACE_SYMBOLS: usize = 500;
        let mut out: Vec<Value> = Vec::new();
        let mut seen_paths: Vec<PathBuf> = Vec::new();
        for folder in &folders {
            for (file_path, file_uri, content) in self.project_documents(folder) {
                if seen_paths.iter().any(|p| same_fs_path(p, &file_path)) {
                    continue;
                }
                seen_paths.push(file_path.clone());
                let container = file_path
                    .strip_prefix(folder)
                    .unwrap_or(&file_path)
                    .display()
                    .to_string()
                    .replace('\\', "/");
                for sym in extract_document_symbols(&content) {
                    let matches = query_lower.is_empty()
                        || sym.name.to_lowercase().contains(&query_lower)
                        || sym.keys.iter().any(|k| k.to_lowercase().contains(&query_lower));
                    if !matches {
                        continue;
                    }
                    out.push(json!({
                        "name": sym.name,
                        "kind": sym.kind,
                        "location": {
                            "uri": file_uri,
                            "range": {
                                "start": { "line": sym.sel_start_line, "character": sym.sel_start_col },
                                "end": { "line": sym.sel_end_line, "character": sym.sel_end_col },
                            },
                        },
                        "containerName": container,
                    }));
                    if out.len() >= MAX_WORKSPACE_SYMBOLS {
                        return Value::Array(out);
                    }
                }
            }
        }
        Value::Array(out)
    }

    /// `textDocument/rename`: computes a `WorkspaceEdit` replacing a top-level symbol in
    /// its declaration and every project use (imported `alias.name` uses included; `_`
    /// private names only in their own file). Rejects invalid identifiers, conflicts in
    /// the declaring file, and non-declaration positions.
    fn rename_result(&self, params: &Value) -> RenameOutcome {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return RenameOutcome::Rejected("Yeniden adlandırma: belge bulunamadı.".to_owned());
        };
        let position = params.get("position").cloned().unwrap_or(Value::Null);
        let line = position.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
        let character = position.get("character").and_then(Value::as_u64).unwrap_or(0) as usize;
        let path = uri_to_path(uri);
        let text = match self.docs.get(uri) {
            Some(t) => t.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(_) => {
                    return RenameOutcome::Rejected(
                        "Yeniden adlandırma: belge okunamadı.".to_owned(),
                    );
                }
            },
        };
        let folder = project_folder_for(&path)
            .unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default());
        let new_name = params.get("newName").and_then(Value::as_str).unwrap_or("");
        if !is_valid_uw_ident(new_name) {
            return RenameOutcome::Rejected(format!(
                "Yeniden adlandırma reddedildi: '{new_name}' geçerli bir UW adı değil."
            ));
        }
        let Some((target_path, _target_uri, sym, ident)) =
            self.locate_top_level_symbol(&path, &text, line, character, &folder)
        else {
            return RenameOutcome::Rejected(
                "Yeniden adlandırma reddedildi: imlecin altında üst düzey bir ad yok.".to_owned(),
            );
        };
        if !symbol_is_renamable(&sym) {
            return RenameOutcome::Rejected(
                "Yeniden adlandırma reddedildi: bu öğe yeniden adlandırılabilir bir üst düzey ad değil."
                    .to_owned(),
            );
        }
        if !ident.starts_with('_') && new_name.starts_with('_') {
            return RenameOutcome::Rejected(format!(
                "Yeniden adlandırma reddedildi: genel ad '{ident}' özel ('_' önekli) bir adla değiştirilemez."
            ));
        }
        if new_name != ident {
            let target_content = self
                .load_path_content(&target_path)
                .map(|(_, content)| content)
                .unwrap_or_default();
            let conflict = extract_document_symbols(&target_content).into_iter().any(|other| {
                !same_symbol_decl(&other, &sym)
                    && (symbol_ident(&other) == new_name || other.name == new_name)
            });
            if conflict {
                return RenameOutcome::Rejected(format!(
                    "Yeniden adlandırma reddedildi: '{new_name}' bu dosyada zaten tanımlı."
                ));
            }
            let target_bindings = import_bindings(&folder, &target_content);
            if target_bindings.contains_key(new_name) {
                return RenameOutcome::Rejected(format!(
                    "Yeniden adlandırma reddedildi: '{new_name}' bu dosyada bir içe aktarma adıyla çakışıyor."
                ));
            }
        }
        let occurrences = self.collect_symbol_occurrences(&target_path, &sym, &ident, &folder);
        if occurrences.is_empty() {
            return RenameOutcome::Rejected(
                "Yeniden adlandırma reddedildi: değiştirilecek kullanım bulunamadı.".to_owned(),
            );
        }
        let mut changes: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for (occ_uri, (occ_line, start, end)) in occurrences {
            changes.entry(occ_uri).or_default().push(json!({
                "range": {
                    "start": { "line": occ_line, "character": start },
                    "end": { "line": occ_line, "character": end },
                },
                "newText": new_name,
            }));
        }
        let mut changes_obj = serde_json::Map::new();
        for (occ_uri, edits) in changes {
            changes_obj.insert(occ_uri, Value::Array(edits));
        }
        let warning = format!(
            "'{ident}' → '{new_name}' yeniden adlandırıldı. Oyuna giden adlar değişir; kayıtlı oyunlarda bu adın değeri sıfırlanabilir."
        );
        RenameOutcome::Edit(json!({ "changes": Value::Object(changes_obj) }), warning)
    }

    /// `textDocument/documentSymbol`: returns the structured outline for the open or on-disk `.uw` file.
    fn document_symbol_result(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return Value::Array(Vec::new());
        };
        let path = uri_to_path(uri);
        let text = match self.docs.get(uri) {
            Some(t) => t.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(_) => return Value::Array(Vec::new()),
            },
        };
        let syms = extract_document_symbols(&text);
        Value::Array(syms.iter().map(doc_sym_to_json).collect())
    }

    /// `textDocument/definition`: resolves imports, `module.symbol`, `kind.id` records/overrides,
    /// and bare declarations across the open document and project `.uw` files.
    fn definition_result(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return Value::Null;
        };
        let position = params.get("position").cloned().unwrap_or(Value::Null);
        let line = position.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
        let character = position.get("character").and_then(Value::as_u64).unwrap_or(0) as usize;
        let path = uri_to_path(uri);
        let text = match self.docs.get(uri) {
            Some(t) => t.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(_) => return Value::Null,
            },
        };
        let Some((word, _, _)) = word_at(&text, line, character) else {
            return Value::Null;
        };
        let folder = project_folder_for(&path)
            .unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default());

        // 1. `import features.trading` / `import lib.map_zones` -> jump to target file start.
        // The whole module path is resolved from the line, so the alias/comment never
        // stands in for it and any cursor column on the path works.
        if let Some(line_text) = text.lines().nth(line)
            && let Some(info) = import_line_info(line_text)
        {
            let code_end = line_text
                .find("//")
                .map(|byte| line_text[..byte].chars().count())
                .unwrap_or(usize::MAX);
            if character >= info.start
                && character <= info.end
                && character < code_end
                && let Some(target) = resolve_import_target(&folder, &info.module_path)
            {
                return json!({
                    "uri": path_to_uri(&target),
                    "range": {
                        "start": { "line": 0, "character": 0 },
                        "end": { "line": 0, "character": 0 },
                    }
                });
            }
        }

        let mut locations: Vec<Value> = Vec::new();
        let push_sym = |locations: &mut Vec<Value>, file_uri: &str, sym: &DocSym| {
            locations.push(json!({
                "uri": file_uri,
                "range": {
                    "start": { "line": sym.sel_start_line, "character": sym.sel_start_col },
                    "end": { "line": sym.sel_end_line, "character": sym.sel_end_col },
                }
            }));
        };

        // 2. Search current document first.
        let bindings = import_bindings(&folder, &text);
        for sym in extract_document_symbols(&text) {
            if sym.keys.iter().any(|k| k == &word) {
                push_sym(&mut locations, uri, &sym);
            }
        }
        if !locations.is_empty() {
            return if locations.len() == 1 {
                locations.remove(0)
            } else {
                Value::Array(locations)
            };
        }

        // 3. `alias.symbol`: resolve `alias` from the file's own import lines (including
        // `as x`), and look only in that imported file. There is no search by file name.
        if let Some((prefix, rest)) = word.split_once('.')
            && let Some(binding) = bindings.get(prefix)
        {
            let Some(target) = &binding.target else {
                return Value::Null;
            };
            if let Some((file_uri, content)) = self.load_path_content(target) {
                for sym in extract_document_symbols(&content) {
                    if sym.keys.iter().any(|k| k == rest || k == &word) {
                        push_sym(&mut locations, &file_uri, &sym);
                    }
                }
            }
            return match locations.len() {
                0 => Value::Null,
                1 => locations.remove(0),
                _ => Value::Array(locations),
            };
        }

        // 4. Search across project `.uw` files for an exact declaration key (preferring an
        // open buffer if present). No file-name/module-stem matching: imports above are the
        // only way a module-qualified name reaches another file.
        let open_by_path: BTreeMap<PathBuf, (String, String)> = self
            .docs
            .iter()
            .map(|(u, body)| (uri_to_path(u), (u.clone(), body.clone())))
            .collect();
        for file_path in collect_project_uw_files(&folder) {
            if same_fs_path(&file_path, &path) {
                continue;
            }
            let (file_uri, content) = match open_by_path.get(&file_path) {
                Some((u, b)) => (u.clone(), b.clone()),
                None => match std::fs::read_to_string(&file_path) {
                    Ok(b) => (path_to_uri(&file_path), b),
                    Err(_) => continue,
                },
            };
            if file_uri == uri {
                continue;
            }
            for sym in extract_document_symbols(&content) {
                if sym.keys.iter().any(|k| k == &word) {
                    push_sym(&mut locations, &file_uri, &sym);
                }
            }
        }

        match locations.len() {
            0 => Value::Null,
            1 => locations.remove(0),
            _ => Value::Array(locations),
        }
    }

    /// `textDocument/references`: all project uses of the top-level symbol at the
    /// position (its declaration and same-file uses, plus imported `alias.name` uses in
    /// other files; comments and strings are ignored, `_` private names stay in their file).
    fn references_result(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return Value::Array(Vec::new());
        };
        let position = params.get("position").cloned().unwrap_or(Value::Null);
        let line = position.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
        let character = position.get("character").and_then(Value::as_u64).unwrap_or(0) as usize;
        let path = uri_to_path(uri);
        let text = match self.docs.get(uri) {
            Some(t) => t.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(_) => return Value::Array(Vec::new()),
            },
        };
        let folder = project_folder_for(&path)
            .unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default());
        let Some((target_path, target_uri, sym, ident)) =
            self.locate_top_level_symbol(&path, &text, line, character, &folder)
        else {
            return Value::Array(Vec::new());
        };
        const MAX_REFS: usize = 500;
        let include_decl = params
            .pointer("/context/includeDeclaration")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let decl_range = (sym.sel_start_line, sym.sel_start_col, sym.sel_end_col);
        let locations: Vec<Value> = self
            .collect_symbol_occurrences(&target_path, &sym, &ident, &folder)
            .into_iter()
            .filter(|(occ_uri, range)| {
                include_decl || !(occ_uri == &target_uri && range == &decl_range)
            })
            .take(MAX_REFS)
            .map(|(occ_uri, (occ_line, start, end))| {
                json!({
                    "uri": occ_uri,
                    "range": {
                        "start": { "line": occ_line, "character": start },
                        "end": { "line": occ_line, "character": end },
                    }
                })
            })
            .collect();
        Value::Array(locations)
    }

    /// Full diagnostics for a document: the provider over its project folder (the whole
    /// checker on open/save). The provider receives the buffer too, for its fallback.
    fn publish_full(&mut self, uri: &str) {
        let path = uri_to_path(uri);
        let buffer = self.docs.get(uri).cloned();
        let diags = (self.provider)(&path, buffer.as_deref());
        self.publish(uri, diags);
    }

    /// `textDocument/codeAction`: offers "Remove unused import" for each unused-import
    /// warning overlapping the requested range. Applying the edit deletes only that import
    /// line (with its line ending).
    fn code_action_result(&self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|d| d.get("uri"))
            .and_then(Value::as_str)
        else {
            return Value::Array(Vec::new());
        };
        let path = uri_to_path(uri);
        let text = match self.docs.get(uri) {
            Some(t) => t.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(_) => return Value::Array(Vec::new()),
            },
        };
        let range = params.get("range").cloned().unwrap_or(Value::Null);
        let start_line = range.pointer("/start/line").and_then(Value::as_u64).unwrap_or(0) as usize;
        let end_line = range
            .pointer("/end/line")
            .and_then(Value::as_u64)
            .unwrap_or(start_line as u64) as usize;
        let (req_start, req_end) = if start_line <= end_line {
            (start_line, end_line)
        } else {
            (end_line, start_line)
        };
        let mut candidates: Vec<(usize, Value)> = Vec::new();
        if let Some(context_diags) = params.pointer("/context/diagnostics").and_then(Value::as_array) {
            for diag in context_diags {
                let is_unused = diag
                    .get("message")
                    .and_then(Value::as_str)
                    .is_some_and(|m| m.contains(UNUSED_IMPORT_MARKER));
                if !is_unused {
                    continue;
                }
                let Some(line0) = diag.pointer("/range/start/line").and_then(Value::as_u64) else {
                    continue;
                };
                candidates.push((line0 as usize, diag.clone()));
            }
        }
        // The published diagnostics cover clients that ask with an empty context.
        if let Some(published) = self.published.get(uri) {
            for diag in published.iter().filter(|d| d.message.contains(UNUSED_IMPORT_MARKER)) {
                candidates.push((diag.line.saturating_sub(1), diag_to_json(diag)));
            }
        }

        let text_lines: Vec<&str> = text.split('\n').collect();
        let mut seen_lines: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
        let mut actions: Vec<Value> = Vec::new();
        for (line0, diag_json) in candidates {
            if line0 < req_start || line0 > req_end || !seen_lines.insert(line0) {
                continue;
            }
            let Some(line_text) = text_lines.get(line0) else { continue };
            let trimmed = line_text.trim_start();
            let is_import = trimmed
                .strip_prefix("import")
                .and_then(|rest| rest.chars().next())
                .is_some_and(char::is_whitespace);
            if !is_import {
                continue;
            }
            let del_end = if line0 + 1 < text_lines.len() {
                json!({ "line": line0 + 1, "character": 0 })
            } else {
                json!({ "line": line0, "character": line_text.chars().count() })
            };
            let edit = json!({
                "range": {
                    "start": { "line": line0, "character": 0 },
                    "end": del_end,
                },
                "newText": "",
            });
            let mut changes = serde_json::Map::new();
            changes.insert(uri.to_owned(), Value::Array(vec![edit]));
            actions.push(json!({
                "title": "Remove unused import",
                "kind": "quickfix",
                "diagnostics": [diag_json],
                "edit": { "changes": Value::Object(changes) },
            }));
        }
        let folder = project_folder_for(&path)
            .unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default());
        if let Some(action) = actions::missing_import_action(&folder, &path, &text, uri) {
            actions.push(action);
        }
        Value::Array(actions)
    }

    fn handle(&mut self, message: &Value) {
        let Some(method) = message.get("method").and_then(Value::as_str) else { return };
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let id = message.get("id").cloned();
        match method {
            "initialize" => {
                if let Some(uri) = params.get("rootUri").and_then(Value::as_str) {
                    let path = uri_to_path(uri);
                    if !path.as_os_str().is_empty() && !self.roots.iter().any(|r| same_fs_path(r, &path)) {
                        self.roots.push(path);
                    }
                }
                if let Some(root) = params.get("rootPath").and_then(Value::as_str) {
                    let path = PathBuf::from(root);
                    if !path.as_os_str().is_empty() && !self.roots.iter().any(|r| same_fs_path(r, &path)) {
                        self.roots.push(path);
                    }
                }
                if let Some(folders) = params.get("workspaceFolders").and_then(Value::as_array) {
                    for folder in folders {
                        if let Some(uri) = folder.get("uri").and_then(Value::as_str) {
                            let path = uri_to_path(uri);
                            if !path.as_os_str().is_empty() && !self.roots.iter().any(|r| same_fs_path(r, &path)) {
                                self.roots.push(path);
                            }
                        }
                    }
                }
                if let Some(id) = &id {
                    self.respond(
                        id,
                        json!({
                            "capabilities": {
                                "textDocumentSync": 1,
                                "hoverProvider": true,
                                "completionProvider": { "triggerCharacters": ["."] },
                                "signatureHelpProvider": {
                                    "triggerCharacters": ["(", ","],
                                    "retriggerCharacters": [","],
                                },
                                "semanticTokensProvider": {
                                    "legend": {
                                        "tokenTypes": semantic::TOKEN_TYPES,
                                        "tokenModifiers": semantic::TOKEN_MODIFIERS,
                                    },
                                    "full": true,
                                },
                                "definitionProvider": true,
                                "documentSymbolProvider": true,
                                "referencesProvider": true,
                                "codeActionProvider": true,
                                "workspaceSymbolProvider": true,
                                "renameProvider": true,
                            },
                            "serverInfo": { "name": "uw-lsp", "version": env!("CARGO_PKG_VERSION") },
                        }),
                    );
                }
            }
            "initialized" => {}
            "shutdown" => {
                self.shutdown = true;
                if let Some(id) = &id {
                    self.respond(id, Value::Null);
                }
            }
            "exit" => {
                self.exit = true;
            }
            "textDocument/didOpen" => {
                if let Some(doc) = params.get("textDocument") {
                    let uri = doc.get("uri").and_then(Value::as_str).unwrap_or_default().to_owned();
                    let text = doc.get("text").and_then(Value::as_str).unwrap_or_default().to_owned();
                    self.docs.insert(uri.clone(), text);
                    self.publish_full(&uri);
                }
            }
            "textDocument/didChange" => {
                if let Some(doc) = params.get("textDocument") {
                    let uri = doc.get("uri").and_then(Value::as_str).unwrap_or_default().to_owned();
                    if let Some(changes) = params.get("contentChanges").and_then(Value::as_array) {
                        let mut text = self.docs.get(&uri).cloned().unwrap_or_default();
                        for change in changes {
                            let replacement = change.get("text").and_then(Value::as_str).unwrap_or_default();
                            text = match change.get("range") {
                                Some(range) => splice_range(&text, range, replacement),
                                None => replacement.to_owned(),
                            };
                        }
                        self.docs.insert(uri.clone(), text.clone());
                        // Fast path: parse the buffer only (semantic errors follow on save).
                        let path = uri_to_path(&uri);
                        let diags = parse_only_diag(&path, Some(&text));
                        self.publish(&uri, diags);
                    }
                }
            }
            "textDocument/hover" => {
                if let Some(id) = &id {
                    let result = self.hover_result(&params);
                    self.respond(id, result);
                }
            }
            "textDocument/completion" => {
                if let Some(id) = &id {
                    let result = self.completion_result(&params);
                    self.respond(id, result);
                }
            }
            "textDocument/signatureHelp" => {
                if let Some(id) = &id {
                    let result = self.signature_help_result(&params);
                    self.respond(id, result);
                }
            }
            "textDocument/semanticTokens/full" => {
                if let Some(id) = &id {
                    let result = self.semantic_tokens_result(&params);
                    self.respond(id, result);
                }
            }
            "textDocument/documentSymbol" => {
                if let Some(id) = &id {
                    let result = self.document_symbol_result(&params);
                    self.respond(id, result);
                }
            }
            "textDocument/definition" => {
                if let Some(id) = &id {
                    let result = self.definition_result(&params);
                    self.respond(id, result);
                }
            }
            "textDocument/references" => {
                if let Some(id) = &id {
                    let result = self.references_result(&params);
                    self.respond(id, result);
                }
            }
            "textDocument/rename" => {
                if let Some(id) = &id {
                    match self.rename_result(&params) {
                        RenameOutcome::Edit(edit, warning) => {
                            self.respond(id, edit);
                            self.write_message(&json!({
                                "jsonrpc": "2.0",
                                "method": "window/showMessage",
                                "params": { "type": 2, "message": warning },
                            }));
                        }
                        RenameOutcome::Rejected(reason) => {
                            self.respond(id, Value::Null);
                            self.write_message(&json!({
                                "jsonrpc": "2.0",
                                "method": "window/showMessage",
                                "params": { "type": 2, "message": reason },
                            }));
                        }
                    }
                }
            }
            "workspace/symbol" => {
                if let Some(id) = &id {
                    let result = self.workspace_symbol_result(&params);
                    self.respond(id, result);
                }
            }
            "textDocument/codeAction" => {
                if let Some(id) = &id {
                    let result = self.code_action_result(&params);
                    self.respond(id, result);
                }
            }
            "textDocument/didSave" => {
                if let Some(doc) = params.get("textDocument")
                    && let Some(uri) = doc.get("uri").and_then(Value::as_str)
                {
                    let uri = uri.to_owned();
                    self.publish_full(&uri);
                }
            }
            "textDocument/didClose" => {
                if let Some(doc) = params.get("textDocument")
                    && let Some(uri) = doc.get("uri").and_then(Value::as_str)
                {
                    let uri = uri.to_owned();
                    self.docs.remove(&uri);
                    self.publish(&uri, Vec::new());
                }
            }
            other => {
                if let Some(id) = &id {
                    self.respond_error(id, -32601, &format!("method not found: {other}"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};

    fn frame(value: &Value) -> Vec<u8> {
        let body = value.to_string();
        format!("Content-Length: {}\r\n\r\n{}", body.len(), body).into_bytes()
    }

    fn frames(values: &[Value]) -> Vec<u8> {
        let mut out = Vec::new();
        for value in values {
            out.extend(frame(value));
        }
        out
    }

    fn read_frames(bytes: &[u8]) -> Vec<Value> {
        let mut reader = std::io::BufReader::new(Cursor::new(bytes.to_vec()));
        let mut out = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let len: usize = trimmed
                .to_lowercase()
                .strip_prefix("content-length:")
                .expect("a content-length header")
                .trim()
                .parse()
                .expect("a numeric length");
            // Blank line after the header.
            let mut blank = String::new();
            reader.read_line(&mut blank).unwrap();
            let mut body = vec![0u8; len];
            reader.read_exact(&mut body).unwrap();
            out.push(serde_json::from_slice(&body).expect("valid JSON body"));
        }
        out
    }

    fn canned_provider(_path: &Path, _buffer: Option<&str>) -> Vec<Diag> {
        vec![Diag {
            line: 3,
            column: 5,
            end_line: 3,
            end_column: 9,
            severity: 1,
            code: "E0302".to_owned(),
            message: "boom".to_owned(),
        }]
    }

    fn fake_hover(_folder: &Path, word: &str) -> Option<String> {
        if word == "unknownword" {
            None
        } else {
            Some(format!("explain({word})"))
        }
    }

    fn fake_completion(_folder: &Path, fragment: &str) -> Vec<CompletionCandidate> {
        let cand = |label: &str, kind: u32, detail: &str| CompletionCandidate {
            label: label.to_owned(),
            kind,
            detail: detail.to_owned(),
        };
        match fragment {
            "pla" => vec![cand("praven", 6, "Praven")],
            "player.g" => vec![cand("player.gold", 5, "altın")],
            "" => vec![cand("fn", 14, "kendi komutunuzu tanımlar")],
            _ => Vec::new(),
        }
    }

    fn run_script(script: &[Value], provider: Provider) -> (ExitCode, Vec<Value>) {
        let input = frames(script);
        let mut writer: Vec<u8> = Vec::new();
        let code = {
            let mut server = Server::new(
                Cursor::new(input),
                &mut writer,
                provider,
                Box::new(fake_hover),
                Box::new(fake_completion),
            );
            server.run()
        };
        (code, read_frames(&writer))
    }

    #[test]
    fn initialize_open_save_shutdown_over_stdio_frames() {
        let uri = "file:///proj/main.uw";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":"fn ok() {}\n"}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didSave","params":{"textDocument":{"uri":uri}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS, "shutdown then exit: {out:?}");
        assert_eq!(out.len(), 4, "init reply, two publishes, shutdown reply: {out:?}");
        assert_eq!(out[0]["result"]["capabilities"]["textDocumentSync"], 1);
        assert_eq!(out[0]["result"]["capabilities"]["hoverProvider"], true);
        assert_eq!(out[0]["result"]["serverInfo"]["name"], "uw-lsp");
        for publish in [&out[1], &out[2]] {
            assert_eq!(publish["method"], "textDocument/publishDiagnostics");
            assert_eq!(publish["params"]["uri"], uri);
            let diags = publish["params"]["diagnostics"].as_array().expect("diagnostics array");
            assert_eq!(diags.len(), 1, "{publish}");
            assert_eq!(diags[0]["range"]["start"], json!({"line":2,"character":4}));
            assert_eq!(diags[0]["range"]["end"], json!({"line":2,"character":8}));
            assert_eq!(diags[0]["severity"], 1);
            assert_eq!(diags[0]["code"], "E0302");
            assert_eq!(diags[0]["message"], "boom");
        }
        assert_eq!(out[3]["id"], 2);
        assert!(out[3]["result"].is_null(), "{}", out[3]);
    }

    #[test]
    fn did_change_publishes_parse_errors_from_the_buffer() {
        let uri = "file:///proj/main.uw";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":"fn ok() {}\n"}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                "textDocument":{"uri":uri},
                "contentChanges":[{"text":"fn broken( {\n"}],
            }}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        // The provider must NOT be consulted for the change publish: canned would say
        // "boom"; the buffer parse error says otherwise.
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let publishes: Vec<&Value> = out
            .iter()
            .filter(|m| m["method"] == "textDocument/publishDiagnostics")
            .collect();
        assert_eq!(publishes.len(), 2, "{out:?}");
        let change_diags = publishes[1]["params"]["diagnostics"].as_array().expect("diags");
        assert!(!change_diags.is_empty(), "the broken buffer reports parse errors: {publishes:?}");
        assert_eq!(change_diags[0]["severity"], 1);
        assert_ne!(change_diags[0]["message"], "boom", "not the provider's canned diagnostic");
    }

    #[test]
    fn unknown_request_with_id_gets_method_not_found() {
        let script = vec![
            json!({"jsonrpc":"2.0","id":"abc","method":"unknown/method","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        assert_eq!(out[0]["id"], "abc");
        assert_eq!(out[0]["error"]["code"], -32601);
    }

    #[test]
    fn eof_without_shutdown_is_a_failure_exit() {
        let script = vec![json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}})];
        let (code, _out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::FAILURE);
    }

    #[test]
    fn project_folder_is_the_main_uw_root_not_the_features_folder() {
        let root = std::env::temp_dir().join(format!("uw-lsp-folder-{}", std::process::id()));
        let features = root.join("features");
        std::fs::create_dir_all(&features).expect("scratch folders");
        std::fs::write(root.join("main.uw"), "on game.start {}\n").expect("main.uw");
        let file = features.join("x.uw");
        std::fs::write(&file, "var n = 0\n").expect("feature file");
        assert_eq!(project_folder_for(&file), Some(root.clone()));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn hover_answers_the_word_under_the_cursor_and_null_elsewhere() {
        let uri = "file:///proj/main.uw";
        let text = "let x = party.town_6\n";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            // Cursor inside `town_6` (chars 15): the whole dotted word hovers.
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":0,"character":15}}}),
            // Cursor on the space before `party` (char 7) is no word: null, not an error.
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":0,"character":7}}}),
            // A word the provider does not know: null too.
            json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                "textDocument":{"uri":uri},"contentChanges":[{"text":"unknownword\n"}]}}),
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":0,"character":2}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        let hover = &by_id[&2]["result"];
        assert_eq!(hover["contents"]["kind"], "markdown");
        assert_eq!(hover["contents"]["value"], "explain(party.town_6)");
        assert_eq!(hover["range"]["start"], json!({"line":0,"character":8}));
        assert_eq!(hover["range"]["end"], json!({"line":0,"character":20}));
        assert!(by_id[&3]["result"].is_null(), "whitespace hovers null: {}", by_id[&3]);
        assert!(by_id[&4]["result"].is_null(), "an unknown word hovers null: {}", by_id[&4]);
    }

    #[test]
    fn completion_filters_by_fragment_and_replaces_exactly_it() {
        let uri = "file:///proj/main.uw";
        let text = "let a = pla\nlet b = player.g\nlet c = \nlet d = zzzz\n";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/completion","params":{
                "textDocument":{"uri":uri},"position":{"line":0,"character":11}}}),
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/completion","params":{
                "textDocument":{"uri":uri},"position":{"line":1,"character":16}}}),
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/completion","params":{
                "textDocument":{"uri":uri},"position":{"line":2,"character":8}}}),
            json!({"jsonrpc":"2.0","id":5,"method":"textDocument/completion","params":{
                "textDocument":{"uri":uri},"position":{"line":3,"character":12}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        assert_eq!(by_id[&1]["result"]["capabilities"]["completionProvider"]["triggerCharacters"][0], ".");
        // Bare fragment: `pla` -> praven, replacing chars 8..11 on line 0.
        let items = by_id[&2]["result"]["items"].as_array().expect("items");
        assert_eq!(items.len(), 1, "{}", by_id[&2]);
        assert_eq!(items[0]["label"], "praven");
        assert_eq!(items[0]["kind"], 6);
        assert_eq!(items[0]["detail"], "Praven");
        assert_eq!(items[0]["textEdit"]["newText"], "praven");
        assert_eq!(items[0]["textEdit"]["range"]["start"], json!({"line":0,"character":8}));
        assert_eq!(items[0]["textEdit"]["range"]["end"], json!({"line":0,"character":11}));
        // Dotted fragment: `player.g` -> player.gold, replacing the whole chain fragment.
        let items = by_id[&3]["result"]["items"].as_array().expect("items");
        assert_eq!(items.len(), 1, "{}", by_id[&3]);
        assert_eq!(items[0]["label"], "player.gold");
        assert_eq!(items[0]["textEdit"]["range"]["start"], json!({"line":1,"character":8}));
        assert_eq!(items[0]["textEdit"]["range"]["end"], json!({"line":1,"character":16}));
        // Empty fragment (after a space): the merged list (std modules, keywords, provider), all
        // inserted at the cursor. The provider's `fn` stays present and nothing duplicates it.
        let items = by_id[&4]["result"]["items"].as_array().expect("items");
        assert!(items.len() > 1, "{}", by_id[&4]);
        let fn_items: Vec<&Value> = items.iter().filter(|i| i["label"] == "fn").collect();
        assert_eq!(fn_items.len(), 1, "fn appears once: {}", by_id[&4]);
        assert_eq!(fn_items[0]["textEdit"]["range"]["start"], json!({"line":2,"character":8}));
        assert_eq!(fn_items[0]["textEdit"]["range"]["end"], json!({"line":2,"character":8}));
        assert!(items.iter().any(|i| i["label"] == "std.math" && i["kind"] == 9), "{}", by_id[&4]);
        assert!(items.iter().any(|i| i["label"] == "import" && i["kind"] == 14), "{}", by_id[&4]);
        // A fragment nothing matches: an empty, complete list (not null, not an error).
        let items = by_id[&5]["result"]["items"].as_array().expect("items");
        assert!(items.is_empty(), "{}", by_id[&5]);
        assert_eq!(by_id[&5]["result"]["isIncomplete"], false);
    }

    #[test]
    fn uri_to_path_decodes_and_unroots_the_drive() {
        let path = uri_to_path("file:///C:/Users/x/my%20mod/main.uw");
        let shown = path.display().to_string().replace('\\', "/");
        assert!(shown.contains("my mod/main.uw"), "{shown}");
        if cfg!(windows) {
            assert!(shown.to_lowercase().starts_with("c:"), "the drive survives: {shown}");
        } else {
            assert!(shown.to_lowercase().starts_with("/c:"), "the POSIX root survives: {shown}");
        }
    }

    #[test]
    fn ranged_change_splices_into_the_buffer() {
        let text = "fn a() {}\nfn b() {}\n";
        let range = json!({
            "start": {"line": 1, "character": 3},
            "end": {"line": 1, "character": 4},
        });
        assert_eq!(splice_range(text, &range, "x"), "fn a() {}\nfn x() {}\n");
    }

    #[test]
    fn path_to_uri_roundtrips_with_uri_to_path() {
        let p = PathBuf::from(if cfg!(windows) {
            r"C:\Users\dev\my mod\features\main.uw"
        } else {
            "/home/dev/my mod/features/main.uw"
        });
        let uri = path_to_uri(&p);
        assert!(uri.starts_with("file:///"), "{uri}");
        assert!(uri.contains("my%20mod"), "{uri}");
        let back = uri_to_path(&uri);
        assert_eq!(
            back.display().to_string().replace('\\', "/").to_lowercase(),
            p.display().to_string().replace('\\', "/").to_lowercase()
        );
    }

    #[test]
    fn document_symbols_definition_and_references_work_end_to_end() {
        let dir = std::env::temp_dir().join(format!("uw_lsp_v2_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("features")).unwrap();
        let main_path = dir.join("main.uw");
        let helper_path = dir.join("features").join("trading.uw");
        let main_text = "import features.trading\nconst LIMIT = 5\nfn start_trade() {\n  let x = trading.buy_goods(LIMIT)\n}\n";
        let helper_text = "var profit = 0\nfn buy_goods(qty: number) -> number {\n  profit += qty\n  return profit\n}\n";
        std::fs::write(&main_path, main_text).unwrap();
        std::fs::write(&helper_path, helper_text).unwrap();

        let main_uri = path_to_uri(&main_path);
        let helper_uri = path_to_uri(&helper_path);
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":main_uri,"text":main_text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":main_uri}}}),
            // Jump on `LIMIT` (same-file const)
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/definition","params":{"textDocument":{"uri":main_uri},"position":{"line":3,"character":29}}}),
            // Jump on `trading.buy_goods` (cross-file fn)
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/definition","params":{"textDocument":{"uri":main_uri},"position":{"line":3,"character":20}}}),
            // Jump on `features.trading` in `import` line
            json!({"jsonrpc":"2.0","id":5,"method":"textDocument/definition","params":{"textDocument":{"uri":main_uri},"position":{"line":0,"character":12}}}),
            // References to `buy_goods` across both files
            json!({"jsonrpc":"2.0","id":6,"method":"textDocument/references","params":{"textDocument":{"uri":main_uri},"position":{"line":3,"character":20}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","id":10,"method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        assert_eq!(by_id[&1]["result"]["capabilities"]["definitionProvider"], true);
        assert_eq!(by_id[&1]["result"]["capabilities"]["documentSymbolProvider"], true);
        assert_eq!(by_id[&1]["result"]["capabilities"]["referencesProvider"], true);

        let syms = by_id[&2]["result"].as_array().expect("symbols array");
        assert!(syms.iter().any(|s| s["name"] == "LIMIT" && s["kind"] == 14), "{syms:?}");
        assert!(syms.iter().any(|s| s["name"] == "start_trade" && s["kind"] == 12), "{syms:?}");

        assert_eq!(by_id[&3]["result"]["uri"], main_uri);
        assert_eq!(by_id[&3]["result"]["range"]["start"]["line"], 1);

        assert_eq!(by_id[&4]["result"]["uri"], helper_uri);
        assert_eq!(by_id[&4]["result"]["range"]["start"]["line"], 1);

        assert_eq!(by_id[&5]["result"]["uri"], helper_uri);
        assert_eq!(by_id[&5]["result"]["range"]["start"]["line"], 0);

        let refs = by_id[&6]["result"].as_array().expect("references array");
        assert_eq!(refs.len(), 2, "expected call in main.uw + decl in trading.uw: {refs:?}");
    }

    #[test]
    fn definition_resolves_aliased_import_to_its_own_file_not_another_same_named_file() {
        let dir = std::env::temp_dir().join(format!("uw_lsp_import_alias_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("deneme")).unwrap();
        std::fs::create_dir_all(dir.join("ozellikler")).unwrap();
        let main_path = dir.join("main.uw");
        let imported_path = dir.join("deneme").join("stamina.uw");
        let other_path = dir.join("ozellikler").join("stamina.uw");
        let main_text = "import deneme.stamina as d\nfn start() {\n  let x = d.MAX\n}\n";
        let imported_text = "const MAX = 100\n";
        let other_text = "const MAX = 999\n";
        std::fs::write(&main_path, main_text).unwrap();
        std::fs::write(&imported_path, imported_text).unwrap();
        std::fs::write(&other_path, other_text).unwrap();

        let main_uri = path_to_uri(&main_path);
        let imported_uri = path_to_uri(&imported_path);
        let other_uri = path_to_uri(&other_path);
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":main_uri,"text":main_text}}}),
            // Cursor inside `MAX` of `d.MAX` on line 2.
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/definition","params":{
                "textDocument":{"uri":main_uri},"position":{"line":2,"character":13}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        let result = &by_id[&2]["result"];
        assert_eq!(result["uri"], imported_uri, "d resolves to deneme/stamina.uw: {result}");
        assert_ne!(result["uri"], other_uri, "ozellikler/stamina.uw must not be picked by file name");
        assert_eq!(result["range"]["start"]["line"], 0);
        assert_eq!(result["range"]["start"]["character"], 6);
    }

    fn temp_project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "uw_lsp_{tag}_{}_{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        for (name, text) in files {
            let path = dir.join(name);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&path, text).unwrap();
        }
        dir
    }

    fn completion_items_at(
        dir: &Path,
        rel: &str,
        text: &str,
        line: usize,
        character: usize,
    ) -> Vec<Value> {
        let uri = path_to_uri(&dir.join(rel));
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/completion","params":{
                "textDocument":{"uri":uri},"position":{"line":line,"character":character}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let reply = out
            .iter()
            .find(|m| m.get("id") == Some(&json!(2)))
            .expect("completion reply");
        reply["result"]["items"].as_array().cloned().unwrap_or_default()
    }

    #[test]
    fn completion_import_suggests_root_files_excluding_self_and_imported() {
        let dir = temp_project(
            "import_root",
            &[
                ("main.uw", "import ticaret2\n"),
                ("ticaret.uw", "var a = 0\n"),
                ("ticaret2.uw", "var b = 0\n"),
                ("baska.uw", "var c = 0\n"),
            ],
        );
        let text = "import ti\nimport ticaret2\n";
        let items = completion_items_at(&dir, "main.uw", text, 0, 9);
        let labels: Vec<&str> = items.iter().filter_map(|i| i["label"].as_str()).collect();
        assert_eq!(labels, ["ticaret"], "self and already imported files are left out: {items:?}");
        assert_eq!(items[0]["textEdit"]["range"]["start"], json!({"line":0,"character":7}));
        assert_eq!(items[0]["textEdit"]["range"]["end"], json!({"line":0,"character":9}));
        assert_eq!(items[0]["textEdit"]["newText"], "ticaret");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn completion_import_suggests_nested_folder_and_short_features_paths() {
        let dir = temp_project(
            "import_nested",
            &[
                ("main.uw", ""),
                ("ozellikler/ticaret.uw", "var a = 0\n"),
                ("features/ozellikler/sprint.uw", "var b = 0\n"),
                ("features/ticaret.uw", "var c = 0\n"),
            ],
        );
        let text = "import oz\nimport ti\n";
        let items = completion_items_at(&dir, "main.uw", text, 0, 9);
        let labels: Vec<&str> = items.iter().filter_map(|i| i["label"].as_str()).collect();
        assert_eq!(
            labels,
            ["ozellikler.", "ozellikler.sprint", "ozellikler.ticaret"],
            "folder prefix plus root and features short paths: {items:?}"
        );
        assert!(
            !labels.iter().any(|label| label.starts_with("features.")),
            "features/ files only complete in their short resolved form: {labels:?}"
        );
        let items = completion_items_at(&dir, "main.uw", text, 1, 9);
        let labels: Vec<&str> = items.iter().filter_map(|i| i["label"].as_str()).collect();
        assert_eq!(labels, ["ticaret"], "features/ticaret.uw completes as `ticaret`: {items:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn completion_import_suggests_std_modules_excluding_already_imported() {
        let dir = temp_project("import_std", &[("main.uw", "")]);
        let text = "import std.\nimport std.math\n";
        let items = completion_items_at(&dir, "main.uw", text, 0, 11);
        let labels: Vec<&str> = items.iter().filter_map(|i| i["label"].as_str()).collect();
        let mut expected: Vec<String> = uw_core::lower::std_sources()
            .iter()
            .map(|(name, _)| format!("std.{name}"))
            .filter(|label| label != "std.math")
            .collect();
        expected.sort();
        assert_eq!(labels, expected, "std modules except the imported one: {items:?}");
        assert!(labels.contains(&"std.ui"), "{labels:?}");
        assert!(!labels.contains(&"std.math"), "already imported std.math is skipped: {labels:?}");
        assert_eq!(items[0]["textEdit"]["range"]["start"], json!({"line":0,"character":7}));
        assert_eq!(items[0]["textEdit"]["range"]["end"], json!({"line":0,"character":11}));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hover_on_import_path_shows_resolved_file_or_std_module() {
        let dir = temp_project(
            "import_hover",
            &[
                ("main.uw", ""),
                ("a/b.uw", "var x = 0\n"),
                ("features/ozellikler/sprint.uw", "var y = 0\n"),
            ],
        );
        let text = "import a.b\nimport ozellikler.sprint\nimport std.math\n";
        let uri = path_to_uri(&dir.join("main.uw"));
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            // Cursor inside `b` of `import a.b`.
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":0,"character":9}}}),
            // Cursor inside `ozellikler` of a features/-resolved import.
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":1,"character":14}}}),
            // Cursor inside `std.math`.
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":2,"character":11}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        assert_eq!(by_id[&2]["result"]["contents"]["value"], "a/b.uw", "{}", by_id[&2]);
        assert_eq!(by_id[&2]["result"]["range"]["start"], json!({"line":0,"character":7}));
        assert_eq!(by_id[&2]["result"]["range"]["end"], json!({"line":0,"character":10}));
        assert_eq!(
            by_id[&3]["result"]["contents"]["value"],
            "features/ozellikler/sprint.uw",
            "{}",
            by_id[&3]
        );
        let std_hover = by_id[&4]["result"]["contents"]["value"].as_str().unwrap_or("");
        assert!(std_hover.contains("Standart Kütüphane Modülü"), "{}", by_id[&4]);
        assert!(std_hover.contains("import std.math"), "{}", by_id[&4]);
    }

    #[test]
    fn definition_on_import_path_opens_the_root_target_file_start() {
        let dir = temp_project(
            "import_def_root",
            &[("main.uw", ""), ("lib/sight.uw", "fn see() {}\n")],
        );
        let main_path = dir.join("main.uw");
        let target_path = dir.join("lib").join("sight.uw");
        let text = "import lib.sight as s\nlet x = s.see()\n";
        let uri = path_to_uri(&main_path);
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            // Cursor inside `sight` of `import lib.sight as s`.
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/definition","params":{
                "textDocument":{"uri":uri},"position":{"line":0,"character":13}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code, ExitCode::SUCCESS);
        let reply = out
            .iter()
            .find(|m| m.get("id") == Some(&json!(2)))
            .expect("definition reply");
        assert_eq!(reply["result"]["uri"], path_to_uri(&target_path), "{reply}");
        assert_eq!(reply["result"]["range"]["start"], json!({"line":0,"character":0}));
        assert_eq!(reply["result"]["range"]["end"], json!({"line":0,"character":0}));
    }

    #[test]
    fn unused_import_warning_is_published_and_code_action_removes_only_that_line() {
        let provider: Provider = Box::new(|_path: &Path, _buffer: Option<&str>| {
            vec![Diag {
                line: 2,
                column: 1,
                end_line: 2,
                end_column: 1,
                severity: 2,
                code: "uw".to_owned(),
                message: "import a.b: `b` is never used in this file; remove the line, or keep it only if you want its listeners to run".to_owned(),
            }]
        });
        let uri = "file:///proj/features/x.uw";
        let text = "fn f() {}\nimport a.b\nlet x = 1\n";
        let warning_diag = json!({
            "range": {
                "start": {"line": 1, "character": 0},
                "end": {"line": 1, "character": 0},
            },
            "severity": 2,
            "source": "uw",
            "code": "uw",
            "message": "import a.b: `b` is never used in this file; remove the line",
        });
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            // Code action for the warning line, as an editor sends it with the diagnostic context.
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":1,"character":0},"end":{"line":1,"character":10}},
                "context":{"diagnostics":[warning_diag]}}}),
            // Same range with an empty context still uses the published warning.
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":1,"character":0},"end":{"line":1,"character":0}},
                "context":{"diagnostics":[]}}}),
            // A range away from the warning yields no action.
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":2,"character":0},"end":{"line":2,"character":0}},
                "context":{"diagnostics":[]}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, provider);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        assert_eq!(by_id[&1]["result"]["capabilities"]["codeActionProvider"], true);
        let publish = out
            .iter()
            .find(|m| m["method"] == "textDocument/publishDiagnostics")
            .expect("diagnostics published");
        let diags = publish["params"]["diagnostics"].as_array().expect("diagnostics array");
        assert_eq!(diags.len(), 1, "{publish}");
        assert_eq!(diags[0]["severity"], 2);
        assert_eq!(diags[0]["range"]["start"]["line"], 1);
        assert!(diags[0]["message"].as_str().unwrap().contains("is never used in this file"));

        for id in [2, 3] {
            let actions = by_id[&id]["result"].as_array().expect("code actions array");
            assert_eq!(actions.len(), 1, "id {id}: {}", by_id[&id]);
            let action = &actions[0];
            assert_eq!(action["title"], "Remove unused import");
            assert_eq!(action["kind"], "quickfix");
            let edit = &action["edit"]["changes"][uri][0];
            assert_eq!(edit["newText"], "");
            assert_eq!(edit["range"]["start"], json!({"line":1,"character":0}));
            let applied = splice_range(text, &edit["range"], "");
            assert_eq!(applied, "fn f() {}\nlet x = 1\n", "only the import line is removed");
        }
        assert!(by_id[&4]["result"].as_array().expect("actions array").is_empty());
    }

    #[test]
    fn document_symbol_outline_lists_top_level_fn_var_const_menu_and_class() {
        let uri = "file:///proj/main.uw";
        let text = "var count = 0\nconst LIMIT = 5\nfn add(a: number) -> number {\n  return a\n}\nclass Camp max 4 {\n  nights = 0\n}\nmenu camp_fire {\n  text = \"Camp\"\n  option rest \"Rest\" {\n    count += 1\n  }\n}\n";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":uri}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let reply = out
            .iter()
            .find(|m| m.get("id") == Some(&json!(2)))
            .expect("documentSymbol reply");
        let syms = reply["result"].as_array().expect("documentSymbol array");
        assert_eq!(syms[0]["name"], "count");
        assert_eq!(syms[0]["kind"], 13);
        assert_eq!(syms[1]["name"], "LIMIT");
        assert_eq!(syms[1]["kind"], 14);
        assert_eq!(syms[2]["name"], "add");
        assert_eq!(syms[2]["kind"], 12);
        assert_eq!(syms[3]["name"], "Camp");
        assert_eq!(syms[3]["kind"], 5);
        assert_eq!(syms[3]["children"][0]["name"], "nights");
        let menu = &syms[4];
        assert_eq!(menu["name"], "menu.camp_fire");
        assert_eq!(menu["kind"], 23);
        assert_eq!(menu["children"][0]["name"], "rest");
    }

    #[test]
    fn workspace_symbol_searches_top_level_names_in_all_project_files() {
        let dir = temp_project(
            "workspace_symbol",
            &[
                ("main.uw", "import features.trading\nfn start() { trading.buy_goods(1) }\n"),
                ("features/trading.uw", "var profit = 0\nfn buy_goods(q: number) -> number { return q }\n"),
                ("lib/helper.uw", "const LIMIT = 3\n"),
            ],
        );
        let trading_uri = path_to_uri(&dir.join("features").join("trading.uw"));
        let helper_uri = path_to_uri(&dir.join("lib").join("helper.uw"));
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri": path_to_uri(&dir)}}),
            json!({"jsonrpc":"2.0","id":2,"method":"workspace/symbol","params":{"query":"buy"}}),
            json!({"jsonrpc":"2.0","id":3,"method":"workspace/symbol","params":{"query":"limit"}}),
            json!({"jsonrpc":"2.0","id":4,"method":"workspace/symbol","params":{"query":"zzz_none"}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        assert_eq!(by_id[&1]["result"]["capabilities"]["workspaceSymbolProvider"], true);
        let hits = by_id[&2]["result"].as_array().expect("workspace symbols");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0]["name"], "buy_goods");
        assert_eq!(hits[0]["kind"], 12);
        assert_eq!(hits[0]["location"]["uri"], trading_uri);
        assert_eq!(hits[0]["location"]["range"]["start"], json!({"line":1,"character":3}));
        assert_eq!(hits[0]["containerName"], "features/trading.uw");
        let hits = by_id[&3]["result"].as_array().expect("workspace symbols");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0]["name"], "LIMIT");
        assert_eq!(hits[0]["location"]["uri"], helper_uri);
        assert!(by_id[&4]["result"].as_array().expect("workspace symbols").is_empty());
    }

    #[test]
    fn references_find_aliased_cross_file_uses_and_skip_comments_strings_and_private_names() {
        let dir = temp_project(
            "references_alias",
            &[
                (
                    "main.uw",
                    "import features.trading as tr\nimport features.trading\nfn start() {\n  let a = tr.buy_goods(1) // tr.buy_goods in comment\n  let b = \"tr.buy_goods in text\"\n  trading.buy_goods(2)\n  let c = tr._secret()\n}\n",
                ),
                (
                    "features/trading.uw",
                    "fn buy_goods(n: number) -> number {\n  return n\n}\nfn helper() -> number {\n  // buy_goods comment\n  let s = \"buy_goods in text\"\n  return buy_goods(1)\n}\nfn _secret() -> number {\n  return 7\n}\nfn use_secret() -> number {\n  return _secret()\n}\n",
                ),
            ],
        );
        let main_uri = path_to_uri(&dir.join("main.uw"));
        let trading_uri = path_to_uri(&dir.join("features").join("trading.uw"));
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/references","params":{
                "textDocument":{"uri":main_uri},"position":{"line":3,"character":15},"context":{"includeDeclaration":true}}}),
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/references","params":{
                "textDocument":{"uri":trading_uri},"position":{"line":8,"character":4},"context":{"includeDeclaration":true}}}),
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/references","params":{
                "textDocument":{"uri":trading_uri},"position":{"line":0,"character":5},"context":{"includeDeclaration":false}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        assert_eq!(by_id[&1]["result"]["capabilities"]["referencesProvider"], true);
        let refs = by_id[&2]["result"].as_array().expect("references");
        let mut main_lines: Vec<u64> = refs
            .iter()
            .filter(|r| r["uri"] == main_uri)
            .filter_map(|r| r["range"]["start"]["line"].as_u64())
            .collect();
        main_lines.sort();
        assert_eq!(main_lines, vec![3, 5], "comment line 3 no, call line 3 (tr) and 5 (trading): {refs:?}");
        let mut trading_lines: Vec<u64> = refs
            .iter()
            .filter(|r| r["uri"] == trading_uri)
            .filter_map(|r| r["range"]["start"]["line"].as_u64())
            .collect();
        trading_lines.sort();
        assert_eq!(trading_lines, vec![0, 6], "declaration line 0 and bare call line 6: {refs:?}");
        let main_call = refs
            .iter()
            .find(|r| r["uri"] == main_uri && r["range"]["start"]["line"] == 3)
            .unwrap();
        assert_eq!(main_call["range"]["start"]["character"], 13, "only the member after `tr.`");
        assert_eq!(main_call["range"]["end"]["character"], 22);

        let private_refs = by_id[&3]["result"].as_array().expect("private references");
        assert_eq!(private_refs.len(), 2, "private `_secret` stays in its own file: {private_refs:?}");
        assert!(private_refs.iter().all(|r| r["uri"] == trading_uri), "{private_refs:?}");

        let no_decl = by_id[&4]["result"].as_array().expect("references without decl");
        assert_eq!(no_decl.len(), 3, "declaration excluded on request: {no_decl:?}");
        assert!(no_decl.iter().all(|r| !(r["uri"] == trading_uri && r["range"]["start"]["line"] == 0)), "{no_decl:?}");
    }

    #[test]
    fn rename_edits_declaration_and_cross_file_alias_uses_and_warns_about_saved_games() {
        let dir = temp_project(
            "rename_cross",
            &[
                (
                    "main.uw",
                    "import features.trading as tr\nfn start() {\n  tr.buy_goods(1)\n  // tr.buy_goods(2)\n  let s = \"tr.buy_goods(3)\"\n}\n",
                ),
                (
                    "features/trading.uw",
                    "fn buy_goods(n: number) -> number {\n  return n\n}\nfn caller() -> number {\n  return buy_goods(2)\n}\n",
                ),
            ],
        );
        let main_uri = path_to_uri(&dir.join("main.uw"));
        let trading_uri = path_to_uri(&dir.join("features").join("trading.uw"));
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/rename","params":{
                "textDocument":{"uri":main_uri},"position":{"line":2,"character":7},"newName":"sell_goods"}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        assert_eq!(by_id[&1]["result"]["capabilities"]["renameProvider"], true);
        let changes = &by_id[&2]["result"]["changes"];
        let main_edits = changes
            .get(main_uri.as_str())
            .expect("main edits")
            .as_array()
            .expect("main edits array");
        assert_eq!(main_edits.len(), 1, "comment and string untouched: {main_edits:?}");
        assert_eq!(main_edits[0]["newText"], "sell_goods");
        assert_eq!(main_edits[0]["range"]["start"], json!({"line":2,"character":5}));
        assert_eq!(main_edits[0]["range"]["end"], json!({"line":2,"character":14}));
        let trading_edits = changes
            .get(trading_uri.as_str())
            .expect("trading edits")
            .as_array()
            .expect("trading edits array");
        assert_eq!(trading_edits.len(), 2, "declaration + same-file call: {trading_edits:?}");
        let mut trading_starts: Vec<(u64, u64)> = trading_edits
            .iter()
            .map(|e| (e["range"]["start"]["line"].as_u64().unwrap(), e["range"]["start"]["character"].as_u64().unwrap()))
            .collect();
        trading_starts.sort();
        assert_eq!(trading_starts, vec![(0, 3), (4, 9)]);
        assert!(trading_edits.iter().all(|e| e["newText"] == "sell_goods"), "{trading_edits:?}");

        let warning = out
            .iter()
            .find(|m| m["method"] == "window/showMessage")
            .expect("rename warning notification");
        assert_eq!(warning["params"]["type"], 2);
        let message = warning["params"]["message"].as_str().unwrap();
        assert!(
            message.contains("kayıtlı oyunlarda bu adın değeri sıfırlanabilir"),
            "the saved-game warning is shown: {message}"
        );
    }

    #[test]
    fn rename_rejects_invalid_or_conflicting_names_and_keeps_private_names_local() {
        let dir = temp_project(
            "rename_reject_private",
            &[
                (
                    "main.uw",
                    "import features.trading as tr\nfn start() {\n  tr.buy_goods(1)\n  let s = tr._secret()\n}\n",
                ),
                (
                    "features/trading.uw",
                    "fn buy_goods(n: number) -> number { return n }\nfn other() -> number { return 0 }\nfn _secret() -> number { return 1 }\nfn _caller() -> number { return _secret() }\n",
                ),
            ],
        );
        let main_uri = path_to_uri(&dir.join("main.uw"));
        let trading_uri = path_to_uri(&dir.join("features").join("trading.uw"));
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            // Invalid identifier.
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/rename","params":{
                "textDocument":{"uri":main_uri},"position":{"line":2,"character":7},"newName":"123bad"}}),
            // Conflicts with `fn other` in the declaring file.
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/rename","params":{
                "textDocument":{"uri":main_uri},"position":{"line":2,"character":7},"newName":"other"}}),
            // Private name: only its own file is edited, even when invoked from an import use.
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/rename","params":{
                "textDocument":{"uri":main_uri},"position":{"line":3,"character":15},"newName":"_hidden"}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        assert!(by_id[&2]["result"].is_null(), "invalid name rejected: {}", by_id[&2]);
        assert!(by_id[&3]["result"].is_null(), "conflicting name rejected: {}", by_id[&3]);
        let changes = &by_id[&4]["result"]["changes"];
        assert!(changes.get(main_uri.as_str()).is_none(), "private rename must not touch the importing file: {changes}");
        let trading_edits = changes
            .get(trading_uri.as_str())
            .expect("trading edits")
            .as_array()
            .expect("trading edits array");
        assert_eq!(trading_edits.len(), 2, "declaration + same-file use: {trading_edits:?}");
        let mut lines: Vec<u64> = trading_edits
            .iter()
            .map(|e| e["range"]["start"]["line"].as_u64().unwrap())
            .collect();
        lines.sort();
        assert_eq!(lines, vec![2, 3]);
        assert!(trading_edits.iter().all(|e| e["newText"] == "_hidden"), "{trading_edits:?}");
        let warnings: Vec<&Value> = out
            .iter()
            .filter(|m| m["method"] == "window/showMessage")
            .collect();
        assert!(warnings.len() >= 3, "rejections and success each report to the user: {warnings:?}");
    }

    fn hover_markdown(
        dir: &Path,
        rel: &str,
        text: &str,
        line: usize,
        character: usize,
    ) -> Option<String> {
        let uri = path_to_uri(&dir.join(rel));
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":line,"character":character}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        out.iter()
            .find(|m| m.get("id") == Some(&json!(2)))
            .and_then(|m| m.pointer("/result/contents/value"))
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    #[test]
    fn hover_covers_record_fields_locals_keywords_std_symbols_and_modules() {
        let dir = temp_project(
            "hover_studio",
            &[
                (
                    "main.uw",
                    "import features.trading as tr\nfn start(a: number) -> number {\n  let local_thing = a\n  return tr.buy_goods(local_thing)\n}\n",
                ),
                (
                    "features/trading.uw",
                    "// Buys goods from a trader.\nfn buy_goods(q: number) -> number {\n  return q\n}\n",
                ),
            ],
        );
        // Record field card from the compiler schema, inside a `new party.…` body.
        let record = "new party.harbor like town_1 {\n  name = \"Harbor\"\n}\n";
        let md = hover_markdown(&dir, "main.uw", record, 1, 4).expect("record field hover");
        assert!(md.contains("party.name: text"), "{md}");
        assert!(md.contains("**Kayıt:** `party` · `parties`"), "{md}");
        assert!(md.contains("module_parties.py"), "{md}");

        let local = "fn f(a: number) {\n  let local_thing = a\n  return local_thing\n}\n";
        let md = hover_markdown(&dir, "main.uw", local, 2, 12).expect("local hover");
        assert!(md.contains("let local_thing = a"), "{md}");
        assert!(md.contains("Yerel değişken (`let`)"), "{md}");
        let md = hover_markdown(&dir, "main.uw", local, 1, 20).expect("parameter hover");
        assert!(md.contains("(parametre) a: number"), "{md}");

        let keyword_text = "let x = 1\nvar y: number = 2\n";
        let md = hover_markdown(&dir, "main.uw", keyword_text, 0, 1).expect("keyword hover");
        assert!(md.contains("Dil Anahtar Kelimesi · UW v1"), "{md}");
        assert!(md.contains("**Rol:** `decl`"), "{md}");
        let md = hover_markdown(&dir, "main.uw", keyword_text, 1, 9).expect("type hover");
        assert!(md.contains("Yerleşik Tür · UW v1"), "{md}");

        // std function through an `as` alias, and a std module card.
        let std_text = "import std.math as m\nlet x = m.clamp(1, 2, 3)\n";
        let md = hover_markdown(&dir, "main.uw", std_text, 1, 12).expect("std fn hover");
        assert!(md.contains("fn math.clamp(x: number, lo: number, hi: number) -> number"), "{md}");
        assert!(md.contains("Standart Kütüphane · `std.math`"), "{md}");
        let module_text = "let m = std.math\n";
        let md = hover_markdown(&dir, "main.uw", module_text, 0, 12).expect("std module hover");
        assert!(md.contains("Standart Kütüphane Modülü"), "{md}");
        assert!(md.contains("import std.math"), "{md}");

        // Imported workspace symbol with its leading `//` doc comment and location.
        let main_text = "import features.trading as tr\nfn start(a: number) -> number {\n  let local_thing = a\n  return tr.buy_goods(local_thing)\n}\n";
        let md = hover_markdown(&dir, "main.uw", main_text, 3, 15).expect("imported symbol hover");
        assert!(md.contains("fn buy_goods(q: number) -> number"), "{md}");
        assert!(md.contains("Buys goods from a trader."), "{md}");
        assert!(md.contains("**Tür:** Fonksiyon"), "{md}");
        assert!(md.contains("features/trading.uw:2"), "{md}");
        // Same-file declaration hover too.
        let md = hover_markdown(&dir, "main.uw", main_text, 1, 4).expect("declaration hover");
        assert!(md.contains("fn start(a: number) -> number"), "{md}");
        assert!(md.contains("main.uw:2"), "{md}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn signature_help_covers_std_and_project_functions() {
        let dir = temp_project(
            "sig_studio",
            &[(
                "main.uw",
                "import std.math as m\nfn greet(name: text, count: number) -> text {\n  return name\n}\nlet a = m.clamp(1, 2, 3)\nlet b = greet(\"x\", 2)\n",
            )],
        );
        let uri = path_to_uri(&dir.join("main.uw"));
        let text = "import std.math as m\nfn greet(name: text, count: number) -> text {\n  return name\n}\nlet a = m.clamp(1, 2, 3)\nlet b = greet(\"x\", 2)\n";
        let clamp_prefix = "let a = m.clamp(1, ";
        let clamp_col = clamp_prefix.chars().count();
        let greet_prefix = "let b = greet(\"x\", ";
        let greet_col = greet_prefix.chars().count();
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/signatureHelp","params":{
                "textDocument":{"uri":uri},"position":{"line":4,"character":clamp_col}}}),
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/signatureHelp","params":{
                "textDocument":{"uri":uri},"position":{"line":5,"character":greet_col}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        assert_eq!(
            by_id[&1]["result"]["capabilities"]["signatureHelpProvider"]["triggerCharacters"],
            json!(["(", ","])
        );
        let std_sig = &by_id[&2]["result"];
        assert_eq!(std_sig["activeParameter"], 1, "{std_sig}");
        let std_sig0 = &std_sig["signatures"][0];
        assert_eq!(
            std_sig0["label"],
            "fn math.clamp(x: number, lo: number, hi: number) -> number"
        );
        assert_eq!(std_sig0["parameters"][1]["label"], "lo: number");
        assert_eq!(std_sig0["parameters"].as_array().unwrap().len(), 3);

        let fn_sig = &by_id[&3]["result"];
        assert_eq!(fn_sig["activeParameter"], 1, "{fn_sig}");
        let fn_sig0 = &fn_sig["signatures"][0];
        assert_eq!(fn_sig0["label"], "fn greet(name: text, count: number) -> text");
        assert_eq!(fn_sig0["parameters"][0]["label"], "name: text");
        let doc = fn_sig0["documentation"]["value"].as_str().unwrap_or("");
        assert!(doc.contains("main.uw:2"), "signature carries the declaration location: {doc}");
    }

    #[test]
    fn semantic_tokens_full_returns_classifications_for_the_buffer() {
        let uri = "file:///proj/main.uw";
        let text = "fn greet(name: text) -> text {\n  let total = math.clamp(1, 2, 3)\n  return greet(name, total)\n}\n";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/semanticTokens/full","params":{
                "textDocument":{"uri":uri}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        let legend = &by_id[&1]["result"]["capabilities"]["semanticTokensProvider"];
        assert_eq!(legend["full"], true);
        let types: Vec<&str> = legend["legend"]["tokenTypes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        for expected in ["keyword", "function", "variable", "parameter", "property", "struct"] {
            assert!(types.contains(&expected), "legend has {expected}: {types:?}");
        }
        let data = by_id[&2]["result"]["data"].as_array().expect("data array");
        assert!(!data.is_empty(), "semantic token data");
        assert_eq!(data.len() % 5, 0);
        let mut line = 0u32;
        let mut start = 0u32;
        let mut found = std::collections::BTreeSet::new();
        let mut std_function_default_library = false;
        for chunk in data.chunks(5) {
            let delta_line = chunk[0].as_u64().unwrap() as u32;
            let delta_start = chunk[1].as_u64().unwrap() as u32;
            line += delta_line;
            start = if delta_line == 0 { start + delta_start } else { delta_start };
            let token_type = types[chunk[3].as_u64().unwrap() as usize];
            let modifiers = chunk[4].as_u64().unwrap();
            found.insert((line, start, token_type, modifiers));
            if token_type == "function" && modifiers & 4 != 0 && line == 1 {
                std_function_default_library = true;
            }
        }
        assert!(found.iter().any(|t| t.2 == "keyword"), "{found:?}");
        assert!(found.iter().any(|t| t.2 == "parameter"), "{found:?}");
        assert!(found.iter().any(|t| t.2 == "variable"), "{found:?}");
        assert!(std_function_default_library, "math.clamp is a stdlib function: {found:?}");
    }

    #[test]
    fn code_action_offers_uw_fix_imports_on_the_entry_file() {
        let dir = temp_project(
            "fix_action",
            &[
                ("main.uw", "import a\nvar x = 0\n"),
                ("features/a.uw", "var a = 0\n"),
                ("features/c.uw", "var c = 0\n"),
            ],
        );
        let main_uri = path_to_uri(&dir.join("main.uw"));
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":main_uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},
                "context":{"diagnostics":[]}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code, ExitCode::SUCCESS);
        let reply = out.iter().find(|m| m.get("id") == Some(&json!(2))).expect("codeAction reply");
        let actions = reply["result"].as_array().expect("actions");
        let fix = actions
            .iter()
            .find(|a| a["title"] == "Add missing imports (uw fix imports)")
            .unwrap_or_else(|| panic!("missing-import action not offered: {actions:?}"));
        assert_eq!(fix["kind"], "source.fixAll");
        let edit = &fix["edit"]["changes"][main_uri.as_str()][0];
        assert_eq!(edit["range"]["start"], json!({"line":1,"character":0}));
        assert_eq!(edit["newText"], "import c\n");
    }

    #[test]
    fn completion_offers_record_fields_workspace_symbols_std_and_keywords() {
        let dir = temp_project(
            "completion_studio",
            &[
                ("main.uw", "import features.trading\n"),
                (
                    "features/trading.uw",
                    "fn buy_goods(q: number) -> number {\n  return q\n}\n",
                ),
            ],
        );
        let record_text = "new party.harbor like town_1 {\n  na\n}\n";
        let items = completion_items_at(&dir, "main.uw", record_text, 1, 4);
        let name = items.iter().find(|i| i["label"] == "name").expect("record field name");
        assert_eq!(name["kind"], 10);
        assert_eq!(name["detail"], "party.name: text");
        assert_eq!(name["textEdit"]["newText"], "name = \"\"");
        assert_eq!(name["filterText"], "name");
        assert!(name["documentation"]["value"].as_str().unwrap().contains("parties"));

        let items = completion_items_at(&dir, "main.uw", "let x = buy_\n", 0, 12);
        let sym = items.iter().find(|i| i["label"] == "buy_goods").expect("workspace symbol");
        assert_eq!(sym["kind"], 3);
        assert!(
            sym["detail"].as_str().unwrap().contains("features/trading.uw:1"),
            "{sym}"
        );

        let items = completion_items_at(&dir, "main.uw", "let x = std.math.cl\n", 0, 20);
        assert!(items.iter().any(|i| i["label"] == "std.math.clamp" && i["kind"] == 3), "{items:?}");
        let items = completion_items_at(&dir, "main.uw", "let x = std.ma\n", 0, 15);
        assert!(items.iter().any(|i| i["label"] == "std.math" && i["kind"] == 9), "{items:?}");
        let items = completion_items_at(&dir, "main.uw", "let x = ret\n", 0, 12);
        assert!(items.iter().any(|i| i["label"] == "return" && i["kind"] == 14), "{items:?}");
        // Import bindings complete as modules.
        let items = completion_items_at(&dir, "main.uw", "import features.trading\nlet x = tra\n", 1, 12);
        assert!(items.iter().any(|i| i["label"] == "trading" && i["kind"] == 9), "{items:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn explain_candidates_derive_kit_prefixes_and_std_queries_from_the_atlas() {
        let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_refs.json");
        let atlas = uw_atlas::Atlas::from_path(fixture).expect("fixture atlas");
        let model = crate::model::Model::new(atlas);
        assert_eq!(kind_ref_tag(&model, "party").as_deref(), Some("p"));
        let candidates = explain_candidates(&model, "party.town_6");
        assert_eq!(candidates[0], "party.town_6");
        assert!(candidates.contains(&"p_town_6".to_owned()), "{candidates:?}");
        assert!(candidates.contains(&"town_6".to_owned()), "{candidates:?}");
        let std_candidates = explain_candidates(&model, "geo.in_circle");
        assert!(std_candidates.contains(&"std.geo.in_circle".to_owned()), "{std_candidates:?}");
    }
}
