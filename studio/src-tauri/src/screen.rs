//! Screen preview and placement backend (U08, `STD_UI_TASARIM.md` §7).
//!
//! Read model (`screen_project_screens`): lowers the open project read-only, boots a fresh
//! `uw_sim` VM per presentation screen (`on load` + one `on run` frame, the same shape as
//! `uw sim --ui`), and returns the raw overlay state of every screen together with the source
//! position statement that controls each overlay when it can be identified without ambiguity.
//!
//! Write model (`screen_apply_position`): a drag on the canvas becomes a surgical edit of the
//! `.uw` source: only the x/y expression spans of one position statement (or the last two
//! arguments of one `ui.*_at` call) are replaced. The file is re-parsed before and after the
//! edit, the caller's expected SHA-256 guards against external edits (TOCTOU), the previous
//! bytes are rotated into `.uw-studio/backups/ekran/` (shared `map_backups` store, manifest,
//! newest 20 per file) and the target is replaced atomically; any failure leaves the target
//! untouched. `screen_backups` / `screen_restore_backup` expose the same backup store.
//!
//! All coordinates are engine screen units (`x` 0..1 across, `y` 0..0.75 up from the bottom);
//! the calibration table (`ui_dx_*`, `ui_w1_*`, `ui_h1_*`) is `uw_sim::ui::Calibration::embedded`,
//! generated from `crates/uw_core/std/ui.uw` by `tools/gen_editor_assets.py`.

use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use uw_core::ast::{AssignOp, BinOp, Block, Call, Expr, File as AstFile, Item, Stmt, TextPart};
use uw_sim::{Arg as SimArg, Op as SimOp, Vm};

use crate::map_backups;

/// Backup store folder name under `.uw-studio/backups/` (same shared store as `map`, `kayit`,
/// `hikaye`).
pub(crate) const BACKUP_TOOL: &str = "ekran";
const MICROS_PER_UNIT: f64 = 1_000_000.0;

// ---------------------------------------------------------------------------
// Root / relative path guards
// ---------------------------------------------------------------------------

fn resolve_root(root: &str) -> Result<PathBuf, String> {
    let given = PathBuf::from(root);
    if !given.is_dir() {
        return Err(format!("project folder not found: {}", given.display()));
    }
    given
        .canonicalize()
        .map_err(|e| format!("project folder could not be resolved ({}): {e}", given.display()))
}

/// Normalizes a project-relative `.uw` path; rejects absolute paths, traversal, hidden segments,
/// `records/` and anything that is not a `.uw` source file.
fn normalize_rel(rel: &str) -> Result<String, String> {
    let norm = rel.replace('\\', "/");
    let norm = norm.trim_start_matches("./").to_string();
    if norm.trim().is_empty() || norm.starts_with('/') || norm.contains(':') {
        return Err(format!("invalid relative file path: {rel}"));
    }
    let parts: Vec<&str> = norm.split('/').collect();
    for part in &parts {
        if part.is_empty() || *part == "." || *part == ".." {
            return Err(format!("invalid relative file path: {rel}"));
        }
        if part.starts_with('.') {
            return Err(format!("hidden folders/files cannot be written: {rel}"));
        }
    }
    if parts.first().is_some_and(|p| p.eq_ignore_ascii_case("records")) {
        return Err(format!("`records/` is generated output and cannot be written: {rel}"));
    }
    if !norm.to_ascii_lowercase().ends_with(".uw") {
        return Err(format!("only `.uw` project files can be written: {rel}"));
    }
    Ok(parts.join("/"))
}

fn resolve_uw_rel(canon_root: &Path, rel: &str) -> Result<(String, PathBuf), String> {
    let norm = normalize_rel(rel)?;
    let path = canon_root.join(norm.replace('/', std::path::MAIN_SEPARATOR_STR));
    let path_str = path.to_string_lossy().into_owned();
    crate::platform::ensure_write_allowed(&path_str)?;
    // Symlink/junction escape guard: canonicalize the nearest existing ancestor.
    let mut probe = path.clone();
    loop {
        if probe.exists() {
            let cp = probe
                .canonicalize()
                .map_err(|e| format!("{}: {e}", probe.display()))?;
            if !cp.starts_with(canon_root) {
                return Err(format!("file is outside the project folder: {rel}"));
            }
            break;
        }
        match probe.parent() {
            Some(p) if p != probe => probe = p.to_path_buf(),
            _ => return Err(format!("file path could not be resolved: {rel}")),
        }
    }
    Ok((norm, path))
}

fn parse_one(rel: &str, text: &str) -> Result<AstFile, String> {
    let stem = Path::new(rel)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("main");
    uw_core::parse(stem, rel, text).map_err(|errors| {
        let first = errors.first();
        match first {
            Some(e) => format!("{rel}:{}: {}", e.line, e.message),
            None => format!("{rel}: parse failed"),
        }
    })
}

// ---------------------------------------------------------------------------
// Project lowering + per-screen VM run (read model)
// ---------------------------------------------------------------------------

fn core_to_sim_arg(arg: &uw_core::Arg) -> SimArg {
    match arg {
        uw_core::Arg::Int(v) => SimArg::Int(*v),
        uw_core::Arg::Local(s) => SimArg::Local(s.clone()),
        uw_core::Arg::Global(s) => SimArg::Global(s.clone()),
        uw_core::Arg::Reg(n) => SimArg::Reg(*n),
        uw_core::Arg::Name(s) => SimArg::Name(s.clone()),
        uw_core::Arg::ScriptIndex(s) => SimArg::Name(s.clone()),
        uw_core::Arg::Text(s) => SimArg::Text(s.clone()),
    }
}

fn core_to_sim_ops(ops: &[uw_core::Op]) -> Vec<SimOp> {
    ops.iter()
        .map(|op| SimOp {
            name: op.name.clone(),
            args: op.args.iter().map(core_to_sim_arg).collect(),
            neg: op.neg,
            this_or_next: op.this_or_next,
        })
        .collect()
}

fn boot_ui_vm(lowered: &uw_core::Lowered) -> Result<Vm, String> {
    let mut vm = Vm::new();
    vm.step_limit = 20_000_000;
    for (name, ops) in &lowered.scripts {
        vm.add_script(name.clone(), core_to_sim_ops(ops));
    }
    for (script_name, ops) in &lowered.script_appends {
        if script_name == "game_start" {
            let sim_ops = core_to_sim_ops(ops);
            vm.run_ops(&sim_ops)
                .map_err(|e| format!("game_start append: {e}"))?;
        }
    }
    for (table, id, body) in &lowered.overrides {
        if table == "scripts" {
            vm.add_script(id.clone(), core_to_sim_ops(body.as_deref().unwrap_or(&[])));
        }
    }
    for (name, ops) in &lowered.script_prepends {
        vm.add_script(format!("__before_{name}"), core_to_sim_ops(ops));
    }
    for (name, ops) in &lowered.script_appends {
        if name != "game_start" {
            vm.add_script(format!("__after_{name}"), core_to_sim_ops(ops));
        }
    }
    for p in &lowered.presentations {
        let id = vm.resolve_name(&format!("prsnt_{}", p.name));
        let find = |ti: &str| {
            p.others
                .iter()
                .find(|(name, _)| name == ti)
                .map(|(_, ops)| core_to_sim_ops(ops))
                .unwrap_or_default()
        };
        vm.register_presentation(
            id,
            uw_sim::PresentationTriggers {
                on_load: core_to_sim_ops(&p.on_load),
                on_run: core_to_sim_ops(&p.on_run),
                on_event_state_change: find("ti_on_presentation_event_state_change"),
                on_mouse_enter_leave: find("ti_on_presentation_mouse_enter_leave"),
                on_mouse_press: find("ti_on_presentation_mouse_press"),
            },
        );
    }
    Ok(vm)
}

struct LoweredScreens {
    lowered: uw_core::Lowered,
    parsed: Vec<AstFile>,
    warnings: Vec<String>,
}

fn lower_for_screens(root: &Path, atlas_override: Option<&Path>) -> Result<LoweredScreens, String> {
    let atlas_path = match atlas_override {
        Some(path) => path.to_path_buf(),
        None => crate::table_records::find_atlas(root).ok_or_else(|| {
            "Atlas not found - run `uw setup` or set `UW_ATLAS` to the compiler atlas (`atlas.json`)"
                .to_owned()
        })?,
    };
    let atlas = uw_atlas::Atlas::from_path(&atlas_path)
        .map_err(|e| format!("atlas could not be read ({}): {e}", atlas_path.display()))?;
    let mut warnings: Vec<String> = Vec::new();
    let mut truncated = false;
    let files = crate::table_records::read_project_files(root, &mut warnings, &mut truncated);
    if truncated {
        warnings.push(
            "Project scan reached its file/byte limit; the screen list may be incomplete.".to_owned(),
        );
    }
    let mut parsed: Vec<AstFile> = Vec::with_capacity(files.len());
    for (stem, shown, text) in &files {
        match uw_core::parse(stem, shown, text) {
            Ok(file) => parsed.push(file),
            Err(errors) => {
                let detail = errors
                    .first()
                    .map(|e| format!("{}:{}: {}", shown, e.line, e.message))
                    .unwrap_or_else(|| shown.clone());
                return Err(format!(
                    "Project could not be parsed; screens were not listed: {detail}"
                ));
            }
        }
    }
    let data = uw_core::lower::CoreData::builtin()
        .map_err(|e| format!("compiler core data could not be loaded: {e}"))?;
    let lowered = uw_core::lower::lower(&parsed, &atlas, &data).map_err(|errors| {
        let detail = errors
            .first()
            .map(|e| format!("{}:{}: {}", e.file, e.line, e.message))
            .unwrap_or_else(|| "unknown lowering error".to_owned());
        format!("Project could not be lowered; screens were not listed: {detail}")
    })?;
    Ok(LoweredScreens { lowered, parsed, warnings })
}

// ---------------------------------------------------------------------------
// Static source mapping: position statements and ui.*_at calls
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct VarUi {
    kind: Option<String>,
    text: Option<String>,
}

#[derive(Debug, Clone)]
struct PosCandidate {
    file: String,
    screen: Option<String>,
    function: Option<String>,
    line: u32,
    target: String,
    source_kind: &'static str,
    kind: Option<String>,
    text: Option<String>,
    x_val: f64,
    y_val: f64,
    x_span: (usize, usize),
    y_span: (usize, usize),
    stmt_start: usize,
    stmt_end: usize,
    in_loop: bool,
    in_branch: bool,
}

#[derive(Debug, Clone)]
struct ScreenSource {
    name: String,
    file: String,
    line: u32,
    candidates: Vec<PosCandidate>,
}

/// Engine-name part of a shown project path (`features/story.uw` -> `story`,
/// `features/a/b.uw` -> `a_b`, `main.uw` -> `main`), the piece the lowering puts between `uw_`
/// and the screen name in a presentation name (`uw_story_talk`).
fn module_part(shown: &str) -> String {
    let path = shown.strip_suffix(".uw").unwrap_or(shown);
    let path = path.strip_prefix("features/").unwrap_or(path);
    path.replace('/', "_")
}

fn eval_number(expr: &Expr, env: &BTreeMap<String, f64>) -> Option<f64> {
    let value = match expr {
        Expr::Number { milli, .. } => *milli as f64 / 1000.0,
        Expr::Unary { neg, expr, .. } if *neg => -eval_number(expr, env)?,
        Expr::Path(p) if p.parts.len() == 1 => *env.get(&p.parts[0].text)?,
        Expr::Binary { op, left, right, .. } => {
            let l = eval_number(left, env)?;
            let r = eval_number(right, env)?;
            match op {
                BinOp::Add => l + r,
                BinOp::Sub => l - r,
                BinOp::Mul => l * r,
                BinOp::Div if r != 0.0 => l / r,
                BinOp::Rem if r != 0.0 => l % r,
                _ => return None,
            }
        }
        _ => return None,
    };
    value.is_finite().then_some(value)
}

fn literal_text(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Text { parts, .. } => {
            let mut out = String::new();
            for part in parts {
                match part {
                    TextPart::Literal(s) => out.push_str(s),
                    TextPart::Expr(_) => return None,
                }
            }
            Some(out)
        }
        _ => None,
    }
}

/// Overlay kind created by a `ui.<name>(...)` word, for matching a variable to its overlay.
fn ui_creator_kind(name: &str) -> Option<&'static str> {
    Some(match name {
        "text" | "text_at" | "label" | "title" | "note" => "text",
        "button" | "button_at" | "text_button" => "button",
        "mesh" | "mesh_at" | "panel" => "mesh",
        "game_button" | "game_button_at" | "menu_button" => "game_button",
        "in_game_button" | "in_game_button_at" => "in_game_button",
        "check_box" | "checkbox" => "check_box",
        "slider" | "interactive_slider_at" | "slider_at" => "slider",
        "progress" | "progress_at" => "progress",
        "text_box" | "text_box_at" | "entry" => "text_box",
        "simple_text_box" | "simple_text_box_at" => "simple_text_box",
        "number_box" | "number_box_at" | "number" => "number_box",
        "listbox" | "listbox_at" => "listbox",
        "combo_button" | "combo_button_at" | "dropdown" => "combo_button",
        "combo_label" | "combo_label_at" => "combo_label",
        "image_button" | "image_button_at" => "image_button",
        "mesh_with_item_id" | "mesh_with_item_at" => "mesh_with_item_id",
        "mesh_with_tableau_material" | "mesh_tableau_at" | "portrait" => {
            "mesh_with_tableau_material"
        }
        "image_button_with_tableau_material" | "image_button_tableau_at" | "portrait_button" => {
            "image_button_with_tableau_material"
        }
        _ => return None,
    })
}

/// The placed `ui.*_at` helpers whose last two arguments are the visible `(x, y)` corner the
/// helper writes (with its own dx compensation for shifted kinds). `scrollable_at` is left out
/// (it carries an area size, not a plain position) and tuple-producing helpers (`table_row`,
/// `slider_at`, `window`, …) create more than one overlay per call.
fn at_helper_kind(name: &str) -> Option<&'static str> {
    match name {
        "text_at" => "text",
        "button_at" => "button",
        "mesh_at" => "mesh",
        "image_button_at" => "image_button",
        "interactive_slider_at" => "slider",
        "progress_at" => "progress",
        "combo_button_at" => "combo_button",
        "combo_label_at" => "combo_label",
        "text_box_at" => "text_box",
        "simple_text_box_at" => "simple_text_box",
        "number_box_at" => "number_box",
        "listbox_at" => "listbox",
        "game_button_at" => "game_button",
        "in_game_button_at" => "in_game_button",
        "mesh_with_item_at" => "mesh_with_item_id",
        "mesh_tableau_at" => "mesh_with_tableau_material",
        "image_button_tableau_at" => "image_button_with_tableau_material",
        _ => return None,
    }
    .into()
}

fn helper_has_label_text(name: &str) -> bool {
    matches!(name, "text_at" | "button_at" | "game_button_at" | "in_game_button_at")
}

fn infer_ui_var(expr: &Expr) -> Option<VarUi> {
    if let Expr::Call(call) = expr {
        if call.callee.parts.len() == 2 && call.callee.parts[0].text == "ui" {
            let name = call.callee.parts[1].text.as_str();
            let kind = ui_creator_kind(name)?;
            let text = if matches!(name, "text" | "text_at" | "button" | "button_at" | "game_button" | "game_button_at" | "in_game_button" | "in_game_button_at" | "text_button" | "menu_button" | "label" | "title" | "note") {
                call.args.first().and_then(literal_text)
            } else {
                None
            };
            return Some(VarUi {
                kind: Some(kind.to_owned()),
                text,
            });
        }
    }
    None
}

struct ScanCtx<'a> {
    rel: &'a str,
    screen: Option<String>,
    function: Option<String>,
    in_loop: bool,
    in_branch: bool,
    env: BTreeMap<String, f64>,
    vars: BTreeMap<String, VarUi>,
    out: &'a mut Vec<PosCandidate>,
}

impl<'a> ScanCtx<'a> {
    fn scan_block(&mut self, block: &Block) {
        for stmt in block {
            self.scan_stmt(stmt);
        }
    }

    fn push_position_from_tuple(
        &mut self,
        target: String,
        value: &Expr,
        var: Option<VarUi>,
        span: uw_core::ast::Span,
        source_kind: &'static str,
        kind_override: Option<&'static str>,
    ) {
        let Expr::Tuple { items, .. } = value else { return };
        if items.len() < 2 {
            return;
        }
        let x_expr = &items[0];
        let y_expr = &items[1];
        let (Some(x_val), Some(y_val)) = (
            eval_number(x_expr, &self.env),
            eval_number(y_expr, &self.env),
        ) else {
            return;
        };
        let xs = x_expr.span();
        let ys = y_expr.span();
        if xs.start >= xs.end || ys.start >= ys.end {
            return;
        }
        let kind = kind_override
            .map(str::to_owned)
            .or_else(|| var.as_ref().and_then(|v| v.kind.clone()));
        let text = var.and_then(|v| v.text);
        self.out.push(PosCandidate {
            file: self.rel.to_owned(),
            screen: self.screen.clone(),
            function: self.function.clone(),
            line: span.line,
            target,
            source_kind,
            kind,
            text,
            x_val,
            y_val,
            x_span: (xs.start, xs.end),
            y_span: (ys.start, ys.end),
            stmt_start: span.start,
            stmt_end: span.end,
            in_loop: self.in_loop,
            in_branch: self.in_branch,
        });
    }

    fn scan_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let { name, value, .. } => {
                self.scan_expr(value);
                self.env.remove(&name.text);
                if let Some(v) = eval_number(value, &self.env) {
                    self.env.insert(name.text.clone(), v);
                }
                match infer_ui_var(value) {
                    Some(ui) => {
                        self.vars.insert(name.text.clone(), ui);
                    }
                    None => {
                        self.vars.remove(&name.text);
                    }
                }
            }
            Stmt::LetTuple { names, value, .. } => {
                self.scan_expr(value);
                for name in names {
                    self.env.remove(&name.text);
                    self.vars.remove(&name.text);
                }
            }
            Stmt::LetList { name, init, .. } => {
                if let Some(init) = init {
                    self.scan_expr(init);
                }
                self.env.remove(&name.text);
                self.vars.remove(&name.text);
            }
            Stmt::Assign { place, op, value, span } => {
                self.scan_expr(value);
                let parts: Vec<&str> = place.parts.iter().map(|p| p.text.as_str()).collect();
                if *op == AssignOp::Set
                    && parts.len() >= 2
                    && parts.last() == Some(&"position")
                {
                    let target = parts[..parts.len() - 1].join(".");
                    let var = if parts.len() == 2 {
                        self.vars.get(parts[0]).cloned()
                    } else {
                        None
                    };
                    self.push_position_from_tuple(target, value, var, *span, "position", None);
                    return;
                }
                if parts.len() == 1 {
                    let name = parts[0].to_owned();
                    if *op == AssignOp::Set {
                        self.env.remove(&name);
                        if let Some(v) = eval_number(value, &self.env) {
                            self.env.insert(name.clone(), v);
                        }
                        match infer_ui_var(value) {
                            Some(ui) => {
                                self.vars.insert(name, ui);
                            }
                            None => {
                                self.vars.remove(&name);
                            }
                        }
                    } else {
                        self.env.remove(&name);
                    }
                }
            }
            Stmt::SetIndex { list, index, field, op, value, span } => {
                self.scan_expr(index);
                self.scan_expr(value);
                if *op == AssignOp::Set
                    && field.last().is_some_and(|f| f.text == "position")
                {
                    let base = list
                        .parts
                        .iter()
                        .map(|p| p.text.as_str())
                        .collect::<Vec<_>>()
                        .join(".");
                    let target = format!("{base}[…]");
                    self.push_position_from_tuple(target, value, None, *span, "position", None);
                }
            }
            Stmt::Call(call) => self.scan_call(call),
            Stmt::If { cond, then, otherwise, .. } => {
                self.scan_expr(cond);
                let saved_env = self.env.clone();
                let saved_vars = self.vars.clone();
                let saved_branch = self.in_branch;
                self.in_branch = true;
                self.scan_block(then);
                self.env = saved_env.clone();
                self.vars = saved_vars.clone();
                if let Some(other) = otherwise {
                    self.scan_block(other);
                }
                self.env = saved_env;
                self.vars = saved_vars;
                self.in_branch = saved_branch;
            }
            Stmt::For { var, iter, filter, body, .. } => {
                self.scan_expr(iter);
                if let Some(filter) = filter {
                    self.scan_expr(filter);
                }
                let saved_env = self.env.clone();
                let saved_vars = self.vars.clone();
                let saved_loop = self.in_loop;
                self.env.remove(&var.text);
                self.vars.remove(&var.text);
                self.in_loop = true;
                self.scan_block(body);
                self.env = saved_env;
                self.vars = saved_vars;
                self.in_loop = saved_loop;
            }
            Stmt::While { cond, body, .. } => {
                self.scan_expr(cond);
                let saved_env = self.env.clone();
                let saved_vars = self.vars.clone();
                let saved_loop = self.in_loop;
                self.in_loop = true;
                self.scan_block(body);
                self.env = saved_env;
                self.vars = saved_vars;
                self.in_loop = saved_loop;
            }
            Stmt::After { delay, body, .. } => {
                self.scan_expr(delay);
                let saved_env = self.env.clone();
                let saved_vars = self.vars.clone();
                let saved_branch = self.in_branch;
                self.in_branch = true;
                self.scan_block(body);
                self.env = saved_env;
                self.vars = saved_vars;
                self.in_branch = saved_branch;
            }
            Stmt::Attempt { arms, .. } => {
                let saved_env = self.env.clone();
                let saved_vars = self.vars.clone();
                let saved_branch = self.in_branch;
                self.in_branch = true;
                for arm in arms {
                    self.scan_block(arm);
                    self.env = saved_env.clone();
                    self.vars = saved_vars.clone();
                }
                self.env = saved_env;
                self.vars = saved_vars;
                self.in_branch = saved_branch;
            }
            Stmt::Return { value, .. } => {
                if let Some(value) = value {
                    self.scan_expr(value);
                }
            }
            Stmt::Require { cond, .. } => self.scan_expr(cond),
            Stmt::Start { call, .. } | Stmt::Emit { call, .. } => self.scan_call(call),
            Stmt::Wait { .. }
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::Cancel { .. }
            | Stmt::Ms { .. } => {}
        }
    }

    fn scan_expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Call(call) => self.scan_call(call),
            Expr::Tuple { items, .. } => {
                for item in items {
                    self.scan_expr(item);
                }
            }
            Expr::Unary { expr, .. } => self.scan_expr(expr),
            Expr::Binary { left, right, .. } => {
                self.scan_expr(left);
                self.scan_expr(right);
            }
            Expr::Index { index, .. } => self.scan_expr(index),
            Expr::Record { fields, .. } => {
                for (_, value) in fields {
                    self.scan_expr(value);
                }
            }
            Expr::Aggregate { value, iter, filter, .. } => {
                if let Some(value) = value {
                    self.scan_expr(value);
                }
                self.scan_expr(iter);
                if let Some(filter) = filter {
                    self.scan_expr(filter);
                }
            }
            Expr::Start { call, .. } | Expr::Wait { call, .. } => self.scan_call(call),
            Expr::After { delay, body, .. } => {
                self.scan_expr(delay);
                let saved_env = self.env.clone();
                let saved_vars = self.vars.clone();
                self.scan_block(body);
                self.env = saved_env;
                self.vars = saved_vars;
            }
            Expr::Number { .. }
            | Expr::Percent { .. }
            | Expr::Rate { .. }
            | Expr::Duration { .. }
            | Expr::Color { .. }
            | Expr::Text { .. }
            | Expr::Bool { .. }
            | Expr::Path(_) => {}
        }
    }

    fn scan_call(&mut self, call: &Call) {
        let parts: Vec<&str> = call.callee.parts.iter().map(|p| p.text.as_str()).collect();
        if parts.len() == 2 && parts[0] == "ui" {
            let helper = parts[1];
            if let Some(kind) = at_helper_kind(helper) {
                if call.args.len() >= 2 && call.names[call.args.len() - 2].is_none() && call.names[call.args.len() - 1].is_none() {
                    let x_expr = &call.args[call.args.len() - 2];
                    let y_expr = &call.args[call.args.len() - 1];
                    if let (Some(x_val), Some(y_val)) = (
                        eval_number(x_expr, &self.env),
                        eval_number(y_expr, &self.env),
                    ) {
                        let xs = x_expr.span();
                        let ys = y_expr.span();
                        if xs.start < xs.end && ys.start < ys.end {
                            let text = if helper_has_label_text(helper) {
                                call.args.first().and_then(literal_text)
                            } else {
                                None
                            };
                            let span = call.span;
                            self.out.push(PosCandidate {
                                file: self.rel.to_owned(),
                                screen: self.screen.clone(),
                                function: self.function.clone(),
                                line: span.line,
                                target: format!("ui.{helper}"),
                                source_kind: "call",
                                kind: Some(kind.to_owned()),
                                text,
                                x_val,
                                y_val,
                                x_span: (xs.start, xs.end),
                                y_span: (ys.start, ys.end),
                                stmt_start: span.start,
                                stmt_end: span.end,
                                in_loop: self.in_loop,
                                in_branch: self.in_branch,
                            });
                        }
                    }
                }
            }
        }
        for arg in &call.args {
            self.scan_expr(arg);
        }
    }
}

// Collect callee names (bare identifiers) to find same-file helper functions reachable from a
// screen's handlers.
fn collect_calls_block(block: &Block, out: &mut BTreeSet<String>) {
    for stmt in block {
        collect_calls_stmt(stmt, out);
    }
}

fn collect_calls_expr(expr: &Expr, out: &mut BTreeSet<String>) {
    match expr {
        Expr::Call(call) => {
            if call.callee.parts.len() == 1 {
                out.insert(call.callee.parts[0].text.clone());
            }
            for arg in &call.args {
                collect_calls_expr(arg, out);
            }
        }
        Expr::Tuple { items, .. } => items.iter().for_each(|e| collect_calls_expr(e, out)),
        Expr::Unary { expr, .. } => collect_calls_expr(expr, out),
        Expr::Binary { left, right, .. } => {
            collect_calls_expr(left, out);
            collect_calls_expr(right, out);
        }
        Expr::Index { index, .. } => collect_calls_expr(index, out),
        Expr::Record { fields, .. } => fields.iter().for_each(|(_, e)| collect_calls_expr(e, out)),
        Expr::Aggregate { value, iter, filter, .. } => {
            if let Some(value) = value {
                collect_calls_expr(value, out);
            }
            collect_calls_expr(iter, out);
            if let Some(filter) = filter {
                collect_calls_expr(filter, out);
            }
        }
        Expr::Start { call, .. } | Expr::Wait { call, .. } => {
            collect_calls_expr(&Expr::Call(call.clone()), out);
        }
        Expr::After { delay, body, .. } => {
            collect_calls_expr(delay, out);
            collect_calls_block(body, out);
        }
        _ => {}
    }
}

fn collect_calls_stmt(stmt: &Stmt, out: &mut BTreeSet<String>) {
    match stmt {
        Stmt::Let { value, .. } | Stmt::LetTuple { value, .. } => collect_calls_expr(value, out),
        Stmt::LetList { init, .. } => {
            if let Some(init) = init {
                collect_calls_expr(init, out);
            }
        }
        Stmt::Assign { value, .. } => collect_calls_expr(value, out),
        Stmt::SetIndex { index, value, .. } => {
            collect_calls_expr(index, out);
            collect_calls_expr(value, out);
        }
        Stmt::Call(call) => {
            collect_calls_expr(&Expr::Call(call.clone()), out);
        }
        Stmt::If { cond, then, otherwise, .. } => {
            collect_calls_expr(cond, out);
            collect_calls_block(then, out);
            if let Some(other) = otherwise {
                collect_calls_block(other, out);
            }
        }
        Stmt::For { iter, filter, body, .. } => {
            collect_calls_expr(iter, out);
            if let Some(filter) = filter {
                collect_calls_expr(filter, out);
            }
            collect_calls_block(body, out);
        }
        Stmt::While { cond, body, .. } => {
            collect_calls_expr(cond, out);
            collect_calls_block(body, out);
        }
        Stmt::After { delay, body, .. } => {
            collect_calls_expr(delay, out);
            collect_calls_block(body, out);
        }
        Stmt::Attempt { arms, .. } => {
            for arm in arms {
                collect_calls_block(arm, out);
            }
        }
        Stmt::Return { value, .. } => {
            if let Some(value) = value {
                collect_calls_expr(value, out);
            }
        }
        Stmt::Require { cond, .. } => collect_calls_expr(cond, out),
        Stmt::Start { call, .. } | Stmt::Emit { call, .. } => {
            collect_calls_expr(&Expr::Call(call.clone()), out);
        }
        Stmt::Break { .. }
        | Stmt::Continue { .. }
        | Stmt::Cancel { .. }
        | Stmt::Wait { .. }
        | Stmt::Ms { .. } => {}
    }
}

struct FnInfo<'a> {
    params: Vec<String>,
    body: &'a Block,
}

/// Scans every `screen` of one parsed file and returns its reachable position candidates keyed
/// by screen name.
fn scan_file_screens(file: &AstFile) -> BTreeMap<String, ScreenSource> {
    let rel = file.path.clone();
    let mut global_env: BTreeMap<String, f64> = BTreeMap::new();
    let mut fns: BTreeMap<String, FnInfo> = BTreeMap::new();
    let mut screens: Vec<(String, u32, Vec<&uw_core::ast::ScreenOn>)> = Vec::new();
    for item in &file.items {
        match item {
            Item::Const { name, value, .. } => {
                if let Some(v) = eval_number(value, &global_env) {
                    global_env.insert(name.text.clone(), v);
                }
            }
            Item::Fn { name, params, body, .. } => {
                fns.insert(
                    name.text.clone(),
                    FnInfo {
                        params: params.iter().map(|p| p.text.clone()).collect(),
                        body,
                    },
                );
            }
            Item::Screen { name, handlers, span, .. } => {
                screens.push((
                    name.text.clone(),
                    span.line,
                    handlers.iter().collect::<Vec<_>>(),
                ));
            }
            _ => {}
        }
    }
    let mut result: BTreeMap<String, ScreenSource> = BTreeMap::new();
    for (screen_name, line, handlers) in screens {
        let mut candidates: Vec<PosCandidate> = Vec::new();
        let mut called: BTreeSet<String> = BTreeSet::new();
        for handler in &handlers {
            collect_calls_block(&handler.body, &mut called);
        }
        // Transitively include same-file helper functions called from the screen.
        let mut reachable: Vec<String> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut queue: Vec<String> = called.into_iter().collect();
        while let Some(name) = queue.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            let Some(info) = fns.get(&name) else { continue };
            let mut more: BTreeSet<String> = BTreeSet::new();
            collect_calls_block(info.body, &mut more);
            for callee in more {
                if !seen.contains(&callee) {
                    queue.push(callee);
                }
            }
            reachable.push(name);
        }
        reachable.sort();
        for handler in &handlers {
            let mut ctx = ScanCtx {
                rel: &rel,
                screen: Some(screen_name.clone()),
                function: None,
                in_loop: false,
                in_branch: false,
                env: global_env.clone(),
                vars: BTreeMap::new(),
                out: &mut candidates,
            };
            ctx.scan_block(&handler.body);
        }
        for fn_name in &reachable {
            let Some(info) = fns.get(fn_name) else { continue };
            let mut env = global_env.clone();
            for param in &info.params {
                env.remove(param);
            }
            let mut ctx = ScanCtx {
                rel: &rel,
                screen: None,
                function: Some(fn_name.clone()),
                in_loop: false,
                in_branch: false,
                env,
                vars: BTreeMap::new(),
                out: &mut candidates,
            };
            ctx.scan_block(info.body);
        }
        result.insert(
            screen_name.clone(),
            ScreenSource {
                name: screen_name,
                file: rel.clone(),
                line,
                candidates,
            },
        );
    }
    result
}

fn scan_project_sources(parsed: &[AstFile]) -> BTreeMap<String, ScreenSource> {
    let mut out: BTreeMap<String, ScreenSource> = BTreeMap::new();
    for file in parsed {
        for (name, source) in scan_file_screens(file) {
            // Lowered presentation names carry the module part: `uw_<module>_<screen>`.
            let key = format!("uw_{}_{}", module_part(&source.file), name);
            out.entry(key).or_insert(source);
        }
    }
    out
}

/// All unique position candidates of one file (used to re-locate the statement on write).
fn file_position_candidates(file: &AstFile) -> Vec<PosCandidate> {
    let mut out: Vec<PosCandidate> = Vec::new();
    let mut seen: BTreeSet<(u32, String, &'static str, usize, usize)> = BTreeSet::new();
    for (_, source) in scan_file_screens(file) {
        for cand in source.candidates {
            let key = (
                cand.line,
                cand.target.clone(),
                cand.source_kind,
                cand.x_span.0,
                cand.y_span.0,
            );
            if seen.insert(key) {
                out.push(cand);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Matching runtime overlays to editable source statements
// ---------------------------------------------------------------------------

struct OverlayEdit {
    edit: Option<Value>,
    blocked: Option<&'static str>,
}

fn source_line_of(text: &str, line: u32) -> String {
    if line == 0 {
        return String::new();
    }
    text.lines()
        .nth((line - 1) as usize)
        .unwrap_or("")
        .trim()
        .to_owned()
}

fn visible_micros(overlay: &uw_sim::Overlay, cal: &uw_sim::ui::Calibration) -> (i64, i64) {
    let dx_um = (cal.dx_for(&overlay.kind) * MICROS_PER_UNIT).round() as i64;
    (overlay.position.x_um - dx_um, overlay.position.y_um)
}

fn candidate_visible_micros(
    cand: &PosCandidate,
    runtime_kind: &str,
    cal: &uw_sim::ui::Calibration,
) -> (i64, i64) {
    let x_src = (cand.x_val * MICROS_PER_UNIT).round() as i64;
    let y_um = (cand.y_val * MICROS_PER_UNIT).round() as i64;
    if cand.source_kind == "position" {
        let dx_um = (cal.dx_for(runtime_kind) * MICROS_PER_UNIT).round() as i64;
        (x_src - dx_um, y_um)
    } else {
        (x_src, y_um)
    }
}

fn match_edits(
    candidates: &[PosCandidate],
    overlays: &[&uw_sim::Overlay],
    cal: &uw_sim::ui::Calibration,
    sources: &BTreeMap<String, String>,
) -> Vec<OverlayEdit> {
    let mut per_overlay: Vec<Vec<usize>> = vec![Vec::new(); overlays.len()];
    for (oi, overlay) in overlays.iter().enumerate() {
        let (vx, vy) = visible_micros(overlay, cal);
        let mut matches: Vec<usize> = Vec::new();
        for (ci, cand) in candidates.iter().enumerate() {
            if let Some(kind) = cand.kind.as_deref() {
                if kind != overlay.kind {
                    continue;
                }
            }
            let (cx, cy) = candidate_visible_micros(cand, &overlay.kind, cal);
            if (cx - vx).abs() <= 2 && (cy - vy).abs() <= 2 {
                matches.push(ci);
            }
        }
        if matches.len() > 1 {
            let strong: Vec<usize> = matches
                .iter()
                .copied()
                .filter(|&ci| candidates[ci].text.as_deref() == Some(overlay.text.as_str()))
                .collect();
            if strong.len() == 1 {
                matches = strong;
            }
        }
        per_overlay[oi] = matches;
    }
    let mut hits: Vec<usize> = vec![0; candidates.len()];
    let mut chosen: Vec<Option<usize>> = vec![None; overlays.len()];
    for (oi, matches) in per_overlay.iter().enumerate() {
        if matches.len() == 1 {
            let ci = matches[0];
            chosen[oi] = Some(ci);
            hits[ci] += 1;
        }
    }
    let mut out = Vec::with_capacity(overlays.len());
    for (oi, overlay) in overlays.iter().enumerate() {
        if per_overlay[oi].len() > 1 {
            out.push(OverlayEdit { edit: None, blocked: Some("ambiguous") });
            continue;
        }
        let Some(ci) = chosen[oi] else {
            out.push(OverlayEdit { edit: None, blocked: Some("no-source") });
            continue;
        };
        let cand = &candidates[ci];
        if cand.in_loop {
            out.push(OverlayEdit { edit: None, blocked: Some("loop") });
            continue;
        }
        if hits[ci] != 1 {
            out.push(OverlayEdit { edit: None, blocked: Some("shared") });
            continue;
        }
        let source = sources.get(&cand.file).map(String::as_str).unwrap_or("");
        let statement = source_line_of(source, cand.line);
        let edit = json!({
            "file": cand.file,
            "line": cand.line,
            "target": cand.target,
            "sourceKind": cand.source_kind,
            "oldX": cand.x_val,
            "oldY": cand.y_val,
            "statement": statement,
            "function": cand.function,
            "inBranch": cand.in_branch,
            "overlayKind": overlay.kind,
            "overlayText": overlay.text,
        });
        out.push(OverlayEdit { edit: Some(edit), blocked: None });
    }
    out
}

// ---------------------------------------------------------------------------
// `screen_project_screens` read command
// ---------------------------------------------------------------------------

pub(crate) fn screen_project_inner_with_atlas(
    root: &str,
    atlas_override: Option<&Path>,
) -> Result<Value, String> {
    let canon = resolve_root(root)?;
    let LoweredScreens { lowered, parsed, warnings } = lower_for_screens(&canon, atlas_override)?;
    let sources: BTreeMap<String, String> = parsed
        .iter()
        .map(|file| (file.path.clone(), file.source.clone()))
        .collect();
    let source_maps = scan_project_sources(&parsed);
    // Fail early when the program cannot boot at all.
    boot_ui_vm(&lowered).map_err(|e| format!("cannot start simulation: {e}"))?;
    let calibration = uw_sim::ui::Calibration::embedded();
    let mut presentations: Vec<&uw_core::Presentation> = lowered.presentations.iter().collect();
    presentations.sort_by(|a, b| a.name.cmp(&b.name));
    let mut screens_json: Vec<Value> = Vec::with_capacity(presentations.len());
    for p in &presentations {
        let presentation_id = format!("prsnt_{}", p.name);
        let mut vm = boot_ui_vm(&lowered).map_err(|e| format!("cannot start simulation: {e}"))?;
        let mut screen_warnings: Vec<String> = Vec::new();
        let open = [SimOp::new("start_presentation", vec![SimArg::Name(presentation_id.clone())])];
        if let Err(error) = vm.run_ops(&open) {
            screen_warnings.push(format!("on load: {error}"));
        }
        if let Err(error) = vm.presentation_frame(0) {
            screen_warnings.push(format!("on run: {error}"));
        }
        let id = vm.resolve_name(&presentation_id);
        let overlays = vm.presentation_overlays(id);
        let source = source_maps.get(&p.name);
        let empty: Vec<PosCandidate> = Vec::new();
        let candidates = source.map(|s| s.candidates.as_slice()).unwrap_or(empty.as_slice());
        let edits = match_edits(candidates, &overlays, calibration, &sources);
        let mut overlay_json: Vec<Value> = Vec::with_capacity(overlays.len());
        for (i, ov) in overlays.iter().enumerate() {
            let edit = edits.get(i);
            overlay_json.push(json!({
                "id": ov.layer,
                "layer": ov.layer,
                "kind": ov.kind,
                "text": ov.text,
                "position": {
                    "x": ov.position.x_um as f64 / MICROS_PER_UNIT,
                    "y": ov.position.y_um as f64 / MICROS_PER_UNIT,
                },
                "size": {
                    "x": ov.size.x_um as f64 / MICROS_PER_UNIT,
                    "y": ov.size.y_um as f64 / MICROS_PER_UNIT,
                },
                "color": (ov.color as u64 & 0x00FF_FFFF) as u32,
                "colorSet": ov.color_set,
                "alpha": ov.alpha,
                "alphaSet": ov.alpha_set,
                "flags": ov.flags,
                "container": ov.container,
                "display": ov.display,
                "dx": calibration.dx_for(&ov.kind),
                "edit": edit.and_then(|e| e.edit.clone()),
                "editBlocked": edit.and_then(|e| e.blocked),
            }));
        }
        let file_sha = source.and_then(|s| {
            std::fs::read(canon.join(&s.file))
                .ok()
                .map(|bytes| map_backups::sha256_hex_bytes(&bytes))
        });
        screens_json.push(json!({
            "name": p.name,
            "screenName": source.map(|s| s.name.clone()).unwrap_or_else(|| p.name.clone()),
            "presentation": presentation_id,
            "file": source.map(|s| s.file.clone()),
            "fileSha256": file_sha,
            "line": source.map(|s| s.line).unwrap_or(0),
            "overlays": overlay_json,
            "warnings": screen_warnings,
        }));
    }
    Ok(json!({
        "root": canon.to_string_lossy(),
        "screens": screens_json,
        "warnings": warnings,
    }))
}

pub(crate) fn screen_project_inner(root: &str) -> Result<Value, String> {
    screen_project_inner_with_atlas(root, None)
}

// ---------------------------------------------------------------------------
// `screen_apply_position` surgical write
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScreenPositionRequest {
    pub file: String,
    pub expected_sha256: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub screen: Option<String>,
    pub line: u32,
    pub target: String,
    pub source_kind: String,
    pub old_x: f64,
    pub old_y: f64,
    pub new_x: f64,
    pub new_y: f64,
}

fn approx(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-9
}

/// Formats a screen coordinate for the `.uw` source: at most 4 decimals (0.1 px on the 1000-wide
/// canvas), trailing zeros trimmed, always with a decimal point (`0.0`, `1.0`, `0.2505`).
pub(crate) fn format_coord(value: f64) -> String {
    let rounded = (value * 10_000.0).round() / 10_000.0;
    if rounded == 0.0 {
        return "0.0".to_owned();
    }
    let text = format!("{rounded:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.contains('.') {
        text.to_owned()
    } else {
        format!("{text}.0")
    }
}

fn find_statement_candidate(
    candidates: &[PosCandidate],
    req: &ScreenPositionRequest,
) -> Result<PosCandidate, String> {
    let matches: Vec<&PosCandidate> = candidates
        .iter()
        .filter(|c| {
            c.line == req.line
                && c.target == req.target
                && c.source_kind == req.source_kind
                && approx(c.x_val, req.old_x)
                && approx(c.y_val, req.old_y)
        })
        .collect();
    if matches.len() == 1 {
        return Ok(matches[0].clone());
    }
    // A helper function position statement can appear once per screen; allow duplicates that are
    // the exact same source span.
    if matches.len() > 1 {
        let first = matches[0];
        let all_same = matches.iter().all(|c| {
            c.x_span == first.x_span && c.y_span == first.y_span && c.file == first.file
        });
        if all_same {
            return Ok(first.clone());
        }
    }
    Err(format!(
        "source position statement was not found at {}:{} for target `{}` (the file changed or the edit is stale); nothing was written",
        req.file, req.line, req.target
    ))
}

pub(crate) fn screen_apply_position_inner(
    root: &str,
    req: &ScreenPositionRequest,
) -> Result<Value, String> {
    let canon = resolve_root(root)?;
    let (rel, path) = resolve_uw_rel(&canon, &req.file)?;
    if req.source_kind != "position" && req.source_kind != "call" {
        return Err(format!("unknown position source kind: {:?}", req.source_kind));
    }
    for (name, value) in [
        ("oldX", req.old_x),
        ("oldY", req.old_y),
        ("newX", req.new_x),
        ("newY", req.new_y),
    ] {
        if !value.is_finite() {
            return Err(format!("coordinate {name} is not a finite number"));
        }
    }
    if !(-1.0..=2.0).contains(&req.new_x) || !(-1.0..=1.5).contains(&req.new_y) {
        return Err(format!(
            "coordinate out of supported range (x -1..2, y -1..1.5): ({}, {})",
            req.new_x, req.new_y
        ));
    }
    let old_bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let old_sha = map_backups::sha256_hex_bytes(&old_bytes);
    if old_sha != req.expected_sha256.trim().to_ascii_lowercase() {
        return Err(format!(
            "CONFLICT: {rel} changed on disk since the screen was loaded; reload and try again (no write was made)"
        ));
    }
    let old_text = String::from_utf8(old_bytes.clone())
        .map_err(|e| format!("file is not valid UTF-8 ({rel}): {e}"))?;
    let parsed = parse_one(&rel, &old_text)?;
    let candidates = file_position_candidates(&parsed);
    let cand = find_statement_candidate(&candidates, req)?;
    let len = old_text.len();
    let (xs, xe) = cand.x_span;
    let (ys, ye) = cand.y_span;
    for (name, s, e) in [("x", xs, xe), ("y", ys, ye)] {
        if s >= e || e > len || !old_text.is_char_boundary(s) || !old_text.is_char_boundary(e) {
            return Err(format!("invalid {name} expression span in {rel}; nothing was written"));
        }
    }
    let overlapping = xs < ye && ys < xe;
    if overlapping {
        return Err("position spans overlap; nothing was written".to_owned());
    }
    if approx(req.new_x, req.old_x) && approx(req.new_y, req.old_y) {
        return Err("no change: the new coordinates equal the source values; nothing was written".to_owned());
    }
    let new_x_text = format_coord(req.new_x);
    let new_y_text = format_coord(req.new_y);
    if old_text[xs..xe] == new_x_text && old_text[ys..ye] == new_y_text {
        return Err("no change: the new coordinates equal the source values; nothing was written".to_owned());
    }
    let mut replacements: Vec<(usize, usize, String)> = vec![
        (xs, xe, new_x_text.clone()),
        (ys, ye, new_y_text.clone()),
    ];
    replacements.sort_by(|a, b| b.0.cmp(&a.0));
    let mut new_text = old_text.clone();
    for (s, e, text) in replacements {
        new_text.replace_range(s..e, &text);
    }
    // Re-parse the candidate content; a syntax failure aborts before the disk is touched.
    let new_parsed = parse_one(&rel, &new_text).map_err(|e| {
        format!("internal guard: edited source would not parse ({e}); nothing was written")
    })?;
    // Re-locate the same statement with the new values in the candidate content.
    let new_candidates = file_position_candidates(&new_parsed);
    let relocated = new_candidates.iter().any(|c| {
        c.line == req.line
            && c.target == req.target
            && c.source_kind == req.source_kind
            && approx(c.x_val, req.new_x)
            && approx(c.y_val, req.new_y)
    });
    if !relocated {
        return Err(
            "internal guard: edited statement could not be relocated; nothing was written".to_owned(),
        );
    }
    // Backup the previous bytes before touching the target (fails closed).
    let backup = map_backups::backup_bytes_inner(
        &canon,
        BACKUP_TOOL,
        &rel,
        &old_bytes,
        "uw",
        "move",
        None,
        None,
    )?;
    let new_bytes = new_text.as_bytes();
    let new_sha = map_backups::sha256_hex_bytes(new_bytes);
    if let Err(e) = crate::platform::write_file_atomically(&path, new_bytes) {
        return Err(format!(
            "atomic write failed ({rel}); the target file was left untouched: {e}"
        ));
    }
    let written = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if written != new_bytes || map_backups::sha256_hex_bytes(&written) != new_sha {
        let _ = crate::platform::write_file_atomically(&path, &old_bytes);
        return Err(format!(
            "verification failed after writing {rel}; previous content was restored"
        ));
    }
    let statement = source_line_of(&new_text, req.line);
    Ok(json!({
        "file": rel,
        "path": path.to_string_lossy(),
        "sha256": new_sha,
        "previousSha256": old_sha,
        "bytesBefore": old_bytes.len(),
        "bytesAfter": new_bytes.len(),
        "backup": backup,
        "line": req.line,
        "target": req.target,
        "sourceKind": req.source_kind,
        "oldX": req.old_x,
        "oldY": req.old_y,
        "newX": req.new_x,
        "newY": req.new_y,
        "statement": statement,
    }))
}

// ---------------------------------------------------------------------------
// Backups
// ---------------------------------------------------------------------------

pub(crate) fn screen_backups_inner(root: &str, file: Option<&str>) -> Result<Value, String> {
    let canon = resolve_root(root)?;
    let entries = map_backups::list_backups_inner(&canon, BACKUP_TOOL)?;
    let filtered: Vec<_> = match file {
        Some(rel) => {
            let norm = normalize_rel(rel)?;
            entries.into_iter().filter(|e| e.original_rel == norm).collect()
        }
        None => entries,
    };
    serde_json::to_value(filtered).map_err(|e| format!("backup list could not be serialized: {e}"))
}

pub(crate) fn screen_restore_backup_inner(root: &str, id: &str) -> Result<Value, String> {
    let canon = resolve_root(root)?;
    let entries = map_backups::list_backups_inner(&canon, BACKUP_TOOL)?;
    let entry = entries
        .into_iter()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("backup entry not found: {id}"))?;
    let (rel, path) = resolve_uw_rel(&canon, &entry.original_rel)?;
    let backup_path = canon
        .join(".uw-studio")
        .join("backups")
        .join(BACKUP_TOOL)
        .join(&entry.id);
    let bytes = std::fs::read(&backup_path)
        .map_err(|e| format!("backup file could not be read ({}): {e}", backup_path.display()))?;
    if map_backups::sha256_hex_bytes(&bytes) != entry.sha256 {
        return Err(format!(
            "backup is corrupt (checksum mismatch): {}; restore refused",
            entry.id
        ));
    }
    let text = String::from_utf8(bytes).map_err(|e| format!("backup is not valid UTF-8: {e}"))?;
    parse_one(&rel, &text).map_err(|e| format!("backup would not parse; restore refused: {e}"))?;
    crate::platform::ensure_write_allowed(&path.to_string_lossy())?;
    let out = map_backups::restore_backup_inner(&canon, BACKUP_TOOL, id)?;
    Ok(json!({
        "file": rel,
        "path": path.to_string_lossy(),
        "restoredFrom": id,
        "sha256": out.sha256,
        "bytes": out.bytes,
        "preRestoreId": out.pre_restore_id,
    }))
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub(crate) async fn screen_project_screens(root: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || screen_project_inner(&root))
        .await
        .map_err(|e| format!("screen listing task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn screen_apply_position(
    root: String,
    edit: ScreenPositionRequest,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || screen_apply_position_inner(&root, &edit))
        .await
        .map_err(|e| format!("screen position write task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn screen_backups(
    root: String,
    file: Option<String>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || screen_backups_inner(&root, file.as_deref()))
        .await
        .map_err(|e| format!("screen backup list task failed: {e}"))?
}

#[tauri::command]
pub(crate) async fn screen_restore_backup(root: String, id: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || screen_restore_backup_inner(&root, &id))
        .await
        .map_err(|e| format!("screen backup restore task failed: {e}"))?
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn atlas_path() -> Option<PathBuf> {
        let path = repo_root().join("target/uw-staging/atlas.json");
        path.is_file().then_some(path)
    }

    fn uw_binary() -> Option<PathBuf> {
        for name in ["uw.exe", "uw"] {
            let path = repo_root().join("target/debug").join(name);
            if path.is_file() {
                return Some(path);
            }
        }
        None
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "uw_screen_{tag}_{}_{}",
            std::process::id(),
            crate::map_backups::utc_stamp()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create scratch dir");
        dir
    }

    const FIXTURE: &str = "// fixture: keep this comment { odd }\nvar letter: ui\n\nscreen hud {\n    on load {\n        let bg = ui.panel(0.05, 0.05, 0.95, 0.70)\n        bg.color = #14100C\n        bg.alpha = 240\n        letter = ui.text(\"Merhaba\")\n        letter.position = (0.20, 0.50) // keep this comment\n        letter.color = #FFFFFF\n        let note = ui.text(\"Not\")\n        note.position = (0.10 + 0.05, 0.30)\n        note.color = #FFFFFF\n        let box = ui.text_box_at(0.40, 0.20)\n        let hidden = ui.button(\"Gizli\")\n        hidden.position = (0.50, 0.40)\n        hidden.color = #FFFFFF\n        hidden.display = false\n    }\n    on run {\n    }\n}\n";

    fn write_fixture(tag: &str) -> PathBuf {
        let dir = scratch(tag);
        std::fs::write(dir.join("main.uw"), FIXTURE).expect("write fixture");
        dir
    }

    fn project(dir: &Path) -> Value {
        screen_project_inner_with_atlas(&dir.to_string_lossy(), atlas_path().as_deref())
            .expect("project screens")
    }

    fn find_overlay<'a>(screen: &'a Value, kind: &str, text: &str) -> &'a Value {
        screen["overlays"]
            .as_array()
            .expect("overlays")
            .iter()
            .find(|o| o["kind"] == kind && o["text"] == text)
            .unwrap_or_else(|| panic!("overlay {kind}/{text} not found: {screen}"))
    }

    fn find_overlay_kind<'a>(screen: &'a Value, kind: &str) -> &'a Value {
        screen["overlays"]
            .as_array()
            .expect("overlays")
            .iter()
            .find(|o| o["kind"] == kind)
            .unwrap_or_else(|| panic!("overlay kind {kind} not found: {screen}"))
    }

    fn request_from_edit(edit: &Value, sha: &str, new_x: f64, new_y: f64) -> ScreenPositionRequest {
        ScreenPositionRequest {
            file: edit["file"].as_str().expect("file").to_owned(),
            expected_sha256: sha.to_owned(),
            screen: None,
            line: edit["line"].as_u64().expect("line") as u32,
            target: edit["target"].as_str().expect("target").to_owned(),
            source_kind: edit["sourceKind"].as_str().expect("sourceKind").to_owned(),
            old_x: edit["oldX"].as_f64().expect("oldX"),
            old_y: edit["oldY"].as_f64().expect("oldY"),
            new_x,
            new_y,
        }
    }

    fn sha(bytes: &[u8]) -> String {
        map_backups::sha256_hex_bytes(bytes)
    }

    fn run_uw_check(dir: &Path) {
        let Some(uw) = uw_binary() else { return };
        let output = std::process::Command::new(&uw)
            .arg("check")
            .arg(dir)
            .output()
            .expect("run uw check");
        assert!(
            output.status.success(),
            "uw check failed after edit:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            let name = entry.file_name();
            if name == "target" || name == ".uw-studio" {
                continue;
            }
            let from = entry.path();
            let to = dst.join(&name);
            if entry.file_type()?.is_dir() {
                copy_dir_all(&from, &to)?;
            } else {
                std::fs::copy(&from, &to)?;
            }
        }
        Ok(())
    }

    fn temp_file_names(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .expect("read dir")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".tmp"))
            .collect()
    }

    #[test]
    fn format_coord_keeps_a_decimal_point_and_trims_zeros() {
        assert_eq!(format_coord(0.0), "0.0");
        assert_eq!(format_coord(-0.0), "0.0");
        assert_eq!(format_coord(0.2), "0.2");
        assert_eq!(format_coord(0.25), "0.25");
        assert_eq!(format_coord(0.25004), "0.25");
        assert_eq!(format_coord(0.25006), "0.2501");
        assert_eq!(format_coord(1.0), "1.0");
        assert_eq!(format_coord(0.99996), "1.0");
        assert_eq!(format_coord(-0.125), "-0.125");
    }

    #[test]
    fn screens_extract_overlays_and_editable_positions() {
        if atlas_path().is_none() {
            return;
        }
        let dir = write_fixture("extract");
        let report = project(&dir);
        let screens = report["screens"].as_array().expect("screens");
        assert_eq!(screens.len(), 1, "{report}");
        let hud = &screens[0];
        assert_eq!(hud["name"], "uw_main_hud");
        assert_eq!(hud["screenName"], "hud");
        assert_eq!(hud["presentation"], "prsnt_uw_main_hud");
        assert_eq!(hud["file"], "main.uw");
        assert!(hud["line"].as_u64().unwrap() > 0);
        let overlays = hud["overlays"].as_array().expect("overlays");
        assert_eq!(overlays.len(), 5, "{hud}");

        // Direct `.position = (literal)` statement with a trailing comment.
        let letter = find_overlay(hud, "text", "Merhaba");
        assert!((letter["position"]["x"].as_f64().unwrap() - 0.20).abs() < 1e-9);
        assert!((letter["position"]["y"].as_f64().unwrap() - 0.50).abs() < 1e-9);
        let edit = &letter["edit"];
        assert_eq!(edit["file"], "main.uw");
        assert_eq!(edit["target"], "letter");
        assert_eq!(edit["sourceKind"], "position");
        assert!((edit["oldX"].as_f64().unwrap() - 0.20).abs() < 1e-9);
        assert!((edit["oldY"].as_f64().unwrap() - 0.50).abs() < 1e-9);
        assert_eq!(edit["line"].as_u64().unwrap(), 10);
        assert!(edit["statement"]
            .as_str()
            .unwrap()
            .contains("letter.position = (0.20, 0.50) // keep this comment"));
        assert!(letter["editBlocked"].is_null());

        // Constant expression in the tuple is evaluated (`0.10 + 0.05`).
        let note = find_overlay(hud, "text", "Not");
        assert!((note["edit"]["oldX"].as_f64().unwrap() - 0.15).abs() < 1e-9);
        assert!((note["edit"]["oldY"].as_f64().unwrap() - 0.30).abs() < 1e-9);

        // Placed helper call `ui.text_box_at(x, y)`: the source coordinate is the visible corner,
        // while the engine position written by std.ui includes the text_box dx (0.144).
        let text_box = find_overlay_kind(hud, "text_box");
        assert!((text_box["position"]["x"].as_f64().unwrap() - 0.544).abs() < 1e-6);
        assert!((text_box["dx"].as_f64().unwrap() - 0.144).abs() < 1e-9);
        assert_eq!(text_box["edit"]["sourceKind"], "call");
        assert_eq!(text_box["edit"]["target"], "ui.text_box_at");
        assert!((text_box["edit"]["oldX"].as_f64().unwrap() - 0.40).abs() < 1e-9);
        assert!((text_box["edit"]["oldY"].as_f64().unwrap() - 0.20).abs() < 1e-9);

        // A hidden overlay is still listed and editable.
        let hidden = find_overlay(hud, "button", "Gizli");
        assert_eq!(hidden["display"], false);
        assert!(hidden["edit"].is_object());

        // The panel mesh is built inside std.ui's `panel`, so no project source statement maps.
        let bg = find_overlay_kind(hud, "mesh");
        assert!(bg["edit"].is_null());
        assert_eq!(bg["editBlocked"], "no-source");
        assert_eq!(bg["colorSet"], true);
        assert_eq!(bg["color"], 0x14100C);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_move_is_surgical_roundtrips_and_checks() {
        if atlas_path().is_none() {
            return;
        }
        let dir = write_fixture("apply");
        let report = project(&dir);
        let hud = &report["screens"][0];
        let letter_edit = find_overlay(hud, "text", "Merhaba")["edit"].clone();
        let old_bytes = std::fs::read(dir.join("main.uw")).unwrap();
        let old_sha = sha(&old_bytes);
        let req = request_from_edit(&letter_edit, &old_sha, 0.25, 0.52);
        let res = screen_apply_position_inner(&dir.to_string_lossy(), &req).expect("apply move");
        assert_eq!(res["file"], "main.uw");
        assert_eq!(res["previousSha256"], old_sha);
        assert_eq!(res["backup"]["originalRel"], "main.uw");
        assert_eq!(res["backup"]["kind"], "uw");
        assert_eq!(res["backup"]["reason"], "move");
        assert_eq!(res["backup"]["sha256"], old_sha);
        assert_eq!(res["statement"], "letter.position = (0.25, 0.52) // keep this comment");

        // Exactly one tuple replaced; comments, whitespace and the rest stay byte-identical.
        let new_text = std::fs::read_to_string(dir.join("main.uw")).unwrap();
        let expected = FIXTURE.replace(
            "letter.position = (0.20, 0.50) // keep this comment",
            "letter.position = (0.25, 0.52) // keep this comment",
        );
        assert_eq!(new_text, expected);
        assert_eq!(res["sha256"], sha(new_text.as_bytes()));
        assert!(temp_file_names(&dir).is_empty(), "no temp files remain");

        // Backup copy is byte-identical to the old target and recorded in the manifest.
        let backup_id = res["backup"]["id"].as_str().unwrap();
        let backup_bytes =
            std::fs::read(dir.join(".uw-studio/backups/ekran").join(backup_id)).unwrap();
        assert_eq!(backup_bytes, old_bytes);
        let manifest: Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join(".uw-studio/backups/ekran/manifest.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(manifest.as_array().unwrap().len(), 1);
        assert_eq!(manifest[0]["id"], backup_id);

        // Read back through the VM: only the moved overlay changed.
        let report2 = project(&dir);
        let hud2 = &report2["screens"][0];
        let letter2 = find_overlay(hud2, "text", "Merhaba");
        assert!((letter2["position"]["x"].as_f64().unwrap() - 0.25).abs() < 1e-9);
        assert!((letter2["position"]["y"].as_f64().unwrap() - 0.52).abs() < 1e-9);
        assert!((letter2["edit"]["oldX"].as_f64().unwrap() - 0.25).abs() < 1e-9);
        assert!((letter2["edit"]["oldY"].as_f64().unwrap() - 0.52).abs() < 1e-9);
        let note2 = find_overlay(hud2, "text", "Not");
        assert!((note2["edit"]["oldX"].as_f64().unwrap() - 0.15).abs() < 1e-9);
        run_uw_check(&dir);

        // Placed helper edit: only the last two arguments of the call are rewritten.
        let prev_sha = res["sha256"].as_str().unwrap().to_owned();
        let box_edit = find_overlay_kind(hud2, "text_box")["edit"].clone();
        let req2 = request_from_edit(&box_edit, &prev_sha, 0.45, 0.22);
        let res2 = screen_apply_position_inner(&dir.to_string_lossy(), &req2).expect("apply call move");
        let newer = std::fs::read_to_string(dir.join("main.uw")).unwrap();
        assert_eq!(
            newer,
            new_text.replace(
                "let box = ui.text_box_at(0.40, 0.20)",
                "let box = ui.text_box_at(0.45, 0.22)"
            )
        );
        assert_eq!(res2["sha256"], sha(newer.as_bytes()));
        let report3 = project(&dir);
        let hud3 = &report3["screens"][0];
        let box3 = find_overlay_kind(hud3, "text_box");
        assert!((box3["position"]["x"].as_f64().unwrap() - (0.45 + 0.144)).abs() < 1e-6);
        assert!((box3["position"]["y"].as_f64().unwrap() - 0.22).abs() < 1e-6);
        assert!((box3["edit"]["oldX"].as_f64().unwrap() - 0.45).abs() < 1e-9);
        run_uw_check(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_move_keeps_crlf_line_endings() {
        if atlas_path().is_none() {
            return;
        }
        let dir = scratch("crlf");
        let crlf = FIXTURE.replace('\n', "\r\n");
        std::fs::write(dir.join("main.uw"), &crlf).unwrap();
        let report = project(&dir);
        let edit = find_overlay(&report["screens"][0], "text", "Merhaba")["edit"].clone();
        let old_sha = sha(crlf.as_bytes());
        let req = request_from_edit(&edit, &old_sha, 0.30, 0.51);
        screen_apply_position_inner(&dir.to_string_lossy(), &req).expect("apply crlf");
        let new_bytes = std::fs::read(dir.join("main.uw")).unwrap();
        let new_text = String::from_utf8(new_bytes.clone()).unwrap();
        assert_eq!(
            new_text,
            crlf.replace(
                "letter.position = (0.20, 0.50)",
                "letter.position = (0.3, 0.51)"
            )
        );
        // Every LF is still part of a CRLF pair.
        let bytes = new_text.as_bytes();
        for (i, b) in bytes.iter().enumerate() {
            if *b == b'\n' {
                assert!(i > 0 && bytes[i - 1] == b'\r', "lone LF left in file");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn conflict_stale_and_validation_leave_target_untouched() {
        if atlas_path().is_none() {
            return;
        }
        let dir = write_fixture("conflict");
        let report = project(&dir);
        let edit = find_overlay(&report["screens"][0], "text", "Merhaba")["edit"].clone();
        let before = std::fs::read(dir.join("main.uw")).unwrap();
        let good_sha = sha(&before);

        // External change (wrong expected hash) -> CONFLICT, untouched.
        let mut stale_hash = request_from_edit(&edit, &"0".repeat(64), 0.25, 0.52);
        let err = screen_apply_position_inner(&dir.to_string_lossy(), &stale_hash).unwrap_err();
        assert!(err.starts_with("CONFLICT:"), "unexpected error: {err}");
        assert_eq!(std::fs::read(dir.join("main.uw")).unwrap(), before);

        // Same hash but stale statement data (wrong oldX) -> not found, untouched.
        let mut stale_values = request_from_edit(&edit, &good_sha, 0.25, 0.52);
        stale_values.old_x = 0.21;
        let err = screen_apply_position_inner(&dir.to_string_lossy(), &stale_values).unwrap_err();
        assert!(err.contains("not found"), "unexpected error: {err}");
        assert!(err.contains("nothing was written"));
        assert_eq!(std::fs::read(dir.join("main.uw")).unwrap(), before);

        // No-op coordinates are refused.
        let same = request_from_edit(&edit, &good_sha, 0.20, 0.50);
        let err = screen_apply_position_inner(&dir.to_string_lossy(), &same).unwrap_err();
        assert!(err.contains("no change"), "unexpected error: {err}");
        assert_eq!(std::fs::read(dir.join("main.uw")).unwrap(), before);

        // Invalid coordinates / source kind.
        let mut nan = request_from_edit(&edit, &good_sha, f64::NAN, 0.5);
        assert!(screen_apply_position_inner(&dir.to_string_lossy(), &nan).unwrap_err().contains("finite"));
        nan = request_from_edit(&edit, &good_sha, 99.0, 0.5);
        assert!(screen_apply_position_inner(&dir.to_string_lossy(), &nan).unwrap_err().contains("range"));
        stale_hash = request_from_edit(&edit, &good_sha, 0.25, 0.52);
        stale_hash.source_kind = "other".into();
        assert!(screen_apply_position_inner(&dir.to_string_lossy(), &stale_hash).unwrap_err().contains("unknown"));

        // Path guards: traversal, other extensions, hidden folders, records/ and absolute paths.
        for bad in [
            "../evil.uw",
            "sub/../../main.uw",
            "main.txt",
            ".hidden/main.uw",
            "records/main.uw",
            "C:/tmp/x.uw",
            "/abs/x.uw",
        ] {
            let mut req = request_from_edit(&edit, &good_sha, 0.25, 0.52);
            req.file = bad.into();
            assert!(
                screen_apply_position_inner(&dir.to_string_lossy(), &req).is_err(),
                "path {bad} must be refused"
            );
        }
        assert_eq!(std::fs::read(dir.join("main.uw")).unwrap(), before);
        // No backup was created by any rejected attempt.
        let backups = screen_backups_inner(&dir.to_string_lossy(), None).unwrap();
        assert_eq!(backups.as_array().unwrap().len(), 0);

        // Unicode content around the edited span stays byte-identical.
        let dir2 = scratch("unicode");
        let unicode = FIXTURE.replace("Merhaba", "Merhaba ğüşıöç —— 世界");
        std::fs::write(dir2.join("main.uw"), &unicode).unwrap();
        let report2 = project(&dir2);
        let edit2 = find_overlay(&report2["screens"][0], "text", "Merhaba ğüşıöç —— 世界")["edit"].clone();
        let req2 = request_from_edit(&edit2, &sha(unicode.as_bytes()), 0.25, 0.52);
        screen_apply_position_inner(&dir2.to_string_lossy(), &req2).expect("unicode apply");
        let after = std::fs::read_to_string(dir2.join("main.uw")).unwrap();
        assert!(after.contains("Merhaba ğüşıöç —— 世界"));
        assert_eq!(
            after,
            unicode.replace(
                "letter.position = (0.20, 0.50)",
                "letter.position = (0.25, 0.52)"
            )
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    #[test]
    fn backup_failure_aborts_before_write() {
        if atlas_path().is_none() {
            return;
        }
        let dir = write_fixture("backupfail");
        let report = project(&dir);
        let edit = find_overlay(&report["screens"][0], "text", "Merhaba")["edit"].clone();
        let before = std::fs::read(dir.join("main.uw")).unwrap();
        let backups_root = dir.join(".uw-studio/backups");
        std::fs::create_dir_all(&backups_root).unwrap();
        // A file where the tool backup folder must be created makes the backup step fail.
        std::fs::write(backups_root.join("ekran"), b"blocker").unwrap();
        let req = request_from_edit(&edit, &sha(&before), 0.25, 0.52);
        let err = screen_apply_position_inner(&dir.to_string_lossy(), &req).unwrap_err();
        assert!(!err.is_empty());
        assert_eq!(std::fs::read(dir.join("main.uw")).unwrap(), before);
        assert!(temp_file_names(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_rotation_keeps_twenty_and_restore_roundtrips() {
        if atlas_path().is_none() {
            return;
        }
        let dir = write_fixture("rotation");
        let report = project(&dir);
        let edit = find_overlay(&report["screens"][0], "text", "Merhaba")["edit"].clone();
        let mut x = 0.20_f64;
        let mut sha_now = sha(FIXTURE.as_bytes());
        for i in 0..22 {
            let next_x = if i % 2 == 0 { 0.21 } else { 0.20 };
            let mut req = request_from_edit(&edit, &sha_now, next_x, 0.50);
            req.old_x = x;
            let res = screen_apply_position_inner(&dir.to_string_lossy(), &req).expect("move");
            sha_now = res["sha256"].as_str().unwrap().to_owned();
            x = next_x;
        }
        assert!((x - 0.20).abs() < 1e-9);
        let manifest: Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join(".uw-studio/backups/ekran/manifest.json")).unwrap(),
        )
        .unwrap();
        let entries = manifest.as_array().unwrap();
        assert_eq!(entries.len(), 20, "newest 20 backups are kept per file");
        assert!(entries.iter().all(|e| e["originalRel"] == "main.uw"));
        let files_on_disk = std::fs::read_dir(dir.join(".uw-studio/backups/ekran"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name() != "manifest.json")
            .count();
        assert_eq!(files_on_disk, 20);

        let list = screen_backups_inner(&dir.to_string_lossy(), Some("main.uw")).unwrap();
        let list = list.as_array().unwrap();
        assert_eq!(list.len(), 20);
        let newest = list[0]["id"].as_str().unwrap().to_owned();
        let oldest = list[19]["id"].as_str().unwrap().to_owned();

        // A tampered backup is refused and leaves the target alone.
        let target_before = std::fs::read(dir.join("main.uw")).unwrap();
        let tampered = dir.join(".uw-studio/backups/ekran").join(&oldest);
        let mut bytes = std::fs::read(&tampered).unwrap();
        bytes.push(b' ');
        std::fs::write(&tampered, &bytes).unwrap();
        let err = screen_restore_backup_inner(&dir.to_string_lossy(), &oldest).unwrap_err();
        assert!(err.contains("corrupt"), "unexpected error: {err}");
        assert_eq!(std::fs::read(dir.join("main.uw")).unwrap(), target_before);

        // Restoring the newest backup (content before the last move: x = 0.21) round-trips.
        let restored = screen_restore_backup_inner(&dir.to_string_lossy(), &newest).unwrap();
        assert_eq!(restored["restoredFrom"], newest);
        assert!(restored["preRestoreId"].is_string(), "restore backs up current first");
        let text = std::fs::read_to_string(dir.join("main.uw")).unwrap();
        assert!(text.contains("letter.position = (0.21, 0.5)"), "{text}");
        assert_eq!(sha(text.as_bytes()), restored["sha256"].as_str().unwrap());
        assert!(screen_restore_backup_inner(&dir.to_string_lossy(), "../escape").is_err());
        assert!(screen_restore_backup_inner(&dir.to_string_lossy(), "no-such-id").is_err());
        let list_after = screen_backups_inner(&dir.to_string_lossy(), Some("main.uw")).unwrap();
        assert_eq!(list_after.as_array().unwrap().len(), 20);
        run_uw_check(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_example_alex_screen_move_and_uw_check() {
        let Some(_) = atlas_path() else { return };
        let src = repo_root().join("examples/alex");
        if !src.is_dir() {
            return;
        }
        let dir = scratch("alex");
        copy_dir_all(&src, &dir).expect("copy alex fixture");
        let report = project(&dir);
        let screens = report["screens"].as_array().expect("screens");
        let talk = screens
            .iter()
            .find(|s| s["screenName"] == "talk")
            .unwrap_or_else(|| panic!("talk screen missing: {report}"));
        assert_eq!(talk["file"], "features/story.uw");
        let who = talk["overlays"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| {
                o["kind"] == "text"
                    && o["edit"]["sourceKind"] == "call"
                    && (o["edit"]["oldX"].as_f64().unwrap_or(-1.0) - 0.36).abs() < 1e-9
                    && (o["edit"]["oldY"].as_f64().unwrap_or(-1.0) - 0.33).abs() < 1e-9
            })
            .unwrap_or_else(|| panic!("talk who overlay not editable: {talk}"));
        let edit = who["edit"].clone();
        let story_path = dir.join("features/story.uw");
        let old_text = std::fs::read_to_string(&story_path).unwrap();
        let req = request_from_edit(&edit, &sha(old_text.as_bytes()), 0.30, 0.36);
        let res = screen_apply_position_inner(&dir.to_string_lossy(), &req).expect("move who");
        assert_eq!(res["file"], "features/story.uw");
        let new_text = std::fs::read_to_string(&story_path).unwrap();
        let expected = old_text.replace(
            "who = ui.text_at(\"\", 0.36, 0.33)",
            "who = ui.text_at(\"\", 0.3, 0.36)",
        );
        assert_ne!(expected, old_text, "fixture line must exist");
        assert_eq!(new_text, expected, "only the who call line may change");
        assert_eq!(
            new_text.lines().count(),
            old_text.lines().count(),
            "line count unchanged"
        );
        let backup_id = res["backup"]["id"].as_str().unwrap();
        assert_eq!(
            std::fs::read(dir.join(".uw-studio/backups/ekran").join(backup_id)).unwrap(),
            old_text.as_bytes()
        );
        // Re-read through the VM: the moved label is at its new source position.
        let report2 = project(&dir);
        let talk2 = report2["screens"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["screenName"] == "talk")
            .unwrap();
        let moved = talk2["overlays"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| {
                o["kind"] == "text"
                    && (o["edit"]["oldX"].as_f64().unwrap_or(-1.0) - 0.30).abs() < 1e-9
                    && (o["edit"]["oldY"].as_f64().unwrap_or(-1.0) - 0.36).abs() < 1e-9
            });
        assert!(moved.is_some(), "moved label lost: {talk2}");
        run_uw_check(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
