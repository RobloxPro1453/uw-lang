//! What a mod does to a script of the game's: lines of its own when the game's are over, ahead of them, or in their
//! place with the old ones still to be called. `uw_decomp` puts the lines where they belong and marks them; here the
//! operations around them are made such that nothing gets lost:
//!
//! - a condition outside all blocks ends a script of the engine. When the game's own lines have one, they stand in a
//!   `try`, so what comes after them comes all the same, and at the end the script fails as it did;
//! - its callers read the registers it leaves (`reg0`, `s1`, …). What the new lines call may use them too, so they are
//!   kept and put back. A register the new lines give a value themselves has that one.

use std::collections::HashSet;

use super::super::tidy::{every_position, positions, register_of, Exact, Reg};
use super::super::{answers, text_answer, Arg, Native, Op, REG0};
use super::FREE_TEXTS;

/// Behind this line stands what comes after the game's own.
pub const AFTER: &str = "// uw_after";
/// Ahead of this line stands what comes before the game's own.
pub const BEFORE: &str = "// uw_before";
/// The new lines end here; what follows gives the answer.
pub const OVER: &str = "// uw_over";

const RAN: &str = ":uw_ran";

/// What the game's own script is called when another one stands in its place: `the_games_give_center_to_faction`. One
/// that may say no is still called `cf_…`, and one that answers with a text says where that stands.
pub fn the_games(script: &str) -> String {
    let (cf, name) = script.strip_prefix("cf_").map_or(("", script), |name| ("cf_", name));
    let words = matches!(answers::of_script(script), Some(answers::Asked::Text { .. })) && text_answer(script).is_none();
    format!("{cf}the_games_{name}{}", if words { "_to_s0" } else { "" })
}

/// The script whose old lines `name` has.
pub fn once_called(name: &str) -> Option<String> {
    let name = name.strip_prefix("script_").unwrap_or(name);
    let old = match name.strip_prefix("cf_the_games_") {
        Some(rest) => format!("cf_{rest}"),
        None => name.strip_prefix("the_games_")?.to_owned(),
    };
    let bare = old.strip_suffix("_to_s0").filter(|bare| the_games(bare) == name);
    Some(bare.map_or_else(|| old.clone(), str::to_owned))
}

/// An operation and the line it comes from.
type At = (u32, Op);

struct Weave<'w, 'a> {
    native: &'w Native<'a>,
    exact: &'w Exact,
    script: &'w str,
    /// how many places were made to keep something in
    kept: usize,
    /// something that is read afterwards found no place to be kept in
    full: bool,
}

/// The operations of a script with what its marks ask for.
pub(super) fn woven(native: &Native, script: &str, text: &str, exact: &Exact, ops: Vec<Op>, ats: &[u32]) -> Result<Vec<Op>, String> {
    let own = format!("script_{}", the_games(script));
    let calls_old = ops.iter().any(|op| op.code == native.codes.call_script && op.args.first() == Some(&Arg::Str(own.clone())));
    if !calls_old && !text.contains("// uw_") {
        return Ok(ops);
    }
    let last = ats.last().copied().unwrap_or(1);
    let mut all: Vec<At> = ops.into_iter().enumerate().map(|(n, op)| (ats.get(n).copied().unwrap_or(last), op)).collect();
    let marks = |mark: &str| text.lines().enumerate().filter(|(_, line)| line.trim() == mark).map(|(n, _)| n as u32 + 1).collect::<Vec<_>>();
    let mut weave = Weave { native, exact, script, kept: 0, full: false };
    let overs = marks(OVER);
    let behind = |all: &[At], line: u32| all.iter().position(|(at, _)| *at > line).unwrap_or(all.len());
    for line in marks(BEFORE) {
        weave.before(&mut all, line);
    }
    let mut stops = false;
    for line in marks(AFTER) {
        let over = overs.iter().copied().find(|over| *over > line).unwrap_or(u32::MAX);
        let (from, to) = (behind(&all, line), behind(&all, over));
        stops |= weave.after(&mut all, from, to);
    }
    if stops {
        let at = all.last().map_or(1, |(at, _)| *at);
        all.push((at, Op { code: native.codes.eq, args: vec![Arg::Str(RAN.to_owned()), Arg::Int(1)] }));
    }
    if calls_old {
        let over = overs.last().map_or(all.len(), |over| behind(&all, *over));
        weave.inherited(&mut all, &own, over);
    }
    if weave.full {
        let shown = crate::pascal::camel(text_answer(script).map_or(script, |(name, _)| name), true);
        return Err(format!("the game's own `{shown}` leaves more texts and positions than can be kept while other procedures are run here; call fewer of them"));
    }
    Ok(all.into_iter().map(|(_, op)| op).collect())
}

impl Weave<'_, '_> {
    fn op(&self, code: u64, args: Vec<Arg>) -> Op {
        Op { code, args }
    }

    fn is_call<'o>(&self, op: &'o Op) -> Option<&'o str> {
        match op.args.first() {
            Some(Arg::Str(script)) if op.code == self.native.codes.call_script => Some(script),
            _ => None,
        }
    }

    /// May the script end before its last line? One the game does not have may.
    fn may_end(&self, script: &str) -> bool {
        let old = once_called(script).map(|old| format!("script_{old}"));
        let known = self.exact.registers.as_ref().is_some_and(|registers| registers.knows(old.as_deref().unwrap_or(script)));
        !known || self.native.can_stop.contains(old.as_deref().unwrap_or(script))
    }

    /// Can one of the operations outside all blocks end the script?
    fn may_stop(&self, ops: &[At]) -> bool {
        let codes = &self.native.codes;
        let mut depth = 0i32;
        ops.iter().any(|(_, op)| {
            let Some(info) = self.native.op_of(op.code) else { return false };
            if op.code == codes.try_end {
                depth -= 1;
            } else if info.name.starts_with("try_") {
                depth += 1;
            }
            depth == 0 && match self.is_call(op) {
                Some(script) => self.may_end(script),
                None => op.code == codes.call_script || info.can_fail && op.code != codes.try_end,
            }
        })
    }

    /// Puts the operations into a `try`; how many more there are now.
    fn tried(&self, all: &mut Vec<At>, from: usize, to: usize, ran: bool) -> usize {
        let codes = &self.native.codes;
        let (first, last) = (all.get(from).map_or(1, |(at, _)| *at), all.get(to.wrapping_sub(1)).map_or(1, |(at, _)| *at));
        let set = |n: i64| self.op(codes.assign, vec![Arg::Str(RAN.to_owned()), Arg::Int(n)]);
        let end = ran.then(|| set(1)).into_iter().chain([self.op(codes.try_end, Vec::new())]).map(|op| (last, op)).collect::<Vec<_>>();
        let begin = ran.then(|| set(0)).into_iter().chain([self.op(codes.try_begin, Vec::new())]).map(|op| (first, op)).collect::<Vec<_>>();
        let more = begin.len() + end.len();
        all.splice(to..to, end);
        all.splice(from..from, begin);
        more
    }

    /// Behind the operations that fetch what the script is given.
    fn head(&self, all: &[At]) -> usize {
        let codes = &self.native.codes;
        all.iter().position(|(_, op)| op.code != codes.script_param && !codes.short_params.contains(&op.code)).unwrap_or(all.len())
    }

    fn before(&mut self, all: &mut Vec<At>, line: u32) {
        let from = self.head(all);
        let mut to = all.iter().position(|(at, _)| *at > line).unwrap_or(all.len()).max(from);
        if self.may_stop(&all[from..to]) {
            to += self.tried(all, from, to, false);
        }
        // what the game's own lines read that whoever calls it has set
        let reads = match &self.exact.registers {
            Some(registers) => registers.reads_first(self.native, &all[to..].iter().map(|(_, op)| op.clone()).collect::<Vec<_>>()),
            None => return,
        };
        let reads = self.certain(reads);
        self.keep(all, &[], from, from, to, &reads, &reads);
    }

    /// `true`: the game's own lines may end early, which the script has to do at its end.
    fn after(&mut self, all: &mut Vec<At>, mut from: usize, mut to: usize) -> bool {
        let left = self.left(&all[..from]);
        if self.may_stop(&all[from..to]) {
            to += self.tried(all, from, to, false);
        }
        self.keep(all, &[], from, from, to, &left, &self.read());
        let head = self.head(all).min(from);
        let stops = self.may_stop(&all[head..from]);
        if stops {
            from += self.tried(all, head, from, true);
        }
        debug_assert!(from <= all.len());
        stops
    }

    /// Around each call of the old lines.
    fn inherited(&mut self, all: &mut Vec<At>, own: &str, over: usize) {
        let codes = &self.native.codes;
        let old = format!("script_{}", self.script);
        let (known, touched, read) = match &self.exact.registers {
            Some(registers) if registers.knows(&old) => (true, registers.touches(&old), self.read()),
            _ => (false, HashSet::new(), HashSet::new()),
        };
        let mut left = &touched | &read;
        if !known {
            left.insert(Reg::Number(0));
            left.extend(text_answer(self.script).map(|(_, n)| Reg::Text(n)));
        }
        let calls: Vec<usize> = (0..all.len()).filter(|n| self.is_call(&all[*n].1) == Some(own)).collect();
        let first = calls[0];
        self.keep(all, &calls, 0, first, over, &left, &self.read());
        // a script that is no question goes on when the game's own lines ended early
        if !self.script.starts_with("cf_") && (!known || self.native.can_stop.contains(&old)) {
            let calls: Vec<usize> = (0..all.len()).filter(|n| self.is_call(&all[*n].1) == Some(own)).collect();
            for n in calls.into_iter().rev() {
                let at = all[n].0;
                all.insert(n + 1, (at, self.op(codes.try_end, Vec::new())));
                all.insert(n, (at, self.op(codes.try_begin, Vec::new())));
            }
        }
    }

    /// The registers these operations give another value.
    fn left(&self, ops: &[At]) -> HashSet<Reg> {
        let ops: Vec<Op> = ops.iter().map(|(_, op)| op.clone()).collect();
        let mut out = match &self.exact.registers {
            Some(registers) => {
                let mut out = registers.given(self.native, &ops);
                out.extend(self.read());
                out
            }
            None => ops.iter().filter_map(|op| self.gives(op)).collect(),
        };
        if out.is_empty() && self.exact.registers.is_none() {
            out.insert(Reg::Number(0));
        }
        out.extend(text_answer(self.script).map(|(_, n)| Reg::Text(n)));
        out
    }

    /// What is read once the script is done.
    fn read(&self) -> HashSet<Reg> {
        self.exact.registers.as_ref().map_or_else(HashSet::new, |registers| self.certain(registers.after(self.script)))
    }

    /// Where the engine may be the one who reads, every position is said to be read ([`Registers::after`] goes on to
    /// what its scripts call); of those only the ones the game's own lines touch count.
    ///
    /// [`Registers::after`]: super::super::tidy::Registers::after
    fn certain(&self, mut regs: HashSet<Reg>) -> HashSet<Reg> {
        if let Some(registers) = &self.exact.registers
            && every_position().all(|reg| regs.contains(&reg))
        {
            let theirs = registers.touches(&format!("script_{}", self.script));
            regs.retain(|reg| !matches!(reg, Reg::Position(_)) || theirs.contains(reg));
        }
        regs
    }

    /// The register one operation fills by itself.
    fn gives(&self, op: &Op) -> Option<Reg> {
        let info = self.native.op_of(op.code)?;
        if gives_position(&info.name) {
            let at = op.args.iter().enumerate().find(|(n, _)| self.native.takes_position(op.code, *n));
            return at.and_then(|(_, arg)| if let Arg::Int(n) = arg { Some(Reg::Position(*n)) } else { None });
        }
        let reg = op.args.first().and_then(register_of)?;
        (info.name.starts_with("str_store_") || info.lhs && matches!(reg, Reg::Number(_))).then_some(reg)
    }

    /// Keeps what stands in the registers `left` over the operations up to `to`. It is taken at `at`, or right after each
    /// of `calls`, and again where a line of its own, from `from` on, gives one of them a value.
    /// `read`: those of them somebody reads later.
    #[expect(clippy::too_many_arguments, reason = "three places in one list of operations, and what to keep between them")]
    fn keep(&mut self, all: &mut Vec<At>, calls: &[usize], from: usize, at: usize, to: usize, left: &HashSet<Reg>, read: &HashSet<Reg>) {
        let codes = &self.native.codes;
        let mut lost: HashSet<Reg> = HashSet::new();
        // what they are kept in has to be nobody else's: not of these lines, nor of what they call
        let mut used: HashSet<Reg> = &self.exact.avoid | left;
        let mut own = false;
        for (n, (_, op)) in all.iter().enumerate().take(to).skip(at) {
            let Some(script) = self.is_call(op).filter(|_| !calls.contains(&n)) else { continue };
            match &self.exact.registers {
                Some(registers) if registers.knows(script) => {
                    let touches = registers.touches(script);
                    lost.extend(touches.intersection(left));
                    used.extend(touches);
                }
                // one of the mod's own: nobody knows what it uses
                _ => {
                    lost.extend(left);
                    own = true;
                }
            }
        }
        if lost.is_empty() {
            return;
        }
        let mut lost: Vec<Reg> = lost.into_iter().collect();
        // the places for texts are few: those somebody reads afterwards come first
        // (of what the game's own lines leave alone it is only known that some way through a caller may read it)
        let theirs = self.exact.registers.as_ref().map_or_else(HashSet::new, |registers| registers.touches(&format!("script_{}", self.script)));
        let needed = |reg: &Reg| read.contains(reg) && theirs.contains(reg);
        lost.sort_by_key(|reg| (!needed(reg), !read.contains(reg), *reg));
        for (_, op) in all.iter() {
            used.extend(self.gives(op));
            used.extend(positions(self.native, std::slice::from_ref(op)));
            used.extend(op.args.iter().filter_map(|arg| if let Arg::Str(text) = arg { Some(super::super::tidy::mentioned(text)) } else { None }).flatten());
        }
        // another script that keeps something may be run in between: each begins somewhere else
        let turned = self.script.bytes().fold(0usize, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into()));
        // the texts of a mod's own procedures stand in the free ones
        let free = FREE_TEXTS.into_iter().filter(|_| !own);
        let mut words = (0..8).map(|n| 56 + (turned as i64 + n).rem_euclid(8)).chain(free).filter(|n| !used.contains(&Reg::Text(*n)));
        let mut spots = (0..16).map(|n| 24 + (turned as i64 + n).rem_euclid(16)).filter(|n| !used.contains(&Reg::Position(*n)));
        let mut full = false;
        let turn = self.kept;
        self.kept += 1;
        let code = |name: &str| self.native.atlas.op(name).map(|op| op.code);
        // how each is put away, and how it comes back
        let ways: Vec<(Reg, Op, Op)> = lost
            .into_iter()
            .filter_map(|reg| match reg {
                Reg::Number(n) => {
                    let place = Arg::Str(format!(":uw_kept{turn}_{n}"));
                    Some((reg, self.op(codes.assign, vec![place.clone(), Arg::Int(REG0 + n)]), self.op(codes.assign, vec![Arg::Int(REG0 + n), place])))
                }
                Reg::Text(n) => {
                    let (copy, place) = (code("str_store_string_reg")?, words.next());
                    full |= place.is_none() && needed(&reg);
                    let place = place?;
                    Some((reg, self.op(copy, vec![Arg::Int(place), Arg::Int(n)]), self.op(copy, vec![Arg::Int(n), Arg::Int(place)])))
                }
                Reg::Position(n) => {
                    let (copy, place) = (code("copy_position")?, spots.next());
                    full |= place.is_none() && needed(&reg);
                    let place = place?;
                    Some((reg, self.op(copy, vec![Arg::Int(place), Arg::Int(n)]), self.op(copy, vec![Arg::Int(n), Arg::Int(place)])))
                }
            })
            .collect();
        self.full |= full;
        // is there a way through that never comes by a place where they are put away?
        let mut depth = 0i32;
        let mut sure = calls.is_empty();
        for (n, (_, op)) in all.iter().enumerate().take(to) {
            if op.code == codes.try_end {
                depth -= 1;
            } else if self.native.op_of(op.code).is_some_and(|info| info.name.starts_with("try_")) {
                depth += 1;
            }
            sure |= depth == 0 && calls.contains(&n);
        }
        let flag = Arg::Str(format!(":uw_kept{turn}"));
        let set = |n: i64| self.op(codes.assign, vec![flag.clone(), Arg::Int(n)]);
        let mut out: Vec<At> = Vec::with_capacity(all.len() + 4 * ways.len());
        let line = |n: usize| all.get(n).or(all.last()).map_or(1, |(at, _)| *at);
        if !sure {
            out.push((line(0), set(0)));
        }
        for n in 0..=all.len() {
            if n == to {
                let back = ways.iter().map(|(_, _, back)| back.clone());
                if sure {
                    out.extend(back.map(|op| (line(n), op)));
                } else {
                    let ask = [self.op(codes.try_begin, Vec::new()), self.op(codes.eq, vec![flag.clone(), Arg::Int(1)])];
                    out.extend(ask.into_iter().chain(back).chain([self.op(codes.try_end, Vec::new())]).map(|op| (line(n), op)));
                }
            }
            if n == at && calls.is_empty() {
                out.extend(ways.iter().map(|(_, put, _)| (line(n), put.clone())));
            }
            let Some(one) = all.get(n) else { break };
            out.push(one.clone());
            if calls.contains(&n) {
                out.extend(ways.iter().map(|(_, put, _)| (one.0, put.clone())));
                if !sure {
                    out.push((one.0, set(1)));
                }
            } else if n >= from && n < to
                && let Some(gives) = self.gives(&one.1)
            {
                out.extend(ways.iter().filter(|(reg, ..)| *reg == gives).map(|(_, put, _)| (one.0, put.clone())));
            }
        }
        *all = out;
    }
}

/// Does the operation give the first position it is told another value? One that asks for a place far away
/// (`position_get_x`, `get_distance_between_positions`) only reads.
fn gives_position(op: &str) -> bool {
    let changes = |what: &str| ["copy_", "move_", "rotate_", "set_", "normalize_", "transform_", "get_screen_projection"].iter().any(|how| what.starts_with(how));
    match op.strip_prefix("position_") {
        Some(what) => changes(what),
        None => matches!(op, "init_position" | "copy_position" | "get_trigger_object_position" | "cast_ray") || !op.starts_with("get_") && op.contains("_get_") && op.contains("position"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_that_is_only_read_is_not_given() {
        for op in ["init_position", "copy_position", "position_set_x", "position_move_y", "agent_get_position", "map_get_random_position_around_position", "position_transform_position_to_local"] {
            assert!(gives_position(op), "{op}");
        }
        for op in ["position_get_x", "get_distance_between_positions", "agent_set_position", "position_is_behind_position", "party_set_position", "position_get_distance_to_terrain", "assign"] {
            assert!(!gives_position(op), "{op}");
        }
    }

    #[test]
    fn the_old_one_has_a_name_that_leads_back() {
        for name in ["give_center_to_faction", "cf_check_enemies_nearby", "get_prosperity_text_to_s50", "game_get_item_extra_text"] {
            let old = the_games(name);
            assert_ne!(old, name);
            assert_eq!(once_called(&old).as_deref(), Some(name), "{old}");
            assert_eq!(old.starts_with("cf_"), name.starts_with("cf_"));
        }
        assert_eq!(once_called("give_center_to_faction"), None);
    }
}
