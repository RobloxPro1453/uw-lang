//! Aggregates (DIL_V1 §4.5, ROADMAP B3.8): `count|any|all v in S where c` and `sum|min|max e for v in S where c`.
//!
//! An aggregate is a value: a fresh local (the accumulator) plus the very loop `for v in S where c { … }` writes
//! ([`Ctx::for_head`]), so `S` is anything `for` takes (a range, a kind of object, a list) and `c` filters the same
//! way. The loop is written in front of the operation that uses the value, so it works in a condition, a `let`, a
//! comparison or a text hole (`"{count a in agent where a.is_alive}"`).
//!
//! Numbers keep the language's scale (thousandths): `count` adds 1000 per object, `sum` adds the values as UW
//! numbers, `any`/`all` give 1000 (true) or 0 like every condition used as a value ([`Ctx::cond_value`]).
//! `min`/`max` of nothing (an empty range, no object passes `where`) is 0 (`none` comes with B2's types).
//!
//! `any`/`all` stop early as far as the kit allows: Warband's loops (`try_for_range`, `try_for_agents`, …) have
//! no `break`, so once the answer is known every remaining turn fails its first test (`eq acc …`) and does nothing
//! else; the filter and the value are not computed again.

use std::collections::BTreeMap;

use super::{is_text_arg, Ctx};
use crate::ast::{AggKind, Expr, Ident, Span};
use crate::{Arg, Error};

impl Ctx<'_> {
    /// The value of `count v in S where c` (and the other five forms) in a fresh local.
    pub(super) fn aggregate_value(
        &mut self,
        kind: AggKind,
        value: Option<&Expr>,
        var: &Ident,
        iter: &Expr,
        filter: Option<&Expr>,
        span: Span,
    ) -> Result<Arg, Error> {
        let acc = self.temp();
        // `all` of nothing holds; every other fold starts at 0
        let start = if kind == AggKind::All { 1000 } else { 0 };
        self.emit("assign", vec![acc.clone(), Arg::Int(start)], span)?;
        // `min`/`max`: the first value passing `where` is taken whatever it is
        let seen = match kind {
            AggKind::Min | AggKind::Max => {
                let seen = self.temp();
                self.emit("assign", vec![seen.clone(), Arg::Int(0)], span)?;
                Some(seen)
            }
            _ => None,
        };
        // a local of its own, so an aggregate inside a `for` over the same name (or another aggregate) never
        // writes the outer loop's variable
        let Arg::Local(base) = self.temp() else {
            return Err(self.error(span, "temp gives a local"));
        };
        let local = format!("{base}_{}", var.text);
        // no `break` inside an aggregate, so no loop counter is needed
        let (object_kind, _) = self.for_head(&local, iter, span, None)?;
        self.locals.push(BTreeMap::new());
        self.declare_local(&var.text, &local, object_kind);
        self.mark_loop_object(&var.text, iter, &[]);
        let result = self.aggregate_turn(kind, value, filter, &acc, seen.as_ref(), span);
        self.locals.pop();
        self.emit("try_end", Vec::new(), span)?;
        result?;
        Ok(acc)
    }

    /// One turn of the loop: the early-stop test, the filter, then the fold.
    fn aggregate_turn(
        &mut self,
        kind: AggKind,
        value: Option<&Expr>,
        filter: Option<&Expr>,
        acc: &Arg,
        seen: Option<&Arg>,
        span: Span,
    ) -> Result<(), Error> {
        match kind {
            // found one already: the remaining turns do nothing
            AggKind::Any => {
                self.emit("eq", vec![acc.clone(), Arg::Int(0)], span)?;
                if let Some(filter) = filter {
                    // as in `for … where`: a turn whose object fails the condition stops here
                    self.cond(filter)?;
                }
                self.emit("assign", vec![acc.clone(), Arg::Int(1000)], span)
            }
            AggKind::All => {
                // found one that fails already: the remaining turns do nothing
                self.emit("neq", vec![acc.clone(), Arg::Int(0)], span)?;
                // every object must pass `where`: the first that does not makes it false
                if let Some(filter) = filter {
                    self.emit("try_begin", Vec::new(), span)?;
                    self.cond(filter)?;
                    self.emit("else_try", Vec::new(), span)?;
                    self.emit("assign", vec![acc.clone(), Arg::Int(0)], span)?;
                    self.emit("try_end", Vec::new(), span)?;
                }
                Ok(())
            }
            AggKind::Count => {
                if let Some(filter) = filter {
                    // as in `for … where`: a turn whose object fails the condition stops here
                    self.cond(filter)?;
                }
                self.emit("val_add", vec![acc.clone(), Arg::Int(1000)], span)
            }
            AggKind::Sum => {
                if let Some(filter) = filter {
                    // as in `for … where`: a turn whose object fails the condition stops here
                    self.cond(filter)?;
                }
                let number = self.aggregate_number(kind, value, span)?;
                self.emit("val_add", vec![acc.clone(), number], span)
            }
            AggKind::Min | AggKind::Max => {
                if let Some(filter) = filter {
                    // as in `for … where`: a turn whose object fails the condition stops here
                    self.cond(filter)?;
                }
                let number = self.aggregate_number(kind, value, span)?;
                let Some(seen) = seen else {
                    return Err(self.error(span, "min/max keep a `seen` flag"));
                };
                let better = if kind == AggKind::Min { "lt" } else { "gt" };
                self.emit("try_begin", Vec::new(), span)?;
                // the first value, or one below (above) the best so far
                self.push(self.checked_op("eq", vec![seen.clone(), Arg::Int(0)], false, true, span)?);
                self.emit(better, vec![number.clone(), acc.clone()], span)?;
                self.emit("assign", vec![acc.clone(), number], span)?;
                self.emit("assign", vec![seen.clone(), Arg::Int(1)], span)?;
                self.emit("try_end", Vec::new(), span)
            }
        }
    }

    /// The `e` of `sum|min|max e for …` as a UW number (thousandths); an object or a text is refused.
    fn aggregate_number(&mut self, kind: AggKind, value: Option<&Expr>, span: Span) -> Result<Arg, Error> {
        let word = kind.word();
        let Some(value) = value else {
            return Err(self.error(span, &format!("`{word}` needs a value: `{word} a.hp for a in agent`")));
        };
        if let Some(object) = self.expr_kind(value) {
            return Err(self.error(
                value.span(),
                &format!("`{word}` folds numbers, and this is a {object}: write a number of it (`{word} a.hp for a in agent`)"),
            ));
        }
        let number = self.lang_value(value)?;
        if is_text_arg(&number) {
            return Err(self.error(value.span(), &format!("a text is not a number: `{word}` folds numbers")));
        }
        // computed once per turn into its own local, so the comparison and the assignment read the same value
        if matches!(number, Arg::Int(_) | Arg::Local(_)) {
            return Ok(number);
        }
        let copy = self.temp();
        self.emit("assign", vec![copy.clone(), number], span)?;
        Ok(copy)
    }
}
