//! Kit documentation hover and "Override Native" code actions for the LSP.
//!
//! Everything here is read from data the compiler and the kit already carry: the atlas
//! (`crate::load_named_in`), `uw explain`/`kit-meta/anlam` (through `crate::explain` and
//! [`crate::anlam`]), `kit-meta/aciklama/ops.json` and `kit-meta/easy/ops.json` (through
//! `uw_core::lower::kit`), `kit-meta/hooks.toml` / `kit-meta/engine_hooks.toml`
//! (`uw_core::lower::kit::engine_hooks`) and `kit-meta/anlam/kancalar/game.json` (embedded
//! below, parsed once). The `uw view` summary is the real `uw view` renderer
//! (`crate::view::render_target`) run in-process over the cached atlas and viewer, then
//! shortened for the hover card and cached per target.
//!
//! The code action opens the `override` forms the current core language lowers and checks
//! (DIL_V1 §12.2): a `native()` wrap for scripts/menus/dialog lines/triggers/options,
//! `when false` where the language accepts it, and the braces record override for records
//! (never `when false`: a record is never turned off). No action is offered on a comment,
//! string, whitespace, an unknown or misspelled name, or a target already overridden in the
//! open buffer or a project `.uw` file.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;

use serde_json::{Map, Value, json};
use uw_atlas::{Atlas, Entry};

use super::{catalog, docs};

const VIEW_SUMMARY_MAX_LINES: usize = 20;
const VIEW_SUMMARY_MAX_CHARS: usize = 1500;
const VIEW_CACHE_CAP: usize = 128;

/// The cached explain model + `uw view` renderer of one project folder.
pub(super) struct NativeCtx {
    pub(super) model: crate::model::Model,
    pub(super) viewer: uw_core::view::Viewer,
}

impl NativeCtx {
    #[cfg(test)]
    fn from_atlas(atlas: Atlas) -> Self {
        Self {
            model: crate::model::Model::new(atlas),
            viewer: uw_core::view::Viewer::new(),
        }
    }
}

/// Per-server native docs cache: one explain model per project folder, plus a bounded cache of
/// rendered `uw view` summaries. `NativeDocs` is only touched on the LSP main thread.
pub(super) struct NativeDocs {
    cache: RefCell<BTreeMap<PathBuf, Option<Rc<NativeCtx>>>>,
    view_cache: RefCell<BTreeMap<String, Option<String>>>,
    #[cfg(test)]
    fixed: Option<Rc<NativeCtx>>,
}

impl NativeDocs {
    pub(super) fn new() -> Self {
        Self {
            cache: RefCell::new(BTreeMap::new()),
            view_cache: RefCell::new(BTreeMap::new()),
            #[cfg(test)]
            fixed: None,
        }
    }

    #[cfg(test)]
    pub(super) fn from_atlas(atlas: Atlas) -> Self {
        Self {
            cache: RefCell::new(BTreeMap::new()),
            view_cache: RefCell::new(BTreeMap::new()),
            fixed: Some(Rc::new(NativeCtx::from_atlas(atlas))),
        }
    }

    fn context(&self, folder: &Path) -> Option<Rc<NativeCtx>> {
        #[cfg(test)]
        if let Some(fixed) = &self.fixed {
            return Some(fixed.clone());
        }
        if let Some(found) = self.cache.borrow().get(folder) {
            return found.clone();
        }
        let loaded = load_context(folder).map(Rc::new);
        self.cache.borrow_mut().insert(folder.to_path_buf(), loaded.clone());
        loaded
    }

    /// The existing `uw explain` hover text: exact explain candidates formatted as the Studio
    /// card, else the `uw words --core` vocabulary entry.
    pub(super) fn explain_markdown(&self, folder: &Path, word: &str) -> Option<String> {
        let ctx = self.context(folder)?;
        for candidate in super::explain_candidates(&ctx.model, word) {
            if let Ok(text) = crate::explain::explain(&ctx.model, &candidate, false)
                && !text.trim().is_empty()
            {
                return Some(docs::format_explain_markdown(&text));
            }
        }
        catalog::core_word(word).map(docs::core_word_markdown)
    }

    /// Kit docs for a parameter name inside an `override script.<hook>(…)` or
    /// `on game.<hook>(…)` header, when the cursor is on that parameter identifier.
    pub(super) fn hook_param_card(&self, folder: &Path, text: &str, line: usize, character: usize) -> Option<String> {
        let _ctx = self.context(folder)?;
        let line_text = text.lines().nth(line)?;
        let (script, index, written) = hook_param_at(line_text, character)?;
        hook_param_markdown(&script, index, &written)
    }

    /// The hover card for a Native word: kit docs (explain + op/hook notes) plus a shortened
    /// `uw view` summary for records `uw view` can render. `None` lets the caller stay silent.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn hover_markdown(
        &self,
        folder: &Path,
        text: &str,
        word: &str,
        line: usize,
        character: usize,
    ) -> Option<String> {
        let ctx = self.context(folder)?;
        let line_text = text.lines().nth(line).unwrap_or("");
        // 1. A parameter name inside `override script.<hook>(name, …)`.
        if let Some((script, index, written)) = hook_param_at(line_text, character) {
            if let Some(card) = hook_param_markdown(&script, index, &written) {
                return Some(card);
            }
        }
        // 2. The full token under the cursor, including an attached `#n` or `[n]`.
        let (token, tok_start) = token_at_line(line_text, character)
            .map(|(t, s, _)| (t, s))
            .unwrap_or_else(|| (word.to_owned(), 0));
        let prefix: String = line_text.chars().take(tok_start).collect();
        let last_word = prefix.split_whitespace().last().unwrap_or("");
        let bare_context = matches!(last_word, "like" | "before");
        let hits = resolve_refs(&ctx, &token, bare_context);
        if hits.is_empty() {
            let base = self.explain_markdown(folder, word);
            if base.is_none() && looks_native(&token) {
                if let Some(suggestion) = native_suggestion(&ctx, &token) {
                    return Some(format!(
                        "**Native adı bulunamadı:** `{}` — did you mean `{}`?",
                        escape_inline(&token),
                        escape_inline(&suggestion)
                    ));
                }
            }
            return base;
        }
        let mut blocks: Vec<String> = Vec::new();
        if hits.len() > 1 {
            let names: Vec<String> = hits
                .iter()
                .map(|hit| format!("`{}`", escape_inline(&hit_label(&ctx, hit))))
                .collect();
            blocks.push(format!("**Eşleşmeler ({}):** {}", hits.len(), names.join(", ")));
        }
        let hit = &hits[0];
        match hit {
            Resolved::Entry { table, index, .. } => {
                if let Some(base) = entry_explain(&ctx, table.as_str(), *index) {
                    blocks.push(base);
                }
                if let Some(summary) = self.entry_view(ctx.as_ref(), table.as_str(), *index) {
                    blocks.push(summary);
                }
                if table == "scripts"
                    && let Some(entry) = entry_at(&ctx.model.atlas, table.as_str(), *index)
                    && let Some(name) = entry_name(entry)
                    && let Some(docs_text) = hook_docs(name)
                {
                    blocks.push(docs_text);
                }
            }
            Resolved::DialogState { state, line: at, count, entry_index } => {
                let key = match at {
                    Some(n) => format!("dialog.{state}[{n}]"),
                    None => format!("dialog.{state}"),
                };
                blocks.push(docs::code_block(&format!(
                    "{key}  // {count} Native dialog line(s) in state `{state}`"
                )));
                if let Some(index) = entry_index {
                    if let Some(entry) = entry_at(&ctx.model.atlas, "dialogs", *index)
                        && let Some(id) = &entry.id
                        && let Some(base) = self.explain_markdown(folder, id)
                    {
                        blocks.push(base);
                    }
                    let source = dialog_source(&ctx.model.atlas, *index);
                    if let Some(summary) = self.view_summary(ctx.as_ref(), &key, source.as_deref()) {
                        blocks.push(summary);
                    }
                } else {
                    let first = first_dialog_line(&ctx.model.atlas, state);
                    let source = first.and_then(|i| dialog_source(&ctx.model.atlas, i));
                    if let Some(summary) = self.view_summary(ctx.as_ref(), &key, source.as_deref()) {
                        blocks.push(summary);
                    }
                    blocks.push(format!(
                        "**İpucu:** belirli bir satırı ezmek için `dialog.{state}[n]` yazın (0..{})",
                        count.saturating_sub(1)
                    ));
                }
            }
            Resolved::MenuOption { menu, option, menu_index } => {
                let key = format!("menu.{menu}.{option}");
                blocks.push(docs::code_block(&key));
                if let Some(entry) = entry_at(&ctx.model.atlas, "menus", *menu_index) {
                    if let Some(text_value) = menu_option_text(entry, option) {
                        blocks.push(format!("**Metin:** {text_value:?}"));
                    }
                    let source = entry_source(&ctx.model.atlas, "menus", *menu_index);
                    if let Some(summary) =
                        self.view_summary(ctx.as_ref(), &format!("menu.{menu}"), source.as_deref())
                    {
                        blocks.push(summary);
                    }
                }
            }
            Resolved::Indexed { table, index, kind } => {
                let key = format!("{kind}[{index}]");
                blocks.push(docs::code_block(&key));
                let source = entry_source(&ctx.model.atlas, table, *index);
                let view_target = match table.as_str() {
                    "triggers" => Some(format!("trigger.{index}")),
                    "simple_triggers" => Some(format!("simple_trigger.{index}")),
                    _ => None,
                };
                if let Some(target) = view_target
                    && let Some(summary) = self.view_summary(ctx.as_ref(), &target, source.as_deref())
                {
                    blocks.push(summary);
                }
            }
            Resolved::Trigger { table, index, name, trigger_index, kind, .. } => {
                let key = format!("{kind}.{name}[{trigger_index}]");
                blocks.push(docs::code_block(&key));
                if let Some(base) = entry_explain(&ctx, table, *index) {
                    blocks.push(base);
                }
                if let Some(summary) = self.entry_view(ctx.as_ref(), table, *index) {
                    blocks.push(summary);
                }
            }
            Resolved::Op { name } => {
                if let Some(base) = self.explain_markdown(folder, name) {
                    blocks.push(base);
                }
                if let Some(kit) = op_kit_docs(name) {
                    blocks.push(kit);
                }
            }
            Resolved::Hook { script } => {
                let base = self
                    .explain_markdown(folder, script)
                    .or_else(|| self.explain_markdown(folder, &token))
                    .or_else(|| catalog::core_word(&token).map(docs::core_word_markdown));
                if let Some(base) = base {
                    blocks.push(base);
                }
                if let Some(docs_text) = hook_docs(script) {
                    blocks.push(docs_text);
                }
                if let Some((table, entry)) =
                    entries_by_name(&ctx.model.atlas, "scripts", script).into_iter().next()
                {
                    if let Some(summary) = self.entry_view(ctx.as_ref(), table.as_str(), entry.index) {
                        blocks.push(summary);
                    }
                }
            }
        }
        if blocks.is_empty() {
            None
        } else {
            Some(blocks.join("\n\n"))
        }
    }

    /// The "Override Native" code actions for the cursor/selection in `range`.
    /// `other_texts` returns the other project `.uw` buffers/files (called only when a Native
    /// target was found, so ordinary code-action requests do not read the project tree).
    pub(super) fn override_actions(
        &self,
        folder: &Path,
        text: &str,
        uri: &str,
        range: &Value,
        other_texts: &dyn Fn() -> Vec<String>,
    ) -> Vec<Value> {
        let start_line = range.pointer("/start/line").and_then(Value::as_u64).unwrap_or(0) as usize;
        let start_char = range.pointer("/start/character").and_then(Value::as_u64).unwrap_or(0) as usize;
        let Some(line_text) = text.lines().nth(start_line) else { return Vec::new() };
        if !position_is_code(line_text, start_char) {
            return Vec::new();
        }
        let Some((token, tok_start, _tok_end)) = token_at_line(line_text, start_char) else {
            return Vec::new();
        };
        let prefix: String = line_text.chars().take(tok_start).collect();
        let last_word = prefix.split_whitespace().last().unwrap_or("");
        let bare_context = matches!(last_word, "like" | "before");
        // Ordinary words cannot be Native names (a dotted path, a snake_case kit name, a
        // `#n`/`[n]` key, or a bare name right after `like`/`before`): skip loading the atlas.
        if !bare_context
            && !token.contains(['.', '_', '#', '[', ':'])
        {
            return Vec::new();
        }
        let Some(ctx) = self.context(folder) else { return Vec::new() };
        let hits = resolve_refs(&ctx, &token, bare_context);
        if hits.is_empty() {
            return Vec::new();
        }
        let mut specs: Vec<OverrideSpec> = Vec::new();
        for hit in &hits {
            specs.extend(specs_for_hit(&ctx, hit));
        }
        if specs.is_empty() {
            return Vec::new();
        }
        let mut existing = existing_override_targets(text);
        if specs.iter().any(|spec| !existing.contains(&spec.target.to_ascii_lowercase())) {
            for other in other_texts() {
                existing.extend(existing_override_targets(&other));
            }
        }
        let end = document_end(text);
        let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let sep = if text.is_empty() {
            String::new()
        } else if text.ends_with('\n') {
            newline.to_owned()
        } else {
            format!("{newline}{newline}")
        };
        let edit_range = json!({
            "range": {
                "start": { "line": end.0, "character": end.1 },
                "end": { "line": end.0, "character": end.1 },
            },
        });
        let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
        let mut actions = Vec::new();
        for spec in specs {
            if existing.contains(&spec.target.to_ascii_lowercase()) {
                continue;
            }
            if !seen.insert((spec.title.clone(), spec.target.clone())) {
                continue;
            }
            let new_text = format!("{sep}{}{newline}", spec.body);
            let mut changes = Map::new();
            changes.insert(
                uri.to_owned(),
                Value::Array(vec![json!({
                    "range": edit_range["range"],
                    "newText": new_text,
                })]),
            );
            actions.push(json!({
                "title": spec.title,
                "kind": spec.kind,
                "edit": { "changes": Value::Object(changes) },
            }));
        }
        actions
    }

    fn entry_view(&self, ctx: &NativeCtx, table: &str, index: usize) -> Option<String> {
        let target = view_target_for_entry(&ctx.model.atlas, table, index)?;
        let source = entry_source(&ctx.model.atlas, table, index);
        self.view_summary(ctx, &target, source.as_deref())
    }

    /// The shortened `uw view <target>` output as a Markdown section, cached per target.
    fn view_summary(&self, ctx: &NativeCtx, target: &str, source: Option<&str>) -> Option<String> {
        let cached = self.view_cache.borrow().get(target).cloned();
        let summary = match cached {
            Some(value) => value,
            None => {
                let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    crate::view::render_target(&ctx.model.atlas, &ctx.viewer, target)
                }))
                .ok()
                .and_then(Result::ok);
                let summarized = rendered.map(|text| summarize_view(&text, target));
                {
                    let mut cache = self.view_cache.borrow_mut();
                    if cache.len() >= VIEW_CACHE_CAP && !cache.contains_key(target) {
                        if let Some(oldest) = cache.keys().next().cloned() {
                            cache.remove(&oldest);
                        }
                    }
                    cache.insert(target.to_owned(), summarized.clone());
                }
                summarized
            }
        }?;
        let mut header = format!("**uw view:** `uw view {}`", escape_inline(target));
        if let Some(source) = source {
            header.push_str(&format!(" · **Kaynak:** `{}`", escape_inline(source)));
        }
        Some(format!("{header}\n\n{summary}"))
    }
}

fn load_context(folder: &Path) -> Option<NativeCtx> {
    let atlas = crate::atlas_path(None).ok()?;
    let model = crate::load_named_in(Some(atlas), folder).ok()?;
    let model = crate::add_tr(model, None).ok()?;
    Some(NativeCtx { model, viewer: uw_core::view::Viewer::new() })
}

// ---------------------------------------------------------------------------------------------
// Native name resolution
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum Resolved {
    Entry {
        table: String,
        index: usize,
        name: String,
        kind: String,
        occurrence: Option<usize>,
        total: usize,
    },
    DialogState {
        state: String,
        line: Option<usize>,
        count: usize,
        entry_index: Option<usize>,
    },
    MenuOption {
        menu: String,
        option: String,
        menu_index: usize,
    },
    Indexed {
        table: String,
        index: usize,
        kind: String,
    },
    Trigger {
        table: String,
        index: usize,
        name: String,
        occurrence: Option<usize>,
        total: usize,
        trigger_index: usize,
        kind: String,
    },
    Op {
        name: String,
    },
    Hook {
        script: String,
    },
}

fn value_list(value: &Value) -> Option<&Vec<Value>> {
    value.as_array().or_else(|| value.get("list")?.as_array())
}

fn entry_name(entry: &Entry) -> Option<&str> {
    entry.name.as_deref().or_else(|| value_list(&entry.value)?.first()?.as_str())
}

fn entry_at<'a>(atlas: &'a Atlas, table: &str, index: usize) -> Option<&'a Entry> {
    atlas.tables.get(table)?.entries.get(index)
}

fn table_kind(table: &str) -> Option<&'static str> {
    catalog::record_schemas().iter().find(|schema| schema.table == table).map(|schema| schema.kind.as_str())
}

fn kind_table(kind: &str) -> Option<&'static str> {
    if matches!(kind, "town" | "castle" | "village") {
        return Some("parties");
    }
    catalog::record_schemas().iter().find(|schema| schema.kind == kind).map(|schema| schema.table.as_str())
}

fn entries_by_name<'a>(atlas: &'a Atlas, table: &str, name: &str) -> Vec<(String, &'a Entry)> {
    let Some(table_info) = atlas.tables.get(table) else { return Vec::new() };
    table_info
        .entries
        .iter()
        .filter(|entry| entry_name(entry).is_some_and(|candidate| candidate.eq_ignore_ascii_case(name)))
        .map(|entry| (table.to_owned(), entry))
        .collect()
}

fn make_entry(atlas: &Atlas, table: &str, index: usize, occurrence: Option<usize>, total: usize) -> Option<Resolved> {
    let entry = entry_at(atlas, table, index)?;
    let name = entry_name(entry)?.to_owned();
    let kind = table_kind(table)?.to_owned();
    Some(Resolved::Entry { table: table.to_owned(), index, name, kind, occurrence, total })
}

/// Splits `name#n` / `name[n]` suffixes off a token (both may not appear together in practice).
fn split_suffix(token: &str) -> (&str, Option<usize>, Option<usize>) {
    let mut base = token;
    let mut bracket = None;
    if let Some(inner) = base.strip_suffix(']')
        && let Some((before, digits)) = inner.rsplit_once('[')
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
        && let Ok(n) = digits.parse::<usize>()
    {
        bracket = Some(n);
        base = before;
    }
    let mut occurrence = None;
    if let Some((before, digits)) = base.rsplit_once('#')
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
        && before.chars().last().is_some_and(|c| c.is_alphanumeric() || c == '_')
        && let Ok(n) = digits.parse::<usize>()
        && n >= 1
    {
        occurrence = Some(n);
        base = before;
    }
    (base, occurrence, bracket)
}

fn trigger_count(entry: &Entry, table: &str) -> usize {
    let field = match table {
        "mission_templates" => 5,
        "presentations" => 3,
        _ => return 0,
    };
    value_list(&entry.value).and_then(|fields| fields.get(field)).and_then(value_list).map_or(0, Vec::len)
}

fn dialog_lines_for_state(atlas: &Atlas, state: &str) -> Vec<usize> {
    atlas
        .tables
        .get("dialogs")
        .map(|table| {
            table
                .entries
                .iter()
                .filter(|entry| {
                    value_list(&entry.value).and_then(|fields| fields.get(1)).and_then(Value::as_str) == Some(state)
                })
                .map(|entry| entry.index)
                .collect()
        })
        .unwrap_or_default()
}

fn dialog_key(atlas: &Atlas, entry: &Entry) -> Option<(String, usize)> {
    let state = value_list(&entry.value)?.get(1)?.as_str()?.to_owned();
    let table = atlas.tables.get("dialogs")?;
    let line = table
        .entries
        .iter()
        .filter(|other| other.index < entry.index)
        .filter(|other| {
            value_list(&other.value).and_then(|fields| fields.get(1)).and_then(Value::as_str) == Some(state.as_str())
        })
        .count();
    Some((state, line))
}

fn resolve_refs(ctx: &NativeCtx, token: &str, bare_context: bool) -> Vec<Resolved> {
    let atlas = &ctx.model.atlas;
    let (base, occurrence, bracket) = split_suffix(token);
    if base.is_empty() {
        return Vec::new();
    }
    // `game.<hook>`: an engine hook listener name.
    if let Some((first, rest)) = base.split_once('.') {
        if first == "game" && !rest.is_empty() && !rest.contains('.') {
            let script = format!("game_{rest}");
            if uw_core::lower::kit::engine_hook(&script).is_some() {
                return vec![Resolved::Hook { script }];
            }
        }
        if first == "dialog" {
            let lines = dialog_lines_for_state(atlas, rest);
            if lines.is_empty() {
                return Vec::new();
            }
            let line = match bracket {
                Some(n) if n < lines.len() => Some(n),
                Some(_) => return Vec::new(),
                None => None,
            };
            return vec![Resolved::DialogState {
                state: rest.to_owned(),
                line,
                count: lines.len(),
                entry_index: line.map(|n| lines[n]),
            }];
        }
        if first == "menu" && rest.contains('.') {
            let (menu, option) = rest.split_once('.').unwrap_or((rest, ""));
            if let Some((_, entry)) = entries_by_name(atlas, "menus", menu).into_iter().next()
                && let Some(options) = value_list(&entry.value).and_then(|fields| fields.get(5)).and_then(value_list)
                && options
                    .iter()
                    .any(|option_value| value_list(option_value).and_then(|parts| parts.first()).and_then(Value::as_str) == Some(option))
            {
                return vec![Resolved::MenuOption {
                    menu: menu.to_owned(),
                    option: option.to_owned(),
                    menu_index: entry.index,
                }];
            }
            return Vec::new();
        }
        if let Some(table) = kind_table(first) {
            if matches!(table, "dialogs" | "triggers" | "simple_triggers") {
                return Vec::new();
            }
            let found = entries_by_name(atlas, table, rest);
            if found.is_empty() {
                return Vec::new();
            }
            let total = found.len();
            let mut out = Vec::new();
            match occurrence {
                Some(n) if n >= 1 && n <= total => {
                    let entry = found[n - 1].1;
                    if let Some(trigger_index) = bracket {
                        if matches!(table, "mission_templates" | "presentations") {
                            if trigger_index >= trigger_count(entry, table) {
                                return Vec::new();
                            }
                            let name = entry_name(entry).unwrap_or(rest).to_owned();
                            let kind = table_kind(table).unwrap_or(table).to_owned();
                            return vec![Resolved::Trigger {
                                table: table.to_owned(),
                                index: entry.index,
                                name,
                                occurrence: Some(n),
                                total,
                                trigger_index,
                                kind,
                            }];
                        }
                        return Vec::new();
                    }
                    if let Some(hit) = make_entry(atlas, table, entry.index, Some(n), total) {
                        out.push(hit);
                    }
                }
                Some(_) => {}
                None => {
                    if let Some(trigger_index) = bracket {
                        if matches!(table, "mission_templates" | "presentations") {
                            let entry = found[0].1;
                            if trigger_index < trigger_count(entry, table) {
                                let name = entry_name(entry).unwrap_or(rest).to_owned();
                                let kind = table_kind(table).unwrap_or(table).to_owned();
                                let occ = (total > 1).then_some(1);
                                return vec![Resolved::Trigger {
                                    table: table.to_owned(),
                                    index: entry.index,
                                    name,
                                    occurrence: occ,
                                    total,
                                    trigger_index,
                                    kind,
                                }];
                            }
                        }
                        return Vec::new();
                    }
                    for (pos, (_, entry)) in found.iter().enumerate() {
                        let occ = (total > 1).then_some(pos + 1);
                        if let Some(hit) = make_entry(atlas, table, entry.index, occ, total) {
                            out.push(hit);
                        }
                    }
                }
            }
            return out;
        }
    }
    // `trigger[0]` / `simple_trigger[0]`.
    if let Some(n) = bracket {
        let table = match base {
            "trigger" => Some("triggers"),
            "simple_trigger" => Some("simple_triggers"),
            _ => None,
        };
        if let Some(table) = table {
            if entry_at(atlas, table, n).is_some() {
                let kind = table_kind(table).unwrap_or(base).to_owned();
                return vec![Resolved::Indexed { table: table.to_owned(), index: n, kind }];
            }
            return Vec::new();
        }
    }
    // A kit operation name (`ms { … }` hatch).
    if atlas.op(base).is_some() {
        return vec![Resolved::Op { name: base.to_owned() }];
    }
    // Kit ids: the table's own id prefix (`trp_`, `itm_`, `p_`, `menu_`, `script_`, …).
    let mut prefixes: Vec<(&str, &str)> = atlas
        .tables
        .iter()
        .filter_map(|(table, info)| info.id_prefix.as_deref().map(|prefix| (prefix, table.as_str())))
        .collect();
    prefixes.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    if let Some((prefix, table)) = prefixes.iter().find(|(prefix, _)| base.starts_with(*prefix) && base.len() > prefix.len()) {
        let name = &base[prefix.len()..];
        let found = entries_by_name(atlas, table, name);
        if !found.is_empty() {
            let total = found.len();
            let mut out = Vec::new();
            match occurrence {
                Some(n) if n >= 1 && n <= total => {
                    if let Some(hit) = make_entry(atlas, table, found[n - 1].1.index, Some(n), total) {
                        out.push(hit);
                    }
                }
                Some(_) => {}
                None => {
                    for (pos, (_, entry)) in found.iter().enumerate() {
                        let occ = (total > 1).then_some(pos + 1);
                        if let Some(hit) = make_entry(atlas, table, entry.index, occ, total) {
                            out.push(hit);
                        }
                    }
                }
            }
            return out;
        }
    }
    // Exact entry id (dialogs, unnamed tables, ids whose prefix is not the table's id_prefix).
    if let Some((table, entry)) = atlas.entry_by_id(base) {
        if let Some(name) = entry_name(entry) {
            let found = entries_by_name(atlas, table, name);
            let total = found.len();
            let position = found.iter().position(|(_, e)| e.index == entry.index).map(|p| p + 1).unwrap_or(1);
            let chosen = occurrence
                .and_then(|n| found.get(n.saturating_sub(1)).map(|(_, e)| e.index))
                .unwrap_or(entry.index);
            if let Some(hit) = make_entry(atlas, table, chosen, (total > 1).then_some(occurrence.unwrap_or(position)), total) {
                return vec![hit];
            }
        } else if table == "dialogs" {
            if let Some((state, line)) = dialog_key(atlas, entry) {
                let count = dialog_lines_for_state(atlas, state.as_str()).len();
                return vec![Resolved::DialogState {
                    state,
                    line: Some(line),
                    count,
                    entry_index: Some(entry.index),
                }];
            }
        } else if let Some(kind) = table_kind(table) {
            return vec![Resolved::Indexed { table: table.to_owned(), index: entry.index, kind: kind.to_owned() }];
        }
    }
    // Kit reference tags (`mnu_camp`, `trp_x`, `mt_x`, …).
    if let Some((tag, rest)) = base.split_once('_')
        && let Some(table) = atlas.table_for_tag(tag)
    {
        let found = entries_by_name(atlas, table, rest);
        if !found.is_empty() {
            let total = found.len();
            let mut out = Vec::new();
            match occurrence {
                Some(n) if n >= 1 && n <= total => {
                    if let Some(hit) = make_entry(atlas, table, found[n - 1].1.index, Some(n), total) {
                        out.push(hit);
                    }
                }
                Some(_) => {}
                None => {
                    for (pos, (_, entry)) in found.iter().enumerate() {
                        let occ = (total > 1).then_some(pos + 1);
                        if let Some(hit) = make_entry(atlas, table, entry.index, occ, total) {
                            out.push(hit);
                        }
                    }
                }
            }
            return out;
        }
    }
    // Bare engine-hook script name (`game_get_troop_wage`, `game_start`).
    if let Some(hook) = uw_core::lower::kit::engine_hook(base) {
        return vec![Resolved::Hook { script: hook.script.clone() }];
    }
    // Bare record name in `like <name>` / `before <name>` context.
    if bare_context {
        let mut hits = Vec::new();
        for (table_name, table) in &atlas.tables {
            if matches!(table_name.as_str(), "dialogs" | "triggers" | "simple_triggers") {
                continue;
            }
            let found = entries_by_name(atlas, table_name, base);
            let total = found.len();
            if total == 0 {
                continue;
            }
            match occurrence {
                Some(n) if n >= 1 && n <= total => {
                    if let Some(hit) = make_entry(atlas, table_name, found[n - 1].1.index, Some(n), total) {
                        hits.push(hit);
                    }
                }
                Some(_) => {}
                None => {
                    for (pos, (_, entry)) in found.iter().enumerate() {
                        let occ = (total > 1).then_some(pos + 1);
                        if let Some(hit) = make_entry(atlas, table_name, entry.index, occ, total) {
                            hits.push(hit);
                        }
                    }
                }
            }
            let _ = table;
        }
        if !hits.is_empty() {
            return hits;
        }
    }
    Vec::new()
}

fn hit_label(ctx: &NativeCtx, hit: &Resolved) -> String {
    match hit {
        Resolved::Entry { table, index, .. } | Resolved::Trigger { table, index, .. } => {
            let kind = table_kind(table).unwrap_or(table);
            let entry = entry_at(&ctx.model.atlas, table, *index);
            let key = entry.and_then(|entry| resolved_entry_key(&ctx.model.atlas, table, entry));
            match key {
                Some(key) => format!("{kind}.{key}"),
                None => format!("{kind} #{index}"),
            }
        }
        Resolved::DialogState { state, line, .. } => match line {
            Some(n) => format!("dialog.{state}[{n}]"),
            None => format!("dialog.{state}"),
        },
        Resolved::MenuOption { menu, option, .. } => format!("menu.{menu}.{option}"),
        Resolved::Indexed { kind, index, .. } => format!("{kind}[{index}]"),
        Resolved::Op { name } => name.clone(),
        Resolved::Hook { script } => format!("script.{script}"),
    }
}

// ---------------------------------------------------------------------------------------------
// `uw view` summaries and Markdown safety
// ---------------------------------------------------------------------------------------------

fn entry_source(atlas: &Atlas, table: &str, index: usize) -> Option<String> {
    let info = atlas.tables.get(table)?;
    let entry = info.entries.get(index)?;
    Some(match entry.line {
        Some(line) => format!("{}.py:{line}", info.module),
        None => format!("{}.py", info.module),
    })
}

fn dialog_source(atlas: &Atlas, index: usize) -> Option<String> {
    entry_source(atlas, "dialogs", index)
}

fn first_dialog_line(atlas: &Atlas, state: &str) -> Option<usize> {
    dialog_lines_for_state(atlas, state).into_iter().next()
}

fn menu_option_text(entry: &Entry, option: &str) -> Option<String> {
    let options = value_list(&entry.value)?.get(5).and_then(value_list)?;
    for option_value in options {
        let parts = value_list(option_value)?;
        if parts.first().and_then(Value::as_str) == Some(option) {
            return parts.get(2).and_then(Value::as_str).map(str::to_owned);
        }
    }
    None
}

fn resolved_entry_key(atlas: &Atlas, table: &str, entry: &Entry) -> Option<String> {
    let info = atlas.tables.get(table)?;
    let name = entry_name(entry)?;
    let total = info
        .entries
        .iter()
        .filter(|other| entry_name(other).is_some_and(|candidate| candidate.eq_ignore_ascii_case(name)))
        .count();
    if total > 1 {
        let position = info
            .entries
            .iter()
            .take_while(|other| other.index != entry.index)
            .filter(|other| entry_name(other).is_some_and(|candidate| candidate.eq_ignore_ascii_case(name)))
            .count()
            + 1;
        Some(format!("{name}#{position}"))
    } else {
        Some(name.to_owned())
    }
}

fn view_target_for_entry(atlas: &Atlas, table: &str, index: usize) -> Option<String> {
    let entry = entry_at(atlas, table, index)?;
    let kind = table_kind(table)?;
    match table {
        "scripts" | "menus" | "items" | "scene_props" | "tableau_materials" | "presentations"
        | "mission_templates" => {
            let key = resolved_entry_key(atlas, table, entry)?;
            Some(format!("{kind}.{key}"))
        }
        "dialogs" => {
            let (state, line) = dialog_key(atlas, entry)?;
            Some(format!("dialog.{state}[{line}]"))
        }
        "triggers" => Some(format!("trigger.{}", entry.index)),
        "simple_triggers" => Some(format!("simple_trigger.{}", entry.index)),
        _ => None,
    }
}

fn truncate_chars(text: &str, max: usize) -> (String, bool) {
    if text.chars().count() <= max {
        (text.to_owned(), false)
    } else {
        let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
        cut.push('…');
        (cut, true)
    }
}

fn summarize_view(text: &str, target: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.lines().collect();
    let mut kept: Vec<String> = Vec::new();
    let mut chars = 0usize;
    for (index, line) in lines.iter().enumerate() {
        if kept.len() >= VIEW_SUMMARY_MAX_LINES {
            let omitted = lines.len() - index;
            kept.push(format!("… ({omitted} more line(s); full output: `uw view {target}`)"));
            break;
        }
        let remaining = VIEW_SUMMARY_MAX_CHARS.saturating_sub(chars);
        if remaining == 0 {
            let omitted = lines.len() - index;
            kept.push(format!("… ({omitted} more line(s); full output: `uw view {target}`)"));
            break;
        }
        let line_len = line.chars().count();
        if line_len + 1 > remaining {
            let (cut, _truncated) = truncate_chars(line, remaining.saturating_sub(1));
            kept.push(format!("{cut}\n… (truncated; full output: `uw view {target}`)"));
            break;
        }
        kept.push((*line).to_owned());
        chars += line_len + 1;
    }
    if kept.is_empty() {
        kept.push("(empty view output)".to_owned());
    }
    let body = kept.join("\n");
    fence_block("uw", &body)
}

fn fence_block(info: &str, body: &str) -> String {
    let mut longest = 0usize;
    let mut run = 0usize;
    for ch in body.chars() {
        if ch == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{info}\n{}\n{fence}", body.trim_end_matches('\n'))
}

fn escape_inline(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '`' => '\'',
            '\n' | '\r' => ' ',
            '\0' => ' ',
            other => other,
        })
        .collect()
}

fn clean_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------------------------------
// Kit documentation for operations and hooks
// ---------------------------------------------------------------------------------------------

fn cached_kit_ops() -> &'static [uw_core::lower::kit::KitOp] {
    static OPS: OnceLock<Vec<uw_core::lower::kit::KitOp>> = OnceLock::new();
    OPS.get_or_init(uw_core::lower::kit::kit_ops)
}

fn op_kit_docs(name: &str) -> Option<String> {
    let mut blocks: Vec<String> = Vec::new();
    let mut described = false;
    if let Some((short, long)) = uw_core::lower::kit::op_doc(name) {
        let short = clean_line(short);
        let long = clean_line(long);
        if !long.is_empty() && long != short {
            blocks.push(format!("**Kit belgesi:** {long}"));
        } else if !short.is_empty() {
            blocks.push(format!("**Kit belgesi:** {short}"));
        }
        described = true;
    }
    if let Some(op) = cached_kit_ops().iter().find(|op| op.native == name) {
        described = true;
        let mut meta: Vec<String> = Vec::new();
        if !op.easy.is_empty() && op.easy != name {
            meta.push(format!("**UW kolay yazım:** `{}`", escape_inline(&op.easy)));
        }
        if !op.params.is_empty() {
            let params: Vec<String> = op
                .params
                .iter()
                .map(|param| {
                    let optional = op.doc.contains(&format!("[{param}]"));
                    if optional {
                        format!("`{param}` (isteğe bağlı)")
                    } else {
                        format!("`{param}`")
                    }
                })
                .collect();
            meta.push(format!("**Parametreler:** {}", params.join(", ")));
        }
        if !op.kind.is_empty() {
            meta.push(format!("**Tür:** `{}`", escape_inline(&op.kind)));
        }
        if !meta.is_empty() {
            blocks.push(meta.join("  \n"));
        }
    }
    let section = crate::anlam::get().section(&[name], true);
    for line in section.lines() {
        let trimmed = line.trim();
        if let Some(note) = trimmed.strip_prefix("kit note:") {
            blocks.push(format!("**Kit notu:** {}", clean_line(note)));
            described = true;
        } else if let Some(fix) = trimmed.strip_prefix("trap fix:") {
            blocks.push(format!("**Çözüm:** {}", clean_line(fix)));
            described = true;
        } else if let Some(kind_short) = trimmed.strip_prefix("kit:") {
            // Only add a short meaning if the ops.json text above was absent.
            if !described {
                blocks.push(format!("**Kit belgesi:** {}", clean_line(kind_short)));
                described = true;
            }
        }
    }
    if blocks.is_empty() {
        None
    } else {
        Some(blocks.join("\n\n"))
    }
}

static HOOK_META_JSON: &str = include_str!("../../../../kit-meta/anlam/kancalar/game.json");

fn hook_meta(script: &str) -> Option<&'static Value> {
    static META: OnceLock<Value> = OnceLock::new();
    let value = META.get_or_init(|| serde_json::from_str(HOOK_META_JSON).unwrap_or(Value::Null));
    value.get(script)
}

fn hook_param_channel_label(channel: &str) -> String {
    match channel.strip_prefix("store_script_param_") {
        Some(n) => format!("param{n}"),
        None => channel.to_owned(),
    }
}

fn hook_docs(script: &str) -> Option<String> {
    let hook = uw_core::lower::kit::engine_hook(script);
    let meta = hook_meta(script);
    if hook.is_none() && meta.is_none() {
        return None;
    }
    let mut blocks: Vec<String> = Vec::new();
    if let Some(meta) = meta {
        if let Some(when) = meta.get("ne_zaman").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
            blocks.push(format!("**Kit belgesi — ne zaman:** {}", clean_line(when)));
        }
        if let Some(params) = meta.get("motor_verir").and_then(Value::as_array)
            && !params.is_empty()
        {
            let mut lines = vec!["**Motorun verdiği parametreler:**".to_owned()];
            for param in params {
                let label = hook_param_channel_label(param.get("kanal").and_then(Value::as_str).unwrap_or(""));
                let ad = param.get("ad").and_then(Value::as_str).unwrap_or("");
                let tur = param.get("tur").and_then(Value::as_str).unwrap_or("");
                let suffix = if tur.is_empty() { String::new() } else { format!(" (`{tur}`)") };
                lines.push(format!("- `{label}` — {}{suffix}", clean_line(ad)));
            }
            blocks.push(lines.join("\n"));
        }
        if let Some(outputs) = meta.get("motor_bekler").and_then(Value::as_array)
            && !outputs.is_empty()
        {
            let mut lines = vec!["**Motorun beklediği:**".to_owned()];
            for output in outputs {
                let channel = output.get("kanal").and_then(Value::as_str).unwrap_or("");
                let meaning = output.get("anlam").and_then(Value::as_str).unwrap_or("");
                lines.push(format!("- `{channel}` — {}", clean_line(meaning)));
            }
            blocks.push(lines.join("\n"));
        }
        if let Some(does) = meta.get("native_ne_yapar").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
            blocks.push(format!("**Native ne yapar:** {}", clean_line(does)));
        }
        if let Some(evidence) = meta.get("kanit").and_then(Value::as_array) {
            let refs: Vec<String> = evidence
                .iter()
                .filter_map(Value::as_str)
                .map(|line| format!("`{}`", escape_inline(line)))
                .collect();
            if !refs.is_empty() {
                blocks.push(format!("**Kanıt:** {}", refs.join(", ")));
            }
        }
    }
    if let Some(hook) = hook {
        if !hook.comment.is_empty() {
            blocks.push(format!(
                "**Kit yorumu (`kit-meta/hooks.toml`):**\n\n{}",
                fence_block("text", &hook.comment.join("\n"))
            ));
        }
        let channels = if hook.channels.is_empty() {
            "(yok)".to_owned()
        } else {
            hook.channels.iter().map(|channel| format!("`{channel}`")).collect::<Vec<_>>().join(", ")
        };
        blocks.push(format!("**Kanallar:** {channels}"));
        let source = match hook.source {
            uw_core::lower::kit::HookSource::Kit => "kit-meta/hooks.toml",
            uw_core::lower::kit::HookSource::EngineOnly => "kit-meta/engine_hooks.toml (engine-only)",
        };
        blocks.push(format!("**Kaynak:** `{source}`"));
    }
    if blocks.is_empty() {
        None
    } else {
        Some(blocks.join("\n\n"))
    }
}

fn hook_param_markdown(script: &str, index: usize, written: &str) -> Option<String> {
    let hook = uw_core::lower::kit::engine_hook(script);
    let meta = hook_meta(script);
    let param = meta.and_then(|meta| meta.get("motor_verir")).and_then(Value::as_array).and_then(|params| params.get(index));
    if hook.is_none() && param.is_none() {
        return None;
    }
    let tur = param.and_then(|param| param.get("tur")).and_then(Value::as_str).unwrap_or("");
    let decl = if tur.is_empty() {
        format!("(kanca parametresi) {written}")
    } else {
        format!("(kanca parametresi) {written}: {tur}")
    };
    let mut blocks = vec![docs::code_block(&decl)];
    if let Some(param) = param {
        let channel = param.get("kanal").and_then(Value::as_str).unwrap_or("");
        let label = hook_param_channel_label(channel);
        let ad = param.get("ad").and_then(Value::as_str).unwrap_or("");
        blocks.push(format!("**Kanca parametresi `{label}`:** {}", clean_line(ad)));
    } else if let Some(hook) = hook {
        let key = format!("param{}", index + 1);
        let arg_key = format!("arg{}", index + 1);
        let line = hook.comment.iter().find(|line| {
            let lower = line.to_ascii_lowercase();
            lower.contains(&key) || lower.contains(&arg_key)
        });
        if let Some(line) = line {
            blocks.push(format!("**Kit yorumu:** {}", clean_line(line)));
        }
    }
    blocks.push(format!("**Kanca:** `script.{script}`"));
    Some(blocks.join("\n\n"))
}

// ---------------------------------------------------------------------------------------------
// Text helpers: tokens, comments/strings, hook header parameters, override detection
// ---------------------------------------------------------------------------------------------

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '.')
}

/// Every token on a line: word characters (`name`, `kind.name`), with attached `#n` and `[n]`
/// suffixes (as the lexer attaches `#<digits>` to an identifier). Returns char columns.
fn tokens_on_line(line: &str) -> Vec<(String, usize, usize)> {
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < n {
        if is_word_char(chars[i]) {
            let start = i;
            while i < n && is_word_char(chars[i]) {
                i += 1;
            }
            if i < n && chars[i] == '#' && i + 1 < n && chars[i + 1].is_ascii_digit() {
                i += 1;
                while i < n && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < n && chars[i] == '[' {
                let mut j = i + 1;
                while j < n && chars[j].is_ascii_digit() {
                    j += 1;
                }
                if j < n && chars[j] == ']' && j > i + 1 {
                    i = j + 1;
                }
            }
            // Trim trailing dots from chains like `foo.` (a hole, not a name).
            let mut end = i;
            while end > start && chars[end - 1] == '.' {
                end -= 1;
            }
            if end > start {
                let text: String = chars[start..end].iter().collect();
                out.push((text, start, end));
            }
        } else {
            i += 1;
        }
    }
    out
}

fn token_at_line(line: &str, character: usize) -> Option<(String, usize, usize)> {
    let tokens = tokens_on_line(line);
    tokens
        .iter()
        .find(|(_, start, end)| character > *start && character <= *end)
        .or_else(|| tokens.iter().find(|(_, start, end)| character >= *start && character < *end))
        .or_else(|| tokens.iter().find(|(_, start, end)| character == *start && *start == *end))
        .cloned()
}

/// Whether a character column is outside comments and string literals.
fn position_is_code(line: &str, character: usize) -> bool {
    let chars: Vec<char> = line.chars().collect();
    let mut in_string = false;
    let mut escaped = false;
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            if i == character {
                return false;
            }
            i += 1;
            continue;
        }
        if ch == '"' {
            if i == character {
                return false;
            }
            in_string = true;
            i += 1;
            continue;
        }
        if ch == '/' && chars.get(i + 1) == Some(&'/') {
            return character < i;
        }
        if i == character {
            return true;
        }
        i += 1;
    }
    true
}

/// A parameter name inside `override script.<hook>(name, …)` or `on game.<hook>(name, …)`;
/// returns (hook script, 0-based parameter index, identifier written).
fn hook_param_at(line_text: &str, character: usize) -> Option<(String, usize, String)> {
    let chars: Vec<char> = line_text.chars().collect();
    let trimmed_start = chars.iter().position(|ch| !ch.is_whitespace())?;
    let rest: String = chars[trimmed_start..].iter().collect();
    let is_override = rest.starts_with("override ");
    let is_on = rest.starts_with("on ") || rest.starts_with("on\t");
    if !is_override && !is_on {
        return None;
    }
    // Stop at a comment.
    let code_end = find_comment_start(&chars).unwrap_or(chars.len());
    let open = (trimmed_start..code_end).find(|&i| chars[i] == '(')?;
    let close = (open..code_end).find(|&i| chars[i] == ')')?;
    if character <= open || character > close {
        return None;
    }
    let header: String = chars[trimmed_start..open].iter().collect();
    let header = header.trim_end();
    let script = if is_override {
        header.strip_prefix("override")?.trim_start().strip_prefix("script.")?.to_owned()
    } else {
        let target = header.strip_prefix("on")?.trim_start();
        format!("game_{}", target.strip_prefix("game.")?)
    };
    if script.is_empty() || !script.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    // Split the parameter list by top-level commas (keeping char columns).
    let mut params: Vec<(usize, usize)> = Vec::new();
    let mut depth = 0i32;
    let mut seg_start = open + 1;
    for (i, ch) in chars.iter().enumerate().take(close).skip(open + 1) {
        match ch {
            '(' | '[' | '<' => depth += 1,
            ')' | ']' | '>' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                params.push((seg_start, i));
                seg_start = i + 1;
            }
            _ => {}
        }
    }
    params.push((seg_start, close));
    for (index, (start, end)) in params.iter().enumerate() {
        let mut ident_start = *start;
        while ident_start < *end && chars[ident_start].is_whitespace() {
            ident_start += 1;
        }
        let mut ident_end = ident_start;
        while ident_end < *end && (chars[ident_end].is_alphanumeric() || chars[ident_end] == '_') {
            ident_end += 1;
        }
        if ident_end > ident_start && character > ident_start && character <= ident_end {
            let written: String = chars[ident_start..ident_end].iter().collect();
            return Some((script.clone(), index, written));
        }
    }
    None
}

fn find_comment_start(chars: &[char]) -> Option<usize> {
    let mut in_string = false;
    let mut escaped = false;
    for (i, ch) in chars.iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if *ch == '\\' {
                escaped = true;
            } else if *ch == '"' {
                in_string = false;
            }
            continue;
        }
        if *ch == '"' {
            in_string = true;
            continue;
        }
        if *ch == '/' && chars.get(i + 1) == Some(&'/') {
            return Some(i);
        }
    }
    None
}

/// Every `override` target already written in `text` (normalized, lower-case): parsed from the
/// AST when possible, else a conservative line scan for a buffer in progress.
fn existing_override_targets(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if let Ok(file) = uw_core::parse("doc", "doc.uw", text) {
        for item in &file.items {
            if let uw_core::ast::Item::Override { target, index, .. } = item {
                let mut name = target
                    .parts
                    .iter()
                    .map(|part| part.text.as_str())
                    .collect::<Vec<_>>()
                    .join(".");
                if let Some((n, _)) = index {
                    name.push_str(&format!("[{n}]"));
                }
                out.insert(name.to_ascii_lowercase());
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    for line in text.lines() {
        let code = line.split("//").next().unwrap_or(line);
        let trimmed = code.trim_start();
        let Some(rest) = trimmed.strip_prefix("override") else { continue };
        let rest = rest.trim_start();
        let candidate: String = rest
            .chars()
            .take_while(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '.' | '#' | '[' | ']'))
            .collect();
        if !candidate.is_empty() && candidate != rest {
            out.insert(candidate.to_ascii_lowercase());
        }
    }
    out
}

fn document_end(text: &str) -> (usize, usize) {
    let line_count = text.split('\n').count();
    let last_line = text.rsplit('\n').next().unwrap_or("");
    (line_count.saturating_sub(1), last_line.chars().count())
}

fn looks_native(token: &str) -> bool {
    token.contains('_') || token.contains('.')
}

fn native_suggestion(ctx: &NativeCtx, token: &str) -> Option<String> {
    let atlas = &ctx.model.atlas;
    if let Some((first, rest)) = token.split_once('.') {
        if let Some(table) = kind_table(first) {
            let names: Vec<String> = atlas
                .tables
                .get(table)
                .into_iter()
                .flat_map(|table| table.entries.iter())
                .filter_map(entry_name)
                .map(str::to_owned)
                .collect();
            if let Some(found) = uw_diag::suggest(rest, names.iter().map(String::as_str)) {
                return Some(format!("{first}.{found}"));
            }
        }
        return None;
    }
    let mut prefixes: Vec<(&str, &str)> = atlas
        .tables
        .iter()
        .filter_map(|(table, info)| info.id_prefix.as_deref().map(|prefix| (prefix, table.as_str())))
        .collect();
    prefixes.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    if let Some(found) = prefixes.iter().find(|(prefix, _)| token.starts_with(*prefix)) {
        let (prefix, table) = *found;
        let stem = &token[prefix.len()..];
        let names: Vec<String> = atlas
            .tables
            .get(table)
            .into_iter()
            .flat_map(|table| table.entries.iter())
            .filter_map(entry_name)
            .map(str::to_owned)
            .collect();
        if let Some(found) = uw_diag::suggest(stem, names.iter().map(String::as_str)) {
            return Some(format!("{prefix}{found}"));
        }
    }
    let mut candidates: Vec<String> = atlas.ops.iter().map(|op| op.name.clone()).collect();
    candidates.extend(uw_core::lower::kit::engine_hooks().iter().map(|hook| hook.script.clone()));
    uw_diag::suggest(token, candidates.iter().map(String::as_str))
}

// ---------------------------------------------------------------------------------------------
// Override templates (DIL_V1 §12.2, ROADMAP E11)
// ---------------------------------------------------------------------------------------------

struct OverrideSpec {
    title: String,
    kind: &'static str,
    target: String,
    body: String,
}

fn wrap_spec(target: &str, title: String) -> OverrideSpec {
    OverrideSpec {
        title,
        kind: "refactor.rewrite",
        target: target.to_owned(),
        body: format!("override {target} {{\n    native()\n}}"),
    }
}

fn disable_spec(target: &str, title: String) -> OverrideSpec {
    OverrideSpec {
        title,
        kind: "refactor.rewrite",
        target: target.to_owned(),
        body: format!("override {target} when false"),
    }
}

fn record_spec(target: &str, kind_name: &str) -> OverrideSpec {
    OverrideSpec {
        title: format!("Override Native {kind_name}: {target}"),
        kind: "refactor.rewrite",
        target: target.to_owned(),
        body: format!("override {target} {{\n    // TODO: add the fields to change\n}}"),
    }
}

fn specs_for_hit(ctx: &NativeCtx, hit: &Resolved) -> Vec<OverrideSpec> {
    let atlas = &ctx.model.atlas;
    match hit {
        Resolved::Entry { table, index, .. } => {
            let Some(entry) = entry_at(atlas, table, *index) else { return Vec::new() };
            match table.as_str() {
                "scripts" => {
                    let Some(key) = resolved_entry_key(atlas, table, entry) else { return Vec::new() };
                    let target = format!("script.{key}");
                    vec![
                        wrap_spec(&target, format!("Override Native script: wrap {target} with native()")),
                        disable_spec(&target, format!("Override Native script: disable {target} (when false)")),
                    ]
                }
                "menus" => {
                    let Some(key) = resolved_entry_key(atlas, table, entry) else { return Vec::new() };
                    let target = format!("menu.{key}");
                    vec![wrap_spec(&target, format!("Override Native menu: wrap {target} enter block with native()"))]
                }
                "dialogs" => {
                    let Some((state, line)) = dialog_key(atlas, entry) else { return Vec::new() };
                    let target = format!("dialog.{state}[{line}]");
                    vec![
                        wrap_spec(&target, format!("Override Native dialog line: wrap {target} with native()")),
                        disable_spec(&target, format!("Override Native dialog line: disable {target} (when false)")),
                    ]
                }
                "triggers" | "simple_triggers" => {
                    let kind = table_kind(table).unwrap_or(table);
                    let target = format!("{kind}[{}]", entry.index);
                    vec![
                        wrap_spec(&target, format!("Override Native {kind}: wrap {target} with native()")),
                        disable_spec(&target, format!("Override Native {kind}: disable {target} (when false)")),
                    ]
                }
                _ => {
                    let Some(kind) = table_kind(table) else { return Vec::new() };
                    let Some(key) = resolved_entry_key(atlas, table, entry) else { return Vec::new() };
                    let target = format!("{kind}.{key}");
                    vec![record_spec(&target, kind)]
                }
            }
        }
        Resolved::DialogState { state, line: Some(line), .. } => {
            let target = format!("dialog.{state}[{line}]");
            vec![
                wrap_spec(&target, format!("Override Native dialog line: wrap {target} with native()")),
                disable_spec(&target, format!("Override Native dialog line: disable {target} (when false)")),
            ]
        }
        Resolved::DialogState { state, line: None, .. } => {
            // Without a line number an override would target the wrong line; no edit is offered.
            let _ = state;
            Vec::new()
        }
        Resolved::MenuOption { menu, option, .. } => {
            let target = format!("menu.{menu}.{option}");
            vec![
                wrap_spec(&target, format!("Override Native menu option: wrap {target} with native()")),
                disable_spec(&target, format!("Override Native menu option: disable {target} (when false)")),
            ]
        }
        Resolved::Indexed { table, index, .. } => {
            if !matches!(table.as_str(), "triggers" | "simple_triggers") {
                return Vec::new();
            }
            let kind = table_kind(table).unwrap_or(table);
            let target = format!("{kind}[{index}]");
            vec![
                wrap_spec(&target, format!("Override Native {kind}: wrap {target} with native()")),
                disable_spec(&target, format!("Override Native {kind}: disable {target} (when false)")),
            ]
        }
        Resolved::Trigger { table, index, trigger_index, kind, .. } => {
            let Some(entry) = entry_at(atlas, table.as_str(), *index) else { return Vec::new() };
            let Some(key) = resolved_entry_key(atlas, table.as_str(), entry) else { return Vec::new() };
            let target = format!("{kind}.{key}[{trigger_index}]");
            vec![
                wrap_spec(&target, format!("Override Native {kind} trigger: wrap {target} with native()")),
                disable_spec(&target, format!("Override Native {kind} trigger: disable {target} (when false)")),
            ]
        }
        Resolved::Op { .. } => Vec::new(),
        Resolved::Hook { script } => {
            if let Some((table, entry)) = entries_by_name(atlas, "scripts", script).into_iter().next() {
                let Some(key) = resolved_entry_key(atlas, table.as_str(), entry) else { return Vec::new() };
                let target = format!("script.{key}");
                return vec![
                    wrap_spec(&target, format!("Override Native script: wrap {target} with native()")),
                    disable_spec(&target, format!("Override Native script: disable {target} (when false)")),
                ];
            }
            let target = format!("script.{script}");
            // An engine-only hook has no Native body to wrap; `when false` still builds an
            // empty script of that name (checked by `uw_core::lower::items::override_item`).
            vec![disable_spec(&target, format!("Override Native hook: disable {target} (when false)"))]
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Explain lookup for an exact entry
// ---------------------------------------------------------------------------------------------

fn entry_query(ctx: &NativeCtx, table: &str, index: usize) -> Option<String> {
    let info = ctx.model.atlas.tables.get(table)?;
    let entry = info.entries.get(index)?;
    let mut candidates: Vec<String> = Vec::new();
    if let Some(id) = &entry.id {
        candidates.push(id.clone());
        let total = entry_name(entry)
            .map(|name| info.entries.iter().filter(|other| entry_name(other).is_some_and(|n| n.eq_ignore_ascii_case(name))).count())
            .unwrap_or(1);
        if total > 1 {
            if let Some(key) = resolved_entry_key(&ctx.model.atlas, table, entry) {
                candidates.push(format!("{id}{}", &key[key.find('#').unwrap_or(key.len())..]));
            }
        }
    }
    if let Some(key) = resolved_entry_key(&ctx.model.atlas, table, entry) {
        if let Some(prefix) = &info.id_prefix {
            candidates.push(format!("{prefix}{key}"));
        }
        candidates.push(format!("{}.{}", table_kind(table).unwrap_or(table), key));
    }
    for candidate in candidates {
        if let Some(crate::model::Target::Entry { table: found_table, index: found_index }) =
            ctx.model.resolve(&candidate)
            && found_table == table
            && found_index == index
        {
            return Some(candidate);
        }
    }
    None
}

fn entry_explain(ctx: &NativeCtx, table: &str, index: usize) -> Option<String> {
    let query = entry_query(ctx, table, index)?;
    let text = crate::explain::explain(&ctx.model, &query, false).ok()?;
    if text.trim().is_empty() {
        return None;
    }
    Some(docs::format_explain_markdown(&text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uw_atlas::Atlas;

    const TEST_ATLAS: &str = r#"{
      "schema": 1, "kit_hash": "l11", "ops": [
        {"name":"call_script","code":1,"line":14,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
        {"name":"jump_to_menu","code":2060,"line":30,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
        {"name":"assign","code":2133,"line":40,"signature":"","lhs":true,"can_fail":false,"global_lhs":false}
      ], "hooks": ["game_start"], "ranges": [],
      "tables": {
        "scripts": {"module":"module_scripts","var":"scripts","id_file":"ID_scripts","id_prefix":"script_","ref_tag":"script",
          "entries": [
            {"index":0,"name":"game_start","id":"script_game_start","dup":null,"line":31,"value":{"list":["game_start",{"list":[[2060,"mnu_camp"]]}]}},
            {"index":1,"name":"helper","id":"script_helper","dup":null,"line":50,"value":{"list":["helper",{"list":[]}]}}
          ]},
        "menus": {"module":"module_game_menus","var":"game_menus","id_file":"ID_menus","id_prefix":"menu_","ref_tag":"mnu",
          "entries": [
            {"index":0,"name":"camp","id":"menu_camp","dup":null,"line":20,"value":{"list":["camp",4096,"Camp text","none",{"list":[]},{"list":[["camp_wait",{"list":[]},"Wait here",{"list":[]}]]}]}}
          ]},
        "items": {"module":"module_items","var":"items","id_file":"ID_items","id_prefix":"itm_","ref_tag":"itm",
          "entries": [
            {"index":0,"name":"tutorial_sword","id":null,"dup":1,"line":13,"value":{"list":["tutorial_sword","Sword","Sword",4194306]}},
            {"index":1,"name":"tutorial_sword","id":"itm_tutorial_sword","dup":2,"line":128,"value":{"list":["tutorial_sword","Sword","Sword",12976130]}}
          ]},
        "dialogs": {"module":"module_dialogs","var":"dialogs","id_file":null,"id_prefix":null,"ref_tag":null,
          "entries": [
            {"index":0,"name":null,"id":null,"dup":null,"line":188,"value":{"list":["anyone","start",{"list":[]},"Hello","close_window",{"list":[[2060,"mnu_camp"]]}]}}
          ]},
        "triggers": {"module":"module_triggers","var":"triggers","id_file":null,"id_prefix":null,"ref_tag":null,
          "entries": [{"index":0,"name":null,"id":null,"dup":null,"line":10,"value":{"list":[0.1,0,0,{"list":[]},{"list":[]}]}}]},
        "simple_triggers": {"module":"module_simple_triggers","var":"simple_triggers","id_file":null,"id_prefix":null,"ref_tag":null,
          "entries": [{"index":0,"name":null,"id":null,"dup":null,"line":5,"value":{"list":[1,{"list":[]}]}}]},
        "mission_templates": {"module":"module_mission_templates","var":"mission_templates","id_file":"ID_mission_templates","id_prefix":"mst_","ref_tag":"mt",
          "entries": [{"index":0,"name":"town_default","id":"mst_town_default","dup":null,"line":70,"value":{"list":["town_default",0,-1,{},0,{"list":[[1,0,0,{"list":[]},{"list":[]}]]}]}}]},
        "presentations": {"module":"module_presentations","var":"presentations","id_file":"ID_presentations","id_prefix":"prsnt_","ref_tag":"prsnt",
          "entries": [{"index":0,"name":"box","id":"prsnt_box","dup":null,"line":80,"value":{"list":["box",1,53,{"list":[[1,0,0,{"list":[]},{"list":[]}]]}]}}]},
        "parties": {"module":"module_parties","var":"parties","id_file":"ID_parties","id_prefix":"p_","ref_tag":"p",
          "entries": [{"index":0,"name":"town_6","id":"p_town_6","dup":null,"line":82,"value":{"list":["p_town_6","Praven"]}}]}
      }
    }"#;

    fn ctx() -> NativeCtx {
        NativeCtx::from_atlas(Atlas::from_str(TEST_ATLAS).expect("test atlas"))
    }

    #[test]
    fn split_suffix_handles_hash_and_brackets() {
        assert_eq!(split_suffix("item.tutorial_sword#2"), ("item.tutorial_sword", Some(2), None));
        assert_eq!(split_suffix("dialog.start[3]"), ("dialog.start", None, Some(3)));
        assert_eq!(split_suffix("troop.swadian_recruit"), ("troop.swadian_recruit", None, None));
        assert_eq!(split_suffix("trigger[0]"), ("trigger", None, Some(0)));
    }

    #[test]
    fn tokens_include_attached_suffixes_and_hook_parameters_are_found() {
        let line = "new troop.x like swadian_recruit { item.practice_sword#2 }";
        let tokens = tokens_on_line(line);
        assert!(tokens.iter().any(|(text, _, _)| text == "item.practice_sword#2"), "{tokens:?}");
        let line = "override script.game_get_troop_wage(troop, party) -> number {";
        assert_eq!(hook_param_at(line, 40), Some(("game_get_troop_wage".to_owned(), 0, "troop".to_owned())));
        assert_eq!(hook_param_at(line, 47), Some(("game_get_troop_wage".to_owned(), 1, "party".to_owned())));
        assert!(hook_param_at(line, 10).is_none());
        let on_line = "on game.get_troop_wage(t: troop, p) when t == 1 {";
        assert_eq!(hook_param_at(on_line, 24), Some(("game_get_troop_wage".to_owned(), 0, "t".to_owned())));
        assert_eq!(hook_param_at(on_line, 34), Some(("game_get_troop_wage".to_owned(), 1, "p".to_owned())));
        // The type annotation after `:` is not the parameter name.
        assert!(hook_param_at(on_line, 29).is_none());
    }

    #[test]
    fn position_in_comment_or_string_is_not_code() {
        assert!(!position_is_code("let x = 1 // troop.swadian_recruit", 20));
        assert!(!position_is_code("let x = \"troop.swadian_recruit\"", 12));
        assert!(position_is_code("let x = troop.swadian_recruit", 12));
    }

    #[test]
    fn resolves_dotted_kit_ids_hooks_ops_and_dialog_lines() {
        let ctx = ctx();
        let hero = resolve_refs(&ctx, "script.game_start", false);
        assert_eq!(hero.len(), 1);
        assert!(matches!(&hero[0], Resolved::Entry { table, index: 0, .. } if table == "scripts"));
        let kit_id = resolve_refs(&ctx, "p_town_6", false);
        assert!(matches!(&kit_id[0], Resolved::Entry { table, index: 0, .. } if table == "parties"));
        let hook = resolve_refs(&ctx, "game.get_troop_wage", false);
        assert_eq!(hook, vec![Resolved::Hook { script: "game_get_troop_wage".to_owned() }]);
        let op = resolve_refs(&ctx, "call_script", false);
        assert_eq!(op, vec![Resolved::Op { name: "call_script".to_owned() }]);
        let dialog = resolve_refs(&ctx, "dialog.start[0]", false);
        assert!(matches!(&dialog[0], Resolved::DialogState { state, line: Some(0), count: 1, .. } if state == "start"));
        let bad_index = resolve_refs(&ctx, "dialog.start[9]", false);
        assert!(bad_index.is_empty());
        let bare = resolve_refs(&ctx, "swadian_recruit", false);
        assert!(bare.is_empty());
        let trigger = resolve_refs(&ctx, "mission_template.town_default[0]", false);
        assert!(matches!(&trigger[0], Resolved::Trigger { table, trigger_index: 0, .. } if table == "mission_templates"));
        let out_of_range = resolve_refs(&ctx, "mission_template.town_default[3]", false);
        assert!(out_of_range.is_empty());
    }

    #[test]
    fn duplicate_record_names_produce_one_hit_per_occurrence() {
        let ctx = ctx();
        let hits = resolve_refs(&ctx, "item.tutorial_sword", false);
        assert_eq!(hits.len(), 2, "{hits:?}");
        assert!(matches!(&hits[0], Resolved::Entry { index: 0, occurrence: Some(1), total: 2, .. }));
        assert!(matches!(&hits[1], Resolved::Entry { index: 1, occurrence: Some(2), total: 2, .. }));
        let one = resolve_refs(&ctx, "item.tutorial_sword#2", false);
        assert!(matches!(&one[0], Resolved::Entry { index: 1, occurrence: Some(2), .. }));
    }

    #[test]
    fn override_specs_use_the_language_override_forms() {
        let ctx = ctx();
        let specs = specs_for_hit(&ctx, &resolve_refs(&ctx, "script.game_start", false)[0]);
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[0].target, "script.game_start");
        assert_eq!(specs[0].body, "override script.game_start {\n    native()\n}");
        assert_eq!(specs[0].kind, "refactor.rewrite");
        assert_eq!(specs[1].body, "override script.game_start when false");

        let menu = specs_for_hit(&ctx, &resolve_refs(&ctx, "menu.camp", false)[0]);
        assert_eq!(menu[0].body, "override menu.camp {\n    native()\n}");

        let items = resolve_refs(&ctx, "item.tutorial_sword", false);
        let first = specs_for_hit(&ctx, &items[0]);
        assert_eq!(first[0].target, "item.tutorial_sword#1");
        assert!(first[0].body.starts_with("override item.tutorial_sword#1 {"));
        assert!(first[0].body.contains("// TODO"));
        let second = specs_for_hit(&ctx, &items[1]);
        assert_eq!(second[0].target, "item.tutorial_sword#2");

        let dialog = specs_for_hit(&ctx, &resolve_refs(&ctx, "dialog.start[0]", false)[0]);
        assert_eq!(dialog[0].body, "override dialog.start[0] {\n    native()\n}");
        assert_eq!(dialog[1].body, "override dialog.start[0] when false");

        let state_only = resolve_refs(&ctx, "dialog.start", false);
        assert!(specs_for_hit(&ctx, &state_only[0]).is_empty(), "no line number: no edit");

        let trigger = specs_for_hit(&ctx, &resolve_refs(&ctx, "trigger[0]", false)[0]);
        assert_eq!(trigger[0].body, "override trigger[0] {\n    native()\n}");
        let simple = specs_for_hit(&ctx, &resolve_refs(&ctx, "simple_trigger[0]", false)[0]);
        assert_eq!(simple[1].body, "override simple_trigger[0] when false");

        let mt = specs_for_hit(&ctx, &resolve_refs(&ctx, "mission_template.town_default[0]", false)[0]);
        assert_eq!(mt[0].target, "mission_template.town_default[0]");
        let mt_record = specs_for_hit(&ctx, &resolve_refs(&ctx, "mission_template.town_default", false)[0]);
        assert_eq!(mt_record[0].target, "mission_template.town_default");
        assert!(mt_record[0].body.contains("// TODO"));

        assert!(specs_for_hit(&ctx, &resolve_refs(&ctx, "call_script", false)[0]).is_empty());
        let engine_only = specs_for_hit(&ctx, &Resolved::Hook { script: "game_character_screen_requested".to_owned() });
        assert_eq!(engine_only.len(), 1);
        assert_eq!(engine_only[0].body, "override script.game_character_screen_requested when false");
    }

    #[test]
    fn view_summary_is_fenced_truncated_and_uses_the_real_renderer() {
        let ctx = ctx();
        let docs = NativeDocs::from_atlas(Atlas::from_str(TEST_ATLAS).expect("test atlas"));
        let summary = docs.view_summary(&ctx, "dialog.start[0]", Some("module_dialogs.py:188")).expect("view summary");
        assert!(summary.contains("**uw view:** `uw view dialog.start[0]`"), "{summary}");
        assert!(summary.contains("module_dialogs.py:188"), "{summary}");
        assert!(summary.contains("Hello"), "view body: {summary}");
        assert!(summary.contains("```uw"), "{summary}");
        let item = docs.view_summary(&ctx, "item.tutorial_sword#2", Some("module_items.py:128")).expect("item view");
        assert!(item.contains("Practice") || item.contains("Sword"), "{item}");
        let long_text = (0..50).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let short = summarize_view(&long_text, "script.long");
        assert!(short.contains("more line(s)"), "{short}");
        assert!(short.contains("uw view script.long"), "{short}");
        assert!(short.lines().count() < 30, "{short}");
        let with_fence = summarize_view("text with ``` inside", "item.x");
        assert!(with_fence.starts_with("````uw"), "fence must outrun content: {with_fence}");
        let very_long = summarize_view(&"x".repeat(5000), "item.long");
        assert!(very_long.starts_with("```uw\n"), "truncated line stays fenced: {very_long}");
        assert!(very_long.ends_with("\n```"), "{very_long}");
        assert!(very_long.contains("truncated"), "{very_long}");
        assert!(docs.view_summary(&ctx, "troop.missing", None).is_none());
    }

    #[test]
    fn existing_overrides_are_detected_from_ast_and_fallback_scan() {
        let text = "var x = 0\noverride script.game_start {\n  native()\n}\noverride item.tutorial_sword#2 { name \"X\" }\noverride trigger[0] when false\n";
        let found = existing_override_targets(text);
        assert!(found.contains("script.game_start"), "{found:?}");
        assert!(found.contains("item.tutorial_sword#2"), "{found:?}");
        assert!(found.contains("trigger[0]"), "{found:?}");
        let broken = "override menu.camp {";
        assert!(existing_override_targets(broken).contains("menu.camp"));
    }

    #[test]
    fn kit_docs_come_from_the_embedded_kit_files() {
        let op = op_kit_docs("troop_add_item").expect("op docs");
        assert!(op.contains("bayrak") || op.contains("envanter") || op.contains("eşya") || op.contains("Kit belgesi"), "{op}");
        assert!(op.contains("troop_id") || op.contains("Parametreler"), "{op}");
        let hook = hook_docs("game_get_troop_wage").expect("hook docs");
        assert!(hook.contains("motor") || hook.contains("Kanallar"), "{hook}");
        assert!(hook.contains("script_get") || hook.contains("game_get_troop_wage") || hook.contains("module_scripts.py"), "{hook}");
        let param = hook_param_markdown("game_get_troop_wage", 0, "troop").expect("param docs");
        assert!(param.contains("param1"), "{param}");
        assert!(param.contains("troop"), "{param}");
    }

    #[test]
    fn markdown_helpers_escape_inline_code_and_choose_longer_fences() {
        assert_eq!(escape_inline("a`b\nc"), "a'b c");
        let fenced = fence_block("uw", "a\nb");
        assert_eq!(fenced, "```uw\na\nb\n```");
        let fenced = fence_block("uw", "x ``` y");
        assert!(fenced.starts_with("````uw"), "{fenced}");
    }
}
