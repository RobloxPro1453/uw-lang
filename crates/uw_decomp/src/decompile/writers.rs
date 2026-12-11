//! Structured writers for the `attempt` / `for` families, in core form (SAL-B14, G3c).
//!
//! Writer-side spec — the shapes below are decided by the sibling lanes in this tree; this module
//! is the writer half of each contract, and the integrator holds the reader halves:
//!
//! **Attempt (SAL-B12, `uw_core` `Stmt::Attempt`/`Stmt::Require`, `lower/attempt.rs`).**
//! The core took the old front's pair verbatim (§4.2/§4.3): `attempt { … } else attempt { … }`
//! with an optional final plain `else { … }`, and `require <cond>` as a statement whose failing
//! condition ends the enclosing arm/block. The writer therefore keeps its spellings exactly:
//! one `attempt` arm per top-level `else_try`; the last arm prints as plain `else` only when it
//! starts with no condition, otherwise `else attempt` with its `require` inside. No `else if`
//! ever follows an attempt block (both readers refuse it with the same fix).
//!
//! **`for` (SAL-B13 teach + core `Stmt::For`).** The core head is `for <bare-name> in <kind> { … }`
//! with a range written `lo..hi` (a two-item tuple to the parser) and a `where` filter the writer
//! does not use — guard conditions stay `require` lines inside the body, which B12 made core form
//! too. The writer prints:
//! - `try_for_range` → `for <bare> in <lo>..<hi> {`, bounds exactly as written. Scale decision
//!   (SAL-B13, `kit-meta/easy/scales.toml` marks the bounds `raw`): the writer never scales —
//!   engine whole units stay whole units; the core lowering's milli ÷1000 and the loop
//!   variable's ×1000 stay in the core, and the legacy reader stores the bounds verbatim.
//! - any other `try_for_<plural>` → `for <bare> in <singular> {` (singular by the core's own
//!   rule, `lower::singular`), or `for <bare> in <singular>(<args>) {` when the opener carries
//!   extra operands past the loop variable.
//! - the loop variable is the written `:local` with its colon stripped (the core declares a
//!   fresh local; SAL-B13's legacy reader keeps the bare name as `Arg::Name`, distinct from
//!   `:local`/`$global`).
//!
//! Fallbacks that stay raw (the zero-ceiling spelling, readable by both readers as `ms { }` /
//! raw calls): a `$global` loop variable (a core `for` variable is always a local — printing it
//! bare would silently change where the loop writes), `try_for_range_backwards` (the core has no
//! backwards range), a range whose bounds are not single values both readers take (a quoted
//! string bound; SAL-B13 refuses those in a `..` head), a kind whose singular is no usable core
//! word, and any opener carrying operands in a shape the core head cannot take.
//!
//! Known reader gaps the integrator owns (this lane does not touch the readers): the legacy
//! checker still refuses a bare `Arg::Name` loop variable and a singular kind head (SAL-B13
//! taught the legacy *parser* only; its bare-kind refusal names this port), so until that port
//! and SAL-B15 (round-trip through the core reader) land, structured `for` text falls back to
//! the raw round-trip outcome — never to a wrong answer.

use super::{indented, is_identifier, is_var_text, Kind, Printer};
use crate::RawArg;

/// Words a core `for` head cannot take as its variable or its kind (they close or open clauses
/// where a name is expected: parse.rs `ends_value_word`/`opens_clause`).
const CORE_HEAD_WORDS: &[&str] = &["and", "or", "in", "where", "for", "per", "as", "else", "otherwise", "max", "when"];

/// The bare core name of a written loop variable: `:local` without its colon. A `$global` has no
/// core spelling (the core loop variable is a fresh local, so a bare `$g` would silently become
/// one) and `:_` names are reserved for lowering. `None` keeps the loop raw.
fn bare_local(var: &str) -> Option<&str> {
    let name = var.strip_prefix(':')?;
    if name.starts_with('_') || !is_identifier(name) || CORE_HEAD_WORDS.contains(&name) {
        return None;
    }
    Some(name)
}

/// The core kind word of a `try_for_<plural>` opener: the same singular the core lowering derives
/// (`parties`→`party`, `prop_instances`→`prop_instance`, `agents`→`agent`). `None` when the result
/// is no word a core head can carry, so the loop stays raw.
fn core_kind(plural: &str) -> Option<String> {
    let kind = if let Some(stem) = plural.strip_suffix("ies") {
        format!("{stem}y")
    } else if ["ches", "shes", "sses"].iter().any(|ending| plural.ends_with(ending)) {
        plural[..plural.len() - 2].to_owned()
    } else {
        plural.strip_suffix('s').unwrap_or(plural).to_owned()
    };
    if kind.is_empty() || !is_identifier(&kind) || CORE_HEAD_WORDS.contains(&kind.as_str()) {
        return None;
    }
    Some(kind)
}

/// True when an operand prints as one bare value both `for` heads take: a number, a `$global` /
/// `:local` in the bare spelling, or a reference name the atlas resolves. A quoted string is a
/// text operand — fine in a raw call, never a range bound or a head argument.
fn head_token(printer: &Printer<'_>, arg: &RawArg) -> bool {
    match arg {
        RawArg::Int(_) => true,
        RawArg::Str(s) => is_var_text(s) || (is_identifier(s) && printer.atlas.resolve_ref(s).is_some()),
    }
}

impl<'a> Printer<'a> {
    /// The `try_end` closing a `try_for_<kind>` loop at `start`, with `kind` (the operation name
    /// without `try_for_`), when the loop can print as a core `for`: the loop variable is a
    /// `:local` the core head can name, the kind has a core spelling, the operands past the
    /// variable are head tokens (exactly two bounds for `range`), and the body has no top-level
    /// `else_try`.
    pub(super) fn loop_end(&self, ops: &[crate::RawOp], start: usize) -> Option<(&'a str, usize)> {
        let op = ops.get(start)?;
        if self.has(op.code, self.neg) || self.has(op.code, self.this_or_next) {
            return None;
        }
        let named = self.atlas.op_for_code(self.base(op.code))?;
        let kind = named.name.strip_prefix("try_for_")?;
        if !is_identifier(kind) || kind == "range_backwards" {
            return None;
        }
        let crate::RawArg::Str(var) = op.args.first()? else { return None };
        // Only a `:local` becomes the core loop variable; a `$global` destination stays raw
        // (see the module spec), as does a sigil operand no reader takes bare.
        if bare_local(var).is_none() {
            return None;
        }
        let rest = &op.args[1..];
        if kind == "range" {
            if rest.len() != 2 || !rest.iter().all(|arg| head_token(self, arg)) {
                return None;
            }
        } else if core_kind(kind).is_none() || !rest.iter().all(|arg| head_token(self, arg)) {
            return None;
        }
        let end = self.matching_end(ops, start)?;
        let mut depth = 0usize;
        for op in &ops[start + 1..end] {
            match self.kind(op.code) {
                Kind::Open => depth += 1,
                Kind::End => depth = depth.checked_sub(1)?,
                // A top-level `else_try` has no place inside a `for` body.
                Kind::Else if depth == 0 => return None,
                Kind::Else | Kind::Other => {}
            }
        }
        Some((kind, end))
    }

    /// One core `for` loop; the body is printed again, recursively. The head:
    /// `for <bare> in <lo>..<hi> {` for `range`, `for <bare> in <singular>[(<args>)] {` otherwise.
    /// The only caller (`loop_end`) has already proven every part of the head writable, so a
    /// missing piece here prints nothing rather than a half-head.
    pub(super) fn for_into(&self, kind: &str, opener: &crate::RawOp, body: &[crate::RawOp], indent: usize, out: &mut Vec<String>) {
        let Some(named) = self.atlas.op_for_code(self.base(opener.code)) else { return };
        let Some(RawArg::Str(var)) = opener.args.first() else { return };
        let Some(var) = bare_local(var) else { return };
        // The kit names the operands from the operation's own argument list, the loop variable
        // first: the head values keep their original index.
        let values: Vec<String> =
            opener.args.iter().enumerate().skip(1).map(|(index, arg)| self.arg(named, index, arg)).collect();
        let head = if kind == "range" {
            if values.len() != 2 {
                return;
            }
            format!("for {var} in {}..{} {{", values[0], values[1])
        } else {
            let Some(kind) = core_kind(kind) else { return };
            if values.is_empty() {
                format!("for {var} in {kind} {{")
            } else {
                format!("for {var} in {kind}({}) {{", values.join(", "))
            }
        };
        out.push(indented(indent, &head));
        self.structured_into(body, indent + 1, out);
        out.push(indented(indent, "}"));
    }

    /// A whole `try_begin … try_end` block (`block` includes both) whose arms are not a clean `if`:
    /// `attempt { } else attempt { } else { }` (SAL-B12's core `Stmt::Attempt`), one arm per
    /// top-level `else_try`. The last arm prints as a plain `else` when it starts with no `require`.
    pub(super) fn attempt_into(&self, block: &[crate::RawOp], indent: usize, out: &mut Vec<String>) {
        // The only caller passes a `try_begin … try_end` slice (at least two operations), but an
        // empty slice would underflow `last` below.
        let Some(last) = block.len().checked_sub(1) else { return };
        let mut bounds = Vec::new();
        let mut start = 1;
        let mut depth = 0usize;
        for (index, op) in block.iter().enumerate().take(last).skip(1) {
            match self.kind(op.code) {
                Kind::Open => depth += 1,
                Kind::End => depth = depth.saturating_sub(1),
                Kind::Else if depth == 0 => {
                    bounds.push((start, index));
                    start = index + 1;
                }
                Kind::Else | Kind::Other => {}
            }
        }
        bounds.push((start, last));
        let count = bounds.len();
        for (position, (from, to)) in bounds.iter().enumerate() {
            let arm = &block[*from..*to];
            let head = if position == 0 {
                "attempt {".to_owned()
            } else if position + 1 == count && !self.arm_guarded(arm) {
                "} else {".to_owned()
            } else {
                "} else attempt {".to_owned()
            };
            out.push(indented(indent, &head));
            self.structured_into(arm, indent + 1, out);
        }
        out.push(indented(indent, "}"));
    }

    /// True when an arm starts with conditions, so its first line is a `require`.
    fn arm_guarded(&self, arm: &[crate::RawOp]) -> bool {
        self.cond_parts(arm).is_some_and(|(parts, _)| !parts.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decompile::{decompile, Mode};
    use crate::RawOp;
    use uw_atlas::Atlas;

    fn atlas() -> Atlas {
        let text = r#"{
          "schema": 1, "kit_hash": "t",
          "ops": [
            {"name":"neg","code":2147483648,"line":440,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"this_or_next","code":1073741824,"line":441,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"try_end","code":3,"line":16,"signature":"(try_end),","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"try_begin","code":4,"line":17,"signature":"(try_begin),","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"else_try","code":5,"line":18,"signature":"(else_try),","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"try_for_range","code":6,"line":19,"signature":"(try_for_range,<destination>,<lower_bound>,<upper_bound>),","lhs":true,"can_fail":false,"global_lhs":false},
            {"name":"try_for_range_backwards","code":7,"line":20,"signature":"(try_for_range_backwards,<destination>,<lower_bound>,<upper_bound>),","lhs":true,"can_fail":false,"global_lhs":false},
            {"name":"try_for_parties","code":11,"line":26,"signature":"(try_for_parties,<destination>),","lhs":true,"can_fail":false,"global_lhs":false},
            {"name":"try_for_prop_instances","code":12,"line":27,"signature":"(try_for_prop_instances,<destination>,<scene_prop_id>),","lhs":true,"can_fail":false,"global_lhs":false},
            {"name":"ge","code":30,"line":30,"signature":"(ge,<value>,<value>),","lhs":false,"can_fail":true,"global_lhs":false},
            {"name":"eq","code":31,"line":31,"signature":"(eq,<value>,<value>),","lhs":false,"can_fail":true,"global_lhs":false},
            {"name":"party_is_active","code":132,"line":94,"signature":"(party_is_active,<party_id>),","lhs":false,"can_fail":true,"global_lhs":false},
            {"name":"display_message","code":1106,"line":482,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"change_screen_map","code":2052,"line":1093,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"assign","code":2133,"line":40,"signature":"","lhs":true,"can_fail":false,"global_lhs":false}
          ],
          "hooks": ["game_start"],
          "ranges": [],
          "constants": [],
          "tables": {
            "parties": {"module":"module_parties","var":"parties","id_file":"ID_parties","id_prefix":"p_","ref_tag":"p",
              "entries": [
                {"index":26,"name":"town_6","id":"p_town_6","dup":null,"line":1,"value":[]}
              ]}
          }
        }"#;
        Atlas::from_str(text).unwrap()
    }

    fn op(code: u64, args: Vec<RawArg>) -> RawOp {
        RawOp { code, args }
    }
    fn int(n: i64) -> RawArg {
        RawArg::Int(n)
    }
    fn text(s: &str) -> RawArg {
        RawArg::Str(s.to_owned())
    }

    /// The core reader (SAL-B12/B13 landed reader halves) over a printed head with a bare body.
    fn core_parses(body: &str) -> Result<(), String> {
        let wrapped = format!("fn probe() {{\n{body}\n}}\n");
        uw_core::parse("probe", "probe.uw", &wrapped).map(|_| ()).map_err(|es| format!("{es:?}"))
    }

    #[test]
    fn core_singular_matches_the_core_lowering_rule() {
        assert_eq!(core_kind("parties").as_deref(), Some("party"));
        assert_eq!(core_kind("agents").as_deref(), Some("agent"));
        assert_eq!(core_kind("prop_instances").as_deref(), Some("prop_instance"));
        assert_eq!(core_kind("players").as_deref(), Some("player"));
        assert_eq!(core_kind("s").as_deref(), None);
        assert_eq!(core_kind("in").as_deref(), None);
    }

    #[test]
    fn a_range_loop_prints_as_core_dotdot_with_the_written_bounds() {
        let atlas = atlas();
        let ops = vec![op(6, vec![text(":i"), int(0), int(3)]), op(2052, vec![]), op(3, vec![])];
        let printed = decompile(&atlas, &ops, Mode::Structured);
        assert_eq!(printed, "for i in 0..3 {\n    change_screen_map()\n}");
        // Both readers take the head back today: the core (existing `Stmt::For`) and the legacy
        // reader SAL-B13 taught (bare variable over a `..` range, bounds stored as written).
        core_parses(&printed).unwrap_or_else(|e| panic!("core reader: {e}\n{printed}"));
        assert!(uw_syntax::parse_block(&printed).is_ok(), "legacy reader: {printed}");
        // A negative lower bound is one integer literal on both sides of the boundary.
        let ops = vec![op(6, vec![text(":i"), int(-5), int(3)]), op(3, vec![])];
        let printed = decompile(&atlas, &ops, Mode::Structured);
        assert_eq!(printed, "for i in -5..3 {\n}");
        assert!(uw_syntax::parse_block(&printed).is_ok(), "legacy reader: {printed}");
        core_parses(&printed).unwrap_or_else(|e| panic!("core reader: {e}\n{printed}"));
        // A `$global` bound is a single value SAL-B13 accepts; it prints as written, unscaled.
        let ops = vec![op(6, vec![text(":i"), int(0), text("$g_hi")]), op(3, vec![])];
        let printed = decompile(&atlas, &ops, Mode::Structured);
        assert_eq!(printed, "for i in 0..$g_hi {\n}");
        assert!(uw_syntax::parse_block(&printed).is_ok(), "legacy reader: {printed}");
    }

    #[test]
    fn loops_without_a_core_head_stay_raw() {
        let atlas = atlas();
        // A `$global` destination: a core loop variable is always a fresh local.
        let ops = vec![op(6, vec![text("$g_i"), int(0), int(3)]), op(2052, vec![]), op(3, vec![])];
        assert_eq!(
            decompile(&atlas, &ops, Mode::Structured),
            "try_for_range($g_i, 0, 3)\n    change_screen_map()\ntry_end()"
        );
        // `range_backwards` has no core spelling.
        let ops = vec![op(7, vec![text(":i"), int(3), int(0)]), op(2052, vec![]), op(3, vec![])];
        assert_eq!(
            decompile(&atlas, &ops, Mode::Structured),
            "try_for_range_backwards(:i, 3, 0)\n    change_screen_map()\ntry_end()"
        );
        // A quoted text bound is no range head on either reader.
        let ops = vec![op(6, vec![text(":i"), text("@lo"), int(3)]), op(3, vec![])];
        assert_eq!(decompile(&atlas, &ops, Mode::Structured), "try_for_range(:i, \"@lo\", 3)\ntry_end()");
        // A range opener without exactly two bounds is not the kit's range.
        let ops = vec![op(6, vec![text(":i"), int(3)]), op(3, vec![])];
        assert_eq!(decompile(&atlas, &ops, Mode::Structured), "try_for_range(:i, 3)\ntry_end()");
    }

    #[test]
    fn a_kind_loop_prints_as_core_singular_and_keeps_its_require_guard() {
        let atlas = atlas();
        let ops = vec![op(11, vec![text(":p")]), op(132, vec![text(":p")]), op(2052, vec![]), op(3, vec![])];
        assert_eq!(
            decompile(&atlas, &ops, Mode::Structured),
            "for p in party {\n    require party_is_active(:p)\n    change_screen_map()\n}"
        );
        // Extra head operands travel as written call arguments of the singular kind.
        let ops = vec![op(12, vec![text(":x"), text("p_town_6")]), op(3, vec![])];
        let printed = decompile(&atlas, &ops, Mode::Structured);
        assert_eq!(printed, "for x in prop_instance(p_town_6) {\n}");
        core_parses(&printed).unwrap_or_else(|e| panic!("core reader: {e}\n{printed}"));
    }

    #[test]
    fn attempt_heads_are_the_core_attempt_spelling() {
        let atlas = atlas();
        // Guarded later arm stays `else attempt` with its `require`; the unguarded last arm is `else`.
        let guarded = vec![
            op(4, vec![]),
            op(2133, vec![text("$g_x"), int(1)]),
            op(5, vec![]),
            op(132, vec![text("p_town_6")]),
            op(2052, vec![]),
            op(3, vec![]),
        ];
        assert_eq!(
            decompile(&atlas, &guarded, Mode::Structured),
            concat!(
                "attempt {\n",
                "    assign($g_x, 1)\n",
                "} else attempt {\n",
                "    require party_is_active(p_town_6)\n",
                "    change_screen_map()\n",
                "}"
            )
        );
        // A sigil-free attempt block parses in the core reader SAL-B12 landed. (The first arm
        // starts with a plain call, so the block is no clean `if`; the second arm's guard is its
        // `require`.)
        let bare = vec![
            op(4, vec![]),
            op(2052, vec![]),
            op(5, vec![]),
            op(132, vec![text("p_town_6")]),
            op(2052, vec![]),
            op(3, vec![]),
        ];
        let printed = decompile(&atlas, &bare, Mode::Structured);
        assert_eq!(
            printed,
            "attempt {\n    change_screen_map()\n} else attempt {\n    require party_is_active(p_town_6)\n    change_screen_map()\n}"
        );
        core_parses(&printed).unwrap_or_else(|e| panic!("core reader: {e}\n{printed}"));
        assert!(uw_syntax::parse_block(&printed).is_ok(), "legacy reader: {printed}");
    }
}
