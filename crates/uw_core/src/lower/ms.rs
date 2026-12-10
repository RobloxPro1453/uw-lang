//! `ms { … }` lowering (DIL_V1 §18, ROADMAP G2 core): the raw escape hatch.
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
//! here and only here.
//!
//! Arguments are the engine's own values, classified by the parser (`ast::MsArg`): a whole number
//! (as written — no thousandths scaling; a fractional literal is refused, compute it into a `let`
//! and pass the name), a percent (`150%` → 150), a colour, a bool (1/0), a literal-only `"text"`
//! (the quick string `@text`; an empty text is refused — the kit's `@` quick string breaks
//! `quick_strings.txt`, pass a string register instead), `:local` and `$global` (verbatim, no
//! existence check — the surrounding Native code may define them; warning/binding for UW names is
//! the H2 completion), `regN`, `sN` and `posN` registers (by those names; a UW local spelled `s60`
//! is shadowed inside this block, which is the kit's own spelling), and a path — a UW name, a kit
//! global (`global.x`), a kit constant or a dotted property — resolved as the engine's value
//! ([`Ctx::value_path_in`] with `raw = true`, so a UW number local is divided to whole units and a
//! getter path emits its operations just before this one). Richer expressions (arithmetic, calls,
//! text holes, indexes) are refused with a "compute it into a `let` first" error: that is the
//! documented G2 core boundary, H2 adds the binding and the write/register accounting.

use super::*;
use crate::ast::{MsArg, MsOp};

impl Ctx<'_> {
    /// Emits every raw operation of one `ms { … }` block, in written order.
    pub(super) fn ms_block(&mut self, ops: &[MsOp]) -> Result<(), Error> {
        for op in ops {
            let mut args = Vec::with_capacity(op.args.len());
            for arg in &op.args {
                args.push(self.ms_arg(arg)?);
            }
            // The line the operation was written on, for `uw log` (the same bookkeeping `emit` does).
            if op.span.line > 0 {
                self.cur_line = op.span.line;
            }
            let built = self.checked_op(&op.name, args, op.neg, op.this_or_next, op.span)?;
            self.push(built);
        }
        Ok(())
    }

    /// One raw argument as the engine holds it (see the module note for each shape).
    fn ms_arg(&mut self, arg: &MsArg) -> Result<Arg, Error> {
        match arg {
            MsArg::Local(name) => Ok(Arg::Local(format!(":{name}"))),
            MsArg::Global(name) => Ok(Arg::Global(format!("${name}"))),
            MsArg::Reg(n) => Ok(Arg::Reg(*n)),
            MsArg::StrReg(name) | MsArg::PosReg(name) => Ok(Arg::Name(name.clone())),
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
            _ => Err(self.ms_unsupported(expr)),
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
            "this cannot be a raw `ms { }` argument yet: inside `ms { }` write the engine's own values \
             (a whole number, a percent, a \"text\", `:local`, `$global`, `reg0`, `s60`, `pos61`) or a name/path; \
             compute the rest into a `let` first and pass its name",
        )
    }
}
