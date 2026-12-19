//! Golden net of the core lowering (ROADMAP B0.1): every folder under `tests/golden/` holds an
//! `input.uw` and the expected text of its lowering, `expected.ops` (every script, trigger, menu,
//! dialog line, presentation, … with its operations, or the errors) and `expected.lock` (the
//! `slots.lock` the build would write back).
//!
//! `input.uw` is one feature named after the case folder; lines `//== feature <name>` split it into
//! several features (the text after each marker, up to the next one, is that feature's file). The
//! atlas is the small inline one of `common/`, or, with a `kit_atlas` marker file, the stripped kit
//! atlas in `tests/fixtures/` (no kit dump needed either way).
//!
//! An optional `input.lock` is the `slots.lock` of an earlier build (a case about growth: old places must stay).
//!
//! Every case is also lowered twice: the two dumps must be byte-identical (U14 determinism).
//!
//! The parsed files are also run through the checker (`check_file_with` over the embedded kit
//! data, B1.2) and their findings join the dump (W6-9): a `== diagnostics` section appears only
//! when a case has a diagnostic other than the provisional assumed-number note (`W3`, U15 —
//! hundreds of those sit in ordinary cases, so dumping them would bury the real findings; a
//! census over the existing cases found zero others, which keeps their text byte-identical),
//! rendered in the `uw_diag` frame. A case with a `scale_dump` marker file additionally gets a
//! `== scales` section: every expression the checker walks, in written order, with the scale
//! `type_of_with` infers for it (the inference behind the checker's `Types` side table, which
//! stores no spans, so the harness pairs snippet and scale by walking the tree itself).
//!
//! After a deliberate change to the lowering, `UW_BLESS=1 cargo test -p uw_core --test golden`
//! rewrites the expected files from the current output. Blessing is not a way to make a test pass:
//! always read the diff it wrote (`git diff crates/uw_core/tests/golden`).

mod common;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use uw_atlas::Atlas;
use uw_core::ast::{Block, Expr, File, Item, Span, Stmt, TextPart, Wait};
use uw_core::check::{DiagKind, check_file_with};
use uw_core::lower::{CoreData, lower_locked};
use uw_core::slots::SlotLock;
use uw_core::ty::{KitData, type_of_with};
use uw_core::{Arg, EditAt, EditChange, Lowered, MissionTarget, Op, TriggerWhen};

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden");
const MARKER: &str = "//== feature ";

fn bless() -> bool {
    std::env::var_os("UW_BLESS").is_some_and(|v| !v.is_empty() && v != "0")
}

/// A CRLF checkout must not change the goldens.
fn norm(text: &str) -> String {
    text.replace("\r\n", "\n")
}

fn cases() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(GOLDEN)
        .expect("tests/golden exists")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs
}

/// The case's features as (feature, text).
fn sources(case: &Path) -> Vec<(String, String)> {
    let name = case.file_name().unwrap().to_string_lossy().into_owned();
    let text = norm(
        &fs::read_to_string(case.join("input.uw"))
            .unwrap_or_else(|e| panic!("{name}/input.uw: {e}")),
    );
    if !text.lines().any(|line| line.starts_with(MARKER)) {
        return vec![(name, text)];
    }
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        if let Some(feature) = line.strip_prefix(MARKER) {
            out.push((feature.trim().to_owned(), String::new()));
        } else if let Some((_, body)) = out.last_mut() {
            body.push_str(line);
            body.push('\n');
        } else {
            assert!(
                line.trim().is_empty() || line.trim_start().starts_with("//"),
                "{name}: text before the first `{MARKER}` line"
            );
        }
    }
    out
}

/// The stripped kit atlas (names, ids, op codes and constants of Module System 1.171; no kit text) for
/// cases with a `kit_atlas` marker file: real mod code such as the Alex features needs the whole kit
/// vocabulary. Made from `target/uw-staging/atlas.json` by keeping each entry's index, name, id and dup.
const KIT_ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json");

/// Each atlas is read once for all cases.
fn atlas_for(case: &Path) -> &'static Atlas {
    static KIT: OnceLock<Atlas> = OnceLock::new();
    static INLINE: OnceLock<Atlas> = OnceLock::new();
    if case.join("kit_atlas").is_file() {
        KIT.get_or_init(|| {
            Atlas::from_path(KIT_ATLAS).unwrap_or_else(|e| panic!("{KIT_ATLAS}: {e}"))
        })
    } else {
        INLINE.get_or_init(common::atlas)
    }
}

fn lower_case(
    sources: &[(String, String)],
    atlas: &Atlas,
    lock: &SlotLock,
) -> Result<Lowered, Vec<String>> {
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for (feature, text) in sources {
        match uw_core::parse(feature, &format!("features/{feature}.uw"), text) {
            Ok(file) => files.push(file),
            Err(errs) => errors.extend(errs.iter().map(|e| format!("parse {e}"))),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let data = CoreData::builtin().expect("the committed properties.toml is valid");
    lower_locked(&files, atlas, &data, lock)
        .map_err(|errs| errs.iter().map(|e| e.to_string()).collect())
}

fn arg(a: &Arg) -> String {
    match a {
        Arg::Int(n) => n.to_string(),
        Arg::Local(name) | Arg::Global(name) => name.clone(), // already `:x` / `$x`
        Arg::Reg(n) => format!("reg{n}"),
        Arg::Name(name) => name.clone(),
        Arg::ScriptIndex(name) => format!("script_index({name})"),
        Arg::Text(text) => format!("{text:?}"),
    }
}

/// Operations one per line, indented like the Module System source (`try_*` blocks).
fn ops(out: &mut String, indent: usize, list: &[Op]) {
    if list.is_empty() {
        let _ = writeln!(out, "{:indent$}(none)", "");
        return;
    }
    let mut depth = 0usize;
    for op in list {
        if op.name == "try_end" || op.name == "else_try" {
            depth = depth.saturating_sub(1);
        }
        let mut head = String::new();
        if op.neg {
            head.push_str("neg|");
        }
        if op.this_or_next {
            head.push_str("this_or_next|");
        }
        head.push_str(&op.name);
        let args: Vec<String> = op.args.iter().map(arg).collect();
        let pad = indent + 2 * depth;
        if args.is_empty() {
            let _ = writeln!(out, "{:pad$}{head}", "");
        } else {
            let _ = writeln!(out, "{:pad$}{head} {}", "", args.join(", "));
        }
        if op.name.starts_with("try_") && op.name != "try_end" || op.name == "else_try" {
            depth += 1;
        }
    }
}

fn section(out: &mut String, title: &str) {
    let _ = writeln!(out, "\n== {title}");
}

/// The text dump of a lowering: stable, one operation per line. `check_text` is the checker's
/// `== diagnostics` / `== scales` sections (see [`check_sections`]); empty for most cases.
fn dump(result: &Result<Lowered, Vec<String>>, check_text: &str) -> (String, String) {
    let lowered = match result {
        Ok(lowered) => lowered,
        Err(errors) => {
            let mut out = String::from("ERRORS\n");
            for e in errors {
                let _ = writeln!(out, "{e}");
            }
            out.push_str(check_text);
            return (out, String::new());
        }
    };
    let mut out = String::from("OK\n");
    for (name, list) in &lowered.script_appends {
        section(&mut out, &format!("script_append {name}"));
        ops(&mut out, 2, list);
    }
    for (name, list) in &lowered.menu_appends {
        section(&mut out, &format!("menu_append {name}"));
        ops(&mut out, 2, list);
    }
    for (name, list) in &lowered.scripts {
        section(&mut out, &format!("script {name}"));
        ops(&mut out, 2, list);
    }
    for (i, t) in lowered.mission_triggers.iter().enumerate() {
        let when = match &t.when {
            TriggerWhen::Interval(s) => format!("every {s}"),
            TriggerWhen::Event(e) => format!("event {e}"),
        };
        let target = match &t.target {
            MissionTarget::WithPlayer => "with_player".to_owned(),
            MissionTarget::Named(names) => names.join(" "),
        };
        section(
            &mut out,
            &format!("mission_trigger {i} ({when}) -> {target}"),
        );
        out.push_str("  conditions:\n");
        ops(&mut out, 4, &t.conditions);
        out.push_str("  body:\n");
        ops(&mut out, 4, &t.body);
    }
    for (i, t) in lowered.simple_triggers.iter().enumerate() {
        let head = match &t.event {
            Some(event) => format!("simple_trigger {i} (event {event})"),
            None => format!("simple_trigger {i} (every {})", t.interval),
        };
        section(&mut out, &head);
        ops(&mut out, 2, &t.body);
    }
    for s in &lowered.schedule {
        section(
            &mut out,
            &format!("scheduled {}:{} {:?} {}", s.file, s.line, s.clock, s.what),
        );
        let _ = writeln!(out, "  kind {:?} phase {} ops {}", s.kind, s.phase, s.ops);
    }
    for p in &lowered.presentations {
        // Name the load/run trigger constants when the handlers are written, so a
        // `// covers: hook.ti_on_presentation_load` tag can prove them (Tur26 wave 35).
        let hooks = format!(
            "{}{}",
            if p.on_load.is_empty() { "" } else { " ti_on_presentation_load" },
            if p.on_run.is_empty() { "" } else { " ti_on_presentation_run" }
        );
        section(
            &mut out,
            &format!(
                "presentation {} flags [{}] mesh {:?}{}",
                p.name,
                p.flags.join(", "),
                p.mesh,
                hooks
            ),
        );
        out.push_str("  on_load:\n");
        ops(&mut out, 4, &p.on_load);
        out.push_str("  on_run:\n");
        ops(&mut out, 4, &p.on_run);
        for (event, list) in &p.others {
            let _ = writeln!(out, "  {event}:");
            ops(&mut out, 4, list);
        }
    }
    for (table, id, body) in &lowered.overrides {
        section(&mut out, &format!("override {table} {id}"));
        match body {
            Some(list) => ops(&mut out, 2, list),
            None => out.push_str("  (emptied)\n"),
        }
    }
    for m in &lowered.menus {
        // A menu's packed flags and mesh print only when written (non-default), so the older cases keep
        // their exact text (the `menu_option` placement rule above).
        let flags = if m.flags != 0 { format!(" flags={}", m.flags) } else { String::new() };
        let mesh = if m.mesh != "none" { format!(" mesh={:?}", m.mesh) } else { String::new() };
        section(&mut out, &format!("menu {} {:?}{}{}", m.name, m.text, flags, mesh));
        out.push_str("  enter:\n");
        ops(&mut out, 4, &m.enter);
        for o in &m.options {
            menu_option(&mut out, o);
        }
    }
    for (menu, o) in &lowered.menu_options {
        section(&mut out, &format!("extend menu {menu}"));
        menu_option(&mut out, o);
    }
    for (i, d) in lowered.dialog_lines.iter().enumerate() {
        section(
            &mut out,
            &format!(
                "dialog {i} {} {} -> {} {:?} ({})",
                if d.player { "player" } else { "npc" },
                d.from,
                d.to,
                d.text,
                d.origin
            ),
        );
        out.push_str("  condition:\n");
        ops(&mut out, 4, &d.condition);
        out.push_str("  consequence:\n");
        ops(&mut out, 4, &d.consequence);
    }
    for r in &lowered.new_records {
        section(
            &mut out,
            &format!(
                "new {} {} {} like {} ({})",
                r.kind, r.table, r.id, r.like, r.origin
            ),
        );
        let _ = writeln!(out, "  {}", r.body);
    }
    // Record & op-block overrides (`override troop.x { … }`, `override dialog.start[0] …`,
    // `override trigger[0] when false`, etc.) land in `native_edits`. Print them cleanly
    // so every golden genuinely pins its lowered native edits and coverage can prove them.
    for edit in &lowered.native_edits {
        let at = match &edit.at {
            EditAt::Entry { table, name } => format!("{table} {name}"),
            EditAt::Line { state, n } => format!("dialogs {state}#{n}"),
            EditAt::Indexed { table, index } => format!("{table}#{index}"),
        };
        match &edit.change {
            EditChange::Record { kind, body } => {
                section(&mut out, &format!("native_edit {at} record {kind} ({})", edit.origin));
                let _ = writeln!(out, "  {body}");
            }
            EditChange::Ops { path, how, ops: list } => {
                let path_s = path.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(".");
                let kind = match how {
                    uw_core::BlockEdit::Replace => "replace",
                    uw_core::BlockEdit::Prepend => "prepend",
                    uw_core::BlockEdit::Append => "append",
                };
                section(&mut out, &format!("native_edit {at} ops {kind} [{path_s}] ({})", edit.origin));
                ops(&mut out, 2, list);
            }
            EditChange::Conditional { path, cond, body, .. } => {
                let path_s = path.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(".");
                section(&mut out, &format!("native_edit {at} conditional [{path_s}] ({})", edit.origin));
                out.push_str("  cond:\n");
                ops(&mut out, 4, cond);
                out.push_str("  body:\n");
                ops(&mut out, 4, body);
            }
            EditChange::Text { path, text } => {
                let path_s = path.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(".");
                section(&mut out, &format!("native_edit {at} text [{path_s}] ({})", edit.origin));
                let _ = writeln!(out, "  {text:?}");
            }
        }
    }
    for (prop, event, list) in &lowered.scene_prop_triggers {
        section(&mut out, &format!("scene_prop {prop} {event}"));
        ops(&mut out, 2, list);
    }
    for (item, event, list) in &lowered.item_triggers {
        section(&mut out, &format!("item {item} {event}"));
        ops(&mut out, 2, list);
    }
    for (icon, event, list) in &lowered.map_icon_triggers {
        section(&mut out, &format!("map_icon {icon} {event}"));
        ops(&mut out, 2, list);
    }
    if !lowered.appended.is_empty() {
        section(&mut out, "appended");
        for (table, id) in &lowered.appended {
            let _ = writeln!(out, "  {table} {id}");
        }
    }
    if !lowered.script_origins.is_empty() {
        section(&mut out, "script_origins");
        for o in &lowered.script_origins {
            let lines: Vec<String> = o
                .ops
                .iter()
                .map(|(file, line)| format!("{file}:{line}"))
                .collect();
            let _ = writeln!(
                out,
                "  {} {}:{} [{}]",
                o.script,
                o.file,
                o.line,
                lines.join(" ")
            );
        }
    }
    if !lowered.warnings.is_empty() {
        section(&mut out, "warnings");
        for w in &lowered.warnings {
            let _ = writeln!(out, "  {w}");
        }
    }
    out.push_str(check_text);
    (out, lowered.slot_lock.to_text())
}

/// The checker's sections of the dump (W6-9, B1.2): the parsed files are checked with
/// [`check_file_with`] over the embedded kit data, after (and independently of) the lowering.
/// A file that does not parse contributes nothing — its parse errors are already the dump's
/// `ERRORS` lines. The `== diagnostics` section (rendered `uw_diag` frames) appears only when
/// a diagnostic other than the provisional assumed-number note (`W3`, U15) exists: a census of
/// the cases that predate this section found zero such diagnostics but hundreds of `W3`s, so
/// the older goldens stay byte-identical while a real finding (a W2 truncation, an E3 type
/// word, a type mismatch) still lands in the dump. The `== scales` section appears only for
/// cases carrying a `scale_dump` marker file and lists, in written order, the scale
/// [`type_of_with`] infers for every expression the checker walks — the same inference that
/// fills the checker's `Types` side table, which stores no spans, hence this walk pairing
/// each snippet with its scale. It mirrors the expression positions `check` visits.
fn check_sections(case: &Path, sources: &[(String, String)]) -> String {
    let kit = KitData::embedded();
    let want_scales = case.join("scale_dump").is_file();
    let mut frames: Vec<String> = Vec::new();
    let mut scales = String::new();
    for (feature, text) in sources {
        let Ok(file) = uw_core::parse(feature, &format!("features/{feature}.uw"), text) else {
            continue;
        };
        let report = check_file_with(&file, kit);
        for d in &report.diagnostics {
            if DiagKind::from_code(d.code) != Some(DiagKind::AssumedNumber) {
                frames.push(
                    d.render(&uw_diag::SourceFile::new(
                        file.path.clone(),
                        file.source.clone(),
                    ))
                    .trim_end()
                    .to_owned(),
                );
            }
        }
        if want_scales {
            for item in &file.items {
                walk_item(item, &file, kit, &mut scales);
            }
        }
    }
    let mut out = String::new();
    if !frames.is_empty() {
        section(&mut out, "diagnostics");
        out.push_str(&frames.join("\n\n"));
        out.push('\n');
    }
    if want_scales && !scales.is_empty() {
        section(&mut out, "scales");
        out.push_str(&scales);
    }
    out
}

/// One expression's source words with whitespace folded, for a `== scales` line.
fn snippet(file: &File, span: Span) -> String {
    let raw = file.source.get(span.start..span.end).unwrap_or("");
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn walk_call(call: &uw_core::ast::Call, file: &File, kit: &KitData, out: &mut String) {
    for arg in &call.args {
        walk_expr(arg, file, kit, out);
    }
}

fn walk_expr(expr: &Expr, file: &File, kit: &KitData, out: &mut String) {
    let scale = type_of_with(expr, kit)
        .scale()
        .map(|s| s.word().to_owned())
        .unwrap_or_else(|| "-".to_owned());
    let span = expr.span();
    let _ = writeln!(out, "  {}:{} {:?} {scale}", file.path, span.line, snippet(file, span));
    match expr {
        Expr::Text { parts, .. } => {
            for part in parts {
                if let TextPart::Expr(inner) = part {
                    walk_expr(inner, file, kit, out);
                }
            }
        }
        Expr::Tuple { items, .. } => {
            for item in items {
                walk_expr(item, file, kit, out);
            }
        }
        Expr::Call(call) => walk_call(call, file, kit, out),
        Expr::Index { index, .. } => walk_expr(index, file, kit, out),
        Expr::Unary { expr: inner, .. } => walk_expr(inner, file, kit, out),
        Expr::Binary { left, right, .. } => {
            walk_expr(left, file, kit, out);
            walk_expr(right, file, kit, out);
        }
        Expr::Aggregate { value, iter, filter, .. } => {
            if let Some(value) = value {
                walk_expr(value, file, kit, out);
            }
            walk_expr(iter, file, kit, out);
            if let Some(filter) = filter {
                walk_expr(filter, file, kit, out);
            }
        }
        Expr::Record { fields, .. } => {
            for (_, value) in fields {
                walk_expr(value, file, kit, out);
            }
        }
        Expr::Start { call, .. } | Expr::Wait { call, .. } => walk_call(call, file, kit, out),
        Expr::After { delay, body, .. } => {
            walk_expr(delay, file, kit, out);
            walk_block(body, file, kit, out);
        }
        Expr::Number { .. }
        | Expr::Percent { .. }
        | Expr::Rate { .. }
        | Expr::Duration { .. }
        | Expr::Color { .. }
        | Expr::Bool { .. }
        | Expr::Path(_) => {}
    }
}

fn walk_block(block: &Block, file: &File, kit: &KitData, out: &mut String) {
    for stmt in block {
        walk_stmt(stmt, file, kit, out);
    }
}

fn walk_stmt(stmt: &Stmt, file: &File, kit: &KitData, out: &mut String) {
    match stmt {
        Stmt::Let { value, .. } | Stmt::LetTuple { value, .. } => {
            walk_expr(value, file, kit, out)
        }
        Stmt::LetList { ty, init, .. } => {
            if let Some(size) = &ty.size {
                walk_expr(size, file, kit, out);
            }
            if let Some(max) = &ty.max {
                walk_expr(max, file, kit, out);
            }
            if let Some(init) = init {
                walk_expr(init, file, kit, out);
            }
        }
        Stmt::Assign { value, .. } => walk_expr(value, file, kit, out),
        Stmt::SetIndex { index, value, .. } => {
            walk_expr(index, file, kit, out);
            walk_expr(value, file, kit, out);
        }
        Stmt::Call(call) => walk_call(call, file, kit, out),
        Stmt::If { cond, then, otherwise, .. } => {
            walk_expr(cond, file, kit, out);
            walk_block(then, file, kit, out);
            if let Some(otherwise) = otherwise {
                walk_block(otherwise, file, kit, out);
            }
        }
        Stmt::For { iter, filter, body, .. } => {
            walk_expr(iter, file, kit, out);
            if let Some(filter) = filter {
                walk_expr(filter, file, kit, out);
            }
            walk_block(body, file, kit, out);
        }
        Stmt::While { cond, max, body, .. } => {
            walk_expr(cond, file, kit, out);
            if let Some(max) = max {
                walk_expr(max, file, kit, out);
            }
            walk_block(body, file, kit, out);
        }
        Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Cancel { .. } => {}
        Stmt::Return { value, .. } => {
            if let Some(value) = value {
                walk_expr(value, file, kit, out);
            }
        }
        Stmt::After { delay, body, .. } => {
            walk_expr(delay, file, kit, out);
            walk_block(body, file, kit, out);
        }
        Stmt::Wait { what, .. } => match what {
            Wait::Time(expr) | Wait::Until(expr) => walk_expr(expr, file, kit, out),
            Wait::On { call, when } => {
                walk_call(call, file, kit, out);
                if let Some(when) = when {
                    walk_expr(when, file, kit, out);
                }
            }
        },
        Stmt::Start { call, .. } | Stmt::Emit { call, .. } => walk_call(call, file, kit, out),
        // `attempt`/`require` (SAL-B12): the condition walked like an `if` head's, each arm in order.
        Stmt::Require { cond, .. } => walk_expr(cond, file, kit, out),
        Stmt::Attempt { arms, .. } => {
            for arm in arms {
                walk_block(arm, file, kit, out);
            }
        }
        Stmt::Ms { ops, .. } => {
            for op in ops {
                for arg in &op.args {
                    if let uw_core::ast::MsArg::Expr(e) = arg {
                        walk_expr(e, file, kit, out);
                    }
                }
            }
        }
    }
}

fn walk_item(item: &Item, file: &File, kit: &KitData, out: &mut String) {
    match item {
        Item::Const { value, .. } => walk_expr(value, file, kit, out),
        Item::Var(decl) => {
            if let Some(init) = &decl.init {
                walk_expr(init, file, kit, out);
            }
            if let Some((lo, hi)) = &decl.range {
                walk_expr(lo, file, kit, out);
                walk_expr(hi, file, kit, out);
            }
            if let Some(ty) = &decl.ty {
                if let Some(size) = &ty.size {
                    walk_expr(size, file, kit, out);
                }
                if let Some(max) = &ty.max {
                    walk_expr(max, file, kit, out);
                }
            }
        }
        Item::Fn { param_defaults, max, body, .. } => {
            for default in param_defaults.iter().flatten() {
                walk_expr(default, file, kit, out);
            }
            if let Some(max) = max {
                walk_expr(max, file, kit, out);
            }
            walk_block(body, file, kit, out);
        }
        Item::Event { .. } => {}
        Item::On { when, body, .. } => {
            if let Some(when) = when {
                walk_expr(when, file, kit, out);
            }
            walk_block(body, file, kit, out);
        }
        Item::Every { period, when, body, .. } => {
            walk_expr(period, file, kit, out);
            if let Some(when) = when {
                walk_expr(when, file, kit, out);
            }
            walk_block(body, file, kit, out);
        }
        Item::Screen { fields, handlers, .. } => {
            for (_, value) in fields {
                walk_expr(value, file, kit, out);
            }
            for handler in handlers {
                walk_block(&handler.body, file, kit, out);
            }
        }
        Item::Menu { fields, handlers, options, .. } => {
            for (_, value) in fields {
                walk_expr(value, file, kit, out);
            }
            for handler in handlers {
                walk_block(&handler.body, file, kit, out);
            }
            for option in options {
                walk_expr(&option.text, file, kit, out);
                if let Some(when) = &option.when {
                    walk_expr(when, file, kit, out);
                }
                walk_block(&option.body, file, kit, out);
            }
        }
        Item::Extend { options, .. } => {
            for option in options {
                walk_expr(&option.text, file, kit, out);
                if let Some(when) = &option.when {
                    walk_expr(when, file, kit, out);
                }
                walk_block(&option.body, file, kit, out);
            }
        }
        Item::Talk { text, when, body, .. } => {
            walk_expr(text, file, kit, out);
            if let Some(when) = when {
                walk_expr(when, file, kit, out);
            }
            walk_block(body, file, kit, out);
        }
        Item::NewRecord { .. } => {}
        Item::Class { max, fields, .. } => {
            walk_expr(max, file, kit, out);
            for field in fields {
                if let Some(size) = &field.size {
                    walk_expr(size, file, kit, out);
                }
                if let Some(default) = &field.default {
                    walk_expr(default, file, kit, out);
                }
            }
        }
        Item::Override { text, when, body, .. } => {
            if let Some(text) = text {
                walk_expr(text, file, kit, out);
            }
            if let Some(when) = when {
                walk_expr(when, file, kit, out);
            }
            if let Some(body) = body {
                walk_block(body, file, kit, out);
            }
        }
    }
}

fn menu_option(out: &mut String, o: &uw_core::MenuOpt) {
    // A placed option (`new menu.<m>.<o> before|after <anchor>`, E4) shows its placement; an ordinary
    // end-placed one prints nothing extra, so the older cases keep their exact text.
    let place = match &o.place {
        uw_core::OptionPlace::End => String::new(),
        uw_core::OptionPlace::After(id) => format!(" after {id}"),
        uw_core::OptionPlace::Before(id) => format!(" before {id}"),
    };
    let _ = writeln!(out, "  option {} {:?}{}", o.id, o.text, place);
    out.push_str("    condition:\n");
    ops(out, 6, &o.condition);
    out.push_str("    consequence:\n");
    ops(out, 6, &o.consequence);
}

/// A short line diff: the first lines that differ, with their numbers.
fn diff(expected: &str, actual: &str) -> String {
    let e: Vec<&str> = expected.lines().collect();
    let a: Vec<&str> = actual.lines().collect();
    let mut out = String::new();
    let mut shown = 0;
    for i in 0..e.len().max(a.len()) {
        let (x, y) = (e.get(i), a.get(i));
        if x != y {
            let _ = writeln!(
                out,
                "  line {}:\n    - {}\n    + {}",
                i + 1,
                x.unwrap_or(&"<end>"),
                y.unwrap_or(&"<end>")
            );
            shown += 1;
            if shown == 12 {
                out.push_str("  … (more differences)\n");
                break;
            }
        }
    }
    let _ = writeln!(
        out,
        "  ({} expected lines, {} actual lines)",
        e.len(),
        a.len()
    );
    out
}

/// One golden case end to end; returns its failure messages (empty = pass).
/// Cases are independent (own files, shared read-only atlases), so the driver
/// below runs them on several threads: this one test used to take ~85 s
/// serially, dominating the whole `uw_core` suite (night Paket T, Tk1).
fn run_case(case: &Path) -> Vec<String> {
    let mut failures = Vec::new();
    let name = case.file_name().unwrap().to_string_lossy().into_owned();
    let sources = sources(case);
    let atlas = atlas_for(case);
    let lock = match fs::read_to_string(case.join("input.lock")) {
        Ok(text) => SlotLock::parse(&norm(&text))
            .unwrap_or_else(|e| panic!("{}/input.lock: {e}", case.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => SlotLock::new(),
        Err(e) => panic!("{}/input.lock: {e}", case.display()),
    };
    let check_text = check_sections(case, &sources);
    let (ops_text, lock_text) = dump(&lower_case(&sources, atlas, &lock), &check_text);
    let (again_ops, again_lock) = dump(&lower_case(&sources, atlas, &lock), &check_text);
    if ops_text != again_ops || lock_text != again_lock {
        failures.push(format!(
            "{name}: lowering twice gives different output\n{}",
            diff(&ops_text, &again_ops)
        ));
        return failures;
    }
    for (file, actual) in [("expected.ops", &ops_text), ("expected.lock", &lock_text)] {
        let path = case.join(file);
        if bless() {
            fs::write(&path, actual).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            continue;
        }
        let expected = match fs::read_to_string(&path) {
            Ok(text) => norm(&text),
            Err(_) => {
                failures.push(format!("{name}/{file} is missing (run with UW_BLESS=1)"));
                continue;
            }
        };
        if &expected != actual {
            failures.push(format!(
                "{name}/{file} differs:\n{}",
                diff(&expected, actual)
            ));
        }
    }
    failures
}

#[test]
fn golden_lowering() {
    let cases = cases();
    assert!(
        cases.len() >= 40,
        "the golden net needs at least 40 cases (ROADMAP B0.1), found {}",
        cases.len()
    );
    // Parallel driver: each worker takes the next case index; results are
    // collected by index so the failure report keeps the sorted case order.
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(cases.len())
        .max(1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: Vec<Vec<String>> = std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 0..workers {
            let cases = &cases;
            let next = &next;
            handles.push(scope.spawn(move || {
                let mut mine = Vec::new();
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    if i >= cases.len() {
                        break;
                    }
                    mine.push((i, run_case(&cases[i])));
                }
                mine
            }));
        }
        let mut by_index: Vec<Vec<String>> = vec![Vec::new(); cases.len()];
        for handle in handles {
            for (i, failures) in handle.join().expect("golden worker panicked") {
                by_index[i] = failures;
            }
        }
        by_index
    });
    let failures: Vec<String> = results.into_iter().flatten().collect();
    assert!(
        failures.is_empty(),
        "{} of {} golden cases failed (after a deliberate change: UW_BLESS=1 cargo test -p uw_core --test golden, then read the diff):\n\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

/// SAL-A02: the named `regalloc_window` family (`regalloc_*` cases). They are
/// also part of the full `golden_lowering` run above (cases are discovered by
/// folder); this named entry point exists so the family can be verified — and
/// blessed — on its own: `cargo test -p uw_core --test golden regalloc`.
#[test]
fn regalloc_window_family() {
    let mine: Vec<PathBuf> = cases()
        .into_iter()
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("regalloc_"))
        })
        .collect();
    assert_eq!(
        mine.len(),
        5,
        "the regalloc_window family is live-across-call, mint-window, pool-full-error, \
         sequential-temps and window-chain (SAL-A02)"
    );
    let failures: Vec<String> = mine.iter().flat_map(|case| run_case(case)).collect();
    assert!(
        failures.is_empty(),
        "{} regalloc golden case(s) failed:\n\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// U06: the named `ui_warnings` case (the compiler UI trap warnings and their quiet cases).
/// It is also part of the full `golden_lowering` run above (cases are discovered by folder);
/// this named entry point lets the case be verified — and blessed — on its own:
/// `cargo test -p uw_core --test golden ui_warnings_family`.
#[test]
fn ui_warnings_family() {
    let mine: Vec<PathBuf> = cases()
        .into_iter()
        .filter(|path| path.file_name().is_some_and(|name| name == "ui_warnings"))
        .collect();
    assert_eq!(mine.len(), 1, "the ui_warnings case is live (U06)");
    let failures: Vec<String> = mine.iter().flat_map(|case| run_case(case)).collect();
    assert!(
        failures.is_empty(),
        "{} ui_warnings golden case(s) failed:\n\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// SAL-A06: the named `fn_local_pos_list` case (a function-local `list[N] of pos`, stride-4).
/// It is also part of the full `golden_lowering` run above (cases are discovered by folder);
/// this named entry point exists so the case can be verified on its own:
/// `cargo test -p uw_core fn_local` (or `--test golden fn_local`).
#[test]
fn fn_local_pos_list_family() {
    let mine: Vec<PathBuf> = cases()
        .into_iter()
        .filter(|path| path.file_name().is_some_and(|name| name == "fn_local_pos_list"))
        .collect();
    assert_eq!(mine.len(), 1, "the fn_local_pos_list case is live (SAL-A06)");
    let failures: Vec<String> = mine.iter().flat_map(|case| run_case(case)).collect();
    assert!(
        failures.is_empty(),
        "{} fn_local_pos_list golden case(s) failed:\n\n{}",
        failures.len(),
        failures.join("\n")
    );
}
