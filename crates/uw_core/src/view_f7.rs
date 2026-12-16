//! F7 (SAL-B05): a loop written back as `for` — Native `try_for_* … try_end` blocks read as the
//! language's own loop (`for a in agent where … { … }`, `for i in 0..10 { … }`).
//!
//! This file is deliberately collision-free: it does not touch `view.rs` or `lib.rs`. The integrator
//! wires it in at two points (see the end of this header); until then nothing calls it, and the walker
//! below is exercised only by this module's own unit tests.
//!
//! Wire point 1 (`lib.rs`, next to `pub mod view;`): `pub mod view_f7;`.
//! Wire point 2 (`view.rs`, `Viewer::statements`): add one arm before the catch-all, delegating to
//! [`loop_head_at`] / [`block_with_loops`]. The smallest honest wiring is to make `Viewer::block`
//! delegate to [`block_with_loops`] (one line); the surgical wiring is an arm in `statements` that
//! calls `loop_head_at`, emits `head.head_text()`, recurses at `depth + 1` and closes with `}`.
//! When wiring, two private helpers of `view.rs` can replace local copies here: `Viewer::arg`
//! (make it `pub(crate)` and drop `arg_text`) and `Viewer::conditions_text` (drop `conditions_text`).
//!
//! What is recognised, exactly as the lowering writes it (`lower::stmt::for_head`):
//! - `try_for_agents` / `try_for_parties` / `try_for_players` / `try_for_prop_instances` (and, by the
//!   same plural-stem rule, any other `try_for_<kind>s` the kit ever grows): `for <dest> in <kind>`,
//!   with the operation's extra arguments as the kind call's arguments
//!   (`agent(pos, radius)`, `prop(scene_prop.x)`, `player(skip)`). Extra-argument counts are capped
//!   by the kit's own parameter lists (`kit-meta/easy/ops.json`: parties 1, agents 3 with its two
//!   optional, players 2, prop instances 2).
//! - `try_for_range` over a tuple range: the compiler counter temp plus the `store_mul …, 1000` that
//!   scales it into the loop variable, so the pair reads `for <var> in <lo>..<hi>` and the
//!   `store_mul` is consumed. A range with no such `store_mul` (raw Native, or a table-kind loop
//!   `for t in troop`, which the operations alone cannot tell apart from `0..<count>`) reads with
//!   the destination itself as the variable.
//! - Leading bare conditions of the body are the `for`'s `where` filter (a failed condition skips
//!   the turn, in Native exactly as in the language). The compiler's own guard temps
//!   (`:_uw_ret == 0`, `:_uw_loop<n>_brk == 0`, written by the `return`/`break` lowering) are
//!   skipped, not shown as filters.
//!
//! What is *not* recognised stays visible in the kit's form, so nothing is hidden:
//! - `try_for_range_backwards`: the language has no backwards range, so the head (and its closing
//!   `try_end`) stay raw while the body still reads as statements.
//! - A head whose destination is not a local, whose bounds/arguments the language cannot write
//!   (a register, a global, an unresolvable name), or that carries `neg`/`this_or_next`.
//! - A filter condition the language cannot write: the conditions then stay in the body as raw
//!   lines instead of being folded into `where`.
//! - A loop with no `try_end`: the head is shown, the rest reads at the deeper depth, and no
//!   closing brace is invented.

use std::collections::HashMap;

use uw_atlas::Atlas;

use crate::lower::kit::kit_constant_names;
use crate::lower::singular;
use crate::view::{Line, Viewer, raw};
use crate::{Arg, Op};

/// One loop head written back: the variable, the iteration source, the optional `where` filter
/// (already joined as one expression), and how many operations the head occupied (the loop
/// operation, a range's scaling `store_mul`, guard temps and filter conditions).
#[derive(Debug, Clone, PartialEq)]
pub struct LoopHead {
    pub var: String,
    pub iter: String,
    pub filter: Option<String>,
    pub consumed: usize,
}

impl LoopHead {
    /// The head as one line of the language, without the opening brace:
    /// `for a in agent where a.is_alive`.
    pub fn head_text(&self) -> String {
        match &self.filter {
            Some(filter) => format!("for {} in {} where {filter}", self.var, self.iter),
            None => format!("for {} in {}", self.var, self.iter),
        }
    }
}

/// True for every Native loop operation (`try_for_range`, `try_for_agents`, …), including
/// `try_for_range_backwards`, which [`loop_head_at`] refuses but the walker still has to contain.
pub fn is_loop_op(name: &str) -> bool {
    name.starts_with("try_for_")
}

/// The most arguments each known loop operation takes, destination included
/// (`kit-meta/easy/ops.json` parameter lists; the extras are the kit's optional parameters).
fn max_args(name: &str) -> Option<usize> {
    match name {
        "try_for_parties" => Some(1),
        "try_for_agents" => Some(3),
        "try_for_players" | "try_for_prop_instances" => Some(2),
        "try_for_range" => Some(3),
        _ => None, // a future `try_for_<kind>s`: any count the operation was actually given
    }
}

/// The kind word of a `try_for_<kind>s` operation, as the language writes it: the singular of the
/// plural (`parties` → `party`), cut back to the vocabulary's own subject when the operations on
/// those objects are named after a shorter word (`prop_instances` → `prop`, whose words are
/// `prop.*`). Read from the committed vocabulary, never a hand list — the same rule, turned
/// around, as the lowering's `loop_op_of_kind`.
fn cached_subjects() -> &'static Vec<String> {
    static SUBJECTS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    SUBJECTS.get_or_init(|| {
        crate::lower::kit::kit_properties(&crate::lower::kit::kit_ops())
            .iter()
            .map(|prop| prop.path.split('.').next().unwrap_or(&prop.path).to_owned())
            .collect()
    })
}

fn cached_constants() -> &'static HashMap<String, String> {
    static CONSTS: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    CONSTS.get_or_init(kit_constant_names)
}

fn loop_kind(plural: &str) -> String {
    let one = singular(plural);
    let subjects = cached_subjects();
    if subjects.iter().any(|subject| subject == &one) {
        return one;
    }
    subjects
        .iter()
        .filter(|subject| one.starts_with(&format!("{subject}_")))
        .max_by_key(|subject| subject.len())
        .cloned()
        .unwrap_or(one)
}

/// One argument as the language writes it — the same reading as `Viewer::arg` (`view.rs`): a kit
/// thing (`scene_prop.cuttable_tree`), a kit constant (`ca.strength`), a number in the engine's
/// units, a quick string, a bare local, a Native global (`global.g_x`), or a register (`reg0`).
fn arg_text(atlas: &Atlas, constants: &HashMap<String, String>, arg: &Arg) -> Option<String> {
    match arg {
        Arg::Int(n) => Some(n.to_string()),
        Arg::Text(text) => {
            let text = text.strip_prefix('@')?;
            (!text.contains(['"', '{'])).then(|| format!("\"{text}\""))
        }
        Arg::Name(name) => {
            if crate::view_h1::is_register_name(name) {
                return Some(name.clone());
            }
            if let Some(easy) = constants.get(name) {
                if atlas.constant(name).is_some() {
                    return Some(easy.clone());
                }
            }
            let (table, entry) = atlas.resolve_ref(name)?;
            let entry_name = entry.name.as_deref()?;
            if !entry_name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                return None;
            }
            Some(format!("{}.{}", singular(table), entry_name.to_lowercase()))
        }
        Arg::Local(name) => Some(name.trim_start_matches(':').to_owned()),
        Arg::Global(name) => crate::view_h1::global_spelling(name),
        Arg::Reg(n) => Some(format!("reg{n}")),
        Arg::ScriptIndex(_) => None,
    }
}

/// A bare local's name without its `:` (`:town` → `town`); anything else is not a loop variable.
fn local_name(arg: &Arg) -> Option<String> {
    match arg {
        Arg::Local(name) => Some(name.trim_start_matches(':').to_owned()),
        _ => None,
    }
}

/// The compiler's own guard conditions at a loop's head (`return`/`break` lowering): they are not
/// part of the source loop, so the view skips them instead of showing them as a `where` filter.
/// The names are the lowering's (`lower::RET_FLAG`, `loop_names`' `:_uw_loop<n>_brk`).
fn is_guard_temp(op: &Op) -> bool {
    if op.name != "eq" || op.neg || op.this_or_next {
        return false;
    }
    match op.args.as_slice() {
        [Arg::Local(name), Arg::Int(0)] => {
            name == ":_uw_ret" || (name.starts_with(":_uw_loop") && name.ends_with("_brk"))
        }
        _ => false,
    }
}

fn is_condition(atlas: &Atlas, op: &Op) -> bool {
    op.neg || op.this_or_next || atlas.op(&op.name).is_some_and(|o| o.can_fail)
}

/// Leading conditions as one expression: `and` between them, `or` after a `this_or_next` one.
/// The same grouping `view.rs` applies to a `try_begin`'s conditions (integrator: dedup against
/// `Viewer::conditions_text` when wiring).
fn conditions_text(viewer: &Viewer, atlas: &Atlas, ops: &[Op]) -> Option<String> {
    let mut groups: Vec<Vec<String>> = vec![Vec::new()];
    for op in ops {
        let mut plain = op.clone();
        plain.this_or_next = false;
        let part = viewer.condition(atlas, &plain)?;
        groups.last_mut()?.push(part);
        if !op.this_or_next {
            groups.push(Vec::new());
        }
    }
    groups.retain(|group| !group.is_empty());
    let several = groups.len() > 1;
    let parts: Vec<String> = groups
        .into_iter()
        .map(|group| {
            let wrap_member = group.len() > 1;
            let members: Vec<String> = group
                .into_iter()
                .map(|m| {
                    if wrap_member && m.contains(" and ") {
                        format!("({m})")
                    } else {
                        m
                    }
                })
                .collect();
            let joined = members.join(" or ");
            if several && joined.contains(" or ") {
                format!("({joined})")
            } else {
                joined
            }
        })
        .collect();
    Some(parts.join(" and "))
}

/// The loop head at `ops[i]` (which must be a `try_for_*` operation), or `None` when the language
/// cannot write it faithfully. On success `consumed` counts the head operation, a range's
/// scaling `store_mul`, the skipped guard temps and the `where` conditions, when those exist
/// and read as conditions; an unwritable condition is left for the body instead.
pub fn loop_head_at(viewer: &Viewer, atlas: &Atlas, ops: &[Op], i: usize) -> Option<LoopHead> {
    let op = ops.get(i)?;
    if op.neg || op.this_or_next || !is_loop_op(&op.name) {
        return None;
    }
    // No backwards range in the language.
    if op.name == "try_for_range_backwards" {
        return None;
    }
    if let Some(max) = max_args(&op.name) {
        if op.args.len() > max {
            return None;
        }
    }
    let constants = cached_constants();
    let (var, iter, head_len) = if op.name == "try_for_range" {
        let [dest, lo, hi] = op.args.as_slice() else {
            return None;
        };
        let lo = arg_text(atlas, constants, lo)?;
        let hi = arg_text(atlas, constants, hi)?;
        // The tuple range's own shape: counter temp, then `store_mul <var>, <counter>, 1000`.
        // The variable is the `store_mul`'s destination; the counter is a compiler temp.
        let scaled = ops.get(i + 1).and_then(|next| {
            if next.name != "store_mul" || next.neg || next.this_or_next {
                return None;
            }
            match next.args.as_slice() {
                [Arg::Local(var), counter, Arg::Int(1000)] if counter == dest => {
                    Some(var.trim_start_matches(':').to_owned())
                }
                _ => None,
            }
        });
        match scaled {
            Some(var) => (var, format!("{lo}..{hi}"), 2),
            None => (local_name(dest)?, format!("{lo}..{hi}"), 1),
        }
    } else {
        let plural = op.name.strip_prefix("try_for_")?;
        let (dest, extras) = op.args.split_first()?;
        let var = local_name(dest)?;
        let kind = loop_kind(plural);
        let mut extra_texts = Vec::new();
        for extra in extras {
            extra_texts.push(arg_text(atlas, constants, extra)?);
        }
        let iter = if extra_texts.is_empty() {
            kind
        } else {
            format!("{}({})", kind, extra_texts.join(", "))
        };
        (var, iter, 1)
    };

    // The head may be followed by guard temps and the `where` conditions, in that order.
    let head_end = i + head_len;
    let mut j = head_end;
    let mut conds: Vec<Op> = Vec::new();
    let mut leading_guards = 0usize;
    while j < ops.len() && is_condition(atlas, &ops[j]) {
        if is_guard_temp(&ops[j]) {
            if conds.is_empty() {
                leading_guards += 1;
            }
        } else {
            conds.push(ops[j].clone());
        }
        j += 1;
    }
    let (filter, consumed_end) = if conds.is_empty() {
        (None, j) // only guards (or nothing): skipped / not taken
    } else {
        match conditions_text(viewer, atlas, &conds) {
            Some(filter) => (Some(filter), j),
            // Not writable as a filter: leave the conditions in the body (guards still skipped).
            None => (None, head_end + leading_guards),
        }
    };
    Some(LoopHead {
        var,
        iter,
        filter,
        consumed: consumed_end - i,
    })
}

/// A whole operation block as lines of the language, with loops read as `for`: the same reading
/// as `Viewer::block`, plus loop heads. What the language cannot write stays in the kit's form.
pub fn block_with_loops(viewer: &Viewer, atlas: &Atlas, ops: &[Op]) -> Vec<Line> {
    let mut out = Vec::new();
    let mut i = 0;
    statements(viewer, atlas, ops, &mut i, 0, &mut out);
    // An unbalanced `else_try`/`try_end` at the top: show the rest as it is.
    while i < ops.len() {
        out.push(Line {
            depth: 0,
            text: raw(&ops[i]),
            written: false,
        });
        i += 1;
    }
    out
}

/// Statements until an `else_try`/`try_end` of the enclosing block (left at `i`) or the end.
fn statements(
    viewer: &Viewer,
    atlas: &Atlas,
    ops: &[Op],
    i: &mut usize,
    depth: usize,
    out: &mut Vec<Line>,
) {
    while *i < ops.len() {
        let op = &ops[*i];
        match op.name.as_str() {
            "else_try" | "try_end" => return,
            "try_begin" => {
                *i += 1;
                try_block(viewer, atlas, ops, i, depth, out);
            }
            name if is_loop_op(name) => loop_block(viewer, atlas, ops, i, depth, out),
            _ => {
                let text = viewer.line(atlas, op);
                out.push(Line {
                    depth,
                    written: text.is_some(),
                    text: text.unwrap_or_else(|| raw(op)),
                });
                *i += 1;
            }
        }
    }
}

/// One `try_for_*` loop (head at `i`): the head as `for … {`, the body one depth in, and `}` at
/// the matching `try_end`. An unwritable head stays raw (and so does its `try_end`); a missing
/// `try_end` gets an unwritten comment instead of an invented brace.
fn loop_block(
    viewer: &Viewer,
    atlas: &Atlas,
    ops: &[Op],
    i: &mut usize,
    depth: usize,
    out: &mut Vec<Line>,
) {
    match loop_head_at(viewer, atlas, ops, *i) {
        Some(head) => {
            out.push(Line {
                depth,
                text: format!("{} {{", head.head_text()),
                written: true,
            });
            *i += head.consumed;
            statements(viewer, atlas, ops, i, depth + 1, out);
            match ops.get(*i).map(|op| op.name.as_str()) {
                Some("try_end") => {
                    *i += 1;
                    out.push(Line {
                        depth,
                        text: "}".to_owned(),
                        written: true,
                    });
                }
                _ => out.push(Line {
                    depth,
                    text: "} // (no try_end)".to_owned(),
                    written: false,
                }),
            }
        }
        None => {
            out.push(Line {
                depth,
                text: raw(&ops[*i]),
                written: false,
            });
            *i += 1;
            statements(viewer, atlas, ops, i, depth + 1, out);
            if matches!(ops.get(*i).map(|op| op.name.as_str()), Some("try_end")) {
                out.push(Line {
                    depth,
                    text: raw(&ops[*i]),
                    written: false,
                });
                *i += 1;
            }
        }
    }
}

/// The branches of a `try_begin` (already passed), through its `try_end`. Mirrors
/// `Viewer::try_block` so a loop inside an `if` (and an `if` inside a loop) keeps its depths;
/// integrator: drop this copy when wiring the loop arm into `view.rs` itself.
fn try_block(
    viewer: &Viewer,
    atlas: &Atlas,
    ops: &[Op],
    i: &mut usize,
    depth: usize,
    out: &mut Vec<Line>,
) {
    let mut first = true;
    loop {
        let start = *i;
        while *i < ops.len() && is_condition(atlas, &ops[*i]) {
            *i += 1;
        }
        let head = conditions_text(viewer, atlas, &ops[start..*i]);
        let keyword = if first { "if" } else { "} else if" };
        if first && start == *i {
            // A `try` with no condition only keeps a failure inside: its body reads as it is.
            statements(viewer, atlas, ops, i, depth, out);
            while *i < ops.len() && ops[*i].name != "try_end" {
                out.push(Line {
                    depth,
                    text: raw(&ops[*i]),
                    written: false,
                });
                *i += 1;
            }
            *i += 1;
            return;
        }
        match (&head, start == *i) {
            (_, true) => out.push(Line {
                depth,
                text: "} else {".to_owned(),
                written: true,
            }),
            (Some(head), false) => out.push(Line {
                depth,
                text: format!("{keyword} {head} {{"),
                written: true,
            }),
            (None, false) => {
                out.push(Line {
                    depth,
                    text: format!("{keyword} (kit conditions) {{"),
                    written: false,
                });
                for op in &ops[start..*i] {
                    out.push(Line {
                        depth: depth + 1,
                        text: format!("// {}", raw(op)),
                        written: false,
                    });
                }
            }
        }
        statements(viewer, atlas, ops, i, depth + 1, out);
        first = false;
        match ops.get(*i).map(|op| op.name.as_str()) {
            Some("else_try") => *i += 1,
            Some("try_end") => {
                *i += 1;
                out.push(Line {
                    depth,
                    text: "}".to_owned(),
                    written: true,
                });
                return;
            }
            _ => {
                out.push(Line {
                    depth,
                    text: "} // (no try_end)".to_owned(),
                    written: false,
                });
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small inline atlas with the loop operations, two conditions and one scene prop: the
    /// shapes under test, without a kit dump.
    fn atlas() -> Atlas {
        fn op_entry(name: &str, code: u32, can_fail: bool) -> String {
            format!(
                r#"{{"name": "{name}", "code": {code}, "line": null, "signature": "", "lhs": false, "can_fail": {can_fail}, "global_lhs": false}}"#
            )
        }
        let ops = [
            op_entry("try_begin", 4, false),
            op_entry("else_try", 5, false),
            op_entry("try_end", 3, false),
            op_entry("try_for_range", 6, false),
            op_entry("try_for_range_backwards", 7, false),
            op_entry("try_for_parties", 11, false),
            op_entry("try_for_agents", 12, false),
            op_entry("try_for_prop_instances", 16, false),
            op_entry("try_for_players", 17, false),
            op_entry("store_mul", 40, false),
            op_entry("change_screen_map", 50, false),
            op_entry("agent_is_alive", 60, true),
            op_entry("eq", 31, true),
        ];
        let json = format!(
            r#"{{
  "schema": 1,
  "ops": [{}],
  "hooks": ["game_start"],
  "ranges": [],
  "constants": [],
  "globals": [],
  "tables": {{
    "scene_props": {{
      "module": "module_scene_props.py", "var": "scene_props", "id_file": null, "id_prefix": "spr_", "ref_tag": "spr",
      "entries": [{{"index": 0, "name": "cuttable_tree", "id": "spr_cuttable_tree", "dup": null, "line": null, "value": "spr_cuttable_tree"}}]
    }},
    "parties": {{
      "module": "module_parties.py", "var": "parties", "id_file": null, "id_prefix": "p", "ref_tag": "p",
      "entries": [{{"index": 0, "name": "main_party", "id": "p_main_party", "dup": null, "line": null, "value": "p_main_party"}}]
    }}
  }}
}}"#,
            ops.join(",\n    ")
        );
        Atlas::from_str(&json).expect("the inline atlas is valid")
    }

    fn op(name: &str, args: Vec<Arg>) -> Op {
        Op {
            name: name.to_owned(),
            args,
            neg: false,
            this_or_next: false,
        }
    }

    fn local(name: &str) -> Arg {
        Arg::Local(format!(":{name}"))
    }

    fn lines(ops: &[Op]) -> Vec<(usize, String, bool)> {
        let viewer = Viewer::new();
        block_with_loops(&viewer, &atlas(), ops)
            .iter()
            .map(|line| (line.depth, line.text.clone(), line.written))
            .collect()
    }

    fn texts(ops: &[Op]) -> Vec<String> {
        lines(ops).into_iter().map(|(_, text, _)| text).collect()
    }

    #[test]
    fn an_agent_loop_reads_as_for_in_agent() {
        let ops = vec![
            op("try_for_agents", vec![local("a")]),
            op("change_screen_map", vec![]),
            op("try_end", vec![]),
        ];
        assert_eq!(
            lines(&ops),
            vec![
                (0, "for a in agent {".to_owned(), true),
                (1, "screen.map()".to_owned(), true),
                (0, "}".to_owned(), true),
            ]
        );
    }

    #[test]
    fn a_party_loop_with_no_body_still_closes() {
        let ops = vec![
            op("try_for_parties", vec![local("p")]),
            op("try_end", vec![]),
        ];
        assert_eq!(texts(&ops), vec!["for p in party {", "}"]);
    }

    #[test]
    fn leading_conditions_are_the_where_filter() {
        let mut alive = op("agent_is_alive", vec![local("a")]);
        alive.this_or_next = true;
        let ops = vec![
            op("try_for_agents", vec![local("a")]),
            alive,
            op("eq", vec![local("a"), Arg::Int(3)]),
            op("change_screen_map", vec![]),
            op("try_end", vec![]),
        ];
        assert_eq!(
            texts(&ops)[0],
            "for a in agent where a.is_alive or a == 3 {"
        );
    }

    #[test]
    fn a_raw_range_loop_reads_as_dotdot() {
        let ops = vec![
            op("try_for_range", vec![local("i"), Arg::Int(0), Arg::Int(10)]),
            op("change_screen_map", vec![]),
            op("try_end", vec![]),
        ];
        assert_eq!(texts(&ops)[0], "for i in 0..10 {");
    }

    #[test]
    fn a_range_with_local_bounds_reads_as_dotdot() {
        let ops = vec![
            op("try_for_range", vec![local("i"), local("lo"), local("hi")]),
            op("try_end", vec![]),
        ];
        assert_eq!(texts(&ops)[0], "for i in lo..hi {");
    }

    #[test]
    fn a_scaled_range_consumes_its_store_mul() {
        // `for i in 0..10`: counter temp, then the ×1000 scale into the variable.
        let ops = vec![
            op(
                "try_for_range",
                vec![local("_uwfor0"), Arg::Int(0), Arg::Int(10)],
            ),
            op(
                "store_mul",
                vec![local("i"), local("_uwfor0"), Arg::Int(1000)],
            ),
            op("change_screen_map", vec![]),
            op("try_end", vec![]),
        ];
        assert_eq!(
            lines(&ops),
            vec![
                (0, "for i in 0..10 {".to_owned(), true),
                (1, "screen.map()".to_owned(), true),
                (0, "}".to_owned(), true),
            ]
        );
    }

    #[test]
    fn a_backwards_range_stays_in_the_kit_form() {
        let ops = vec![
            op(
                "try_for_range_backwards",
                vec![local("i"), Arg::Int(0), Arg::Int(10)],
            ),
            op("change_screen_map", vec![]),
            op("try_end", vec![]),
        ];
        let got = lines(&ops);
        assert_eq!(
            got[0],
            (0, "(try_for_range_backwards, :i, 0, 10)".to_owned(), false)
        );
        // the body still reads as statements, and the loop does not leak a `for`
        assert_eq!(got[1].1, "screen.map()");
        assert!(
            got.iter().all(|(_, text, _)| !text.starts_with("for ")),
            "{got:?}"
        );
    }

    #[test]
    fn kind_loop_extra_arguments_become_call_arguments() {
        let players = vec![
            op("try_for_players", vec![local("x"), Arg::Int(1)]),
            op("try_end", vec![]),
        ];
        assert_eq!(texts(&players)[0], "for x in player(1) {");

        let props = vec![
            op(
                "try_for_prop_instances",
                vec![local("s"), Arg::Name("spr_cuttable_tree".into())],
            ),
            op("try_end", vec![]),
        ];
        assert_eq!(
            texts(&props)[0],
            "for s in prop(scene_prop.cuttable_tree) {"
        );

        let agents = vec![
            op(
                "try_for_agents",
                vec![local("a"), local("here"), Arg::Int(5000)],
            ),
            op("try_end", vec![]),
        ];
        assert_eq!(texts(&agents)[0], "for a in agent(here, 5000) {");
    }

    #[test]
    fn guard_temps_are_skipped_not_shown_as_a_filter() {
        let ops = vec![
            op(
                "try_for_range",
                vec![local("_uwfor0"), Arg::Int(0), Arg::Int(3)],
            ),
            op(
                "store_mul",
                vec![local("i"), local("_uwfor0"), Arg::Int(1000)],
            ),
            op("eq", vec![local("_uw_ret"), Arg::Int(0)]),
            op("eq", vec![local("_uw_loop0_brk"), Arg::Int(0)]),
            op("eq", vec![local("i"), Arg::Int(2)]),
            op("change_screen_map", vec![]),
            op("try_end", vec![]),
        ];
        assert_eq!(texts(&ops)[0], "for i in 0..3 where i == 2 {");
    }

    #[test]
    fn loops_nest_and_live_inside_an_if() {
        let ops = vec![
            op("try_begin", vec![]),
            op("eq", vec![local("x"), Arg::Int(0)]),
            op("try_for_range", vec![local("i"), Arg::Int(0), Arg::Int(2)]),
            op("try_for_agents", vec![local("a")]),
            op("change_screen_map", vec![]),
            op("try_end", vec![]),
            op("try_end", vec![]),
            op("try_end", vec![]),
        ];
        assert_eq!(
            lines(&ops),
            vec![
                (0, "if x == 0 {".to_owned(), true),
                (1, "for i in 0..2 {".to_owned(), true),
                (2, "for a in agent {".to_owned(), true),
                (3, "screen.map()".to_owned(), true),
                (2, "}".to_owned(), true),
                (1, "}".to_owned(), true),
                (0, "}".to_owned(), true),
            ]
        );
    }

    #[test]
    fn an_unwritable_head_stays_raw_and_contains_its_end() {
        // a register destination is no loop variable the language can name
        let ops = vec![
            op("try_for_agents", vec![Arg::Reg(0)]),
            op("change_screen_map", vec![]),
            op("try_end", vec![]),
            op("change_screen_map", vec![]),
        ];
        let got = lines(&ops);
        assert_eq!(got[0], (0, "(try_for_agents, reg0)".to_owned(), false));
        assert_eq!(got[1].1, "screen.map()");
        assert_eq!(got[2], (0, "(try_end)".to_owned(), false));
        // the statement after the loop is back at the outer level, not swallowed
        assert_eq!(got[3], (0, "screen.map()".to_owned(), true));
    }

    #[test]
    fn a_loop_without_try_end_invents_no_brace() {
        let ops = vec![
            op("try_for_agents", vec![local("a")]),
            op("change_screen_map", vec![]),
        ];
        let got = lines(&ops);
        assert_eq!(got[0].1, "for a in agent {");
        assert_eq!(got[2], (0, "} // (no try_end)".to_owned(), false));
    }

    #[test]
    fn loop_head_at_refuses_non_loops_and_flagged_heads() {
        let viewer = Viewer::new();
        let atlas = atlas();
        let plain = vec![op("change_screen_map", vec![])];
        assert_eq!(loop_head_at(&viewer, &atlas, &plain, 0), None);
        let mut flagged = op("try_for_agents", vec![local("a")]);
        flagged.neg = true;
        let flagged_ops = vec![flagged, op("try_end", vec![])];
        assert_eq!(loop_head_at(&viewer, &atlas, &flagged_ops, 0), None);
        // too many arguments for the operation: not a shape the kind call takes
        let wide = vec![
            op("try_for_parties", vec![local("p"), Arg::Int(1)]),
            op("try_end", vec![]),
        ];
        assert_eq!(loop_head_at(&viewer, &atlas, &wide, 0), None);
    }
}
