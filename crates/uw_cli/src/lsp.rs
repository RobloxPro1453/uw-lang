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
//! quickfix, `uw fix imports` missing-import source action, and "Override Native"
//! refactor actions for known Native records/hooks; see `lsp::native`),
//! `textDocument/inlayHint` (inferred types, ×1000/time units and kit parameter names; see
//! `lsp::inlay`), `textDocument/formatting` (full-document edits over the open buffer through
//! `uw_fmt`; the server never writes disk), and `textDocument/didOpen` / `didChange` /
//! `didSave` / `didClose` publishing diagnostics. Hover on Native operations, records, hooks and hook parameters
//! adds the kit docs and a shortened `uw view` summary (`lsp::native`).
//! `workspace/didChangeConfiguration` updates the inlay-hint settings and, when the client
//! advertises `workspace.inlayHint.refreshSupport`, asks it to re-query with
//! `workspace/inlayHint/refresh`.
//!
//! Diagnostics reuse the one checker path: open/save run `uw check --json` on the
//! document's project folder (through this same binary, `UW_NO_SELF_UPDATE=1` so the
//! child never tries to rebuild itself) and filter to the document's file; change runs
//! the parser over the buffer in memory (fast, parse errors only — semantic errors
//! return on the next save). Documents are never written to disk by the server.

mod actions;
mod catalog;
mod code;
mod complete;
mod docs;
mod index;
mod inlay;
mod intel;
mod mend;
mod past;
mod native;
mod native_text;
pub use native_text::mistakes;
mod nav;
mod semantic;
mod signatures;
mod workspace;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use workspace::{
    Event, WorkerCmd, WorkspaceDone, WorkspaceProvider, OPEN_DELAY, WATCH_DEBOUNCE, WORKSPACE_DEBOUNCE,
};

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
/// tests substitute a canned one. Thread-safe because the workspace worker also uses it
/// for the providers built on top of a single-document provider.
type Provider = Box<dyn Fn(&Path, Option<&str>) -> Vec<Diag> + Send + Sync>;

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

/// The default hover provider: the shared [`native::NativeDocs`] cache (one explain model per
/// project folder, loaded lazily on first hover in that folder). The explain text is turned
/// into the structured Markdown card with kit-trap callouts; words outside `uw explain`'s
/// reach fall back to the compiler's `uw words --core` vocabulary entry.
fn explain_hover_provider(native: Arc<native::NativeDocs>) -> HoverProvider {
    Box::new(move |folder: &Path, word: &str| native.explain_markdown(folder, word))
}

pub fn cmd(args: &[String]) -> ExitCode {
    if let Some(arg) = args.first() {
        return crate::fail(&format!(
            "unknown argument '{arg}'\nusage:\n  uw lsp\n      LSP server over stdio: workspace diagnostics (didOpen/didChange/didSave/didClose,\n      didChangeWatchedFiles), hover, completion, signatureHelp, definition, references,\n      rename, documentSymbol, semanticTokens, inlayHint, codeAction, workspace/symbol"
        ));
    }
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let provider: Provider = Box::new(workspace::check_json_provider);
    let native_docs = Arc::new(native::NativeDocs::new());
    let mut server = Server::new_with_workspace(
        std::io::BufReader::new(stdin),
        stdout,
        Arc::new(provider),
        Arc::new(workspace::check_workspace_provider),
        explain_hover_provider(native_docs.clone()),
        words_completion_provider(),
    );
    server.native = Some(native_docs);
    server.run()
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
pub(super) const MAX_PROJECT_UW_FILES: usize = 2000;

/// All `.uw` files of the project in `folder`: the entry file plus the non-entry project files.
/// Follows `uw_core::project` rules (hidden folders, `target`, `node_modules`, the root `std/`
/// folder and nested projects with their own entry file are skipped; `.uw` files may live in any
/// folder). Capped so huge trees stay responsive.
fn collect_project_uw_files(folder: &Path) -> Vec<PathBuf> {
    workspace::workspace_uw_files(folder)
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
                    detail: "folder".to_owned(),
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
                detail: "standard library".to_owned(),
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
    path_key(a) == path_key(b)
}

/// A comparable key for a path: forward slashes, no Windows verbatim prefix, lowercase on
/// Windows (and lowercased everywhere to match [`same_file`]'s historical comparison).
pub(super) fn path_key(path: &Path) -> String {
    let raw = path.display().to_string().replace('\\', "/");
    let stripped = raw.strip_prefix("//?/").unwrap_or(&raw);
    stripped.trim_start_matches('/').to_lowercase()
}

/// Whether `path` is `folder` itself or lies below it (normalized comparison).
pub(super) fn path_within(path: &Path, folder: &Path) -> bool {
    if same_fs_path(path, folder) {
        return true;
    }
    let folder_key = path_key(folder);
    let folder_prefix = format!("{}/", folder_key.trim_end_matches('/'));
    path_key(path).starts_with(&folder_prefix)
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

/// The largest frame body accepted (guards against a corrupt `Content-Length` exhausting memory).
const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

/// One framed JSON-RPC message, or `None` at EOF / a torn frame. Malformed JSON bodies are
/// skipped (the server keeps serving the next frame); a missing or invalid `Content-Length`
/// ends the stream because the framing is lost.
fn read_frame<R: BufRead>(reader: &mut R) -> Option<Value> {
    loop {
        let mut length: Option<usize> = None;
        let mut saw_header = false;
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => return None,
                Ok(_) => {}
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                if saw_header {
                    break;
                }
                continue;
            }
            saw_header = true;
            let lower = trimmed.to_lowercase();
            if let Some(value) = lower.strip_prefix("content-length:") {
                length = value.trim().parse::<usize>().ok();
            }
        }
        let len = length?;
        if len > MAX_MESSAGE_BYTES {
            return None;
        }
        let mut body = vec![0u8; len];
        if reader.read_exact(&mut body).is_err() {
            return None;
        }
        match serde_json::from_slice::<Value>(&body) {
            Ok(value) => return Some(value),
            Err(_) => continue,
        }
    }
}

/// A scheduled workspace check superseded by a newer one (or by a synchronous refresh).
struct PendingWorkspace {
    generation: u64,
    cancel: Arc<AtomicBool>,
}

/// Cached workspace diagnostics keyed by the project's content fingerprint.
struct CachedWorkspace {
    fingerprint: u64,
    results: Vec<(PathBuf, Vec<Diag>)>,
}

struct Server<R: BufRead + Send + 'static, W: Write> {
    reader: Option<R>,
    writer: W,
    docs: BTreeMap<String, String>,
    /// Latest `textDocument.version` reported for each open document (attached to publishes).
    versions: BTreeMap<String, i64>,
    /// Open documents whose buffer changed since open/save; workspace refreshes do not overwrite
    /// their buffer-derived (parse-only) diagnostics.
    dirty: BTreeSet<String>,
    /// Last diagnostics published per document URI, so code actions still know the
    /// compiler's unused-import lines even when a client sends an empty context.
    published: BTreeMap<String, Vec<Diag>>,
    shutdown: bool,
    exit: bool,
    provider: Arc<Provider>,
    workspace_provider: WorkspaceProvider,
    hover: HoverProvider,
    completion: CompletionProvider,
    /// Shared Native kit docs + `uw view` summaries (None in the small unit-test server,
    /// which injects its own `hover` provider).
    native: Option<Arc<native::NativeDocs>>,
    /// `uw new <mod>` projects: Native's records as text.
    texts: native_text::TextProjects,
    /// the files of those projects that were changed and not checked yet
    unread: BTreeSet<String>,
    /// Workspace roots announced by `initialize` (`rootUri`/`rootPath`/`workspaceFolders`).
    roots: Vec<PathBuf>,
    /// Whether the client supports dynamic registration of didChangeWatchedFiles.
    client_dynamic_watch: bool,
    /// Inlay-hint settings (`initializationOptions` / `workspace/didChangeConfiguration` /
    /// `workspace/configuration`).
    inlay: inlay::InlayConfig,
    /// Whether the client asked for server-driven `workspace/inlayHint/refresh` requests.
    client_inlay_refresh: bool,
    /// Whether the client accepts server-initiated `workspace/configuration` requests
    /// (`capabilities.workspace.configuration`).
    client_configuration: bool,
    /// Pending `workspace/configuration` requests: request id → (generation, reset_on_empty).
    pending_config: BTreeMap<String, (u64, bool)>,
    /// Generation of the newest configuration pull request sent.
    config_request_gen: u64,
    /// Last full-document inlay hints per document URI, keyed by content hash, settings and
    /// project signature revision.
    hint_cache: BTreeMap<String, inlay::CachedHints>,
    /// Project-wide function signature indexes keyed by project folder key (dropped on edits
    /// and file-watcher events).
    signature_cache: BTreeMap<String, Arc<signatures::ProjectIndex>>,
    /// Revision bumped whenever a project signature index is invalidated; cached hints carry it.
    project_rev: u64,
    /// Event channel sender (reader thread + workspace worker) and the main-loop receiver.
    event_tx: Sender<Event>,
    event_rx: Option<Receiver<Event>>,
    /// Background workspace-check worker.
    worker_tx: Sender<WorkerCmd>,
    /// Generation counter for scheduled workspace checks.
    workspace_gen: u64,
    /// Checks sent to the worker and not yet applied/cancelled, keyed by folder key.
    jobs: BTreeMap<String, PendingWorkspace>,
    /// Every generation still awaited (including jobs cancelled while a newer one runs).
    outstanding: BTreeSet<u64>,
    /// URIs last published by a workspace refresh per folder key (for stale clearing).
    workspace_uris: BTreeMap<String, BTreeSet<String>>,
    /// Diagnostics cache per folder key (content fingerprint -> results).
    workspace_cache: BTreeMap<String, CachedWorkspace>,
    /// Request ids cancelled via `$/cancelRequest` before they were handled.
    cancelled_requests: BTreeSet<String>,
    /// Ids for server-initiated requests (`client/registerCapability`).
    next_server_request_id: u64,
}

impl<R: BufRead + Send + 'static, W: Write> Server<R, W> {
    /// Test constructor: one injected single-document provider is also used for workspace
    /// checks (applied to every project file).
    #[cfg(test)]
    fn new(
        reader: R,
        writer: W,
        provider: Provider,
        hover: HoverProvider,
        completion: CompletionProvider,
    ) -> Self {
        let single: Arc<Provider> = Arc::new(provider);
        let for_workspace = single.clone();
        let workspace_provider: WorkspaceProvider = Arc::new(move |folder: &Path, cancel: &AtomicBool| {
            workspace::single_provider_workspace(&for_workspace, folder, cancel)
        });
        Self::new_with_workspace(reader, writer, single, workspace_provider, hover, completion)
    }

    /// Full constructor: separate single-document provider, workspace provider and the rest.
    /// (Kept separate so `cmd` can hand in the one-run-per-folder checker while tests keep
    /// injecting a canned provider.)
    fn new_with_workspace(
        reader: R,
        writer: W,
        provider: Arc<Provider>,
        workspace_provider: WorkspaceProvider,
        hover: HoverProvider,
        completion: CompletionProvider,
    ) -> Self {
        let (event_tx, event_rx) = mpsc::channel::<Event>();
        let (worker_tx, worker_rx) = mpsc::channel::<WorkerCmd>();
        workspace::spawn_worker(worker_rx, event_tx.clone(), workspace_provider.clone());
        Server {
            reader: Some(reader),
            writer,
            docs: BTreeMap::new(),
            versions: BTreeMap::new(),
            dirty: BTreeSet::new(),
            published: BTreeMap::new(),
            shutdown: false,
            exit: false,
            provider,
            workspace_provider,
            hover,
            completion,
            native: None,
            texts: Default::default(),
            roots: Vec::new(),
            unread: BTreeSet::new(),
            client_dynamic_watch: false,
            inlay: inlay::InlayConfig::default(),
            client_inlay_refresh: false,
            client_configuration: false,
            pending_config: BTreeMap::new(),
            config_request_gen: 0,
            hint_cache: BTreeMap::new(),
            signature_cache: BTreeMap::new(),
            project_rev: 0,
            event_tx,
            event_rx: Some(event_rx),
            worker_tx,
            workspace_gen: 0,
            jobs: BTreeMap::new(),
            outstanding: BTreeSet::new(),
            workspace_uris: BTreeMap::new(),
            workspace_cache: BTreeMap::new(),
            cancelled_requests: BTreeSet::new(),
            next_server_request_id: 0,
        }
    }

    fn run(&mut self) -> ExitCode {
        let rx = match self.event_rx.take() {
            Some(rx) => rx,
            None => return ExitCode::FAILURE,
        };
        if let Some(mut reader) = self.reader.take() {
            let tx = self.event_tx.clone();
            let _ = std::thread::Builder::new()
                .name("uw-lsp-reader".to_owned())
                .spawn(move || {
                    while let Some(message) = read_frame(&mut reader) {
                        if tx.send(Event::Message(message)).is_err() {
                            return;
                        }
                    }
                    let _ = tx.send(Event::Eof);
                });
        }
        let mut deferred: VecDeque<Event> = VecDeque::new();
        while !self.exit {
            let event = match deferred.pop_front().or_else(|| rx.try_recv().ok()) {
                Some(event) => event,
                // nobody waits for an answer: time to say what is wrong
                None if !self.unread.is_empty() => {
                    self.check_unread(&mut || match rx.try_recv() {
                        Ok(event) => {
                            deferred.push_back(event);
                            true
                        }
                        Err(_) => false,
                    });
                    continue;
                }
                None => match rx.recv() {
                    Ok(event) => event,
                    Err(_) => break,
                },
            };
            match event {
                Event::Message(message) => {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        self.handle(&message, &rx, &mut deferred);
                    }));
                    if result.is_err() {
                        // A malformed message must not take the language server down.
                        continue;
                    }
                }
                Event::WorkspaceDone(done) => self.apply_workspace_done(done),
                Event::ReadAgain(again) => {
                    if let Some(folder) = self.texts.put(*again) {
                        let open = self.open_texts(&folder);
                        // it was read from the disk; what is not saved yet counts before any file is checked
                        for (uri, text) in open.iter().filter_map(|uri| Some((uri, self.docs.get(uri)?))) {
                            // a text the reader falls over is one file's trouble
                            let texts = &mut self.texts;
                            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| texts.typed(&folder, &uri_to_path(uri), text)));
                        }
                        self.unread.extend(open);
                    }
                }
                Event::Eof => {
                    while !self.unread.is_empty() {
                        self.check_unread(&mut || false);
                    }
                    break;
                }
            }
        }
        self.stop_worker();
        if self.shutdown { ExitCode::SUCCESS } else { ExitCode::FAILURE }
    }

    fn stop_worker(&mut self) {
        for job in self.jobs.values() {
            job.cancel.store(true, Ordering::SeqCst);
        }
        self.jobs.clear();
        self.outstanding.clear();
        let _ = self.worker_tx.send(WorkerCmd::Shutdown);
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

    /// Publishes diagnostics for `uri`; open documents carry their latest LSP version so an
    /// editor can discard stale publishes that raced behind a newer edit.
    fn publish(&mut self, uri: &str, diags: Vec<Diag>) {
        self.published.insert(uri.to_owned(), diags.clone());
        let diagnostics: Vec<Value> = diags.iter().map(diag_to_json).collect();
        let mut params = json!({ "uri": uri, "diagnostics": diagnostics });
        if let Some(version) = self.versions.get(uri) {
            params["version"] = json!(version);
        }
        self.write_message(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/publishDiagnostics",
            "params": params,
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
    fn symbol_hover_for(&self, path: &Path, text: &str, folder: &Path, word: &str) -> Option<(String, bool)> {
        let match_symbol = |symbols: Vec<DocSym>| -> Option<DocSym> {
            symbols.into_iter().find(|sym| {
                (!sym.name.chars().any(char::is_whitespace) && sym.name == word)
                    || sym.keys.iter().any(|key| key == word)
            })
        };
        if let Some(sym) = match_symbol(extract_document_symbols(text)) {
            let is_override = sym.detail == "override";
            return Some((symbol_hover_markdown(&sym, text, path, folder), is_override));
        }
        for (file_path, _file_uri, content) in self.project_documents(folder) {
            if same_fs_path(&file_path, path) {
                continue;
            }
            let Some(sym) = match_symbol(extract_document_symbols(&content)) else { continue };
            let is_override = sym.detail == "override";
            return Some((symbol_hover_markdown(&sym, &content, &file_path, folder), is_override));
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
        // A parameter name in an `override script.<hook>(…)` / `on game.<hook>(…)` header gets
        // the kit's parameter docs (what the engine passes in this slot), alongside the local
        // binding card when there is one.
        if let Some(native) = &self.native
            && let Some(param_card) = native.hook_param_card(&folder, &text, line, character)
        {
            let mut value = String::new();
            if let Some(local) = docs::local_binding_hover(&text, line, &word) {
                value.push_str(&local);
                value.push_str("\n\n");
            }
            value.push_str(&param_card);
            return card(value);
        }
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
        // 3. Declared project symbols (current file and workspace). An `override` declaration is
        // also a Native reference: add the kit docs + `uw view` summary below its symbol card.
        if let Some((value, is_override)) = self.symbol_hover_for(&path, &text, &folder, &word) {
            if is_override
                && let Some(native) = &self.native
                && let Some(native_card) = native.hover_markdown(&folder, &text, &word, line, character)
            {
                return card(format!("{value}\n\n{native_card}"));
            }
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
        // 7. Kit docs (`uw explain` + kit notes/traps) and a shortened `uw view` summary for
        // Native operations, records, hooks and hook parameters; tests without the native
        // cache keep their injected explain provider.
        let resolved = match &self.native {
            Some(native) => native.hover_markdown(&folder, &text, &word, line, character),
            None => (self.hover)(&folder, &canonical),
        };
        match resolved {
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
                format!("*Standard library · `std.{}`*", module.name)
            } else {
                format!("{}\n\n*Standard library · `std.{}`*", function.doc, module.name)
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
        let location = format!("Defined in {shown}:{}", sym.sel_start_line + 1);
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

    /// Sources for the project-wide signature index of `folder`: every project `.uw` file found on
    /// disk (open buffers win over disk text) plus open unsaved buffers inside the folder that
    /// follow the project scan rules (hidden/build/`std/` folders and nested projects skipped).
    fn project_signature_sources(&self, folder: &Path) -> Vec<(PathBuf, String)> {
        let open: BTreeMap<String, String> = self
            .docs
            .iter()
            .map(|(doc_uri, body)| (path_key(&uri_to_path(doc_uri)), body.clone()))
            .collect();
        let mut sources: BTreeMap<String, (PathBuf, String)> = BTreeMap::new();
        for path in workspace::workspace_uw_files(folder) {
            let key = path_key(&path);
            let text = open
                .get(&key)
                .cloned()
                .or_else(|| std::fs::read_to_string(&path).ok());
            if let Some(text) = text {
                sources.insert(key, (path, text));
            }
        }
        let entry_rel = uw_core::project::entry_file(folder).replace('\\', "/");
        for (doc_uri, body) in &self.docs {
            let path = uri_to_path(doc_uri);
            if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("uw"))
                || !path_within(&path, folder)
            {
                continue;
            }
            let Some(rel) = path
                .strip_prefix(folder)
                .ok()
                .map(|rel| rel.to_string_lossy().replace('\\', "/"))
            else {
                continue;
            };
            if rel.is_empty() {
                continue;
            }
            if rel != entry_rel {
                let parts: Vec<&str> = rel.split('/').collect();
                let dirs = &parts[..parts.len().saturating_sub(1)];
                if dirs
                    .iter()
                    .any(|part| part.starts_with('.') || matches!(*part, "target" | "node_modules"))
                    || parts.first() == Some(&"std")
                {
                    continue;
                }
                if let Some(owner) = project_folder_for(&path)
                    && !same_fs_path(&owner, folder)
                {
                    continue;
                }
            }
            sources.entry(path_key(&path)).or_insert_with(|| (path, body.clone()));
        }
        sources.into_values().collect()
    }

    /// Cached project-wide signature index for `folder`, rebuilt lazily after invalidation.
    fn project_index_for(&mut self, folder: &Path) -> Arc<signatures::ProjectIndex> {
        let key = path_key(folder);
        if let Some(index) = self.signature_cache.get(&key) {
            return index.clone();
        }
        let sources = self.project_signature_sources(folder);
        let index = Arc::new(signatures::ProjectIndex::build(folder, sources));
        if self.signature_cache.len() >= 16
            && let Some(oldest) = self.signature_cache.keys().next().cloned()
        {
            self.signature_cache.remove(&oldest);
        }
        self.signature_cache.insert(key, index.clone());
        index
    }

    /// Drops cached signature indexes for projects containing `path` and bumps the revision so
    /// cached inlay hints of every open document are recomputed against the new index.
    fn invalidate_project_signatures_for(&mut self, path: &Path) {
        self.project_rev = self.project_rev.wrapping_add(1);
        let file_key = path_key(path);
        self.signature_cache.retain(|folder_key, _| {
            let prefix = format!("{}/", folder_key.trim_end_matches('/'));
            !(file_key == *folder_key || file_key.starts_with(&prefix))
        });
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
            return RenameOutcome::Rejected("Not renamed: the file is not known.".to_owned());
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
                        "Not renamed: the file cannot be read.".to_owned(),
                    );
                }
            },
        };
        let folder = project_folder_for(&path)
            .unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default());
        let new_name = params.get("newName").and_then(Value::as_str).unwrap_or("");
        if !is_valid_uw_ident(new_name) {
            return RenameOutcome::Rejected(format!(
                "Not renamed: '{new_name}' is no name in UW."
            ));
        }
        let Some((target_path, _target_uri, sym, ident)) =
            self.locate_top_level_symbol(&path, &text, line, character, &folder)
        else {
            return RenameOutcome::Rejected(
                "Not renamed: there is no name of the whole mod here.".to_owned(),
            );
        };
        if !symbol_is_renamable(&sym) {
            return RenameOutcome::Rejected(
                "Not renamed: this has no name of its own that can change."
                    .to_owned(),
            );
        }
        if !ident.starts_with('_') && new_name.starts_with('_') {
            return RenameOutcome::Rejected(format!(
                "Not renamed: other files use '{ident}', and a name that begins with '_' is known only in its own file."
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
                    "Not renamed: this file has a '{new_name}' already."
                ));
            }
            let target_bindings = import_bindings(&folder, &target_content);
            if target_bindings.contains_key(new_name) {
                return RenameOutcome::Rejected(format!(
                    "Not renamed: this file imports something as '{new_name}'."
                ));
            }
        }
        let occurrences = self.collect_symbol_occurrences(&target_path, &sym, &ident, &folder);
        if occurrences.is_empty() {
            return RenameOutcome::Rejected(
                "Not renamed: it is used nowhere.".to_owned(),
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
            "'{ident}' is now '{new_name}'. The game knows it by the new name, so a saved game may lose its value."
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

    /// The `uw new <mod>` projects of this window: its folders, and those of its open files.
    fn text_folders(&self) -> Vec<PathBuf> {
        let roots = self.roots.iter().filter_map(|root| native_text::folder_of(&root.join("uw.toml")));
        let open = self.docs.keys().filter_map(|uri| native_text::folder_of(&uri_to_path(uri)));
        let mut seen = BTreeSet::new();
        roots.chain(open).filter(|folder| seen.insert(path_key(folder))).collect()
    }

    /// The open files of such a project.
    fn open_texts(&self, folder: &Path) -> Vec<String> {
        self.docs.keys().filter(|uri| native_text::folder_of(&uri_to_path(uri)).as_deref() == Some(folder)).cloned().collect()
    }

    /// Says what is wrong in one of the files that were changed, unless a message comes in meanwhile.
    fn check_unread(&mut self, busy: &mut dyn FnMut() -> bool) {
        let Some(uri) = self.unread.pop_first() else { return };
        let path = uri_to_path(&uri);
        let Some(folder) = native_text::folder_of(&path) else { return };
        let Some(text) = self.docs.get(&uri).cloned().or_else(|| std::fs::read_to_string(&path).ok()) else { return };
        // a mistake of the compiler's own must not take the language server down
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.texts.errors(&folder, &path, &text, busy))) {
            Ok(Some(diags)) => self.publish(&uri, diags),
            Ok(None) => drop(self.unread.insert(uri)),
            Err(_) => {}
        }
    }

    /// A message about a file of a `uw new <mod>` project; true when it is answered here.
    fn handle_native_text(&mut self, method: &str, id: Option<&Value>, params: &Value) -> bool {
        // colours come from the words alone, so the core's own answer serves
        if method == "workspace/symbol" {
            let folders = self.text_folders();
            let Some(id) = id.filter(|_| !folders.is_empty()) else { return false };
            let query = params.get("query").and_then(Value::as_str).unwrap_or_default();
            let found = self.texts.symbols(&folders, query);
            self.respond(id, Value::from(found));
            return true;
        }
        if !method.starts_with("textDocument/") || method.starts_with("textDocument/semanticTokens") {
            return false;
        }
        let Some(uri) = params.pointer("/textDocument/uri").and_then(Value::as_str).map(str::to_owned) else { return false };
        let path = uri_to_path(&uri);
        let Some(folder) = native_text::folder_of(&path) else { return false };
        match method {
            "textDocument/didOpen" | "textDocument/didChange" => {
                let Some(text) = (if method == "textDocument/didOpen" {
                    params.pointer("/textDocument/text").and_then(Value::as_str).map(str::to_owned)
                } else {
                    let changes = params.get("contentChanges").and_then(Value::as_array);
                    self.docs.get(&uri).zip(changes).map(|(text, changes)| {
                        changes.iter().fold(text.clone(), |text, change| {
                            let new = change.get("text").and_then(Value::as_str).unwrap_or_default();
                            change.get("range").map_or_else(|| new.to_owned(), |range| splice_range(&text, range, new))
                        })
                    })
                }) else {
                    return true;
                };
                if let Some(version) = params.pointer("/textDocument/version").and_then(Value::as_i64) {
                    self.versions.insert(uri.clone(), version);
                }
                // what stands on the disk is checked in the background and does not speak for a changed file
                if method == "textDocument/didChange" {
                    self.dirty.insert(uri.clone());
                } else {
                    self.dirty.remove(&uri);
                }
                if self.texts.typed(&folder, &path, &text) {
                    self.unread.extend(self.open_texts(&folder));
                }
                self.docs.insert(uri.clone(), text);
                self.unread.insert(uri);
            }
            "textDocument/didSave" => {
                self.dirty.remove(&uri);
                if self.texts.saved(&folder, &path) {
                    let tx = self.event_tx.clone();
                    self.texts.read_again(&folder, move |again| drop(tx.send(Event::ReadAgain(Box::new(again)))));
                }
                self.unread.extend(self.open_texts(&folder));
                // the files nobody has open: what still uses a name this save took away
                self.schedule_workspace(&folder, WORKSPACE_DEBOUNCE);
            }
            "textDocument/didClose" => {
                let unsaved = self.dirty.remove(&uri);
                self.docs.remove(&uri);
                self.versions.remove(&uri);
                if unsaved {
                    if self.texts.typed(&folder, &path, &std::fs::read_to_string(&path).unwrap_or_default()) {
                        self.unread.extend(self.open_texts(&folder));
                    }
                    self.unread.insert(uri);
                }
            }
            "textDocument/rename" | "textDocument/prepareRename" => {
                let Some(id) = id else { return true };
                let text = self.docs.get(&uri).cloned().or_else(|| std::fs::read_to_string(&path).ok()).unwrap_or_default();
                match self.texts.rename(&folder, &text, params) {
                    Ok(answer) => self.respond(id, answer),
                    // the editor shows it where the new name is typed
                    Err(why) => self.respond_error(id, -32803, &why),
                }
            }
            _ => {
                let Some(id) = id else { return true };
                let text = self.docs.get(&uri).cloned().or_else(|| std::fs::read_to_string(&path).ok()).unwrap_or_default();
                let answer = self.texts.answer(method, &folder, &text, params).unwrap_or(Value::Null);
                self.respond(id, answer);
            }
        }
        true
    }

    /// Publishes one document from the single-document provider (the no-project fallback and
    /// files outside the project-file rules).
    fn publish_document(&mut self, uri: &str) {
        let path = uri_to_path(uri);
        let buffer = self.docs.get(uri).cloned();
        let diags = workspace::call_single_provider(&self.provider, &path, buffer.as_deref());
        self.publish(uri, diags);
    }

    /// Full diagnostics for a document: workspace-wide when the document belongs to a real
    /// project folder (one checker run covers every project `.uw` file), else the
    /// single-document provider. The open document is always covered.
    fn publish_full(&mut self, uri: &str) {
        let path = uri_to_path(uri);
        if let Some(folder) = project_folder_for(&path).filter(|folder| workspace::is_project_folder(folder)) {
            self.refresh_workspace_sync(&folder, Some(uri));
        } else {
            self.publish_document(uri);
        }
    }

    /// The client URI under which `path` is open, if any.
    fn open_uri_for_path(&self, path: &Path) -> Option<String> {
        self.docs.keys().find(|uri| same_fs_path(&uri_to_path(uri), path)).cloned()
    }

    /// Cancels a scheduled workspace check for `folder` (a synchronous refresh supersedes it).
    fn cancel_job(&mut self, folder: &Path) {
        let key = path_key(folder);
        if let Some(job) = self.jobs.remove(&key) {
            job.cancel.store(true, Ordering::SeqCst);
            self.outstanding.remove(&job.generation);
        }
    }

    /// Runs a workspace check immediately on the main thread, reusing cached diagnostics when
    /// the project content fingerprint is unchanged.
    fn refresh_workspace_sync(&mut self, folder: &Path, ensure_uri: Option<&str>) {
        self.cancel_job(folder);
        let key = path_key(folder);
        let fingerprint = workspace::project_fingerprint(folder);
        let cached = self
            .workspace_cache
            .get(&key)
            .filter(|cached| cached.fingerprint == fingerprint)
            .map(|cached| cached.results.clone());
        let results = match cached {
            Some(results) => results,
            None => {
                let cancel = AtomicBool::new(false);
                let results = workspace::call_workspace_provider(&self.workspace_provider, folder, &cancel);
                self.workspace_cache.insert(key.clone(), CachedWorkspace { fingerprint, results: results.clone() });
                results
            }
        };
        self.apply_workspace_results(folder, results);
        if let Some(uri) = ensure_uri {
            let path = uri_to_path(uri);
            let covered = self
                .workspace_uris
                .get(&key)
                .is_some_and(|uris| uris.iter().any(|open| same_fs_path(&uri_to_path(open), &path)));
            if !covered {
                self.publish_document(uri);
            }
        }
    }

    /// Applies one folder's workspace results: publishes diagnostics for every result file
    /// (open clean documents with their version, non-open files without), keeps dirty buffers'
    /// own diagnostics untouched, skips non-existent files (deleted files clear), and clears
    /// every previously published workspace URI of this folder that is no longer reported.
    fn apply_workspace_results(&mut self, folder: &Path, results: Vec<(PathBuf, Vec<Diag>)>) {
        let key = path_key(folder);
        let mut new_uris: BTreeSet<String> = BTreeSet::new();
        for (path, diags) in results {
            let open_uri = self.open_uri_for_path(&path);
            if open_uri.is_none() && !path.is_file() {
                continue;
            }
            match open_uri {
                Some(open) => {
                    if !self.dirty.contains(&open) {
                        let mut diags = diags;
                        // the open file was looked through past its first mistake
                        if native_text::folder_of(&path).is_some() {
                            let known = self.published.get(&open).cloned().unwrap_or_default();
                            diags.retain(|diag| !known.iter().any(|one| one.line == diag.line));
                            diags.extend(known);
                            diags.sort_by_key(|diag| (diag.line, diag.column));
                        }
                        self.publish(&open, diags);
                    }
                    new_uris.insert(open);
                }
                None => {
                    let uri = path_to_uri(&path);
                    self.publish(&uri, diags);
                    new_uris.insert(uri);
                }
            }
        }
        let previous = self.workspace_uris.get(&key).cloned().unwrap_or_default();
        for old in previous.difference(&new_uris) {
            // A watcher-deleted file was already cleared when the event arrived.
            if self.published.get(old).is_some_and(|diags| diags.is_empty()) {
                continue;
            }
            self.publish(old, Vec::new());
        }
        self.workspace_uris.insert(key, new_uris);
    }

    /// Queues a debounced background workspace check for `folder`, cancelling any earlier
    /// queued or running check for the same folder.
    fn schedule_workspace(&mut self, folder: &Path, delay: Duration) {
        self.cancel_job(folder);
        self.workspace_gen = self.workspace_gen.wrapping_add(1);
        let generation = self.workspace_gen;
        let cancel = Arc::new(AtomicBool::new(false));
        let key = path_key(folder);
        self.jobs.insert(key.clone(), PendingWorkspace { generation, cancel: cancel.clone() });
        self.outstanding.insert(generation);
        let sent = self.worker_tx.send(WorkerCmd::Check {
            folder: folder.to_path_buf(),
            generation,
            delay,
            cancel,
        });
        if sent.is_err() {
            self.jobs.remove(&key);
            self.outstanding.remove(&generation);
            self.refresh_workspace_sync(folder, None);
        }
    }

    /// Handles a finished background workspace check; stale generations are ignored.
    fn apply_workspace_done(&mut self, done: WorkspaceDone) {
        let key = path_key(&done.folder);
        let current = self.jobs.get(&key).is_some_and(|job| job.generation == done.generation);
        self.outstanding.remove(&done.generation);
        if !current {
            return;
        }
        self.jobs.remove(&key);
        self.apply_workspace_results(&done.folder, done.results);
    }

    /// Runs every pending debounced workspace check before replying to `shutdown`, so a scripted
    /// client (and a clean editor exit) sees the latest diagnostics. Non-workspace events read
    /// while waiting are put back in front of `deferred` in their original order.
    fn flush_workspace(&mut self, rx: &Receiver<Event>, deferred: &mut VecDeque<Event>) {
        if self.outstanding.is_empty() {
            return;
        }
        let _ = self.worker_tx.send(WorkerCmd::Flush);
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut held: Vec<Event> = Vec::new();
        while !self.outstanding.is_empty() {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            match rx.recv_timeout(deadline - now) {
                Ok(Event::WorkspaceDone(done)) => self.apply_workspace_done(done),
                Ok(other) => held.push(other),
                Err(_) => break,
            }
        }
        for event in held.into_iter().rev() {
            deferred.push_front(event);
        }
    }

    /// Refreshes a workspace root: the root itself when it is a project, otherwise every nested
    /// project folder discovered under it.
    fn refresh_root(&mut self, root: &Path) {
        for folder in workspace::discover_projects(root) {
            // thousands of files: the editor gets its first answers while they are looked through
            if native_text::folder_of(&folder.join(uw_core::project::UW_TOML_FILE)).is_some() {
                self.schedule_workspace(&folder, OPEN_DELAY);
                continue;
            }
            self.refresh_workspace_sync(&folder, None);
        }
    }

    /// Clears published diagnostics for a file that no longer exists on disk.
    fn clear_deleted_path(&mut self, path: &Path) {
        let uris: Vec<String> = self
            .published
            .keys()
            .filter(|uri| same_fs_path(&uri_to_path(uri), path))
            .cloned()
            .collect();
        for uri in uris {
            self.publish(&uri, Vec::new());
        }
    }

    /// Project folders affected by a file-watcher event for `path`.
    fn folders_for_path(&self, path: &Path) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = Vec::new();
        let push = |folder: PathBuf, folders: &mut Vec<PathBuf>| {
            if !folders.iter().any(|known| same_fs_path(known, &folder)) {
                folders.push(folder);
            }
        };
        if let Some(folder) = project_folder_for(path).filter(|folder| workspace::is_project_folder(folder)) {
            push(folder, &mut folders);
        }
        if let Some(parent) = path.parent() {
            let settings_or_lock = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    name.eq_ignore_ascii_case(uw_core::project::UW_TOML_FILE)
                        || name.eq_ignore_ascii_case("slots.lock")
                });
            if settings_or_lock && workspace::is_project_folder(parent) {
                push(parent.to_path_buf(), &mut folders);
            }
        }
        for root in &self.roots {
            if !path_within(path, root) {
                continue;
            }
            for project in workspace::discover_projects(root) {
                if path_within(path, &project) {
                    push(project, &mut folders);
                }
            }
        }
        folders
    }

    /// Drops a removed workspace folder: cancels jobs, forgets caches and clears diagnostics.
    fn drop_workspace_under(&mut self, root: &Path) {
        let root_key = path_key(root);
        let prefix = format!("{}/", root_key.trim_end_matches('/'));
        let under = |key: &str| key == root_key || key.starts_with(&prefix);
        let uri_keys: Vec<String> = self.workspace_uris.keys().filter(|key| under(key)).cloned().collect();
        for key in uri_keys {
            if let Some(uris) = self.workspace_uris.remove(&key) {
                for uri in uris {
                    self.publish(&uri, Vec::new());
                }
            }
        }
        let job_keys: Vec<String> = self.jobs.keys().filter(|key| under(key)).cloned().collect();
        for key in job_keys {
            if let Some(job) = self.jobs.remove(&key) {
                job.cancel.store(true, Ordering::SeqCst);
                self.outstanding.remove(&job.generation);
            }
        }
        self.workspace_cache.retain(|key, _| !under(key));
        self.signature_cache.retain(|key, _| !under(key));
        self.project_rev = self.project_rev.wrapping_add(1);
    }

    /// `workspace/didChangeWatchedFiles`: created/changed/deleted `.uw`, `uw.toml` and
    /// `slots.lock` events refresh the affected project folders (debounced), and a deleted
    /// file's diagnostics are cleared immediately.
    fn watched_files_changed(&mut self, params: &Value) {
        let changes = params.get("changes").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut folders: Vec<PathBuf> = Vec::new();
        let mut deleted: Vec<PathBuf> = Vec::new();
        for change in &changes {
            let Some(uri) = change.get("uri").and_then(Value::as_str) else { continue };
            let path = uri_to_path(uri);
            let file_name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
            let relevant = path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("uw"))
                || file_name.eq_ignore_ascii_case(uw_core::project::UW_TOML_FILE)
                || file_name.eq_ignore_ascii_case("slots.lock");
            if !relevant {
                continue;
            }
            self.invalidate_project_signatures_for(&path);
            let kind = change.get("type").and_then(Value::as_u64).unwrap_or(2);
            if kind == 3 && !path.exists() {
                deleted.push(path.clone());
            }
            for folder in self.folders_for_path(&path) {
                if !folders.iter().any(|known| same_fs_path(known, &folder)) {
                    folders.push(folder);
                }
            }
        }
        for path in changes.iter().filter_map(|change| change.get("uri").and_then(Value::as_str)).map(uri_to_path) {
            // another program wrote it, or took it away
            if let Some(folder) = native_text::folder_of(&path).filter(|_| self.open_uri_for_path(&path).is_none()) {
                if self.texts.typed(&folder, &path, &std::fs::read_to_string(&path).unwrap_or_default()) {
                    self.unread.extend(self.open_texts(&folder));
                }
            }
        }
        for path in deleted {
            self.clear_deleted_path(&path);
        }
        for folder in folders {
            self.schedule_workspace(&folder, WATCH_DEBOUNCE);
        }
    }

    /// `workspace/didChangeWorkspaceFolders`: adds/removes roots and refreshes diagnostics.
    fn workspace_folders_changed(&mut self, params: &Value) {
        let Some(event) = params.get("event") else { return };
        let folders_changed = ["added", "removed"].iter().any(|key| {
            event
                .get(*key)
                .and_then(Value::as_array)
                .is_some_and(|folders| !folders.is_empty())
        });
        let mut removed: Vec<PathBuf> = Vec::new();
        if let Some(folders) = event.get("removed").and_then(Value::as_array) {
            for folder in folders {
                if let Some(uri) = folder.get("uri").and_then(Value::as_str) {
                    removed.push(uri_to_path(uri));
                }
            }
        }
        for path in removed {
            self.roots.retain(|root| !same_fs_path(root, &path));
            self.drop_workspace_under(&path);
        }
        let mut added: Vec<PathBuf> = Vec::new();
        if let Some(folders) = event.get("added").and_then(Value::as_array) {
            for folder in folders {
                if let Some(uri) = folder.get("uri").and_then(Value::as_str) {
                    let path = uri_to_path(uri);
                    if !path.as_os_str().is_empty() && !self.roots.iter().any(|root| same_fs_path(root, &path)) {
                        self.roots.push(path.clone());
                        added.push(path);
                    }
                }
            }
        }
        for path in added {
            self.refresh_root(&path);
        }
        if folders_changed {
            self.signature_cache.clear();
            self.project_rev = self.project_rev.wrapping_add(1);
        }
    }

    /// `textDocument/codeAction`: offers "Remove unused import" (`quickfix`) for each
    /// unused-import warning overlapping the requested range (the edit deletes only that
    /// import line with its line ending), the entry file's `uw fix imports` action
    /// (`source.fixAll`), and "Override Native" actions (`refactor.rewrite`, see
    /// `lsp::native`). `context.only` is honoured for all of them.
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
        if let Some(native) = &self.native {
            let other_texts = || -> Vec<String> {
                self.project_documents(&folder)
                    .into_iter()
                    .filter(|(file_path, _, _)| !same_fs_path(file_path, &path))
                    .map(|(_, _, content)| content)
                    .collect()
            };
            actions.extend(native.override_actions(&folder, &text, uri, &range, &other_texts));
        }
        // LSP `CodeActionContext.only`: keep only actions whose kind is the requested kind or
        // a sub-kind of it (`refactor` matches `refactor.rewrite`, `source` matches `source.fixAll`).
        if let Some(only) = params.pointer("/context/only").and_then(Value::as_array)
            && !only.is_empty()
        {
            let requested: Vec<&str> = only.iter().filter_map(Value::as_str).collect();
            if !requested.is_empty() {
                actions.retain(|action| {
                    let kind = action.get("kind").and_then(Value::as_str).unwrap_or("");
                    requested
                        .iter()
                        .any(|wanted| kind == *wanted || kind.starts_with(&format!("{wanted}.")))
                });
            }
        }
        Value::Array(actions)
    }

    /// Asks the client to re-query inlay hints after a configuration change, when it advertised
    /// `workspace.inlayHint.refreshSupport` in `initialize`.
    fn refresh_inlay_hints(&mut self) {
        if !self.client_inlay_refresh {
            return;
        }
        self.next_server_request_id = self.next_server_request_id.wrapping_add(1);
        let request_id = format!("uw-inlay-refresh-{}", self.next_server_request_id);
        self.write_message(&json!({
            "jsonrpc": "2.0",
            "id": request_id,
            "method": "workspace/inlayHint/refresh",
            "params": null,
        }));
    }

    /// Applies a new inlay configuration: changing it clears cached hints, asks the client to
    /// refresh inlay hints (when it advertised `workspace.inlayHint.refreshSupport`) and
    /// invalidates/refreshes workspace diagnostics caches.
    fn apply_inlay_config(&mut self, config: inlay::InlayConfig) {
        if config == self.inlay {
            return;
        }
        self.inlay = config;
        self.hint_cache.clear();
        self.refresh_inlay_hints();
        self.refresh_diagnostics_after_configuration();
    }

    /// Invalidates cached diagnostics and queues a debounced workspace check for every known
    /// project folder after a configuration change (no-op when no roots or projects exist).
    fn refresh_diagnostics_after_configuration(&mut self) {
        self.workspace_cache.clear();
        let mut folders: Vec<PathBuf> = Vec::new();
        let push = |folder: PathBuf, folders: &mut Vec<PathBuf>| {
            if !folders.iter().any(|known| same_fs_path(known, &folder)) {
                folders.push(folder);
            }
        };
        for root in &self.roots {
            for folder in workspace::discover_projects(root) {
                push(folder, &mut folders);
            }
        }
        for doc_uri in self.docs.keys() {
            let path = uri_to_path(doc_uri);
            if let Some(folder) = project_folder_for(&path).filter(|folder| workspace::is_project_folder(folder)) {
                push(folder, &mut folders);
            }
        }
        for folder in folders {
            self.schedule_workspace(&folder, WATCH_DEBOUNCE);
        }
    }

    /// Sends a `workspace/configuration` request for the `uw` settings sections when the client
    /// advertised `capabilities.workspace.configuration`. `reset_on_empty` applies the defaults
    /// when a re-pull triggered by `workspace/didChangeConfiguration` comes back with no settings
    /// section (settings removed); the initial pull keeps `initializationOptions`/defaults.
    fn request_configuration(&mut self, reset_on_empty: bool) {
        if !self.client_configuration {
            return;
        }
        self.config_request_gen = self.config_request_gen.wrapping_add(1);
        let generation = self.config_request_gen;
        let id = format!("uw-config-{generation}");
        self.pending_config.insert(id.clone(), (generation, reset_on_empty));
        self.write_message(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "workspace/configuration",
            "params": { "items": [
                { "section": "uw" },
                { "section": "inlayHints" },
                { "section": "inlay_hints" }
            ] },
        }));
    }

    /// Handles a client response to a server-initiated `workspace/configuration` request. Only the
    /// newest request's response is applied; an error or missing/malformed result keeps the
    /// previous settings (safe fallback), while a successful re-pull with no settings section
    /// resets to the defaults.
    fn handle_config_response(&mut self, id: &str, message: &Value) {
        let Some((generation, reset_on_empty)) = self.pending_config.remove(id) else {
            return;
        };
        if generation != self.config_request_gen {
            return;
        }
        if message.get("error").is_some_and(|error| !error.is_null()) {
            return;
        }
        let Some(result) = message.get("result") else { return };
        let config = if result.is_null() {
            if !reset_on_empty {
                return;
            }
            inlay::InlayConfig::default()
        } else if let Some(items) = result.as_array() {
            match items.iter().find_map(inlay::config_from_section) {
                Some(config) => config,
                None if reset_on_empty => inlay::InlayConfig::default(),
                None => return,
            }
        } else {
            return;
        };
        self.apply_inlay_config(config);
    }

    /// `textDocument/inlayHint`: full-document hints computed once per content/configuration/
    /// project-signature revision and cached, then filtered to the requested range. Project
    /// files get workspace-wide parameter names from the cached [`signatures::ProjectIndex`].
    /// Unknown files answer an empty array; hints never carry `data` (no `inlayHint/resolve`).
    fn inlay_hint_result(&mut self, params: &Value) -> Value {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|doc| doc.get("uri"))
            .and_then(Value::as_str)
        else {
            return Value::Array(Vec::new());
        };
        if !self.inlay.enabled {
            return Value::Array(Vec::new());
        }
        let path = uri_to_path(uri);
        let text = match self.docs.get(uri) {
            Some(text) => text.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(_) => return Value::Array(Vec::new()),
            },
        };
        let folder = project_folder_for(&path).filter(|folder| workspace::is_project_folder(folder));
        let project = folder.map(|folder| self.project_index_for(&folder));
        let feature = project
            .as_ref()
            .and_then(|index| index.feature_of_path(&path).map(str::to_owned))
            .unwrap_or_else(|| {
                path.file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "main".to_owned())
            });
        let hash = inlay::content_hash(&text);
        let config = self.inlay;
        let project_rev = self.project_rev;
        let fresh = self.hint_cache.get(uri).is_some_and(|entry| {
            entry.hash == hash && entry.config == config && entry.project_rev == project_rev
        });
        if !fresh {
            let path_label = path.display().to_string();
            let hints = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                inlay::hints_for_text_with_project(
                    &feature,
                    &path_label,
                    &text,
                    config,
                    project.as_deref(),
                )
            }))
            .unwrap_or_default();
            self.hint_cache.insert(
                uri.to_owned(),
                inlay::CachedHints { hash, config, project_rev, hints },
            );
            if self.hint_cache.len() > 32
                && let Some(oldest) = self.hint_cache.keys().find(|key| key.as_str() != uri).cloned()
            {
                self.hint_cache.remove(&oldest);
            }
        }
        let Some(entry) = self.hint_cache.get(uri) else {
            return Value::Array(Vec::new());
        };
        Value::Array(inlay::hints_json(&entry.hints, params.get("range")))
    }

    /// `textDocument/formatting`: formats the open in-memory buffer (never the file on disk) with
    /// the server's canonical style and returns one full-document `TextEdit` (or `[]` when it is
    /// already formatted). Client `options` (`tabSize`/`insertSpaces`) are ignored in v1 like
    /// gofmt; a refusal is reported as `null` plus `window/showMessage`. The document is never
    /// written to disk by the server.
    fn formatting_result(&self, params: &Value) -> FormattingOutcome {
        let Some(uri) = params
            .get("textDocument")
            .and_then(|doc| doc.get("uri"))
            .and_then(Value::as_str)
        else {
            return FormattingOutcome::Rejected("uw fmt: missing textDocument.uri".to_owned());
        };
        let path = uri_to_path(uri);
        let shown = if path.as_os_str().is_empty() {
            uri.to_owned()
        } else {
            path.display().to_string()
        };
        let Some(text) = self.docs.get(uri) else {
            return FormattingOutcome::Rejected(format!("uw fmt: {shown}: document is not open"));
        };
        let cfg = uw_fmt::FormatConfig::default();
        match uw_fmt::format_text(text, &cfg) {
            Ok(formatted) if !formatted.changed => FormattingOutcome::Edits(json!([])),
            Ok(formatted) => {
                let end = lsp_end_position(text);
                FormattingOutcome::Edits(json!([{
                    "range": {
                        "start": { "line": 0, "character": 0 },
                        "end": end,
                    },
                    "newText": formatted.text,
                }]))
            }
            Err(refusal) => FormattingOutcome::Rejected(format!("uw fmt: {shown}: {refusal}")),
        }
    }

    fn handle(&mut self, message: &Value, rx: &Receiver<Event>, deferred: &mut VecDeque<Event>) {
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            // Responses to server-initiated requests carry no `method`.
            if let Some(id) = message.get("id").and_then(Value::as_str)
                && id.starts_with("uw-config-")
            {
                self.handle_config_response(id, message);
            }
            return;
        };
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let id = message.get("id").cloned();
        // A request cancelled before it reached the main loop answers RequestCancelled at once.
        if !matches!(method, "$/cancelRequest" | "exit")
            && let Some(request_id) = &id
            && self.cancelled_requests.remove(&request_id_key(request_id))
        {
            self.respond_error(request_id, -32800, "request cancelled");
            return;
        }
        if self.handle_native_text(method, id.as_ref(), &params) {
            return;
        }
        match method {
            "initialize" => {
                self.client_dynamic_watch = params
                    .pointer("/capabilities/workspace/didChangeWatchedFiles/dynamicRegistration")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                self.client_inlay_refresh = params
                    .pointer("/capabilities/workspace/inlayHint/refreshSupport")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                self.client_configuration = params
                    .pointer("/capabilities/workspace/configuration")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                self.texts.snippets = params.pointer("/capabilities/textDocument/completion/completionItem/snippetSupport").and_then(Value::as_bool).unwrap_or(false);
                self.pending_config.clear();
                self.signature_cache.clear();
                self.project_rev = self.project_rev.wrapping_add(1);
                if let Some(options) = params.get("initializationOptions")
                    && let Some(config) = inlay::config_from_settings(options)
                {
                    self.inlay = config;
                    self.hint_cache.clear();
                }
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
                                "documentFormattingProvider": true,
                                "hoverProvider": true,
                                "completionProvider": { "triggerCharacters": [".", "{"] },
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
                                "codeActionProvider": {
                                    "codeActionKinds": [
                                        "quickfix",
                                        "refactor.rewrite",
                                        "source.fixAll",
                                    ],
                                    "resolveProvider": false,
                                },
                                "workspaceSymbolProvider": true,
                                "renameProvider": if params.pointer("/capabilities/textDocument/rename/prepareSupport").and_then(Value::as_bool) == Some(true) { json!({ "prepareProvider": true }) } else { json!(true) },
                                "inlayHintProvider": { "resolveProvider": false },
                                "workspace": {
                                    "workspaceFolders": {
                                        "supported": true,
                                        "changeNotifications": "uw-workspace",
                                    },
                                },
                            },
                            "serverInfo": { "name": "uw-lsp", "version": env!("CARGO_PKG_VERSION") },
                        }),
                    );
                }
                // Workspace-wide diagnostics for every project root, one checker run per folder.
                let roots = self.roots.clone();
                for root in roots {
                    self.refresh_root(&root);
                }
            }
            "initialized" => {
                if self.client_dynamic_watch {
                    self.next_server_request_id = self.next_server_request_id.wrapping_add(1);
                    let request_id = format!("uw-watch-{}", self.next_server_request_id);
                    self.write_message(&json!({
                        "jsonrpc": "2.0",
                        "id": request_id,
                        "method": "client/registerCapability",
                        "params": {
                            "registrations": [{
                                "id": "uw-watched-files",
                                "method": "workspace/didChangeWatchedFiles",
                                "registerOptions": {
                                    "watchers": [
                                        { "globPattern": "**/*.uw" },
                                        { "globPattern": "**/uw.toml" },
                                        { "globPattern": "**/slots.lock" },
                                    ],
                                },
                            }],
                        },
                    }));
                }
                if self.client_configuration {
                    self.request_configuration(false);
                }
            }
            "shutdown" => {
                self.shutdown = true;
                while !self.unread.is_empty() {
                    self.check_unread(&mut || false);
                }
                self.flush_workspace(rx, deferred);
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
                    if uri.is_empty() {
                        return;
                    }
                    let text = doc.get("text").and_then(Value::as_str).unwrap_or_default().to_owned();
                    match doc.get("version").and_then(Value::as_i64) {
                        Some(version) => {
                            self.versions.insert(uri.clone(), version);
                        }
                        None => {
                            self.versions.remove(&uri);
                        }
                    }
                    self.dirty.remove(&uri);
                    self.docs.insert(uri.clone(), text);
                    self.hint_cache.remove(&uri);
                    self.invalidate_project_signatures_for(&uri_to_path(&uri));
                    self.publish_full(&uri);
                }
            }
            "textDocument/didChange" => {
                if let Some(doc) = params.get("textDocument") {
                    let uri = doc.get("uri").and_then(Value::as_str).unwrap_or_default().to_owned();
                    if uri.is_empty() {
                        return;
                    }
                    let Some(mut text) = self.docs.get(&uri).cloned() else { return };
                    let Some(changes) = params.get("contentChanges").and_then(Value::as_array) else {
                        return;
                    };
                    for change in changes {
                        let replacement = change.get("text").and_then(Value::as_str).unwrap_or_default();
                        text = match change.get("range") {
                            Some(range) => splice_range(&text, range, replacement),
                            None => replacement.to_owned(),
                        };
                    }
                    if let Some(version) = doc.get("version").and_then(Value::as_i64) {
                        self.versions.insert(uri.clone(), version);
                    }
                    self.docs.insert(uri.clone(), text.clone());
                    self.dirty.insert(uri.clone());
                    self.hint_cache.remove(&uri);
                    self.invalidate_project_signatures_for(&uri_to_path(&uri));
                    // Fast path: parse the buffer only (workspace semantic check is debounced
                    // and the buffer's semantic errors return on save).
                    let path = uri_to_path(&uri);
                    let diags = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        parse_only_diag(&path, Some(&text))
                    }))
                    .unwrap_or_default();
                    self.publish(&uri, diags);
                    if let Some(folder) =
                        project_folder_for(&path).filter(|folder| workspace::is_project_folder(folder))
                    {
                        self.schedule_workspace(&folder, WORKSPACE_DEBOUNCE);
                    }
                }
            }
            "textDocument/formatting" => {
                if let Some(id) = &id {
                    match self.formatting_result(&params) {
                        FormattingOutcome::Edits(edits) => self.respond(id, edits),
                        FormattingOutcome::Rejected(reason) => {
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
            "textDocument/inlayHint" => {
                if let Some(id) = &id {
                    let result = self.inlay_hint_result(&params);
                    self.respond(id, result);
                }
            }
            "workspace/didChangeConfiguration" => {
                let pushed = params.get("settings").and_then(inlay::config_from_settings);
                if self.client_configuration {
                    // Pull-model clients: apply any pushed settings as an immediate fallback,
                    // then re-pull the authoritative section settings from the client.
                    if let Some(config) = pushed {
                        self.apply_inlay_config(config);
                    }
                    self.request_configuration(pushed.is_none());
                } else if let Some(config) = pushed {
                    self.apply_inlay_config(config);
                }
            }
            "textDocument/didSave" => {
                if let Some(doc) = params.get("textDocument")
                    && let Some(uri) = doc.get("uri").and_then(Value::as_str)
                {
                    let uri = uri.to_owned();
                    if uri.is_empty() {
                        return;
                    }
                    if let Some(text) = params.get("text").and_then(Value::as_str) {
                        self.docs.insert(uri.clone(), text.to_owned());
                    }
                    if let Some(version) = doc.get("version").and_then(Value::as_i64) {
                        self.versions.insert(uri.clone(), version);
                    }
                    self.dirty.remove(&uri);
                    self.hint_cache.remove(&uri);
                    self.invalidate_project_signatures_for(&uri_to_path(&uri));
                    self.publish_full(&uri);
                }
            }
            "textDocument/didClose" => {
                if let Some(doc) = params.get("textDocument")
                    && let Some(uri) = doc.get("uri").and_then(Value::as_str)
                {
                    let uri = uri.to_owned();
                    if uri.is_empty() {
                        return;
                    }
                    self.docs.remove(&uri);
                    self.versions.remove(&uri);
                    self.dirty.remove(&uri);
                    self.hint_cache.remove(&uri);
                    let path = uri_to_path(&uri);
                    self.invalidate_project_signatures_for(&path);
                    if let Some(folder) =
                        project_folder_for(&path).filter(|folder| workspace::is_project_folder(folder))
                    {
                        // Workspace diagnostics survive closing a tab: republish from disk.
                        self.refresh_workspace_sync(&folder, None);
                        let covered = self
                            .workspace_uris
                            .get(&path_key(&folder))
                            .is_some_and(|uris| uris.iter().any(|open| same_fs_path(&uri_to_path(open), &path)));
                        if !covered {
                            self.publish(&uri, Vec::new());
                        }
                    } else {
                        self.publish(&uri, Vec::new());
                    }
                }
            }
            "workspace/didChangeWatchedFiles" => {
                self.watched_files_changed(&params);
            }
            "workspace/didChangeWorkspaceFolders" => {
                self.workspace_folders_changed(&params);
            }
            "$/cancelRequest" => {
                if let Some(request_id) = params.get("id") {
                    self.cancelled_requests.insert(request_id_key(request_id));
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

impl<R: BufRead + Send + 'static, W: Write> Drop for Server<R, W> {
    fn drop(&mut self) {
        for job in self.jobs.values() {
            job.cancel.store(true, Ordering::SeqCst);
        }
        let _ = self.worker_tx.send(WorkerCmd::Shutdown);
    }
}

/// Outcome of a `textDocument/formatting` request.
enum FormattingOutcome {
    /// `TextEdit[]`: `[]` for an already formatted document or one full-document replacement.
    Edits(Value),
    /// Report `null` and show the short reason through `window/showMessage`.
    Rejected(String),
}

/// UTF-16 end position of `text` (LSP default position encoding): `line` counts `\n` and
/// `character` counts UTF-16 code units of the last line; astral characters count as two.
fn lsp_end_position(text: &str) -> Value {
    let mut line = 0u64;
    let mut character = 0u64;
    for ch in text.chars() {
        if ch == '\n' {
            line += 1;
            character = 0;
        } else {
            character += ch.len_utf16() as u64;
        }
    }
    json!({ "line": line, "character": character })
}

/// Stable key for a JSON-RPC request id (number or string) in the cancelled set.
fn request_id_key(id: &Value) -> String {
    match id {
        Value::String(text) => text.clone(),
        other => other.to_string(),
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
            "player.g" => vec![cand("player.gold", 5, "denars")],
            "" => vec![cand("fn", 14, "makes a command of your own")],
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
        assert!(std_hover.contains("Standard library module"), "{}", by_id[&4]);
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
        let code_action_caps = &by_id[&1]["result"]["capabilities"]["codeActionProvider"];
        assert_eq!(
            code_action_caps["codeActionKinds"],
            json!(["quickfix", "refactor.rewrite", "source.fixAll"])
        );
        assert_eq!(code_action_caps["resolveProvider"], false);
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
            message.contains("a saved game may lose its value"),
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
        assert!(md.contains("**Record:** `party` · `parties`"), "{md}");
        assert!(md.contains("module_parties.py"), "{md}");

        let local = "fn f(a: number) {\n  let local_thing = a\n  return local_thing\n}\n";
        let md = hover_markdown(&dir, "main.uw", local, 2, 12).expect("local hover");
        assert!(md.contains("let local_thing = a"), "{md}");
        assert!(md.contains("Variable, only here (`let`)"), "{md}");
        let md = hover_markdown(&dir, "main.uw", local, 1, 20).expect("parameter hover");
        assert!(md.contains("(parameter) a: number"), "{md}");

        let keyword_text = "let x = 1\nvar y: number = 2\n";
        let md = hover_markdown(&dir, "main.uw", keyword_text, 0, 1).expect("keyword hover");
        assert!(md.contains("A word of UW"), "{md}");
        assert!(md.contains("**Role:** `decl`"), "{md}");
        let md = hover_markdown(&dir, "main.uw", keyword_text, 1, 9).expect("type hover");
        assert!(md.contains("A kind of UW's own"), "{md}");

        // std function through an `as` alias, and a std module card.
        let std_text = "import std.math as m\nlet x = m.clamp(1, 2, 3)\n";
        let md = hover_markdown(&dir, "main.uw", std_text, 1, 12).expect("std fn hover");
        assert!(md.contains("fn math.clamp(x: number, lo: number, hi: number) -> number"), "{md}");
        assert!(md.contains("Standard library · `std.math`"), "{md}");
        let module_text = "let m = std.math\n";
        let md = hover_markdown(&dir, "main.uw", module_text, 0, 12).expect("std module hover");
        assert!(md.contains("Standard library module"), "{md}");
        assert!(md.contains("import std.math"), "{md}");

        // Imported workspace symbol with its leading `//` doc comment and location.
        let main_text = "import features.trading as tr\nfn start(a: number) -> number {\n  let local_thing = a\n  return tr.buy_goods(local_thing)\n}\n";
        let md = hover_markdown(&dir, "main.uw", main_text, 3, 15).expect("imported symbol hover");
        assert!(md.contains("fn buy_goods(q: number) -> number"), "{md}");
        assert!(md.contains("Buys goods from a trader."), "{md}");
        assert!(md.contains("**Kind:** function"), "{md}");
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

    fn fixture_native_docs() -> Arc<native::NativeDocs> {
        let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_refs.json");
        let atlas = uw_atlas::Atlas::from_path(fixture).expect("fixture atlas");
        Arc::new(native::NativeDocs::from_atlas(atlas))
    }

    fn run_script_with_native(script: &[Value]) -> (ExitCode, Vec<Value>) {
        let input = frames(script);
        let mut writer: Vec<u8> = Vec::new();
        let code = {
            let mut server = Server::new(
                Cursor::new(input),
                &mut writer,
                Box::new(canned_provider),
                Box::new(fake_hover),
                Box::new(fake_completion),
            );
            server.native = Some(fixture_native_docs());
            server.run()
        };
        (code, read_frames(&writer))
    }

    #[test]
    fn native_hover_shows_kit_docs_and_view_summary_for_records_ops_and_hooks() {
        let uri = "file:///proj/main.uw";
        let text = concat!(
            "var zzz = 0\n",
            "let s = dialog.start[0]\n",
            "let c = call_script\n",
            "on game.get_troop_wage(t: troop, p) {\n",
            "}\n",
            "let u = qqq\n",
            "override script.game_get_troop_wage(troop, party) -> number {\n",
            "  return 1\n",
            "}\n",
        );
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            // dialog.start[0]: kit header + real `uw view` summary of that dialog line.
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":1,"character":14}}}),
            // operation name: explain card + op kit docs (parameters).
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":2,"character":11}}}),
            // hook reference: hook docs (kit hook comment / anlam hook notes).
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":3,"character":12}}}),
            // An unknown word has no Native card.
            json!({"jsonrpc":"2.0","id":5,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":5,"character":9}}}),
            // 6: hook parameter on `on game.<hook>(t: troop, p)`: kit docs for param1 (named `t`).
            json!({"jsonrpc":"2.0","id":6,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":3,"character":24}}}),
            // 7: hook parameter `troop` in the `override script.<hook>(troop, party)` header
            // (the word is also a type keyword; the Native parameter card must win).
            json!({"jsonrpc":"2.0","id":7,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri},"position":{"line":6,"character":39}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script_with_native(&script);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        let dialog = by_id[&2]["result"]["contents"]["value"].as_str().unwrap_or("");
        assert!(dialog.contains("uw view dialog.start[0]"), "{dialog}");
        assert!(dialog.contains("Hello"), "view summary body: {dialog}");
        assert!(dialog.contains("```uw"), "fenced view output: {dialog}");

        let op = by_id[&3]["result"]["contents"]["value"].as_str().unwrap_or("");
        assert!(op.contains("call_script"), "{op}");
        assert!(op.contains("script_id") || op.contains("Takes"), "kit params: {op}");
        assert!(op.contains("```uw"), "{op}");

        let hook = by_id[&4]["result"]["contents"]["value"].as_str().unwrap_or("");
        assert!(hook.contains("game_get_troop_wage") || hook.contains("game.get_troop_wage"), "{hook}");
        assert!(hook.contains("The game gives it") || hook.contains("What the game's files say"), "{hook}");

        assert!(by_id[&5]["result"].is_null(), "local variable has no Native hover: {}", by_id[&5]);
        let on_param = by_id[&6]["result"]["contents"]["value"].as_str().unwrap_or("");
        assert!(on_param.contains("value of the event"), "hook param card: {on_param}");
        assert!(on_param.contains("param1"), "hook param index: {on_param}");
        let override_param = by_id[&7]["result"]["contents"]["value"].as_str().unwrap_or("");
        assert!(override_param.contains("value of the event"), "override header param card: {override_param}");
        assert!(override_param.contains("param1") || override_param.contains("asker"), "{override_param}");
    }

    #[test]
    fn native_override_code_actions_offer_valid_edits_and_respect_context() {
        let uri = "file:///proj/main.uw";
        let text = concat!(
            "var value = party.town_6\n",
            "// party.town_6 in a comment\n",
            "let label = \"party.town_6\"\n",
            "var doubled = menu.camp\n",
        );
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"text":text}}}),
            // 2: party.town_6 -> record override action.
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":14},"end":{"line":0,"character":14}},
                "context":{"diagnostics":[]}}}),
            // 3: comment line -> no native action.
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":1,"character":5},"end":{"line":1,"character":5}},
                "context":{"diagnostics":[]}}}),
            // 4: string literal -> no native action.
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":2,"character":18},"end":{"line":2,"character":18}},
                "context":{"diagnostics":[]}}}),
            // 5: multiple matches (`camp` and `Camp` in the fixture atlas): one action per occurrence.
            json!({"jsonrpc":"2.0","id":5,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":3,"character":15},"end":{"line":3,"character":15}},
                "context":{"diagnostics":[]}}}),
            // 6: context.only quickfix filters the refactor action out.
            json!({"jsonrpc":"2.0","id":6,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":14},"end":{"line":0,"character":14}},
                "context":{"diagnostics":[],"only":["quickfix"]}}}),
            // 7: context.only refactor (prefix kind) keeps it.
            json!({"jsonrpc":"2.0","id":7,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":14},"end":{"line":0,"character":14}},
                "context":{"diagnostics":[],"only":["refactor"]}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script_with_native(&script);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        let actions = by_id[&2]["result"].as_array().expect("actions");
        let party = actions
            .iter()
            .find(|a| a["title"].as_str().is_some_and(|t| t.contains("party.town_6")))
            .unwrap_or_else(|| panic!("party override action missing: {actions:?}"));
        assert_eq!(party["kind"], "refactor.rewrite");
        let edit = &party["edit"]["changes"][uri][0];
        assert_eq!(edit["range"]["start"], json!({"line":4,"character":0}));
        let new_text = edit["newText"].as_str().unwrap();
        assert!(new_text.contains("override party.town_6 {"), "{new_text}");
        assert!(new_text.ends_with('\n'), "{new_text}");
        let applied = splice_range(text, &edit["range"], new_text);
        assert!(applied.contains("override party.town_6 {"), "{applied}");

        assert!(by_id[&3]["result"].as_array().expect("comment actions").is_empty());
        assert!(by_id[&4]["result"].as_array().expect("string actions").is_empty());

        let matches = by_id[&5]["result"].as_array().expect("menu actions");
        assert_eq!(matches.len(), 2, "one action per duplicate menu entry: {matches:?}");
        let new_texts: Vec<&str> = matches.iter().filter_map(|a| a["edit"]["changes"][uri][0]["newText"].as_str()).collect();
        assert!(new_texts.iter().any(|t| t.contains("override menu.camp#1")), "{new_texts:?}");
        assert!(new_texts.iter().any(|t| t.contains("override menu.Camp#2")), "{new_texts:?}");

        assert!(by_id[&6]["result"].as_array().expect("only quickfix").is_empty());
        assert_eq!(by_id[&7]["result"].as_array().expect("only refactor").len(), 1);
    }

    #[test]
    fn native_override_action_is_not_offered_when_already_overridden_or_in_like_context() {
        let uri = "file:///proj/main.uw";
        let text = concat!(
            "override script.game_start {\n",
            "  native()\n",
            "}\n",
            "new party.harbor like town_6\n",
            "var x = script.game_start\n",
        );
        let dir = temp_project("native_existing", &[("main.uw", text)]);
        let main_uri = path_to_uri(&dir.join("main.uw"));
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":main_uri,"text":text}}}),
            // 2: script.game_start is already overridden in this buffer.
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":main_uri},
                "range":{"start":{"line":4,"character":16},"end":{"line":4,"character":16}},
                "context":{"diagnostics":[]}}}),
            // 3: bare `town_6` after `like` resolves to party.town_6.
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":main_uri},
                "range":{"start":{"line":3,"character":26},"end":{"line":3,"character":26}},
                "context":{"diagnostics":[]}}}),
            // 4: a bare word outside `like`/`before` is not treated as a Native name.
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/codeAction","params":{
                "textDocument":{"uri":main_uri},
                "range":{"start":{"line":0,"character":10},"end":{"line":0,"character":10}},
                "context":{"diagnostics":[]}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script_with_native(&script);
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        let _ = uri;
        let existing_actions = by_id[&2]["result"].as_array().expect("actions");
        assert!(
            existing_actions.iter().all(|a| a["kind"] != "refactor.rewrite"),
            "already overridden: {existing_actions:?}"
        );
        let like_actions = by_id[&3]["result"].as_array().expect("like actions");
        assert!(
            like_actions.iter().any(|a| a["title"].as_str().is_some_and(|t| t.contains("party.town_6"))),
            "like context action missing: {like_actions:?}"
        );
        let keyword_actions = by_id[&4]["result"].as_array().expect("keyword actions");
        assert!(
            keyword_actions.iter().all(|a| a["kind"] != "refactor.rewrite"),
            "override keyword is not a Native name: {keyword_actions:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn test_diag(code: &str, message: &str) -> Diag {
        Diag {
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 2,
            severity: 1,
            code: code.to_owned(),
            message: message.to_owned(),
        }
    }

    fn run_script_ws(
        script: &[Value],
        provider: Provider,
        workspace_provider: WorkspaceProvider,
    ) -> (ExitCode, Vec<Value>) {
        let input = frames(script);
        let mut writer: Vec<u8> = Vec::new();
        let code = {
            let mut server = Server::new_with_workspace(
                Cursor::new(input),
                &mut writer,
                Arc::new(provider),
                workspace_provider,
                Box::new(fake_hover),
                Box::new(fake_completion),
            );
            server.run()
        };
        (code, read_frames(&writer))
    }

    fn broken_workspace_provider() -> WorkspaceProvider {
        Arc::new(|folder: &Path, _cancel: &AtomicBool| {
            workspace::workspace_uw_files(folder)
                .into_iter()
                .map(|file| {
                    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned();
                    let diags = if matches!(name.as_str(), "bad.uw" | "other.uw") {
                        vec![test_diag("E0001", &format!("broken {name}"))]
                    } else {
                        Vec::new()
                    };
                    (file, diags)
                })
                .collect()
        })
    }

    fn last_publish<'a>(out: &'a [Value], uri: &str) -> Option<&'a Value> {
        out.iter().rev().find(|message| {
            message["method"] == "textDocument/publishDiagnostics"
                && message["params"]["uri"] == uri
        })
    }

    #[test]
    fn workspace_diagnostics_cover_closed_files_and_follow_project_rules() {
        let dir = temp_project(
            "ws_closed",
            &[
                ("main.uw", "on game.start {}\n"),
                ("features/bad.uw", "fn bad() {}\n"),
                ("features/good.uw", "var g = 0\n"),
                ("nested/main.uw", "on game.start {}\n"),
                ("nested/bad.uw", "fn nested_bad() {}\n"),
                (".hidden/bad.uw", "fn hidden_bad() {}\n"),
            ],
        );
        let main_uri = path_to_uri(&dir.join("main.uw"));
        let bad_uri = path_to_uri(&dir.join("features").join("bad.uw"));
        let good_uri = path_to_uri(&dir.join("features").join("good.uw"));
        let nested_uri = path_to_uri(&dir.join("nested").join("bad.uw"));
        let hidden_uri = path_to_uri(&dir.join(".hidden").join("bad.uw"));
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":path_to_uri(&dir)}}),
            json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script_ws(&script, Box::new(|_, _| Vec::new()), broken_workspace_provider());
        assert_eq!(code, ExitCode::SUCCESS);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        assert_eq!(by_id[&1]["result"]["capabilities"]["workspace"]["workspaceFolders"]["supported"], true);
        let bad = last_publish(&out, &bad_uri).expect("closed bad file diagnostics published");
        let bad_diags = bad["params"]["diagnostics"].as_array().expect("diagnostics");
        assert_eq!(bad_diags.len(), 1, "{bad}");
        assert_eq!(bad_diags[0]["message"], "broken bad.uw");
        assert!(bad["params"].get("version").is_none(), "non-open file has no version: {bad}");
        let main = last_publish(&out, &main_uri).expect("closed entry published");
        assert!(main["params"]["diagnostics"].as_array().expect("diagnostics").is_empty());
        let good = last_publish(&out, &good_uri).expect("closed clean file published");
        assert!(good["params"]["diagnostics"].as_array().expect("diagnostics").is_empty());
        assert!(last_publish(&out, &nested_uri).is_none(), "nested project skipped: {out:?}");
        assert!(last_publish(&out, &hidden_uri).is_none(), "hidden folder skipped: {out:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parent_workspace_root_discovers_projects_and_honours_uw_toml_entry() {
        let root = temp_project(
            "ws_parent",
            &[
                ("mod_a/main.uw", "on game.start {}\n"),
                ("mod_a/features/bad.uw", "fn bad() {}\n"),
                ("mod_a/inner/main.uw", "on game.start {}\n"),
                ("mod_a/inner/bad.uw", "fn inner_bad() {}\n"),
                ("mod_b/uw.toml", "entry = \"src/giris.uw\"\n"),
                ("mod_b/src/giris.uw", "on game.start {}\n"),
                ("mod_b/src/other.uw", "fn other() {}\n"),
            ],
        );
        let found: Vec<PathBuf> = workspace::discover_projects(&root);
        assert_eq!(found.len(), 2, "{found:?}");
        let bad_uri = path_to_uri(&root.join("mod_a").join("features").join("bad.uw"));
        let other_uri = path_to_uri(&root.join("mod_b").join("src").join("other.uw"));
        let entry_b_uri = path_to_uri(&root.join("mod_b").join("src").join("giris.uw"));
        let inner_uri = path_to_uri(&root.join("mod_a").join("inner").join("bad.uw"));
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":path_to_uri(&root)}}),
            json!({"jsonrpc":"2.0","id":2,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script_ws(&script, Box::new(|_, _| Vec::new()), broken_workspace_provider());
        assert_eq!(code, ExitCode::SUCCESS);
        let bad = last_publish(&out, &bad_uri).expect("mod_a bad file");
        assert_eq!(bad["params"]["diagnostics"].as_array().expect("diags").len(), 1);
        let other = last_publish(&out, &other_uri).expect("mod_b non-entry file");
        assert_eq!(other["params"]["diagnostics"].as_array().expect("diags").len(), 1);
        let entry_b = last_publish(&out, &entry_b_uri).expect("uw.toml entry published");
        assert!(entry_b["params"]["diagnostics"].as_array().expect("diags").is_empty());
        assert!(last_publish(&out, &inner_uri).is_none(), "nested project skipped: {out:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn open_change_save_close_keep_versions_and_workspace_consistency() {
        let dir = temp_project(
            "ws_versions",
            &[("main.uw", "on game.start {}\n"), ("features/bad.uw", "fn bad() {}\n")],
        );
        let main_uri = path_to_uri(&dir.join("main.uw"));
        let other_uri = path_to_uri(&dir.join("features").join("other.uw"));
        let workspace_provider: WorkspaceProvider = Arc::new(|folder: &Path, _cancel: &AtomicBool| {
            workspace::workspace_uw_files(folder)
                .into_iter()
                .map(|file| {
                    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned();
                    let diags = if name == "main.uw" {
                        vec![test_diag("E1001", "ws-main")]
                    } else if name == "bad.uw" {
                        vec![test_diag("E1002", "ws-bad")]
                    } else {
                        Vec::new()
                    };
                    (file, diags)
                })
                .collect()
        });
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":path_to_uri(&dir)}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":main_uri,"version":1,"text":"on game.start {}\n"}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                "textDocument":{"uri":main_uri,"version":2},
                "contentChanges":[{"text":"fn broken( {\n"}]}}),
            // A change for an unopened document is ignored.
            json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                "textDocument":{"uri":other_uri,"version":9},
                "contentChanges":[{"text":"fn broken( {\n"}]}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didSave","params":{
                "textDocument":{"uri":main_uri}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{
                "textDocument":{"uri":main_uri}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script_ws(&script, Box::new(|_, _| Vec::new()), workspace_provider);
        assert_eq!(code, ExitCode::SUCCESS);
        let publishes: Vec<&Value> = out
            .iter()
            .filter(|m| m["method"] == "textDocument/publishDiagnostics" && m["params"]["uri"] == main_uri)
            .collect();
        assert_eq!(publishes.len(), 5, "{publishes:?}");
        // init (not open: no version), open v1, change v2 (parse errors), save v2 (workspace), close (no version).
        assert!(publishes[0]["params"].get("version").is_none(), "{}", publishes[0]);
        assert_eq!(publishes[0]["params"]["diagnostics"][0]["message"], "ws-main");
        assert_eq!(publishes[1]["params"]["version"], 1, "{}", publishes[1]);
        assert_eq!(publishes[2]["params"]["version"], 2, "{}", publishes[2]);
        assert_ne!(publishes[2]["params"]["diagnostics"][0]["message"], "ws-main", "parse diag from buffer");
        assert_eq!(publishes[3]["params"]["version"], 2, "{}", publishes[3]);
        assert_eq!(publishes[3]["params"]["diagnostics"][0]["message"], "ws-main");
        assert!(publishes[4]["params"].get("version").is_none(), "closed: {}", publishes[4]);
        assert_eq!(publishes[4]["params"]["diagnostics"][0]["message"], "ws-main", "workspace diag survives close");
        assert!(last_publish(&out, &other_uri).is_none(), "unopened change ignored: {out:?}");
        let bad_uri = path_to_uri(&dir.join("features").join("bad.uw"));
        let bad = last_publish(&out, &bad_uri).expect("bad file stays published");
        assert_eq!(bad["params"]["diagnostics"][0]["message"], "ws-bad");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn did_close_outside_a_project_clears_diagnostics() {
        let uri = "file:///proj/features/x.uw";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":uri,"version":4,"text":"fn ok() {}\n"}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{
                "textDocument":{"uri":uri}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let publishes: Vec<&Value> = out
            .iter()
            .filter(|m| m["method"] == "textDocument/publishDiagnostics")
            .collect();
        assert_eq!(publishes.len(), 2, "{publishes:?}");
        assert_eq!(publishes[0]["params"]["version"], 4);
        assert_eq!(publishes[0]["params"]["diagnostics"][0]["message"], "boom");
        assert!(publishes[1]["params"]["diagnostics"].as_array().expect("diags").is_empty());
        assert!(publishes[1]["params"].get("version").is_none());
    }

    #[test]
    fn watched_files_refresh_created_changed_and_deleted_files() {
        let dir = temp_project(
            "ws_watch",
            &[("main.uw", "on game.start {}\n"), ("features/bad.uw", "BROKEN\n")],
        );
        let workspace_provider: WorkspaceProvider = Arc::new(|folder: &Path, _cancel: &AtomicBool| {
            workspace::workspace_uw_files(folder)
                .into_iter()
                .map(|file| {
                    let content = std::fs::read_to_string(&file).unwrap_or_default();
                    let diags = if content.contains("BROKEN") {
                        vec![test_diag("E0001", &format!("broken {}", file.file_name().unwrap().to_string_lossy()))]
                    } else {
                        Vec::new()
                    };
                    (file, diags)
                })
                .collect()
        });
        let mut server = Server::new_with_workspace(
            Cursor::new(Vec::<u8>::new()),
            Vec::<u8>::new(),
            Arc::new(Box::new(|_: &Path, _: Option<&str>| Vec::new()) as Provider),
            workspace_provider,
            Box::new(fake_hover),
            Box::new(fake_completion),
        );
        let rx = server.event_rx.take().expect("event receiver");
        let mut deferred = VecDeque::new();
        server.handle(
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":path_to_uri(&dir)}}),
            &rx,
            &mut deferred,
        );
        let bad_path = dir.join("features").join("bad.uw");
        let bad_uri = path_to_uri(&bad_path);
        let main_uri = path_to_uri(&dir.join("main.uw"));
        let out = read_frames(&server.writer);
        assert_eq!(last_publish(&out, &bad_uri).unwrap()["params"]["diagnostics"].as_array().unwrap().len(), 1);

        // Created: a new broken file appears on disk.
        let new_path = dir.join("features").join("new.uw");
        std::fs::write(&new_path, "BROKEN\n").unwrap();
        let new_uri = path_to_uri(&new_path);
        server.handle(
            &json!({"jsonrpc":"2.0","method":"workspace/didChangeWatchedFiles","params":{
                "changes":[{"uri":new_uri,"type":1}]}}),
            &rx,
            &mut deferred,
        );
        server.flush_workspace(&rx, &mut deferred);
        let out = read_frames(&server.writer);
        let created = last_publish(&out, &new_uri).expect("created file published");
        assert_eq!(created["params"]["diagnostics"][0]["message"], "broken new.uw", "{created}");

        // Changed: fixing the file clears its diagnostics after the debounced refresh.
        std::fs::write(&new_path, "fixed\n").unwrap();
        server.handle(
            &json!({"jsonrpc":"2.0","method":"workspace/didChangeWatchedFiles","params":{
                "changes":[{"uri":new_uri,"type":2}]}}),
            &rx,
            &mut deferred,
        );
        server.flush_workspace(&rx, &mut deferred);
        let out = read_frames(&server.writer);
        let changed = last_publish(&out, &new_uri).expect("changed file published");
        assert!(changed["params"]["diagnostics"].as_array().unwrap().is_empty(), "{changed}");

        // Deleted: diagnostics clear immediately and stay clear after the refresh.
        std::fs::remove_file(&bad_path).unwrap();
        server.handle(
            &json!({"jsonrpc":"2.0","method":"workspace/didChangeWatchedFiles","params":{
                "changes":[{"uri":bad_uri,"type":3}]}}),
            &rx,
            &mut deferred,
        );
        let out = read_frames(&server.writer);
        let deleted = last_publish(&out, &bad_uri).expect("deleted file cleared");
        assert!(deleted["params"]["diagnostics"].as_array().unwrap().is_empty(), "{deleted}");
        server.flush_workspace(&rx, &mut deferred);
        let out = read_frames(&server.writer);
        let deleted_after = last_publish(&out, &bad_uri).expect("deleted stays cleared");
        assert!(deleted_after["params"]["diagnostics"].as_array().unwrap().is_empty());
        let main = last_publish(&out, &main_uri).expect("entry still published");
        assert!(main["params"]["diagnostics"].as_array().unwrap().is_empty());
        // Ignored extensions do not schedule workspace work.
        server.handle(
            &json!({"jsonrpc":"2.0","method":"workspace/didChangeWatchedFiles","params":{
                "changes":[{"uri":path_to_uri(&dir.join("notes.txt")),"type":1}]}}),
            &rx,
            &mut deferred,
        );
        assert!(server.jobs.is_empty(), "unrelated watcher event ignored");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dynamic_watched_file_registration_follows_client_capability() {
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}}}),
            json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let register = out
            .iter()
            .find(|m| m["method"] == "client/registerCapability")
            .unwrap_or_else(|| panic!("registerCapability request missing: {out:?}"));
        assert_eq!(register["id"], "uw-watch-1");
        let registration = &register["params"]["registrations"][0];
        assert_eq!(registration["method"], "workspace/didChangeWatchedFiles");
        let watchers = registration["registerOptions"]["watchers"].as_array().expect("watchers");
        let patterns: Vec<&str> = watchers.iter().filter_map(|w| w["globPattern"].as_str()).collect();
        assert!(patterns.contains(&"**/*.uw"), "{patterns:?}");
        assert!(patterns.contains(&"**/uw.toml"), "{patterns:?}");

        let script_static = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{}}}),
            json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script_static, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(out.iter().all(|m| m["method"] != "client/registerCapability"), "{out:?}");
    }

    #[test]
    fn malformed_frames_and_cancelled_requests_are_tolerated() {
        let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}});
        let cancel = json!({"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":7}});
        let hover = json!({"jsonrpc":"2.0","id":7,"method":"textDocument/hover","params":{}});
        let shutdown = json!({"jsonrpc":"2.0","id":2,"method":"shutdown"});
        let exit = json!({"jsonrpc":"2.0","method":"exit"});
        let mut input = frame(&init);
        let bad_body = b"{not json";
        input.extend_from_slice(
            format!(
                "Content-Length: {}\r\nContent-Type: application/vscode-jsonrpc; charset=utf-8\r\n\r\n",
                bad_body.len()
            )
            .as_bytes(),
        );
        input.extend_from_slice(bad_body);
        input.extend(frame(&cancel));
        input.extend(frame(&hover));
        input.extend(frame(&shutdown));
        input.extend(frame(&exit));
        let mut writer: Vec<u8> = Vec::new();
        let code = {
            let mut server = Server::new(
                Cursor::new(input),
                &mut writer,
                Box::new(canned_provider),
                Box::new(fake_hover),
                Box::new(fake_completion),
            );
            server.run()
        };
        assert_eq!(code, ExitCode::SUCCESS);
        let out = read_frames(&writer);
        let by_id: BTreeMap<i64, &Value> = out
            .iter()
            .filter_map(|m| m.get("id").and_then(Value::as_i64).map(|id| (id, m)))
            .collect();
        assert_eq!(by_id[&1]["result"]["capabilities"]["hoverProvider"], true);
        assert_eq!(by_id[&7]["error"]["code"], -32800, "cancelled request: {}", by_id[&7]);
        assert!(by_id[&2]["result"].is_null());
    }

    #[test]
    fn workspace_check_is_cached_until_content_changes_and_changes_debounce() {
        let dir = temp_project(
            "ws_cache",
            &[("main.uw", "var a = 0\n"), ("features/other.uw", "var b = 0\n")],
        );
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let calls_for_provider = calls.clone();
        let workspace_provider: WorkspaceProvider = Arc::new(move |folder: &Path, _cancel: &AtomicBool| {
            calls_for_provider.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            workspace::workspace_uw_files(folder)
                .into_iter()
                .map(|file| {
                    let diags = if file.file_name().and_then(|n| n.to_str()) == Some("other.uw") {
                        vec![test_diag("E0001", "other")]
                    } else {
                        Vec::new()
                    };
                    (file, diags)
                })
                .collect()
        });
        let mut server = Server::new_with_workspace(
            Cursor::new(Vec::<u8>::new()),
            Vec::<u8>::new(),
            Arc::new(Box::new(|_: &Path, _: Option<&str>| Vec::new()) as Provider),
            workspace_provider,
            Box::new(fake_hover),
            Box::new(fake_completion),
        );
        let rx = server.event_rx.take().expect("event receiver");
        let mut deferred = VecDeque::new();
        let main_uri = path_to_uri(&dir.join("main.uw"));
        server.handle(
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":path_to_uri(&dir)}}),
            &rx,
            &mut deferred,
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        server.handle(
            &json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":main_uri,"version":1,"text":"var a = 0\n"}}}),
            &rx,
            &mut deferred,
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1, "unchanged project uses cache");

        // Two quick edits coalesce into one debounced check; the superseded job is cancelled.
        server.handle(
            &json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                "textDocument":{"uri":main_uri,"version":2},
                "contentChanges":[{"text":"var a = 1\n"}]}}),
            &rx,
            &mut deferred,
        );
        let first = server.jobs.values().next().expect("scheduled job").cancel.clone();
        server.handle(
            &json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                "textDocument":{"uri":main_uri,"version":3},
                "contentChanges":[{"text":"var a = 2\n"}]}}),
            &rx,
            &mut deferred,
        );
        assert_eq!(server.jobs.len(), 1, "one pending job per folder");
        assert_eq!(server.outstanding.len(), 1, "only the newest generation awaited");
        assert!(first.load(Ordering::SeqCst), "previous debounce job cancelled");
        server.flush_workspace(&rx, &mut deferred);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2, "debounced edits ran one check");
        let out = read_frames(&server.writer);
        let other_uri = path_to_uri(&dir.join("features").join("other.uw"));
        let other = last_publish(&out, &other_uri).expect("other file refreshed");
        assert_eq!(other["params"]["diagnostics"][0]["message"], "other");
        let main = last_publish(&out, &main_uri).expect("open doc keeps buffer diag");
        assert_eq!(main["params"]["version"], 3, "dirty buffer publish keeps latest version");

        // Saving changed disk content invalidates the cache and runs the checker again.
        std::fs::write(dir.join("main.uw"), "var a = 3\n").unwrap();
        server.handle(
            &json!({"jsonrpc":"2.0","method":"textDocument/didSave","params":{
                "textDocument":{"uri":main_uri}}}),
            &rx,
            &mut deferred,
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3, "changed content rechecked");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn workspace_folder_changes_add_and_remove_diagnostics() {
        let root = temp_project(
            "ws_folders",
            &[("mod/main.uw", "on game.start {}\n"), ("mod/features/bad.uw", "fn bad() {}\n")],
        );
        let mod_dir = root.join("mod");
        let bad_uri = path_to_uri(&mod_dir.join("features").join("bad.uw"));
        let workspace_provider: WorkspaceProvider = Arc::new(|folder: &Path, _cancel: &AtomicBool| {
            workspace::workspace_uw_files(folder)
                .into_iter()
                .map(|file| {
                    let diags = if file.file_name().and_then(|n| n.to_str()) == Some("bad.uw") {
                        vec![test_diag("E0001", "bad")]
                    } else {
                        Vec::new()
                    };
                    (file, diags)
                })
                .collect()
        });
        let mut server = Server::new_with_workspace(
            Cursor::new(Vec::<u8>::new()),
            Vec::<u8>::new(),
            Arc::new(Box::new(|_: &Path, _: Option<&str>| Vec::new()) as Provider),
            workspace_provider,
            Box::new(fake_hover),
            Box::new(fake_completion),
        );
        let rx = server.event_rx.take().expect("event receiver");
        let mut deferred = VecDeque::new();
        server.handle(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}), &rx, &mut deferred);
        server.handle(
            &json!({"jsonrpc":"2.0","method":"workspace/didChangeWorkspaceFolders","params":{
                "event":{"added":[{"uri":path_to_uri(&mod_dir),"name":"mod"}],"removed":[]}}}),
            &rx,
            &mut deferred,
        );
        let out = read_frames(&server.writer);
        let added = last_publish(&out, &bad_uri).expect("added folder diagnostics");
        assert_eq!(added["params"]["diagnostics"][0]["message"], "bad");
        server.handle(
            &json!({"jsonrpc":"2.0","method":"workspace/didChangeWorkspaceFolders","params":{
                "event":{"added":[],"removed":[{"uri":path_to_uri(&mod_dir),"name":"mod"}]}}}),
            &rx,
            &mut deferred,
        );
        let out = read_frames(&server.writer);
        let removed = last_publish(&out, &bad_uri).expect("removed folder cleared");
        assert!(removed["params"]["diagnostics"].as_array().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn by_id(out: &[Value]) -> BTreeMap<i64, &Value> {
        out.iter()
            .filter_map(|message| message.get("id").and_then(Value::as_i64).map(|id| (id, message)))
            .collect()
    }

    #[test]
    fn inlay_hints_protocol_capability_range_and_kinds() {
        let uri = "file:///proj/main.uw";
        let text = "let half = 0.5\nfn f() {\n  game.rest(8)\n}\n";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":uri,"version":1,"text":text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":4,"character":0}}}}),
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":2,"character":0},"end":{"line":2,"character":40}}}}),
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let replies = by_id(&out);
        let caps = &replies[&1]["result"]["capabilities"];
        assert_eq!(caps["inlayHintProvider"]["resolveProvider"], false, "{caps}");
        let all = replies[&2]["result"].as_array().expect("inlay hints array");
        assert_eq!(all.len(), 2, "{all:?}");
        let type_hint = all.iter().find(|hint| hint["kind"] == 1).expect("type hint");
        assert_eq!(type_hint["label"], ": number ×1000");
        assert_eq!(type_hint["position"], json!({"line":0,"character":8}));
        let param_hint = all.iter().find(|hint| hint["kind"] == 2).expect("parameter hint");
        assert_eq!(param_hint["label"], "rest_period (hours):");
        assert_eq!(param_hint["position"], json!({"line":2,"character":12}));
        assert_eq!(param_hint["paddingRight"], true);
        for hint in all {
            assert!(hint.get("data").is_none(), "no resolve data: {hint}");
            assert!(hint.get("label").and_then(Value::as_str).is_some(), "{hint}");
        }
        let only_line_two = replies[&3]["result"].as_array().expect("filtered array");
        assert_eq!(only_line_two.len(), 1, "{only_line_two:?}");
        assert_eq!(only_line_two[0]["position"]["line"], 2);
        assert!(replies[&4]["result"].as_array().expect("empty array").is_empty());
    }

    #[test]
    fn inlay_hints_follow_did_change_and_the_current_version() {
        let uri = "file:///proj/main.uw";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":uri,"version":1,"text":"let x = 0.5\n"}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":1,"character":0}}}}),
            // Incremental range edit: `0.5` -> `"hi"` with a new version.
            json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                "textDocument":{"uri":uri,"version":2},
                "contentChanges":[{"range":{"start":{"line":0,"character":8},"end":{"line":0,"character":11}},"text":"\"hi\""}]}}),
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":1,"character":0}}}}),
            // Full replacement with a version.
            json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                "textDocument":{"uri":uri,"version":3},
                "contentChanges":[{"text":"let other = true\n"}]}}),
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":1,"character":0}}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":uri}}}),
            json!({"jsonrpc":"2.0","id":5,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":1,"character":0}}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let replies = by_id(&out);
        let first = replies[&2]["result"].as_array().expect("initial hints");
        assert_eq!(first.len(), 1, "{first:?}");
        assert_eq!(first[0]["label"], ": number ×1000");
        let edited = replies[&3]["result"].as_array().expect("edited hints");
        assert_eq!(edited.len(), 1, "{edited:?}");
        assert_eq!(edited[0]["label"], ": text");
        assert_eq!(edited[0]["position"], json!({"line":0,"character":5}));
        let replaced = replies[&4]["result"].as_array().expect("replaced hints");
        assert_eq!(replaced.len(), 1, "{replaced:?}");
        assert_eq!(replaced[0]["label"], ": bool");
        assert_eq!(replaced[0]["position"], json!({"line":0,"character":9}));
        assert!(
            replies[&5]["result"].as_array().expect("closed doc hints").is_empty(),
            "a closed unsaved document has no open buffer to hint"
        );
    }

    #[test]
    fn inlay_config_toggles_and_requests_refresh_when_supported() {
        let uri = "file:///proj/main.uw";
        let text = "let value = 0.5\nfn f() {\n  game.rest(8)\n}\n";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "initializationOptions":{"inlayHints":false},
                "capabilities":{"workspace":{"inlayHint":{"refreshSupport":true}}}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":uri,"version":1,"text":text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":9,"character":0}}}}),
            json!({"jsonrpc":"2.0","method":"workspace/didChangeConfiguration","params":{
                "settings":{"uw":{"inlayHints":{"enabled":true}}}}}),
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":9,"character":0}}}}),
            json!({"jsonrpc":"2.0","method":"workspace/didChangeConfiguration","params":{
                "settings":{"inlayHints":{"types":false}}}}),
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":9,"character":0}}}}),
            json!({"jsonrpc":"2.0","method":"workspace/didChangeConfiguration","params":{
                "settings":{"inlayHints":false}}}),
            json!({"jsonrpc":"2.0","id":5,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":9,"character":0}}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let replies = by_id(&out);
        assert!(replies[&1]["result"]["capabilities"]["inlayHintProvider"].is_object());
        assert!(replies[&2]["result"].as_array().expect("disabled hints").is_empty());
        let enabled = replies[&3]["result"].as_array().expect("enabled hints");
        assert_eq!(enabled.len(), 2, "{enabled:?}");
        assert!(enabled.iter().any(|hint| hint["label"] == ": number ×1000"));
        assert!(enabled.iter().any(|hint| hint["label"] == "rest_period (hours):"));
        let params_only = replies[&4]["result"].as_array().expect("types off hints");
        assert_eq!(params_only.len(), 1, "{params_only:?}");
        assert_eq!(params_only[0]["kind"], 2);
        assert_eq!(params_only[0]["label"], "rest_period (hours):");
        assert!(replies[&5]["result"].as_array().expect("disabled again").is_empty());
        let refreshes: Vec<&Value> = out
            .iter()
            .filter(|message| message["method"] == "workspace/inlayHint/refresh")
            .collect();
        assert_eq!(refreshes.len(), 3, "one refresh request per accepted config change: {refreshes:?}");
        for refresh in refreshes {
            assert!(refresh["id"].is_string(), "{refresh}");
            assert!(refresh.get("params").is_some_and(Value::is_null), "{refresh}");
            assert!(refresh.get("result").is_none(), "server->client request, not a response: {refresh}");
        }

        // Without `workspace.inlayHint.refreshSupport` no server->client refresh is sent.
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(out.iter().all(|message| message["method"] != "workspace/inlayHint/refresh"));
    }

    #[test]
    fn inlay_hints_stay_inside_the_open_document() {
        let a_uri = "file:///proj/main.uw";
        let b_uri = "file:///proj/features/other.uw";
        let a_text = "let x = 0.5\nfn f() {\n  game.rest(8)\n}\n";
        let b_text = "let secret = \"other file\"\n";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":a_uri,"version":1,"text":a_text}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":b_uri,"version":1,"text":b_text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":a_uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":999,"character":999}}}}),
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":"file:///proj/missing.uw"},
                "range":{"start":{"line":0,"character":0},"end":{"line":9,"character":0}}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let replies = by_id(&out);
        let hints = replies[&2]["result"].as_array().expect("hints for open doc");
        assert_eq!(hints.len(), 2, "{hints:?}");
        let line_lengths: Vec<usize> = a_text.split('\n').map(|line| line.chars().count()).collect();
        for hint in hints {
            let line = hint["position"]["line"].as_u64().unwrap() as usize;
            let character = hint["position"]["character"].as_u64().unwrap() as usize;
            assert!(line < line_lengths.len(), "{hint}");
            assert!(character <= line_lengths[line], "{hint}");
            let label = hint["label"].as_str().unwrap_or("");
            assert!(!label.contains("other file") && label != ": text", "{hint}");
        }
        assert!(replies[&3]["result"].as_array().expect("missing doc hints").is_empty());

        // Initialization options accept the nested `uw.inlayHints` shape too.
        let init_script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "initializationOptions":{"inlayHints":{"enabled":true,"types":false,"units":false}}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":a_uri,"version":1,"text":a_text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":a_uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":4,"character":0}}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&init_script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let replies = by_id(&out);
        let hints = replies[&2]["result"].as_array().expect("configured hints");
        assert_eq!(hints.len(), 1, "{hints:?}");
        assert_eq!(hints[0]["label"], "rest_period:");
    }

    #[test]
    fn workspace_configuration_pull_handles_response_error_and_repull() {
        let uri = "file:///proj/main.uw";
        let text = "let value = 0.5\nfn f() {\n  game.rest(8)\n}\n";
        let full_range = json!({"start":{"line":0,"character":0},"end":{"line":4,"character":0}});
        let inlay = |id: i64| {
            json!({"jsonrpc":"2.0","id":id,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},"range":full_range}})
        };
        let config_response = |id: &str, result: Value| {
            json!({"jsonrpc":"2.0","id":id,"result":result})
        };
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "capabilities":{"workspace":{"configuration":true}}}}),
            json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
            config_response("uw-config-1", json!([{"inlayHints":{"enabled":false}}])),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":uri,"version":1,"text":text}}}),
            inlay(2),
            json!({"jsonrpc":"2.0","method":"workspace/didChangeConfiguration","params":{"settings":null}}),
            config_response("uw-config-2", json!([{"inlayHints":{"enabled":true,"types":false}}])),
            inlay(3),
            json!({"jsonrpc":"2.0","method":"workspace/didChangeConfiguration","params":{"settings":null}}),
            json!({"jsonrpc":"2.0","id":"uw-config-3","error":{"code":-32603,"message":"pull failed"}}),
            inlay(4),
            json!({"jsonrpc":"2.0","method":"workspace/didChangeConfiguration","params":{"settings":null}}),
            config_response("uw-config-4", Value::Null),
            inlay(5),
            json!({"jsonrpc":"2.0","method":"workspace/didChangeConfiguration","params":{
                "settings":{"inlayHints":{"types":false}}}}),
            json!({"jsonrpc":"2.0","id":"uw-config-5","error":{"code":-32601,"message":"unsupported"}}),
            inlay(6),
            json!({"jsonrpc":"2.0","method":"workspace/didChangeConfiguration","params":{"settings":null}}),
            config_response("uw-config-6", json!([null, null, null])),
            inlay(7),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let replies = by_id(&out);
        let pulls: Vec<&Value> = out.iter().filter(|m| m["method"] == "workspace/configuration").collect();
        assert_eq!(pulls.len(), 6, "initial pull + one per didChangeConfiguration: {pulls:?}");
        for (index, pull) in pulls.iter().enumerate() {
            assert_eq!(pull["id"], format!("uw-config-{}", index + 1), "{pull}");
            let items = pull["params"]["items"].as_array().expect("configuration items");
            assert_eq!(items[0]["section"], "uw", "{pull}");
            assert!(items.iter().any(|item| item["section"] == "inlayHints"), "{pull}");
        }
        assert!(
            out.iter().all(|m| m["method"] != "workspace/inlayHint/refresh"),
            "no refresh request without the client capability"
        );

        assert!(replies[&2]["result"].as_array().expect("disabled hints").is_empty());
        let params_only = replies[&3]["result"].as_array().expect("pulled types off");
        assert_eq!(params_only.len(), 1, "{params_only:?}");
        assert_eq!(params_only[0]["kind"], 2);
        assert_eq!(params_only[0]["label"], "rest_period (hours):");
        let after_error = replies[&4]["result"].as_array().expect("error keeps previous config");
        assert_eq!(after_error.len(), 1, "{after_error:?}");
        assert_eq!(after_error[0]["kind"], 2);
        let after_null = replies[&5]["result"].as_array().expect("null repull resets defaults");
        assert_eq!(after_null.len(), 2, "{after_null:?}");
        assert!(after_null.iter().any(|hint| hint["kind"] == 1 && hint["label"] == ": number ×1000"));
        assert!(after_null.iter().any(|hint| hint["kind"] == 2));
        let push_fallback = replies[&6]["result"].as_array().expect("pushed settings survive failed pull");
        assert_eq!(push_fallback.len(), 1, "{push_fallback:?}");
        assert_eq!(push_fallback[0]["kind"], 2);
        let reset_again = replies[&7]["result"].as_array().expect("empty repull resets defaults");
        assert_eq!(reset_again.len(), 2, "{reset_again:?}");
        assert!(reset_again.iter().any(|hint| hint["kind"] == 1));
    }

    #[test]
    fn workspace_configuration_pull_keeps_initialization_options_on_empty_result() {
        let uri = "file:///proj/main.uw";
        let text = "let value = 0.5\nfn f() {\n  game.rest(8)\n}\n";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "initializationOptions":{"inlayHints":{"types":false}},
                "capabilities":{"workspace":{"configuration":true}}}}),
            json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
            json!({"jsonrpc":"2.0","id":"uw-config-1","result":[]}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":uri,"version":1,"text":text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":4,"character":0}}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let replies = by_id(&out);
        let hints = replies[&2]["result"].as_array().expect("configured hints");
        assert_eq!(hints.len(), 1, "initializationOptions stay when the initial pull is empty: {hints:?}");
        assert_eq!(hints[0]["kind"], 2);
    }

    #[test]
    fn configuration_pull_is_not_requested_from_legacy_clients() {
        let uri = "file:///proj/main.uw";
        let text = "let value = 0.5\nfn f() {\n  game.rest(8)\n}\n";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":uri,"version":1,"text":text}}}),
            json!({"jsonrpc":"2.0","method":"workspace/didChangeConfiguration","params":{
                "settings":{"inlayHints":false}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":4,"character":0}}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(out.iter().all(|m| m["method"] != "workspace/configuration"));
        assert!(by_id(&out)[&2]["result"].as_array().expect("hints").is_empty());
    }

    #[test]
    fn pulled_configuration_refreshes_inlay_hints_and_diagnostics_caches() {
        let dir = temp_project("config_diag", &[("main.uw", "var half = 0.5\nfn f() {}\n")]);
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let provider_calls = calls.clone();
        let workspace_provider: WorkspaceProvider = Arc::new(move |folder: &Path, _cancel: &AtomicBool| {
            provider_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            workspace::workspace_uw_files(folder)
                .into_iter()
                .map(|file| (file, Vec::new()))
                .collect()
        });
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "rootUri":path_to_uri(&dir),
                "capabilities":{"workspace":{
                    "configuration":true,
                    "inlayHint":{"refreshSupport":true}}}}}),
            json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
            json!({"jsonrpc":"2.0","id":"uw-config-1","result":[{"inlayHints":{"enabled":false}}]}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script_ws(&script, Box::new(|_, _| Vec::new()), workspace_provider);
        assert_eq!(code, ExitCode::SUCCESS);
        let refresh: Vec<&Value> = out
            .iter()
            .filter(|message| message["method"] == "workspace/inlayHint/refresh")
            .collect();
        assert_eq!(refresh.len(), 1, "pulled config change asks for inlay refresh: {refresh:?}");
        assert!(refresh[0]["id"].is_string() && refresh[0]["params"].is_null(), "{}", refresh[0]);
        assert!(
            calls.load(std::sync::atomic::Ordering::SeqCst) >= 2,
            "configuration change invalidates the workspace diagnostics cache and rechecks (calls={})",
            calls.load(std::sync::atomic::Ordering::SeqCst)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_wide_parameter_hints_follow_open_buffers_and_watched_files() {
        let main_text = "import lib.helpers as h\nfn run() {\n  h.greet(\"ann\", 2)\n}\n";
        let dir = temp_project(
            "hint_project",
            &[
                ("main.uw", main_text),
                ("lib/helpers.uw", "fn greet(name: text, count: number = 1) {}\n"),
            ],
        );
        let main_uri = path_to_uri(&dir.join("main.uw"));
        let helpers_path = dir.join("lib").join("helpers.uw");
        let helpers_uri = path_to_uri(&helpers_path);
        let full_range = json!({"start":{"line":0,"character":0},"end":{"line":99,"character":0}});
        let hint_request = |id: i64| {
            json!({"jsonrpc":"2.0","id":id,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":main_uri},"range":full_range}})
        };
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":path_to_uri(&dir)}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":main_uri,"version":1,"text":main_text}}}),
            hint_request(2),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":helpers_uri,"version":1,"text":"fn greet(person: text, times: number = 1) {}\n"}}}),
            hint_request(3),
            json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                "textDocument":{"uri":helpers_uri,"version":2},
                "contentChanges":[{"text":"fn greet(who: text, amount: number = 1) {}\n"}]}}),
            hint_request(4),
            json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":helpers_uri}}}),
            hint_request(5),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS);
        let replies = by_id(&out);
        let labels = |id: i64| -> Vec<String> {
            replies[&id]["result"]
                .as_array()
                .expect("hint array")
                .iter()
                .filter(|hint| hint["kind"] == 2)
                .filter_map(|hint| hint["label"].as_str().map(str::to_owned))
                .collect()
        };
        assert_eq!(labels(2), ["name:", "count:"], "disk dependency on first request");
        assert_eq!(labels(3), ["person:", "times:"], "open dependency buffer invalidates cached hints");
        assert_eq!(labels(4), ["who:", "amount:"], "dependency didChange updates the call hints");
        assert_eq!(labels(5), ["name:", "count:"], "didClose restores the disk signature");

        // Watched-file change: a provider side effect rewrites the dependency on disk while the
        // server is running (triggered by opening an outside-project document); the cached index
        // stays until `workspace/didChangeWatchedFiles` arrives, then the next request re-reads it.
        let watcher_dir = temp_project(
            "hint_watch",
            &[
                ("main.uw", main_text),
                ("lib/helpers.uw", "fn greet(name: text, count: number = 1) {}\n"),
            ],
        );
        let watch_main_uri = path_to_uri(&watcher_dir.join("main.uw"));
        let watch_helpers_path = watcher_dir.join("lib").join("helpers.uw");
        let watch_helpers_uri = path_to_uri(&watch_helpers_path);
        let watch_hint = |id: i64| {
            json!({"jsonrpc":"2.0","id":id,"method":"textDocument/inlayHint","params":{
                "textDocument":{"uri":watch_main_uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":99,"character":0}}}})
        };
        let rewrite_target = watch_helpers_path.clone();
        let side_effect_provider: Provider = Box::new(move |_path: &Path, buffer: Option<&str>| {
            if buffer == Some("trigger-disk-rewrite") {
                let _ = std::fs::write(&rewrite_target, "fn greet(fresh: text, extra: number = 1) {}\n");
            }
            Vec::new()
        });
        let watch_script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":watch_main_uri,"version":1,"text":main_text}}}),
            watch_hint(2),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":"file:///elsewhere/trigger.uw","version":1,"text":"trigger-disk-rewrite"}}}),
            watch_hint(3),
            json!({"jsonrpc":"2.0","method":"workspace/didChangeWatchedFiles","params":{"changes":[
                {"uri":watch_helpers_uri,"type":2}]}}),
            watch_hint(4),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&watch_script, side_effect_provider);
        assert_eq!(code, ExitCode::SUCCESS);
        let replies = by_id(&out);
        let labels = |id: i64| -> Vec<String> {
            replies[&id]["result"]
                .as_array()
                .expect("hint array")
                .iter()
                .filter(|hint| hint["kind"] == 2)
                .filter_map(|hint| hint["label"].as_str().map(str::to_owned))
                .collect()
        };
        assert_eq!(labels(2), ["name:", "count:"]);
        assert_eq!(labels(3), ["name:", "count:"], "disk rewrite alone keeps the cached project index");
        assert_eq!(labels(4), ["fresh:", "extra:"], "watched-file event invalidates the cached project index");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&watcher_dir);
    }

    #[test]
    fn formatting_returns_a_full_document_edit_for_the_open_buffer_and_ignores_client_options() {
        let dir = std::env::temp_dir().join(format!("uw_lsp_fmt_edit_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("main.uw");
        std::fs::write(&file, "const   DISK=7\n").unwrap();
        let uri = path_to_uri(&file);
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":uri,"version":1,"text":"const   X=1\n"}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/formatting","params":{
                "textDocument":{"uri":uri},
                "options":{"tabSize":8,"insertSpaces":false}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS, "{out:?}");
        let replies = by_id(&out);
        assert_eq!(replies[&1]["result"]["capabilities"]["documentFormattingProvider"], true);
        let edits = replies[&2]["result"].as_array().expect("TextEdit[]");
        assert_eq!(edits.len(), 1, "{:?}", replies[&2]);
        assert_eq!(edits[0]["range"]["start"], json!({"line":0,"character":0}));
        assert_eq!(edits[0]["range"]["end"], json!({"line":1,"character":0}));
        assert_eq!(edits[0]["newText"], "const X = 1\n");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "const   DISK=7\n",
            "the server never writes the file on disk"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn formatting_already_formatted_empty_and_broken_documents() {
        let dir = std::env::temp_dir().join(format!("uw_lsp_fmt_states_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ok_file = dir.join("ok.uw");
        std::fs::write(&ok_file, "const X = 1\n").unwrap();
        let ok_uri = path_to_uri(&ok_file);
        let empty_uri = path_to_uri(&dir.join("empty.uw"));
        let bad_file = dir.join("bad.uw");
        std::fs::write(&bad_file, "fn broken( {\n").unwrap();
        let bad_uri = path_to_uri(&bad_file);
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":ok_uri,"version":1,"text":"const X = 1\n"}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/formatting","params":{
                "textDocument":{"uri":ok_uri}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":empty_uri,"version":1,"text":""}}}),
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/formatting","params":{
                "textDocument":{"uri":empty_uri}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":bad_uri,"version":1,"text":"fn broken( {\n"}}}),
            json!({"jsonrpc":"2.0","id":4,"method":"textDocument/formatting","params":{
                "textDocument":{"uri":bad_uri}}}),
            json!({"jsonrpc":"2.0","id":5,"method":"textDocument/formatting","params":{}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS, "{out:?}");
        let replies = by_id(&out);
        assert_eq!(replies[&2]["result"], json!([]), "already formatted document has no edits");
        assert_eq!(replies[&3]["result"], json!([]), "empty document has no edits");
        assert!(replies[&4]["result"].is_null(), "broken buffer is refused with null");
        assert!(replies[&5]["result"].is_null(), "missing uri is refused with null");
        let warnings: Vec<String> = out
            .iter()
            .filter(|m| m["method"] == "window/showMessage")
            .map(|m| m["params"]["message"].as_str().unwrap_or("").to_owned())
            .collect();
        assert_eq!(warnings.len(), 2, "one warning per refusal: {warnings:?}");
        assert!(warnings.iter().all(|w| w.starts_with("uw fmt: ")), "{warnings:?}");
        assert!(warnings[0].contains("parse error"), "{warnings:?}");
        assert!(warnings[1].contains("missing textDocument.uri"), "{warnings:?}");
        assert_eq!(std::fs::read_to_string(&bad_file).unwrap(), "fn broken( {\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn formatting_uses_the_latest_did_change_buffer_and_keeps_crlf() {
        let dir = std::env::temp_dir().join(format!("uw_lsp_fmt_change_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("crlf.uw");
        std::fs::write(&file, "// disk sentinel\r\n").unwrap();
        let uri = path_to_uri(&file);
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":uri,"version":1,"text":"const A=1\r\nconst B=2\r\n"}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/formatting","params":{
                "textDocument":{"uri":uri}}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                "textDocument":{"uri":uri,"version":2},
                "contentChanges":[{"text":"const   C=3\n"}]}}),
            json!({"jsonrpc":"2.0","id":3,"method":"textDocument/formatting","params":{
                "textDocument":{"uri":uri}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS, "{out:?}");
        let replies = by_id(&out);
        assert_eq!(replies[&2]["result"][0]["newText"], "const A = 1\r\nconst B = 2\r\n");
        assert_eq!(replies[&2]["result"][0]["range"]["end"], json!({"line":2,"character":0}));
        assert_eq!(replies[&3]["result"][0]["newText"], "const C = 3\n");
        assert_eq!(replies[&3]["result"][0]["range"]["end"], json!({"line":1,"character":0}));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "// disk sentinel\r\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn formatting_end_position_counts_utf16_code_units() {
        let uri = "file:///proj/emoji.uw";
        let text = "const A=1\n// 😀";
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
                "uri":uri,"version":1,"text":text}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/formatting","params":{
                "textDocument":{"uri":uri}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS, "{out:?}");
        let replies = by_id(&out);
        let edit = &replies[&2]["result"][0];
        assert_eq!(edit["range"]["end"], json!({"line":1,"character":5}), "{edit:?}");
        assert_eq!(edit["newText"], "const A = 1\n// 😀\n");
    }

    #[test]
    fn formatting_an_unopened_document_never_reads_or_formats_disk() {
        let dir = std::env::temp_dir().join(format!("uw_lsp_fmt_unopened_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("closed.uw");
        std::fs::write(&file, "const   X=1\n").unwrap();
        let uri = path_to_uri(&file);
        let script = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/formatting","params":{
                "textDocument":{"uri":uri}}}),
            json!({"jsonrpc":"2.0","id":9,"method":"shutdown"}),
            json!({"jsonrpc":"2.0","method":"exit"}),
        ];
        let (code, out) = run_script(&script, Box::new(canned_provider));
        assert_eq!(code, ExitCode::SUCCESS, "{out:?}");
        let replies = by_id(&out);
        assert!(replies[&2]["result"].is_null());
        let warning = out
            .iter()
            .find(|m| m["method"] == "window/showMessage")
            .expect("showMessage warning");
        assert_eq!(warning["params"]["type"], 2);
        assert!(warning["params"]["message"].as_str().unwrap().contains("document is not open"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "const   X=1\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
