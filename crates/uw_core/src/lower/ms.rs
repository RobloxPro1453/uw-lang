//! `ms { … }` lowering (DIL_V1 §18, ROADMAP G2 core + H2 completion): the raw escape hatch.
//!
//! Grammar (see `parse.rs`, `Parser::ms_stmt`): inside the block each line is one raw Module System
//! operation — the spec's tuple `(op, args…)` or the call-shaped `op(args…)`, either optionally
//! prefixed `neg|` / `this_or_next|` (in the kit's order `this_or_next|neg|op`, or reversed). Both
//! spellings parse to one [`ast::MsOp`] and lower identically, verbatim: the operation name is
//! checked against the atlas through [`Ctx::checked_op`] — the same path `emit` uses, including the
//! `lt`→`neg|ge` / `neq`→`neg|eq` / `le`→`neg|gt` normalization — and an unknown operation is a
//! compile error naming it (`the atlas has no operation '…'`), never silently dropped. The built
//! operation is pushed as written: `emit`'s rewriting passes (the empty-quick-string guard, the
//! `call_script` holder) are deliberately *not* applied, because this block is the one place the
//! modder writes the engine's own operations byte for byte — `set_fixed_point_multiplier` is free
//! here and only here. A `try_begin`/`try_end` pair is just two such lines, so a raw `try` block
//! needs no special spelling.
//!
//! Arguments are the engine's own values, classified by the parser (`ast::MsArg`): a whole number
//! (as written — no thousandths scaling; a fractional literal is refused, compute it into a `let`
//! and pass the name), a percent (`150%` → 150), a colour, a bool (1/0), a literal-only `"text"`
//! (the quick string `@text`; an empty text is refused — the kit's `@` quick string breaks
//! `quick_strings.txt`, pass a string register instead), `:local` and `$global` (bound to the UW
//! variable of that name when one is in scope here — a `let`/parameter gets the Native local the
//! rest of the block uses, a feature `var` its `$uw_…` global; a name no UW variable owns goes
//! verbatim, and when the atlas lists the kit's globals and the name is none of them — and for a
//! `:local`, always — the line carries a warning saying the surrounding Native code must define
//! it), `regN`, `sN` and `posN` registers (by those names; a UW local spelled `s60` is shadowed
//! inside this block, which is the kit's own spelling), and a path — a UW name, a kit global
//! (`global.x`), a kit constant or a dotted property — resolved as the engine's value
//! ([`Ctx::value_path_in`] with `raw = true`, so a UW number local is divided to whole units and a
//! getter path emits its operations just before this one).
//!
//! A raw line is never silent (U15): when the operation already has a UW word — its entry in the
//! kit vocabulary (`kit-meta/easy/ops.json`, the same map `purity.rs` reads) — the line warns and
//! names that word, so `ms { }` stays the door for what UW cannot spell yet. The two families
//! with no UW word are left alone: the `flow.*` operations (a raw `try_begin`, a `try_for_*`)
//! and the generic `value.*` operators (`assign`, `eq`, …), which UW spells with statements and
//! operators rather than a word a warning could name. Register *counting* inside the block
//! (ROADMAP H2, risk 1) warns when a raw `regN`/`sN`/`posN` lands in a register the compiler
//! may be keeping a value in — this function's plan window, its own text-parameter channels,
//! or (before any window is known) the compiler's whole pool for the kind — and when it is one
//! of the engine-banned registers (U8). It warns, never refuses: the line still lowers verbatim.
//! Richer expressions (indexes, arithmetic, calls, text holes) are *computed* arguments: they
//! lower like ordinary UW expressions first (their helper operations land before the raw line,
//! in UW scale), and the result converts to the engine's whole units exactly like a name/path
//! argument (`raw = true`). Literals stay the engine's own numbers as written; computed values
//! are UW values. Shapes with no single engine value (tuples, aggregates, durations, flows)
//! stay refused with the "compute it into a `let` first" error.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::*;
use crate::ast::{MsArg, MsOp};

/// (easy word, kind, subject) of every kit operation by its Native name, from the committed
/// vocabulary (`kit-meta/easy/ops.json`) — the same reading `purity.rs` does for its map.
fn ms_easy_words() -> &'static HashMap<String, (String, String, String)> {
    static MAP: OnceLock<HashMap<String, (String, String, String)>> = OnceLock::new();
    MAP.get_or_init(|| {
        kit::kit_ops()
            .into_iter()
            .map(|op| (op.native, (op.easy, op.kind, op.subject)))
            .collect()
    })
}

impl Ctx<'_> {
    /// Emits every raw operation of one `ms { … }` block, in written order.
    pub(super) fn ms_block(&mut self, ops: &[MsOp]) -> Result<(), Error> {
        for op in ops {
            let mut args = Vec::with_capacity(op.args.len());
            for arg in &op.args {
                args.push(self.ms_arg(arg, op.span)?);
            }
            // The line the operation was written on, for `uw log` (the same bookkeeping `emit` does).
            if op.span.line > 0 {
                self.cur_line = op.span.line;
            }
            let built = self.checked_op(&op.name, args, op.neg, op.this_or_next, op.span)?;
            self.ms_warn_easy(&built, op.span);
            self.push(built);
        }
        Ok(())
    }

    /// U15: a raw line that already has a UW word says so (naming the word from `ops.json`), so the
    /// escape hatch stays visibly the last resort. The `flow.*` family has no UW word (a raw
    /// `try_begin` is how a `try` block is written) and the `value.*` operators are spelled by UW
    /// statements/operators, not by a word — neither warns.
    fn ms_warn_easy(&mut self, built: &Op, span: Span) {
        let Some((easy, kind, subject)) = ms_easy_words().get(&built.name) else { return };
        if kind == "flow" || subject == "value" {
            return;
        }
        self.item_warnings.push(self.error(
            span,
            &format!(
                "the raw operation `{}` has a UW word, `{easy}`: write `{easy}` instead, and keep a raw \
                 `ms {{ }}` line only for an operation UW cannot spell yet",
                built.name
            ),
        ));
    }

    /// One raw argument as the engine holds it (see the module note for each shape). `span` is the
    /// operation's, for the warnings a `:local`/`$global` with no UW owner carries.
    fn ms_arg(&mut self, arg: &MsArg, span: Span) -> Result<Arg, Error> {
        match arg {
            // H2 binding: a UW local takes the Native name the rest of this block uses (a shadowed
            // `let x` is `:x__2`, a text/pos local its register), never a fresh `:{name}` guess.
            MsArg::Local(name) => match self.local(name) {
                Some(native) => Ok(Arg::Local(native)),
                None => {
                    self.item_warnings.push(self.error(
                        span,
                        &format!(
                            "`:{name}` names no UW local here: it goes to the engine as-is, so the surrounding \
                             Native code must define `:{name}`; write `{name}` without the colon to use a UW \
                             variable"
                        ),
                    ));
                    Ok(Arg::Local(format!(":{name}")))
                }
            },
            // H2 binding: a feature `var` of this name takes its `$uw_…` global; a kit global
            // (`$g_cheat_mode`, in the atlas's `variables.txt` list) passes as-is and silently.
            // Only a name that is neither — and only when the atlas actually lists the kit's
            // globals — warns and still passes as-is.
            MsArg::Global(name) => {
                let key = (self.feature.clone(), name.clone());
                if self.globals.contains_key(&key) {
                    return Ok(Arg::Global(self.global_for(&self.feature, name)));
                }
                if self.atlas.globals.is_empty() || self.atlas.has_global(name) {
                    return Ok(Arg::Global(format!("${name}")));
                }
                self.item_warnings.push(self.error(
                    span,
                    &format!(
                        "`${name}` is neither a UW variable of this feature nor a kit global \
                         (`variables.txt`): it goes to the engine as-is, so the surrounding Native code \
                         must define `${name}`; declare `var {name}` to keep its value in UW"
                    ),
                ));
                Ok(Arg::Global(format!("${name}")))
            }
            MsArg::Reg(n) => {
                self.ms_numeric_warn(*n, span);
                Ok(Arg::Reg(*n))
            }
            MsArg::StrReg(name) => {
                self.ms_register_warn(name, crate::uir::RegKind::Text, span);
                Ok(Arg::Name(name.clone()))
            }
            MsArg::PosReg(name) => {
                self.ms_register_warn(name, crate::uir::RegKind::Pos, span);
                Ok(Arg::Name(name.clone()))
            }
            MsArg::Expr(expr) => self.ms_expr(expr),
        }
    }

    /// The expression shapes a raw argument may take (module note): the engine's own literal values
    /// and paths. Anything else is refused here — this error is the G2 core boundary for expression
    /// arguments inside `ms { }`.
    fn ms_expr(&mut self, expr: &Expr) -> Result<Arg, Error> {
        match expr {
            Expr::Number { milli, span } => Self::ms_whole(*milli, *span, self),
            // A percent is the number as written (`150%` → 150), like everywhere in the language.
            Expr::Percent { value, .. } => Ok(Arg::Int(*value)),
            Expr::Color { rgb, .. } => Ok(Arg::Int(i64::from(*rgb))),
            Expr::Bool { value, .. } => Ok(Arg::Int(i64::from(*value))),
            Expr::Unary {
                neg: true,
                not: false,
                expr: inner,
                span,
            } => match &**inner {
                Expr::Number { milli, .. } => Self::ms_whole(-*milli, *span, self),
                _ => Err(self.ms_unsupported(expr)),
            },
            // A text with holes is computed (stored into a string register first), like any
            // other computed argument below; a literal-only text stays the quick string.
            Expr::Text { parts, .. } if parts.iter().any(|p| matches!(p, TextPart::Expr(_))) => {
                self.ms_computed(expr)
            }
            Expr::Text { parts, span } => {
                let mut text = String::new();
                for part in parts {
                    match part {
                        TextPart::Literal(piece) => text.push_str(piece),
                        TextPart::Expr(_) => return Err(self.ms_unsupported(expr)),
                    }
                }
                if text.is_empty() {
                    return Err(self.error(
                        *span,
                        "an empty \"\" text cannot be a raw `ms { }` argument (the kit's \"@\" quick string breaks \
                         quick_strings.txt): pass a string register (`s60`) instead",
                    ));
                }
                Ok(Arg::Text(format!("@{text}")))
            }
            // A name or dotted path: UW locals/globals, kit globals/constants and property getters
            // resolve exactly as they do for a kit script call's arguments — as the engine holds
            // them (`raw`: a UW number is divided down to whole units).
            Expr::Path(path) => self.value_path_in(path, true),
            // Computed arguments (indexes, arithmetic, calls, unary): evaluated as ordinary
            // UW expressions before the raw line, then converted like a name (`raw = true`
            // semantics): UW thousandths become whole engine units, engine-typed results
            // (objects, texts) pass as they are.
            Expr::Index { .. } | Expr::Binary { .. } | Expr::Call(_) | Expr::Unary { .. } => {
                self.ms_computed(expr)
            }
            _ => Err(self.ms_unsupported(expr)),
        }
    }

    /// Register counting (ROADMAP H2 risk 1): a raw `sN`/`posN` that the compiler itself
    /// may be keeping a value in — this function's plan window, its own text-parameter
    /// channels, or (when no window is known yet) the compiler's whole pool for the kind —
    /// warns by name instead of silently clobbering that value. The engine-banned
    /// registers (U8: `s64`–`s67`, `pos63`) warn as banned however they are reached.
    /// Warning, not refusal: `ms { }` is the deliberate raw door, and Native's own blocks
    /// legitimately scratch registers the compiler also pools between calls — the modder
    /// is told, the line still lowers verbatim.
    fn ms_register_warn(&mut self, name: &str, kind: crate::uir::RegKind, span: Span) {
        use crate::uir::RegKind;
        let number: Option<usize> = name
            .strip_prefix("s")
            .or_else(|| name.strip_prefix("pos"))
            .and_then(|digits| digits.parse().ok());
        let banned = match (kind, number) {
            (RegKind::Text, Some(64..=67)) => true,
            (RegKind::Pos, Some(63)) => true,
            _ => false,
        };
        if banned {
            self.item_warnings.push(self.error(
                span,
                &format!(
                    "`{name}` is one of the engine's banned registers (U8): the engine keeps its own \
                     dialog/HUD state there, so a raw write breaks it. Pick another register."
                ),
            ));
            return;
        }
        let pools = crate::regalloc::Pools::builtin(&self.data.registers);
        let in_pool = match (kind, number) {
            (RegKind::Text, Some(n)) => pools.text.contains(&n),
            (RegKind::Pos, Some(n)) => pools.pos.contains(&n),
            _ => false,
        };
        let window = self.mint_window_regs(kind);
        if window.as_ref().is_some_and(|regs| regs.iter().any(|r| r == name)) {
            self.item_warnings.push(self.error(
                span,
                &format!(
                    "`{name}` is inside this function's compiler register window: UW may be keeping \
                     a value there across this block, and the raw line would overwrite it. Write the \
                     value through a UW variable, or pick a register outside the compiler pools."
                ),
            ));
            return;
        }
        if kind == RegKind::Text {
            if let Some(plan) = &self.mint_plan {
                if let Some(win) = plan.windows.iter().find(|w| w.script == self.mint_fn) {
                    let channels = win.text_channels.min(pools.text.len());
                    let own: Vec<String> = pools.text[pools.text.len() - channels..]
                        .iter()
                        .map(|n| format!("s{n}"))
                        .collect();
                    if own.iter().any(|r| r == name) {
                        self.item_warnings.push(self.error(
                            span,
                            &format!(
                                "`{name}` carries this function's text parameter(s): UW reads its \
                                 parameters there, and the raw line would overwrite one. Write through \
                                 a UW variable instead."
                            ),
                        ));
                        return;
                    }
                }
            }
        }
        if window.is_none() && in_pool {
            let (what, pool) = match kind {
                RegKind::Text => ("text", "s27, s28, s29, s36, s37"),
                RegKind::Pos => ("position", "pos53–pos59"),
            };
            self.item_warnings.push(self.error(
                span,
                &format!(
                    "`{name}` is in the compiler's {what} register pool ({pool}): UW mints {what} \
                     values there, and the raw line may overwrite one. Write the value through a UW \
                     variable, or pick a register outside the pools."
                ),
            ));
        }
    }

    /// The numeric twin of [`ms_register_warn`](Self::ms_register_warn): a raw `regN` in
    /// the compiler's numeric temp pool (`reg52`–`reg59`) warns the same way.
    fn ms_numeric_warn(&mut self, n: u8, span: Span) {
        let pool = &self.data.registers.numeric.uw_pool;
        if pool.contains(&(n as usize)) {
            self.item_warnings.push(self.error(
                span,
                &format!(
                    "`reg{n}` is in the compiler's numeric temp pool (reg52–reg59): UW keeps \
                     computed values there, and the raw line may overwrite one. Write the value \
                     through a UW variable, or pick a register outside the pool."
                ),
            ));
        }
    }

    /// One computed raw argument: the expression lowers (helper operations first), and its
    /// value converts exactly like a path argument — a language number is divided to whole
    /// units, an engine value (object id, string register, colour, bool) passes as-is.
    fn ms_computed(&mut self, expr: &Expr) -> Result<Arg, Error> {
        match self.scaled_value(expr)? {
            Scaled::Engine(arg) => Ok(arg),
            Scaled::Lang(arg) => self.to_engine(arg, expr.span()),
        }
    }

    /// A whole raw number, as written. The parser keeps UW numbers in thousandths, so a fractional
    /// literal arrives here with a remainder and is refused rather than silently scaled: inside
    /// `ms { }` the number *is* the engine's number.
    fn ms_whole(milli: i64, span: Span, ctx: &Self) -> Result<Arg, Error> {
        if milli % 1000 != 0 {
            return Err(ctx.error(
                span,
                "a raw `ms { }` number is the engine's own number, written whole: a fractional literal cannot be \
                 written raw (compute it into a `let` first and pass its name)",
            ));
        }
        Ok(Arg::Int(milli / 1000))
    }

    fn ms_unsupported(&self, expr: &Expr) -> Error {
        self.error(
            expr.span(),
            "this cannot be a raw `ms { }` argument: inside `ms { }` write the engine's own values \
             (a whole number, a percent, a \"text\", `:local`, `$global`, `reg0`, `s60`, `pos61`), a name/path, \
             or a computed value (an index, arithmetic, a call — evaluated first, in UW scale); \
             compute the rest into a `let` first and pass its name",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lower::lower;

    /// Lowers `src` (one feature `f`) against the stripped kit atlas fixture: the real kit
    /// vocabulary and globals list, so binding and the easy-word map read the same data a build does.
    fn lower_kit(src: &str) -> Lowered {
        let atlas = Atlas::from_path(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/atlas_kit.json"
        ))
        .expect("the kit atlas fixture");
        let data = CoreData::builtin().expect("the committed properties.toml is valid");
        let file = crate::parse::parse("f", "features/f.uw", src).expect("the source parses");
        lower(&[file], &atlas, &data).unwrap_or_else(|errors| panic!("lowering failed: {errors:?}"))
    }

    /// Every operation of every lowered script, in build order.
    fn script_ops(lowered: &Lowered) -> Vec<&Op> {
        lowered
            .scripts
            .iter()
            .flat_map(|(_, body)| body.iter())
            .collect()
    }

    fn warnings_about<'a>(lowered: &'a Lowered, needle: &str) -> Vec<&'a str> {
        lowered
            .warnings
            .iter()
            .map(|w| w.message.as_str())
            .filter(|m| m.contains(needle))
            .collect()
    }

    /// H2 binding, `:local`: a shadowed `let x` owns a renamed Native local (`:x__2`); `:x` inside
    /// `ms { }` must land on that same local the block's own read of `x` uses, not on a verbatim `:x`.
    #[test]
    fn ms_local_binds_shadowed_uw_local() {
        let lowered = lower_kit(
            "fn probe(a: agent) {\n\
             \x20 let x = 1\n\
             \x20 if x == 1 {\n\
             \x20   let x = 2\n\
             \x20   let z = x\n\
             \x20   ms { (assign, :x, 5) }\n\
             \x20 }\n\
             }\n",
        );
        let ops = script_ops(&lowered);
        // The block's own read of the inner `x` (the `let z = x` copy): an `assign` whose value
        // operand is the inner local.
        let inner_read = ops
            .iter()
            .find(|op| op.name == "assign" && matches!(op.args.get(1), Some(Arg::Local(n)) if n != ":x"))
            .expect("the lowering reads the shadowed local somewhere");
        let Arg::Local(inner) = &inner_read.args[1] else { panic!("a local read") };
        let raw = ops
            .iter()
            .find(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Int(5)))
            .expect("the raw assign is emitted");
        assert_eq!(
            raw.args[0],
            Arg::Local(inner.clone()),
            "`:x` in `ms {{ }}` binds to the shadowed UW local, got {:?}",
            raw.args[0]
        );
        assert!(
            warnings_about(&lowered, ":x").is_empty(),
            "a bound `:x` warns about nothing: {:?}",
            lowered.warnings
        );
    }

    /// H2 binding, `$global`: a feature `var` written `$score` lands on its `$uw_…` global.
    #[test]
    fn ms_global_binds_uw_var() {
        let lowered = lower_kit(
            "var score = 0\n\
             fn probe(a: agent) {\n\
             \x20 ms { (assign, $score, 5) }\n\
             }\n",
        );
        let raw = script_ops(&lowered)
            .into_iter()
            .find(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Int(5)))
            .expect("the raw assign is emitted");
        match &raw.args[0] {
            Arg::Global(name) => assert!(
                name.starts_with("$uw_") && name.ends_with("_score"),
                "$score binds to the feature global, got {name}"
            ),
            other => panic!("expected a global, got {other:?}"),
        }
        assert!(
            warnings_about(&lowered, "$score").is_empty(),
            "a bound `$score` warns about nothing: {:?}",
            lowered.warnings
        );
    }

    /// Unbound names pass verbatim but say so (once each, at the line): `:dest` has no UW local,
    /// `$nosuchglobal` is no kit global — while the kit global `$players_kingdom` stays silent.
    #[test]
    fn ms_unbound_names_warn_kit_global_silent() {
        let lowered = lower_kit(
            "fn probe(a: agent) {\n\
             \x20 ms {\n\
             \x20   (assign, :dest, 1)\n\
             \x20   (assign, $nosuchglobal, 2)\n\
             \x20   (assign, $players_kingdom, 3)\n\
             \x20 }\n\
             }\n",
        );
        let ops = script_ops(&lowered);
        for (value, want) in [
            (1, Arg::Local(":dest".to_owned())),
            (2, Arg::Global("$nosuchglobal".to_owned())),
            (3, Arg::Global("$players_kingdom".to_owned())),
        ] {
            let op = ops
                .iter()
                .find(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Int(value)))
                .expect("each raw assign is emitted verbatim");
            assert_eq!(op.args[0], want, "value {value} passes as written");
        }
        assert_eq!(warnings_about(&lowered, ":dest").len(), 1, "one warning for `:dest`");
        assert_eq!(
            warnings_about(&lowered, "$nosuchglobal").len(),
            1,
            "one warning for `$nosuchglobal`"
        );
        assert!(
            warnings_about(&lowered, "players_kingdom").is_empty(),
            "a kit global warns about nothing: {:?}",
            lowered.warnings
        );
        assert_eq!(lowered.warnings.len(), 2, "exactly the two unbound warnings: {:?}", lowered.warnings);
    }

    /// U15: an operation with a UW word warns and names it (`ops.json`: `agent.speed_modifier`);
    /// the generic `value.*` operators (`assign`) do not, and neither do the `flow.*` lines of a
    /// raw `try` block, which pass byte-for-byte with the bound `:a`.
    #[test]
    fn ms_easy_word_warns_value_and_flow_silent() {
        let lowered = lower_kit(
            "fn probe(a: agent) {\n\
             \x20 ms {\n\
             \x20   (agent_set_speed_modifier, a, 120)\n\
             \x20   (try_begin)\n\
             \x20   (assign, :a, 1)\n\
             \x20   (try_end)\n\
             \x20 }\n\
             }\n",
        );
        let names: Vec<&str> = script_ops(&lowered).iter().map(|op| op.name.as_str()).collect();
        assert!(
            names.windows(3).any(|w| w == ["try_begin", "assign", "try_end"]),
            "the raw try block is emitted as written: {names:?}"
        );
        let easy = warnings_about(&lowered, "agent.speed_modifier");
        assert_eq!(easy.len(), 1, "one UW-word warning: {:?}", lowered.warnings);
        assert!(
            easy[0].contains("agent_set_speed_modifier"),
            "the warning names the raw operation too: {}",
            easy[0]
        );
        assert_eq!(
            lowered.warnings.len(),
            1,
            "`assign` (value.*), the flow lines and the bound `:a` warn about nothing: {:?}",
            lowered.warnings
        );
    }

    /// Computed ms arguments (H-tavanı): an index, arithmetic and a call lower as ordinary
    /// UW expressions before the raw line (helper ops first), and the result converts like a
    /// name/path argument — UW thousandths divided to whole engine units into a temp the raw
    /// op then reads. A text hole stores first and lands as a `{regN}` hole in the raw text.
    #[test]
    fn ms_computed_arguments_evaluate_before_the_raw_line() {
        let lowered = lower_kit(
            "fn helper(x: number) -> number {\n  return x + 100\n}\n\
             fn probe(xs: list of number, n: number) {\n\
             \x20 ms { (assign, :a, xs[1]) }\n\
             \x20 ms { (assign, :b, n + 5) }\n\
             \x20 ms { (assign, :c, helper(n)) }\n\
             \x20 ms { (str_store_string, s60, \"hi {n}\") }\n\
             }\n",
        );
        let ops = script_ops(&lowered);
        let assign_to = |local: &str| {
            ops.iter()
                .position(|op| {
                    op.name == "assign" && matches!(op.args.first(), Some(Arg::Local(n)) if n == local)
                })
                .unwrap_or_else(|| panic!("an assign to {local}: {ops:?}"))
        };
        for local in [":a", ":b", ":c"] {
            let at = assign_to(local);
            // The raw line reads a compiler temp, never the milli value itself...
            assert!(
                matches!(ops[at].args.get(1), Some(Arg::Local(t)) if t.starts_with(":_uw")),
                "the raw assign to {local} reads a computed temp: {:?}",
                ops[at]
            );
            // ...produced by a divide to whole units just before it.
            assert!(
                ops[..at].iter().any(|op| op.name == "store_div"),
                "a whole-unit conversion precedes the raw assign to {local}: {ops:?}"
            );
        }
        // The index load (bounds-checked slot read) precedes its raw assign.
        let at = assign_to(":a");
        assert!(
            ops[..at].iter().any(|op| op.name == "troop_get_slot"),
            "the list index loads before the raw line: {ops:?}"
        );
        // The call runs before its raw assign.
        let at = assign_to(":c");
        assert!(
            ops[..at].iter().any(|op| op.name == "call_script"),
            "the call evaluates before the raw line: {ops:?}"
        );
        // The text hole: computed into a register, written as a `{regN}` hole in the raw text.
        let store = ops
            .iter()
            .find(|op| op.name == "str_store_string")
            .expect("the raw text store");
        assert!(matches!(store.args.first(), Some(Arg::Name(n)) if n == "s60"), "{store:?}");
        assert!(
            matches!(store.args.get(1), Some(Arg::Text(t)) if t.starts_with("@hi {reg")),
            "the hole rides as a register hole: {store:?}"
        );
    }

    /// Register counting (H2 risk 1): a raw register the compiler may be keeping a value
    /// in warns by name — plan window, own text channels, numeric pool, engine-banned —
    /// and never refuses (the line still lowers verbatim).
    #[test]
    fn ms_registers_warn_on_compiler_collisions() {
        // Window: the fn keeps two texts; s27 is inside its compiler window.
        let lowered = lower_kit(
            "fn probe() {\n  let a = \"one\"\n  let b = \"two\"\n\
             \x20 ms { (assign, reg0, s27) }\n  display.message(a)\n  display.message(b)\n}\n",
        );
        let hits = warnings_about(&lowered, "compiler register window");
        assert_eq!(hits.len(), 1, "{:?}", lowered.warnings);
        assert!(hits[0].contains("`s27`"), "{}", hits[0]);
        // The raw line still lowered verbatim.
        assert!(
            script_ops(&lowered).iter().any(|op| op.name == "assign"
                && matches!(op.args.get(1), Some(Arg::Name(n)) if n == "s27")),
            "the raw assign still landed: {:?}",
            script_ops(&lowered)
        );

        // Channel: s37 carries this fn's text parameter.
        let lowered = lower_kit(
            "fn probe(t: text) {\n  ms { (assign, reg0, s37) }\n  display.message(t)\n}\n",
        );
        let hits = warnings_about(&lowered, "text parameter");
        assert_eq!(hits.len(), 1, "{:?}", lowered.warnings);
        assert!(hits[0].contains("`s37`"), "{}", hits[0]);

        // Numeric pool: reg52 is a compiler temp.
        let lowered = lower_kit("fn probe() {\n  ms { (assign, reg52, 1) }\n}\n");
        let hits = warnings_about(&lowered, "numeric temp pool");
        assert_eq!(hits.len(), 1, "{:?}", lowered.warnings);
        assert!(hits[0].contains("`reg52`"), "{}", hits[0]);

        // Engine-banned (U8): s64 and pos63 warn as banned, whatever the fn.
        for (reg, src) in [
            ("s64", "fn probe() {\n  ms { (assign, reg0, s64) }\n}\n"),
            ("pos63", "fn probe() {\n  ms { (assign, reg0, pos63) }\n}\n"),
        ] {
            let lowered = lower_kit(src);
            let hits = warnings_about(&lowered, "banned registers");
            assert_eq!(hits.len(), 1, "{reg}: {:?}", lowered.warnings);
            assert!(hits[0].contains(&format!("`{reg}`")), "{}", hits[0]);
        }
    }

    /// Registers the compiler is not using here stay silent: a Native scratch string
    /// register outside every pool, and a pool position register this fn never mints
    /// (its plan window is empty for pos).
    #[test]
    fn ms_registers_outside_the_pools_stay_silent() {
        let lowered = lower_kit("fn probe() {\n  ms { (assign, reg0, s60) }\n}\n");
        assert!(warnings_about(&lowered, "register").is_empty(), "{:?}", lowered.warnings);
        let lowered = lower_kit("fn probe() {\n  ms { (assign, reg0, pos55) }\n}\n");
        assert!(warnings_about(&lowered, "register").is_empty(), "{:?}", lowered.warnings);
    }

    /// Shapes with no single engine value stay refused (a duration here): the error names the
    /// boundary and the `let` workaround instead of guessing a conversion.
    #[test]
    fn ms_uncomputable_argument_stays_refused() {
        let atlas = Atlas::from_path(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/atlas_kit.json"
        ))
        .expect("the kit atlas fixture");
        let data = CoreData::builtin().expect("the committed properties.toml is valid");
        let file = crate::parse::parse(
            "f",
            "features/f.uw",
            "fn probe() {\n  ms { (assign, :a, 3 days) }\n}\n",
        )
        .expect("the source parses");
        let errors = lower(&[file], &atlas, &data).expect_err("a duration argument refuses");
        let joined = errors.iter().map(|e| e.message.clone()).collect::<Vec<_>>().join("\n");
        assert!(joined.contains("cannot be a raw `ms { }` argument"), "{joined}");
    }
}
