//! Temporary text (DIL_V1 B2.1): `let t = "Hello {x}"`, `s: text` parameters and `-> text` answers live in
//! the compiler's string registers (`kit-meta/registers.toml`, `uw_pool`).
//!
//! The engine has no stack of texts: a register keeps its words only until other UW code reuses it. So a
//! `let` text is read only while no call has run since it was written (a call runs code that rotates over
//! the same registers), an `after`/`every` block (it runs later) cannot read the texts around it, and a loop
//! whose body calls a function cannot read a text made before the loop. Each case is a compile error that
//! says what to do instead (keep it in a `var … : text`, or make it after the call).
//!
//! Calls: the `k`-th text parameter travels in the `k`-th register from the end of the pool (`s37`, `s36`,
//! …); a `-> text` function leaves its answer in the last one (`s37`). Arguments are worked out first and then
//! moved into place in an order that never overwrites a register another argument still reads.

use super::*;

impl Ctx<'_> {
    /// The string register the `k`-th text parameter travels in.
    pub(super) fn text_param_reg(&self, k: usize) -> String {
        let pool = &self.data.registers.string.uw_pool;
        // `registers_from_toml` guarantees at least 3 string registers and callers bound `k`
        // by `text_param_max`; the saturating index keeps even a hand-built `CoreData` from
        // panicking here.
        let value = pool.get(pool.len().saturating_sub(1 + k)).copied().unwrap_or(0);
        format!("s{value}")
    }

    /// The most text parameters a function may take: two registers always stay free for the body's own texts.
    pub(super) fn text_param_max(&self) -> usize {
        self.data.registers.string.uw_pool.len().saturating_sub(2)
    }

    /// The string register a `-> text` function leaves its answer in, if `parts` names one.
    pub(super) fn text_fn_reg(&self, parts: &[String]) -> Option<String> {
        let key = match parts {
            [name] => (self.feature.clone(), name.clone()),
            [feature, name] => self.qualify(feature, name),
            _ => return None,
        };
        self.text_fns.contains(&key).then(|| self.text_param_reg(0))
    }

    /// Which parameters of the function `parts` names are `text`.
    pub(super) fn fn_texts(&self, parts: &[String]) -> Vec<bool> {
        let key = match parts {
            [name] => (self.feature.clone(), name.clone()),
            [feature, name] => self.qualify(feature, name),
            _ => return Vec::new(),
        };
        self.fn_params.get(&key).map(|p| p.texts.clone()).unwrap_or_default()
    }

    /// The string registers held by live `let` texts and `text` parameters.
    pub(super) fn held_text_regs(&self) -> Vec<String> {
        self.locals
            .iter()
            .flat_map(|scope| scope.values())
            .filter(|local| local.kind.as_deref() == Some(TEXT_KIND))
            .map(|local| local.name.clone())
            .collect()
    }

    /// Names `reg` as the text local `name`, written now.
    pub(super) fn bind_text(&mut self, name: &str, reg: &str) {
        let serial = self.text_serial;
        self.text_serial += 1;
        self.text_born.insert(reg.to_owned(), (self.text_clobbers, serial, self.stmts_depth));
        self.declare_local(name, reg, Some(TEXT_KIND.to_owned()));
        // UIR (M0, recorder-only): a text def (covers `let` texts and `text` params).
        self.uir_rec.def_text(name, reg, self.cur_line);
    }

    /// `let t = <text>`: the text goes into a string register of its own, held while `t` is in scope.
    pub(super) fn let_text(&mut self, name: &str, value: Arg, span: Span) -> Result<(), Error> {
        let held = self.held_text_regs();
        let max = self.data.registers.string.uw_pool.len().saturating_sub(1);
        // `let t = "a"` again in the same scope gives `t` a new register; the old one is free again
        let rebinding = self.locals.last().and_then(|scope| scope.get(name)).is_some_and(|l| l.kind.as_deref() == Some(TEXT_KIND));
        if held.len() >= max && !rebinding {
            return Err(self.error(
                span,
                &format!(
                    "at most {max} `let` texts can be alive at once (the engine has {} free string registers); \
                     keep fewer, or keep one in a `var … : text`",
                    max + 1
                ),
            ));
        }
        let reg = match &value {
            // a register no `let` text holds (a getter's or call's answer) becomes the text's own
            Arg::Name(src) if is_str_reg(src) && !held.contains(src) && !self.str_pins.contains(src) => src.clone(),
            _ => {
                if let Arg::Name(src) = &value {
                    self.str_pins.push(src.clone());
                }
                let reg = self.str_reg(span);
                if matches!(&value, Arg::Name(_)) {
                    self.str_pins.pop();
                }
                let Arg::Name(reg) = reg? else { return Err(self.error(span, "str_reg gives a register")) };
                reg
            }
        };
        let src_name = match &value {
            Arg::Name(src) => Some(src.clone()),
            _ => None,
        };
        self.store_text(&reg, value, span)?;
        // Mint liveness (W8-2 pin hook): the source register was pinned only
        // while the new register was minted (`let_text` above) and is consumed
        // by the store just emitted, so its mint dies here — unless it became
        // the bound register itself, whose def then tracks the value.
        if let Some(src) = src_name {
            if src != reg {
                if let Some(mint) = self.uir_rec.latest_mint(RegKind::Text, &src) {
                    self.uir_rec.record_mint_dead(mint);
                }
            }
        }
        self.bind_text(name, &reg);
        Ok(())
    }

    /// `t = <text>` / `t += <text>` on a `let` text or `text` parameter.
    pub(super) fn assign_text_local(&mut self, name: &str, op: AssignOp, value: &Expr, span: Span) -> Result<(), Error> {
        let reg = self.local(name).unwrap_or_default();
        let value = self.expr(value)?;
        match op {
            AssignOp::Set => self.store_text(&reg, value, span)?,
            AssignOp::Add => {
                // the old words are read after the added part was worked out: still there only without a call
                self.text_local_read(name, span)?;
                let piece = match &value {
                    Arg::Text(text) => text.strip_prefix('@').unwrap_or(text).to_owned(),
                    Arg::Name(src) if is_str_reg(src) => format!("{{{src}}}"),
                    _ => return Err(self.error(span, "a text grows by a text: write a number inside one (`t += \"{n}\"`)")),
                };
                self.emit("str_store_string", vec![Arg::Name(reg.clone()), Arg::Text(format!("@{{{reg}}}{piece}"))], span)?;
            }
            _ => return Err(self.error(span, "a text only takes `=` and `+=` (add text at its end)")),
        }
        // written again in its own block: it holds its words from here on. Written inside a nested block
        // (`if c { t = "x" }`), another path may have skipped that write after a call, so it stays as it was.
        if let Some((born, _, depth)) = self.text_born.get_mut(&reg) {
            if self.stmts_depth <= *depth {
                *born = self.text_clobbers;
            }
        }
        Ok(())
    }

    /// A loop body: a text made before the loop cannot be read inside it when the body calls a function,
    /// because the second turn reads it after the first turn's call.
    pub(super) fn text_loop_check(&mut self, serial: usize, reads: usize, calls: usize) -> Result<(), Error> {
        if self.text_clobbers == calls {
            return Ok(());
        }
        if let Some((_, _, span, name)) = self.text_reads[reads..].iter().find(|read| read.1 < serial).cloned() {
            return Err(self.error(
                span,
                &format!(
                    "the text '{name}' was made before this loop, and the loop calls a function that reuses its \
                     string register on the first turn; make the text inside the loop, or keep it in a `var … : text`"
                ),
            ));
        }
        Ok(())
    }

    /// Moves the text arguments of a call into their parameter registers (`moves` = (source, parameter
    /// register)). A register is written only once no other move still reads it; a cycle goes through a free one.
    pub(super) fn move_text_args(&mut self, mut moves: Vec<(String, String)>, span: Span) -> Result<(), Error> {
        moves.retain(|(src, dst)| src != dst);
        let pins = self.str_pins.len();
        for (src, dst) in &moves {
            self.str_pins.push(src.clone());
            self.str_pins.push(dst.clone());
        }
        let result = (|| {
            while !moves.is_empty() {
                let ready = moves.iter().position(|(_, dst)| !moves.iter().any(|(src, _)| src == dst));
                match ready {
                    Some(i) => {
                        let (src, dst) = moves.remove(i);
                        self.emit("str_store_string_reg", vec![Arg::Name(dst), Arg::Name(src)], span)?;
                    }
                    None => {
                        let Arg::Name(free) = self.str_reg(span)? else { return Err(self.error(span, "str_reg gives a register")) };
                        let src = moves[0].0.clone();
                        self.emit("str_store_string_reg", vec![Arg::Name(free.clone()), Arg::Name(src.clone())], span)?;
                        for (from, _) in moves.iter_mut().filter(|(from, _)| *from == src) {
                            *from = free.clone();
                        }
                    }
                }
            }
            Ok(())
        })();
        let drained: Vec<String> = self.str_pins.split_off(pins);
        // Mint liveness (W8-2 pin hook): every move copy has been emitted, so
        // the pinned source (and overwritten destination) mints die here.
        if result.is_ok() {
            let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
            for name in &drained {
                if seen.insert(name.as_str()) {
                    if let Some(mint) = self.uir_rec.latest_mint(RegKind::Text, name) {
                        self.uir_rec.record_mint_dead(mint);
                    }
                }
            }
        }
        result
    }

    /// A text argument of an `inline fn` (B2.1k): its value in a string register of the parameter's own,
    /// so the body's writes to its parameter never touch the caller's text. Like `let_text`, a fresh
    /// getter/call answer can be adopted; a register a live `let`/parameter or pin holds is copied to a
    /// free one. The caller pins the returned register until the body's own parameter local is bound.
    pub(super) fn inline_text_arg(&mut self, value: Arg, span: Span) -> Result<String, Error> {
        if !is_text_arg(&value) {
            return Err(self.error(span, "a text value is expected here"));
        }
        let held = self.held_text_regs();
        let reg = match &value {
            Arg::Name(src) if is_str_reg(src) && !held.contains(src) && !self.str_pins.contains(src) => {
                src.clone()
            }
            _ => {
                if let Arg::Name(src) = &value {
                    self.str_pins.push(src.clone());
                }
                let reg = self.str_reg(span);
                if matches!(&value, Arg::Name(_)) {
                    self.str_pins.pop();
                }
                let Arg::Name(reg) = reg? else { return Err(self.error(span, "str_reg gives a register")) };
                self.store_text(&reg, value, span)?;
                reg
            }
        };
        Ok(reg)
    }
}
