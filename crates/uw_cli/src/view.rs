//! `uw view` (ROADMAP D8a): Native read as the core language. Today: the measure of how much of Native's
//! operations the language can already write (`uw_core::view`), per table, with the operations most often
//! left in the kit's form; and one entry's blocks printed line by line.

use std::collections::BTreeMap;

use uw_atlas::Atlas;
use uw_core::view::Viewer;
use uw_core::{Arg, Op};
use uw_decomp::{RawArg, RawOp};

/// A Native operation from the atlas as the core language's [`Op`] (flags split off, operands typed).
pub fn core_op(atlas: &Atlas, raw: &RawOp) -> Option<Op> {
    let bit = |name: &str| atlas.op(name).map_or(0, |op| op.code);
    let (neg, ton) = (bit("neg"), bit("this_or_next"));
    let op = atlas.op_for_code(raw.code)?;
    Some(Op {
        name: op.name.clone(),
        args: core_args(raw),
        neg: neg != 0 && raw.code & neg != 0,
        this_or_next: ton != 0 && raw.code & ton != 0,
    })
}

fn core_args(raw: &RawOp) -> Vec<Arg> {
    raw.args
        .iter()
        .map(|arg| match arg {
            RawArg::Int(n) => Arg::Int(*n),
            RawArg::Str(s) if s.starts_with(':') => Arg::Local(s.clone()),
            RawArg::Str(s) if s.starts_with('$') => Arg::Global(s.clone()),
            RawArg::Str(s) if s.starts_with('@') => Arg::Text(s.clone()),
            RawArg::Str(s) => Arg::Name(s.clone()),
        })
        .collect()
}

/// How many operations of each table the language writes, and which operations it leaves most often.
pub struct Measure {
    /// table → (written, total)
    pub tables: BTreeMap<String, (usize, usize)>,
    /// operation → times left in the kit's form
    pub left: BTreeMap<String, usize>,
}

pub fn measure(atlas: &Atlas, viewer: &Viewer) -> Measure {
    let mut tables: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut left: BTreeMap<String, usize> = BTreeMap::new();
    for block in uw_decomp::extract::all(atlas) {
        let count = tables.entry(block.table.clone()).or_default();
        for raw in &block.ops {
            count.1 += 1;
            match core_op(atlas, raw) {
                Some(op) if viewer.line(atlas, &op).is_some() => count.0 += 1,
                Some(op) => *left.entry(op.name).or_default() += 1,
                None => *left.entry(format!("code {}", raw.code)).or_default() += 1,
            }
        }
    }
    Measure { tables, left }
}

fn percent(part: usize, whole: usize) -> f64 {
    if whole == 0 { 0.0 } else { part as f64 * 100.0 / whole as f64 }
}

/// Formats one block of Native operations through [`Viewer`] with indentation.
fn render_ops(atlas: &Atlas, viewer: &Viewer, raw_ops: &[RawOp], indent: &str) -> String {
    let mut out = String::new();
    let core_ops: Vec<Op> = raw_ops
        .iter()
        .map(|raw| {
            // a code the atlas does not know stays in its place, by its number
            core_op(atlas, raw).unwrap_or_else(|| Op {
                name: format!("unknown_op_{}", raw.code),
                args: core_args(raw),
                neg: false,
                this_or_next: false,
            })
        })
        .collect();
    for line in viewer.block(atlas, &core_ops) {
        let pad = "  ".repeat(line.depth);
        out.push_str(&format!("{indent}{pad}{}\n", line.text));
    }
    out
}

fn value_list(value: &serde_json::Value) -> Option<&Vec<serde_json::Value>> {
    value.as_array().or_else(|| value.get("list").and_then(serde_json::Value::as_array))
}

/// Lists all dialog states in kit order with their line count and `dialog.<state>[0]` key.
pub fn render_dialog_states(atlas: &Atlas) -> Result<String, String> {
    let Some(table) = atlas.tables.get("dialogs") else {
        return Err("the atlas has no `dialogs` table".into());
    };
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in &table.entries {
        if let Some(state) = value_list(&entry.value).and_then(|f| f.get(1)).and_then(serde_json::Value::as_str) {
            *counts.entry(state.to_owned()).or_default() += 1;
        }
    }
    let mut out = format!("dialog states ({} state(s), {} total line(s)):\n", counts.len(), table.entries.len());
    for (state, count) in counts {
        out.push_str(&format!("  dialog.{state}[0..{count}]  ({count} line{})\n", if count == 1 { "" } else { "s" }));
    }
    Ok(out)
}

/// Renders one dialog state (`dialog.<state>`) or one specific line (`dialog.<state>[n]`) with
/// its K8 key (`dialog.<state>[n]`) beside every line (0-based in kit order, preparation lines included).
pub fn render_dialog(atlas: &Atlas, viewer: &Viewer, spec: &str) -> Result<String, String> {
    let Some(table) = atlas.tables.get("dialogs") else {
        return Err("the atlas has no `dialogs` table".into());
    };
    let (state, want_index) = match spec.strip_suffix(']').and_then(|s| s.rsplit_once('[')) {
        Some((st, idx_str)) => {
            let n = idx_str
                .parse::<usize>()
                .map_err(|_| format!("dialog.{spec}: line index must be a whole number from 0"))?;
            (st, Some(n))
        }
        None => (spec, None),
    };
    let lines: Vec<&Vec<serde_json::Value>> = table
        .entries
        .iter()
        .filter_map(|e| value_list(&e.value))
        .filter(|fields| fields.get(1).and_then(serde_json::Value::as_str) == Some(state))
        .collect();
    if lines.is_empty() {
        return Err(format!("the kit has no dialog state '{state}' (run `uw view dialogs` to list states)"));
    }
    if let Some(n) = want_index {
        if n >= lines.len() {
            return Err(format!(
                "dialog state '{state}' has {} Native line(s): write dialog.{state}[0] .. dialog.{state}[{}]",
                lines.len(),
                lines.len() - 1
            ));
        }
    }
    let mut out = String::new();
    for (n, fields) in lines.iter().enumerate() {
        if want_index.is_some_and(|want| want != n) {
            continue;
        }
        let speaker = fields.first().map(|v| v.to_string()).unwrap_or_else(|| "?".into());
        let text = fields.get(3).and_then(serde_json::Value::as_str).unwrap_or("");
        let next = fields.get(4).and_then(serde_json::Value::as_str).unwrap_or("");
        out.push_str(&format!("dialog.{state}[{n}]  ({speaker}) -> {next}\n"));
        out.push_str(&format!("  text: {text:?}\n"));
        if let Some(cond_raw) = fields.get(2).and_then(uw_decomp::parse_ops) {
            if !cond_raw.is_empty() {
                out.push_str("  when:\n");
                out.push_str(&render_ops(atlas, viewer, &cond_raw, "    "));
            }
        }
        if let Some(body_raw) = fields.get(5).and_then(uw_decomp::parse_ops) {
            if !body_raw.is_empty() {
                out.push_str("  body:\n");
                out.push_str(&render_ops(atlas, viewer, &body_raw, "    "));
            }
        }
    }
    Ok(out)
}

/// The `resolve_atlas_entry_checked` error of a `uw view` target (`cmd` hands the bare name, `camp#x`), with
/// the table prefix the user wrote: a bad `#` part must reach the user, never fall back to the first record.
fn entry_error(kind: &str, err: String) -> String {
    format!("{kind}.{err}")
}

/// Renders one Native menu (`menu.<name>`) with its enter block and option keys (`menu.<name>.<option>`).
/// `name` may carry the `#n` of a repeated name; a `#` part that is not a whole number from 1 is an error
/// here, never the first record of that name.
pub fn render_menu(atlas: &Atlas, viewer: &Viewer, name: &str) -> Result<String, String> {
    let Some(table) = atlas.tables.get("menus") else {
        return Err("the atlas has no `menus` table".into());
    };
    let found = crate::native_guard::resolve_atlas_entry_checked(table, name)
        .map_err(|err| entry_error("menu", err))?;
    let Some((resolved, entry)) = found else {
        return Err(format!("the kit has no menu '{name}'"));
    };
    let Some(fields) = value_list(&entry.value) else {
        return Err(format!("menu '{resolved}' has no record data in the atlas"));
    };
    let text = fields.get(2).and_then(serde_json::Value::as_str).unwrap_or("");
    let mut out = format!("menu.{resolved}\n  text: {text:?}\n");
    if let Some(enter_raw) = fields.get(4).and_then(uw_decomp::parse_ops) {
        if !enter_raw.is_empty() {
            out.push_str("  enter:\n");
            out.push_str(&render_ops(atlas, viewer, &enter_raw, "    "));
        }
    }
    if let Some(opts) = fields.get(5).and_then(value_list) {
        for opt in opts {
            let Some(parts) = value_list(opt) else { continue };
            let opt_id = parts.first().and_then(serde_json::Value::as_str).unwrap_or("?");
            let opt_text = parts.get(2).and_then(serde_json::Value::as_str).unwrap_or("");
            out.push_str(&format!("  menu.{resolved}.{opt_id}  {opt_text:?}\n"));
            if let Some(cond_raw) = parts.get(1).and_then(uw_decomp::parse_ops) {
                if !cond_raw.is_empty() {
                    out.push_str("    when:\n");
                    out.push_str(&render_ops(atlas, viewer, &cond_raw, "      "));
                }
            }
            if let Some(body_raw) = parts.get(3).and_then(uw_decomp::parse_ops) {
                if !body_raw.is_empty() {
                    out.push_str("    body:\n");
                    out.push_str(&render_ops(atlas, viewer, &body_raw, "      "));
                }
            }
        }
    }
    Ok(out)
}

/// Renders one Native script (`script.<name>`); a `#n` part is checked like [`render_menu`]'s.
pub fn render_script(atlas: &Atlas, viewer: &Viewer, name: &str) -> Result<String, String> {
    let Some(table) = atlas.tables.get("scripts") else {
        return Err("the atlas has no `scripts` table".into());
    };
    let found = crate::native_guard::resolve_atlas_entry_checked(table, name)
        .map_err(|err| entry_error("script", err))?;
    let Some((resolved, entry)) = found else {
        return Err(format!("the kit has no script '{name}'"));
    };
    let Some(fields) = value_list(&entry.value) else {
        return Err(format!("script '{resolved}' has no record data in the atlas"));
    };
    let mut out = format!("script.{resolved}\n");
    if let Some(raw) = fields.get(1).and_then(uw_decomp::parse_ops) {
        out.push_str(&render_ops(atlas, viewer, &raw, "  "));
    }
    Ok(out)
}

/// `uw view [<target>] [--atlas <atlas.json>] [--top N]`:
/// - no target: operation coverage measure across all tables
/// - `dialogs`: list dialog states with `dialog.<state>[0..N]` keys
/// - `dialog.<state>` / `dialog.<state>[n]`: show Native dialog lines with their `dialog.<state>[n]` keys
/// - `menu.<name>` / `script.<name>`: show one Native menu or script
pub fn cmd(args: &[String]) -> Result<(), String> {
    let mut atlas_arg = None;
    let mut top = 20usize;
    let mut target: Option<String> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--atlas" => match it.next() {
                Some(p) => atlas_arg = Some(std::path::PathBuf::from(p)),
                None => return Err("--atlas needs a path".to_owned()),
            },
            "--top" => top = it.next().and_then(|n| n.parse().ok()).ok_or("--top needs a number")?,
            other if other.starts_with('-') => return Err(format!("uw view: unknown argument '{other}'")),
            other => {
                if target.is_some() {
                    return Err(format!("uw view: unexpected argument '{other}' (give one target like `dialog.start` or `menu.camp`)"));
                }
                target = Some(other.to_owned());
            }
        }
    }
    let path = crate::atlas_path(atlas_arg)?;
    let atlas = Atlas::from_path(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    let viewer = Viewer::new();
    if let Some(target) = target {
        let rendered = if target == "dialogs" {
            render_dialog_states(&atlas)?
        } else if let Some(spec) = target.strip_prefix("dialog.") {
            render_dialog(&atlas, &viewer, spec)?
        } else if let Some(name) = target.strip_prefix("menu.") {
            render_menu(&atlas, &viewer, name)?
        } else if let Some(name) = target.strip_prefix("script.") {
            render_script(&atlas, &viewer, name)?
        } else {
            return Err(format!(
                "uw view: unsupported target '{target}' (try `dialogs`, `dialog.<state>`, `dialog.<state>[n]`, `menu.<name>` or `script.<name>`)"
            ));
        };
        print!("{rendered}");
        return Ok(());
    }
    let m = measure(&atlas, &viewer);
    let (mut written, mut total) = (0, 0);
    println!("Native operations the core language writes (D8a, read-only view):");
    for (table, (w, t)) in &m.tables {
        written += w;
        total += t;
        println!("  {table:<20} {w:>6}/{t:<6} {:>5.1}%", percent(*w, *t));
    }
    println!("  {:<20} {written:>6}/{total:<6} {:>5.1}%", "all", percent(written, total));
    let mut left: Vec<(&String, &usize)> = m.left.iter().collect();
    left.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    println!("most often left in the kit's form:");
    for (name, count) in left.into_iter().take(top) {
        println!("  {count:>6}  {name}");
    }
    Ok(())
}
