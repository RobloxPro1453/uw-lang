//! Module System operation interpreter with `header_operations.py` line citations.

use std::collections::BTreeMap;

use crate::str_fmt::format_string;
use crate::{Arg, Op, Pos, SimError, SlotSpace, Vm};

/// Exact list of operation names supported by `uw_sim`.
pub fn supported_ops() -> &'static [&'static str] {
    &[
        // Assignment & arithmetic
        "assign",
        "store_add",
        "store_sub",
        "store_mul",
        "store_div",
        "store_mod",
        "store_and",
        "store_or",
        "val_add",
        "val_sub",
        "val_mul",
        "val_div",
        "val_mod",
        "val_min",
        "val_max",
        "val_clamp",
        "val_abs",
        "val_and",
        "val_or",
        "val_lshift",
        "val_rshift",
        "set_fixed_point_multiplier",
        "convert_to_fixed_point",
        "convert_from_fixed_point",
        // Control flow & scripts
        "try_begin",
        "else_try",
        "try_end",
        "try_for_range",
        "try_for_range_backwards",
        "try_for_agents",
        "try_for_parties",
        "call_script",
        "store_script_param",
        "store_script_param_1",
        "store_script_param_2",
        "set_trigger_result",
        "store_trigger_param",
        "store_trigger_param_1",
        "set_result_string",
        // Conditions
        "eq",
        "neq",
        "gt",
        "ge",
        "lt",
        "le",
        "is_between",
        // Slots
        "troop_set_slot",
        "troop_get_slot",
        "troop_slot_eq",
        "troop_slot_ge",
        "party_set_slot",
        "party_get_slot",
        "party_slot_eq",
        "party_slot_ge",
        "agent_set_slot",
        "agent_get_slot",
        "agent_slot_eq",
        "agent_slot_ge",
        "faction_set_slot",
        "faction_get_slot",
        "item_set_slot",
        "item_get_slot",
        "scene_set_slot",
        "scene_get_slot",
        // Strings
        "str_clear",
        "str_store_string",
        "str_store_string_reg",
        "str_store_troop_name",
        "str_store_party_name",
        "str_store_agent_name",
        "str_is_empty",
        "troop_set_name",
        // Positions
        "init_position",
        "copy_position",
        "position_set_x",
        "position_set_y",
        "position_set_z",
        "position_get_x",
        "position_get_y",
        "position_get_z",
        "position_move_x",
        "position_move_y",
        "position_move_z",
        "position_get_rotation_around_z",
        "position_rotate_z",
        "get_distance_between_positions",
        // Time & messages
        "display_message",
        "store_current_hours",
        "store_time_of_day",
        "store_mission_timer_a_msec",
    ]
}

#[derive(Debug, Clone)]
enum BlockFrame {
    Try {
        /// Branch indexes (`else_try` positions) + final `try_end` index.
        next_else: Option<usize>,
        end: usize,
    },
    Loop {
        var_arg: Arg,
        step: LoopStep,
        body_start: usize,
        end: usize,
    },
}

/// How a running loop gets its next turn. `try_for_agents`/`try_for_parties` and
/// `try_for_range_backwards` copy their list once; a `try_for_range` keeps its upper bound as an argument
/// and reads it again every turn (see [`Vm::loop_next`]), so a `break` that lowers the bound ends the loop.
#[derive(Debug, Clone)]
enum LoopStep {
    Range {
        /// The value the next turn's variable gets.
        next: i64,
        /// The upper bound as an argument, read again on every turn.
        upper: Arg,
    },
    Fixed {
        items: Vec<i64>,
        cursor: usize,
    },
    /// `try_for_range_backwards`: yields `next - 1`, `next - 2`, … down to `lo`.
    /// Lazy like the forward range — materialising `lo..hi` up front would allocate
    /// the whole span (and hang/OOM on a huge one) before the first turn.
    BackRange {
        /// The value yielded on the previous turn.
        next: i64,
        /// Stop before going below this bound.
        lo: i64,
    },
}

struct JumpTable {
    /// For each `try_begin` / `else_try`, the next `else_try` (if any) and matching `try_end`.
    try_next_else: BTreeMap<usize, usize>,
    block_end: BTreeMap<usize, usize>,
}

fn build_jumps(ops: &[Op]) -> Result<JumpTable, SimError> {
    let mut try_next_else = BTreeMap::new();
    let mut block_end = BTreeMap::new();
    // Stack entries: (is_try, list of branch header pcs)
    let mut stack: Vec<(bool, Vec<usize>)> = Vec::new();

    for (pc, op) in ops.iter().enumerate() {
        match op.name.as_str() {
            "try_begin" => stack.push((true, vec![pc])),
            "try_for_range"
            | "try_for_range_backwards"
            | "try_for_agents"
            | "try_for_parties" => stack.push((false, vec![pc])),
            "else_try" => {
                let Some((is_try, headers)) = stack.last_mut() else {
                    return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc });
                };
                if !*is_try {
                    return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc });
                }
                if let Some(&prev) = headers.last() {
                    try_next_else.insert(prev, pc);
                }
                headers.push(pc);
            }
            "try_end" => {
                let Some((_, headers)) = stack.pop() else {
                    return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc });
                };
                for h in headers {
                    block_end.insert(h, pc);
                }
            }
            _ => {}
        }
    }
    if let Some((_, headers)) = stack.pop() {
        let pc = headers[0];
        return Err(SimError::UnbalancedBlock { op: ops[pc].name.clone(), pc });
    }
    Ok(JumpTable { try_next_else, block_end })
}

fn parse_reg_name(name: &str, prefix: &str) -> Option<usize> {
    let idx = name.strip_prefix(prefix)?.parse::<usize>().ok()?;
    (idx < 128).then_some(idx)
}

impl Vm {
    pub(crate) fn exec_frame(
        &mut self,
        ops: &[Op],
        params: &[i64],
        depth: usize,
    ) -> Result<bool, SimError> {
        if depth > self.call_depth_limit {
            return Err(SimError::CallDepthExceeded(self.call_depth_limit));
        }
        let jumps = build_jumps(ops)?;
        let mut locals: BTreeMap<String, i64> = BTreeMap::new();
        let mut blocks: Vec<BlockFrame> = Vec::new();
        let mut pc = 0usize;

        while pc < ops.len() {
            // `steps` is a public field: saturate instead of overflowing when a caller
            // presets it near usize::MAX (the limit check below still fires).
            self.steps = self.steps.saturating_add(1);
            if self.steps > self.step_limit {
                return Err(SimError::StepLimitExceeded(self.step_limit));
            }
            let op = &ops[pc];

            // Handle block delimiters first.
            match op.name.as_str() {
                // header_operations.py:17 (try_begin)
                "try_begin" => {
                    let end = jumps.block_end[&pc];
                    let next_else = jumps.try_next_else.get(&pc).copied();
                    blocks.push(BlockFrame::Try { next_else, end });
                    pc += 1;
                    continue;
                }
                // header_operations.py:19 (else_try)
                // Reached normally at the end of a succeeding branch -> jump to try_end.
                "else_try" => {
                    let Some(BlockFrame::Try { end, .. }) = blocks.pop() else {
                        return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc });
                    };
                    pc = end + 1;
                    continue;
                }
                // header_operations.py:16 (try_end)
                "try_end" => {
                    match blocks.pop() {
                        Some(BlockFrame::Try { .. }) => {
                            pc += 1;
                        }
                        Some(BlockFrame::Loop { var_arg, step, body_start, end }) => {
                            match self.loop_next(step, &locals) {
                                Some((step, val)) => {
                                    self.write_val(&mut locals, &var_arg, val, "try_end")?;
                                    blocks.push(BlockFrame::Loop { var_arg, step, body_start, end });
                                    pc = body_start;
                                }
                                None => pc = end + 1,
                            }
                        }
                        None => return Err(SimError::UnbalancedBlock { op: op.name.clone(), pc }),
                    }
                    continue;
                }
                // header_operations.py:21 (try_for_range, <dest>, <lower>, <upper>)
                "try_for_range" => {
                    require_arity(op, 3)?;
                    let lo = self.read_val(&locals, &op.args[1]);
                    let end = jumps.block_end[&pc];
                    let step = LoopStep::Range { next: lo, upper: op.args[2].clone() };
                    match self.loop_next(step, &locals) {
                        Some((step, val)) => {
                            self.write_val(&mut locals, &op.args[0], val, &op.name)?;
                            blocks.push(BlockFrame::Loop {
                                var_arg: op.args[0].clone(),
                                step,
                                body_start: pc + 1,
                                end,
                            });
                            pc += 1;
                        }
                        None => pc = end + 1,
                    }
                    continue;
                }
                // header_operations.py:24 (try_for_range_backwards, <dest>, <lower>, <upper>)
                "try_for_range_backwards" => {
                    require_arity(op, 3)?;
                    let lo = self.read_val(&locals, &op.args[1]);
                    let hi = self.read_val(&locals, &op.args[2]);
                    let end = jumps.block_end[&pc];
                    if lo >= hi {
                        pc = end + 1;
                    } else {
                        // hi > lo >= i64::MIN, so hi - 1 cannot underflow.
                        let first = hi - 1;
                        self.write_val(&mut locals, &op.args[0], first, &op.name)?;
                        blocks.push(BlockFrame::Loop {
                            var_arg: op.args[0].clone(),
                            step: LoopStep::BackRange { next: first, lo },
                            body_start: pc + 1,
                            end,
                        });
                        pc += 1;
                    }
                    continue;
                }
                // header_operations.py:27 (try_for_agents, <dest>, [pos], [radius])
                "try_for_agents" => {
                    require_min_arity(op, 1)?;
                    let end = jumps.block_end[&pc];
                    let items = self.agents.clone();
                    if items.is_empty() {
                        pc = end + 1;
                    } else {
                        self.write_val(&mut locals, &op.args[0], items[0], &op.name)?;
                        blocks.push(BlockFrame::Loop {
                            var_arg: op.args[0].clone(),
                            step: LoopStep::Fixed { items, cursor: 0 },
                            body_start: pc + 1,
                            end,
                        });
                        pc += 1;
                    }
                    continue;
                }
                // header_operations.py:26 (try_for_parties, <dest>)
                "try_for_parties" => {
                    require_arity(op, 1)?;
                    let end = jumps.block_end[&pc];
                    let items = self.parties.clone();
                    if items.is_empty() {
                        pc = end + 1;
                    } else {
                        self.write_val(&mut locals, &op.args[0], items[0], &op.name)?;
                        blocks.push(BlockFrame::Loop {
                            var_arg: op.args[0].clone(),
                            step: LoopStep::Fixed { items, cursor: 0 },
                            body_start: pc + 1,
                            end,
                        });
                        pc += 1;
                    }
                    continue;
                }
                _ => {}
            }

            // Regular op or can-fail condition op.
            let cond_result = self.exec_single(op, &mut locals, params, depth)?;
            if let Some(raw_ok) = cond_result {
                let passed = if op.neg { !raw_ok } else { raw_ok };
                if op.this_or_next {
                    if passed {
                        // Short-circuit the rest of the `this_or_next` OR-chain.
                        let mut skip = pc;
                        while skip < ops.len() && ops[skip].this_or_next {
                            skip += 1;
                        }
                        // Also skip the final operand of the OR-chain.
                        pc = (skip + 1).min(ops.len());
                    } else {
                        // Try the next condition in the OR-chain.
                        pc += 1;
                    }
                } else if passed {
                    pc += 1;
                } else {
                    // Condition failed -> fail innermost block or return false from script.
                    match blocks.pop() {
                        Some(BlockFrame::Try { next_else, end }) => {
                            if let Some(else_pc) = next_else {
                                let after_else = jumps.try_next_else.get(&else_pc).copied();
                                blocks.push(BlockFrame::Try { next_else: after_else, end });
                                pc = else_pc + 1;
                            } else {
                                pc = end + 1;
                            }
                        }
                        Some(BlockFrame::Loop { var_arg, step, body_start, end }) => {
                            // Warband: failing a condition inside a loop skips to the next iteration.
                            match self.loop_next(step, &locals) {
                                Some((step, val)) => {
                                    self.write_val(&mut locals, &var_arg, val, "loop_next")?;
                                    blocks.push(BlockFrame::Loop { var_arg, step, body_start, end });
                                    pc = body_start;
                                }
                                None => pc = end + 1,
                            }
                        }
                        None => return Ok(false),
                    }
                }
            } else {
                pc += 1;
            }
        }
        Ok(true)
    }

    /// The next turn of a loop: the value its variable gets and the step that follows it, or `None` at its end.
    /// A `try_for_range` reads its upper bound from the current locals again on every turn (the compiler's `break`
    /// writes a smaller bound there, and a `while` drops it to 0 to stop); the other loops go over a list they
    /// copied when they started.
    fn loop_next(&mut self, step: LoopStep, locals: &BTreeMap<String, i64>) -> Option<(LoopStep, i64)> {
        match step {
            LoopStep::Range { next, upper } => {
                let hi = self.read_val(locals, &upper);
                (next < hi).then(|| (LoopStep::Range { next: next + 1, upper }, next))
            }
            LoopStep::Fixed { items, mut cursor } => {
                cursor += 1;
                if cursor < items.len() {
                    let val = items[cursor];
                    Some((LoopStep::Fixed { items, cursor }, val))
                } else {
                    None
                }
            }
            LoopStep::BackRange { next, lo } => {
                // next > lo >= i64::MIN here, so next - 1 cannot underflow.
                (next > lo).then(|| (LoopStep::BackRange { next: next - 1, lo }, next - 1))
            }
        }
    }

    /// Executes one non-block operation. Returns `Ok(Some(bool))` for can-fail / condition ops
    /// (including `call_script`) and `Ok(None)` for unconditional statement ops.
    fn exec_single(
        &mut self,
        op: &Op,
        locals: &mut BTreeMap<String, i64>,
        params: &[i64],
        depth: usize,
    ) -> Result<Option<bool>, SimError> {
        let name = op.name.as_str();
        match name {
            // === Assignment & arithmetic ===
            // header_operations.py:1191 (assign, <dest>, <val>)
            "assign" => {
                require_arity(op, 2)?;
                let v = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1168 (store_add, <dest>, <a1>, <a2>)
            "store_add" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[1]).wrapping_add(self.read_val(locals, &op.args[2]));
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1170 (store_sub, <dest>, <a1>, <a2>)
            "store_sub" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[1]).wrapping_sub(self.read_val(locals, &op.args[2]));
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1172 (store_mul, <dest>, <a1>, <a2>)
            "store_mul" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[1]).wrapping_mul(self.read_val(locals, &op.args[2]));
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1174 (store_div, <dest>, <a1>, <a2>)
            "store_div" => {
                require_arity(op, 3)?;
                let a = self.read_val(locals, &op.args[1]);
                let b = self.read_val(locals, &op.args[2]);
                if b == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.write_val(locals, &op.args[0], a.wrapping_div(b), name)?;
                Ok(None)
            }
            // header_operations.py:1166 (store_mod, <dest>, <a1>, <a2>)
            "store_mod" => {
                require_arity(op, 3)?;
                let a = self.read_val(locals, &op.args[1]);
                let b = self.read_val(locals, &op.args[2]);
                if b == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.write_val(locals, &op.args[0], a.wrapping_rem(b), name)?;
                Ok(None)
            }
            // header_operations.py:1163 (store_and, <dest>, <a1>, <a2>)
            "store_and" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[1]) & self.read_val(locals, &op.args[2]);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1161 (store_or, <dest>, <a1>, <a2>)
            "store_or" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[1]) | self.read_val(locals, &op.args[2]);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            // header_operations.py:1139 (val_add, <dest>, <operand>)
            "val_add" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur.wrapping_add(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1141 (val_sub, <dest>, <operand>)
            "val_sub" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur.wrapping_sub(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1143 (val_mul, <dest>, <operand>)
            "val_mul" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur.wrapping_mul(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1145 (val_div, <dest>, <operand>)
            "val_div" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                if rhs == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.write_val(locals, &op.args[0], cur.wrapping_div(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1147 (val_mod, <dest>, <operand>)
            "val_mod" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                if rhs == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.write_val(locals, &op.args[0], cur.wrapping_rem(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1149 (val_min, <dest>, <operand>)
            "val_min" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur.min(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1151 (val_max, <dest>, <operand>)
            "val_max" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur.max(rhs), name)?;
                Ok(None)
            }
            // header_operations.py:1153 (val_clamp, <dest>, <lower>, <upper_exclusive>)
            // dest = max(min(dest, upper_bound - 1), lower_bound)
            "val_clamp" => {
                require_arity(op, 3)?;
                let cur = self.read_val(locals, &op.args[0]);
                let lo = self.read_val(locals, &op.args[1]);
                let hi_excl = self.read_val(locals, &op.args[2]);
                let clamped = cur.min(hi_excl.saturating_sub(1)).max(lo);
                self.write_val(locals, &op.args[0], clamped, name)?;
                Ok(None)
            }
            // header_operations.py:1155 (val_abs, <dest>)
            "val_abs" => {
                require_arity(op, 1)?;
                let cur = self.read_val(locals, &op.args[0]);
                self.write_val(locals, &op.args[0], cur.wrapping_abs(), name)?;
                Ok(None)
            }
            // header_operations.py:1159 (val_and, <dest>, <operand>)
            "val_and" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur & rhs, name)?;
                Ok(None)
            }
            // header_operations.py:1157 (val_or, <dest>, <operand>)
            "val_or" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let rhs = self.read_val(locals, &op.args[1]);
                self.write_val(locals, &op.args[0], cur | rhs, name)?;
                Ok(None)
            }
            // header_operations.py:1136 (val_lshift, <dest>, <shift>)
            "val_lshift" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let sh = self.read_val(locals, &op.args[1]) as u32;
                self.write_val(locals, &op.args[0], cur.wrapping_shl(sh), name)?;
                Ok(None)
            }
            // header_operations.py:1137 (val_rshift, <dest>, <shift>)
            "val_rshift" => {
                require_arity(op, 2)?;
                let cur = self.read_val(locals, &op.args[0]);
                let sh = self.read_val(locals, &op.args[1]) as u32;
                self.write_val(locals, &op.args[0], cur.wrapping_shr(sh), name)?;
                Ok(None)
            }
            // header_operations.py:1177 (set_fixed_point_multiplier, <value>)
            "set_fixed_point_multiplier" => {
                require_arity(op, 1)?;
                let m = self.read_val(locals, &op.args[0]);
                if m == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.fixed_point_multiplier = m;
                Ok(None)
            }
            // header_operations.py:1188 (convert_to_fixed_point, <dest>)
            "convert_to_fixed_point" => {
                require_arity(op, 1)?;
                let cur = self.read_val(locals, &op.args[0]);
                self.write_val(locals, &op.args[0], cur.wrapping_mul(self.fixed_point_multiplier), name)?;
                Ok(None)
            }
            // header_operations.py:1189 (convert_from_fixed_point, <dest>)
            "convert_from_fixed_point" => {
                require_arity(op, 1)?;
                // The multiplier is a public field; `set_fixed_point_multiplier` guards
                // zero, a direct assignment may not. Dividing by it must not panic.
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                let cur = self.read_val(locals, &op.args[0]);
                self.write_val(locals, &op.args[0], cur.wrapping_div(self.fixed_point_multiplier), name)?;
                Ok(None)
            }

            // === Scripts & triggers ===
            // header_operations.py:14 (call_script, <script_id>, [params...])
            "call_script" => {
                require_min_arity(op, 1)?;
                let target_name = match &op.args[0] {
                    Arg::Name(s) | Arg::Text(s) => s.clone(),
                    other => {
                        return Err(SimError::BadTarget {
                            op: name.to_owned(),
                            arg: format!("{other:?}"),
                        })
                    }
                };
                let bare = target_name.strip_prefix("script_").unwrap_or(&target_name);
                let callee = self
                    .scripts
                    .get(bare)
                    .cloned()
                    .ok_or_else(|| SimError::UnknownScript(target_name.clone()))?;
                let call_args: Vec<i64> =
                    op.args[1..].iter().map(|a| self.read_val(locals, a)).collect();
                let ok = self.exec_frame(&callee, &call_args, depth + 1)?;
                Ok(Some(ok))
            }
            // header_operations.py:34 (store_script_param, <dest>, <1-based index>)
            "store_script_param" => {
                require_arity(op, 2)?;
                let idx = self.read_val(locals, &op.args[1]);
                let val = if idx >= 1 {
                    params.get((idx - 1) as usize).copied().unwrap_or(0)
                } else {
                    0
                };
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:32 (store_script_param_1, <dest>)
            "store_script_param_1" => {
                require_arity(op, 1)?;
                let val = params.first().copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:33 (store_script_param_2, <dest>)
            "store_script_param_2" => {
                require_arity(op, 1)?;
                let val = params.get(1).copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:1113 (set_trigger_result, <val>)
            "set_trigger_result" => {
                require_arity(op, 1)?;
                self.trigger_result = self.read_val(locals, &op.args[0]);
                Ok(None)
            }
            // header_operations.py:63 (set_result_string, <string_register>): the text a `-> text` hook gives back.
            "set_result_string" => {
                require_arity(op, 1)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                self.result_string = self.strings[sreg].clone();
                Ok(None)
            }
            // header_operations.py:1110 (store_trigger_param_1, <dest>)
            "store_trigger_param_1" => {
                require_arity(op, 1)?;
                let val = self.trigger_params.first().copied().unwrap_or(0);
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }
            // header_operations.py:1109 (store_trigger_param, <dest>, <1-based index>)
            "store_trigger_param" => {
                require_arity(op, 2)?;
                let idx = self.read_val(locals, &op.args[1]);
                let val = if idx >= 1 {
                    self.trigger_params.get((idx - 1) as usize).copied().unwrap_or(0)
                } else {
                    0
                };
                self.write_val(locals, &op.args[0], val, name)?;
                Ok(None)
            }

            // === Conditions ===
            // header_operations.py:41 (eq, <a>, <b>)
            "eq" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) == self.read_val(locals, &op.args[1])))
            }
            // macro neg|eq emitted directly by uw_core
            "neq" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) != self.read_val(locals, &op.args[1])))
            }
            // header_operations.py:42 (gt, <a>, <b>)
            "gt" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) > self.read_val(locals, &op.args[1])))
            }
            // header_operations.py:40 (ge, <a>, <b>)
            "ge" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) >= self.read_val(locals, &op.args[1])))
            }
            // macro neg|ge emitted directly by uw_core
            "lt" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) < self.read_val(locals, &op.args[1])))
            }
            // macro neg|gt emitted directly by uw_core
            "le" => {
                require_arity(op, 2)?;
                Ok(Some(self.read_val(locals, &op.args[0]) <= self.read_val(locals, &op.args[1])))
            }
            // header_operations.py:44 (is_between, <val>, <lower>, <upper_exclusive>)
            "is_between" => {
                require_arity(op, 3)?;
                let v = self.read_val(locals, &op.args[0]);
                let lo = self.read_val(locals, &op.args[1]);
                let hi = self.read_val(locals, &op.args[2]);
                Ok(Some(v >= lo && v < hi))
            }

            // === Slots (header_operations.py:239-283) ===
            "troop_set_slot" => self.slot_set(SlotSpace::Troop, op, locals),
            "troop_get_slot" => self.slot_get(SlotSpace::Troop, op, locals),
            "troop_slot_eq" => self.slot_eq(SlotSpace::Troop, op, locals),
            "troop_slot_ge" => self.slot_ge(SlotSpace::Troop, op, locals),
            "party_set_slot" => self.slot_set(SlotSpace::Party, op, locals),
            "party_get_slot" => self.slot_get(SlotSpace::Party, op, locals),
            "party_slot_eq" => self.slot_eq(SlotSpace::Party, op, locals),
            "party_slot_ge" => self.slot_ge(SlotSpace::Party, op, locals),
            "agent_set_slot" => self.slot_set(SlotSpace::Agent, op, locals),
            "agent_get_slot" => self.slot_get(SlotSpace::Agent, op, locals),
            "agent_slot_eq" => self.slot_eq(SlotSpace::Agent, op, locals),
            "agent_slot_ge" => self.slot_ge(SlotSpace::Agent, op, locals),
            "faction_set_slot" => self.slot_set(SlotSpace::Faction, op, locals),
            "faction_get_slot" => self.slot_get(SlotSpace::Faction, op, locals),
            "item_set_slot" => self.slot_set(SlotSpace::Item, op, locals),
            "item_get_slot" => self.slot_get(SlotSpace::Item, op, locals),
            "scene_set_slot" => self.slot_set(SlotSpace::Scene, op, locals),
            "scene_get_slot" => self.slot_get(SlotSpace::Scene, op, locals),

            // === Strings (header_operations.py:588, 1297-1308) ===
            "str_clear" => {
                require_arity(op, 1)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                self.strings[sreg].clear();
                Ok(None)
            }
            "str_store_string" => {
                require_arity(op, 2)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                let text = self.resolve_string_arg(&op.args[1]);
                let formatted = format_string(&text, &self.regs, &self.strings);
                self.strings[sreg] = formatted;
                Ok(None)
            }
            "str_store_string_reg" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let src = self.read_str_reg(locals, &op.args[1], name)?;
                let copied = self.strings[src].clone();
                self.strings[dst] = copied;
                Ok(None)
            }
            "str_store_troop_name" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let trp = self.read_val(locals, &op.args[1]);
                self.strings[dst] = self.troop_names.get(&trp).cloned().unwrap_or_default();
                Ok(None)
            }
            "str_store_party_name" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let pty = self.read_val(locals, &op.args[1]);
                self.strings[dst] = self.party_names.get(&pty).cloned().unwrap_or_default();
                Ok(None)
            }
            "str_store_agent_name" => {
                require_arity(op, 2)?;
                let dst = self.read_str_reg(locals, &op.args[0], name)?;
                let ag = self.read_val(locals, &op.args[1]);
                self.strings[dst] = self.agent_names.get(&ag).cloned().unwrap_or_default();
                Ok(None)
            }
            "str_is_empty" => {
                require_arity(op, 1)?;
                let sreg = self.read_str_reg(locals, &op.args[0], name)?;
                Ok(Some(self.strings[sreg].is_empty()))
            }
            "troop_set_name" => {
                require_arity(op, 2)?;
                let trp = self.read_val(locals, &op.args[0]);
                let text = match &op.args[1] {
                    Arg::Name(s) if parse_reg_name(s, "s").is_some() => {
                        let idx = parse_reg_name(s, "s").unwrap();
                        self.strings[idx].clone()
                    }
                    other => {
                        let raw = self.resolve_string_arg(other);
                        format_string(&raw, &self.regs, &self.strings)
                    }
                };
                self.troop_names.insert(trp, text);
                Ok(None)
            }

            // === Positions (header_operations.py:300-344) ===
            "init_position" => {
                require_arity(op, 1)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                self.positions[p] = Pos::default();
                Ok(None)
            }
            "copy_position" => {
                require_arity(op, 2)?;
                let dst = self.read_pos_reg(locals, &op.args[0], name)?;
                let src = self.read_pos_reg(locals, &op.args[1], name)?;
                self.positions[dst] = self.positions[src];
                Ok(None)
            }
            "position_set_x" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let v = self.read_val(locals, &op.args[1]);
                // See convert_from_fixed_point: never divide by a zero multiplier.
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.positions[p].x_um = fp_to_um(v, self.fixed_point_multiplier);
                Ok(None)
            }
            "position_set_y" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let v = self.read_val(locals, &op.args[1]);
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.positions[p].y_um = fp_to_um(v, self.fixed_point_multiplier);
                Ok(None)
            }
            "position_set_z" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let v = self.read_val(locals, &op.args[1]);
                if self.fixed_point_multiplier == 0 {
                    return Err(SimError::DivisionByZero { op: name.to_owned() });
                }
                self.positions[p].z_um = fp_to_um(v, self.fixed_point_multiplier);
                Ok(None)
            }
            "position_get_x" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let v = um_to_fp(self.positions[p].x_um, self.fixed_point_multiplier);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "position_get_y" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let v = um_to_fp(self.positions[p].y_um, self.fixed_point_multiplier);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "position_get_z" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let v = um_to_fp(self.positions[p].z_um, self.fixed_point_multiplier);
                self.write_val(locals, &op.args[0], v, name)?;
                Ok(None)
            }
            "position_move_x" => {
                require_min_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let cm = self.read_val(locals, &op.args[1]);
                self.positions[p].x_um = self.positions[p].x_um.wrapping_add(cm.wrapping_mul(10_000));
                Ok(None)
            }
            "position_move_y" => {
                require_min_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let cm = self.read_val(locals, &op.args[1]);
                self.positions[p].y_um = self.positions[p].y_um.wrapping_add(cm.wrapping_mul(10_000));
                Ok(None)
            }
            "position_move_z" => {
                require_min_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let cm = self.read_val(locals, &op.args[1]);
                self.positions[p].z_um = self.positions[p].z_um.wrapping_add(cm.wrapping_mul(10_000));
                Ok(None)
            }
            "position_get_rotation_around_z" => {
                require_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[1], name)?;
                let rot = self.positions[p].rot_z_deg;
                self.write_val(locals, &op.args[0], rot, name)?;
                Ok(None)
            }
            "position_rotate_z" => {
                require_min_arity(op, 2)?;
                let p = self.read_pos_reg(locals, &op.args[0], name)?;
                let deg = self.read_val(locals, &op.args[1]);
                self.positions[p].rot_z_deg =
                    self.positions[p].rot_z_deg.wrapping_add(deg).rem_euclid(360);
                Ok(None)
            }
            "get_distance_between_positions" => {
                require_arity(op, 3)?;
                let p1 = self.read_pos_reg(locals, &op.args[1], name)?;
                let p2 = self.read_pos_reg(locals, &op.args[2], name)?;
                // Subtract in i128: opposite-sign extremes overflow i64 (and panicked in debug).
                let dx = (self.positions[p1].x_um as i128 - self.positions[p2].x_um as i128) as f64 / 10_000.0;
                let dy = (self.positions[p1].y_um as i128 - self.positions[p2].y_um as i128) as f64 / 10_000.0;
                let dz = (self.positions[p1].z_um as i128 - self.positions[p2].z_um as i128) as f64 / 10_000.0;
                let cm = (dx * dx + dy * dy + dz * dz).sqrt().round() as i64;
                self.write_val(locals, &op.args[0], cm, name)?;
                Ok(None)
            }

            // === Time & messages ===
            // header_operations.py:482 (display_message, <string_id>, [color])
            "display_message" => {
                require_min_arity(op, 1)?;
                let msg = match &op.args[0] {
                    Arg::Name(s) if parse_reg_name(s, "s").is_some() => {
                        self.strings[parse_reg_name(s, "s").unwrap()].clone()
                    }
                    other => {
                        let raw = self.resolve_string_arg(other);
                        format_string(&raw, &self.regs, &self.strings)
                    }
                };
                let color = op.args.get(1).map(|a| self.read_val(locals, a)).unwrap_or(0xFFFFFF);
                self.messages.push((msg, color));
                Ok(None)
            }
            // header_operations.py:1273
            "store_current_hours" => {
                require_arity(op, 1)?;
                let h = self.current_hours;
                self.write_val(locals, &op.args[0], h, name)?;
                Ok(None)
            }
            // header_operations.py:1274
            "store_time_of_day" => {
                require_arity(op, 1)?;
                let h = self.time_of_day;
                self.write_val(locals, &op.args[0], h, name)?;
                Ok(None)
            }
            // header_operations.py:1329
            "store_mission_timer_a_msec" => {
                require_arity(op, 1)?;
                let ms = self.mission_timer_a_msec;
                self.write_val(locals, &op.args[0], ms, name)?;
                Ok(None)
            }

            // Never silently skip unknown operations (ROADMAP B0.7).
            other => Err(SimError::UnsupportedOp(other.to_owned())),
        }
    }

    fn slot_set(
        &mut self,
        space: SlotSpace,
        op: &Op,
        locals: &BTreeMap<String, i64>,
    ) -> Result<Option<bool>, SimError> {
        require_arity(op, 3)?;
        let ent = self.read_val(locals, &op.args[0]);
        let slot = self.read_val(locals, &op.args[1]);
        let val = self.read_val(locals, &op.args[2]);
        self.set_slot(space, ent, slot, val);
        Ok(None)
    }

    fn slot_get(
        &mut self,
        space: SlotSpace,
        op: &Op,
        locals: &mut BTreeMap<String, i64>,
    ) -> Result<Option<bool>, SimError> {
        require_arity(op, 3)?;
        let ent = self.read_val(locals, &op.args[1]);
        let slot = self.read_val(locals, &op.args[2]);
        let val = self.slot(space, ent, slot);
        self.write_val(locals, &op.args[0], val, &op.name)?;
        Ok(None)
    }

    fn slot_eq(
        &mut self,
        space: SlotSpace,
        op: &Op,
        locals: &BTreeMap<String, i64>,
    ) -> Result<Option<bool>, SimError> {
        require_arity(op, 3)?;
        let ent = self.read_val(locals, &op.args[0]);
        let slot = self.read_val(locals, &op.args[1]);
        let val = self.read_val(locals, &op.args[2]);
        Ok(Some(self.slot(space, ent, slot) == val))
    }

    fn slot_ge(
        &mut self,
        space: SlotSpace,
        op: &Op,
        locals: &BTreeMap<String, i64>,
    ) -> Result<Option<bool>, SimError> {
        require_arity(op, 3)?;
        let ent = self.read_val(locals, &op.args[0]);
        let slot = self.read_val(locals, &op.args[1]);
        let val = self.read_val(locals, &op.args[2]);
        Ok(Some(self.slot(space, ent, slot) >= val))
    }

    fn read_val(&mut self, locals: &BTreeMap<String, i64>, arg: &Arg) -> i64 {
        match arg {
            Arg::Int(n) => *n,
            Arg::Local(name) => locals.get(name).copied().unwrap_or(0),
            Arg::Global(name) => self.globals.get(name).copied().unwrap_or(0),
            Arg::Reg(r) => self.regs.get(*r as usize).copied().unwrap_or(0),
            Arg::Name(s) => {
                if let Some(r) = parse_reg_name(s, "reg") {
                    self.regs[r]
                } else {
                    self.resolve_name(s)
                }
            }
            Arg::Text(s) => self.resolve_name(s),
        }
    }

    fn write_val(
        &mut self,
        locals: &mut BTreeMap<String, i64>,
        arg: &Arg,
        val: i64,
        op: &str,
    ) -> Result<(), SimError> {
        match arg {
            Arg::Local(name) => {
                locals.insert(name.clone(), val);
                Ok(())
            }
            Arg::Global(name) => {
                self.globals.insert(name.clone(), val);
                Ok(())
            }
            Arg::Reg(r) => {
                if (*r as usize) < self.regs.len() {
                    self.regs[*r as usize] = val;
                    Ok(())
                } else {
                    Err(SimError::BadTarget { op: op.to_owned(), arg: format!("reg{r}") })
                }
            }
            Arg::Name(s) if parse_reg_name(s, "reg").is_some() => {
                let r = parse_reg_name(s, "reg").unwrap();
                self.regs[r] = val;
                Ok(())
            }
            other => Err(SimError::BadTarget { op: op.to_owned(), arg: format!("{other:?}") }),
        }
    }

    fn read_str_reg(
        &mut self,
        locals: &BTreeMap<String, i64>,
        arg: &Arg,
        op: &str,
    ) -> Result<usize, SimError> {
        let idx = match arg {
            Arg::Name(s) => parse_reg_name(s, "s"),
            Arg::Int(n) => (*n >= 0 && (*n as usize) < self.strings.len()).then_some(*n as usize),
            Arg::Local(_) | Arg::Global(_) | Arg::Reg(_) => {
                let v = self.read_val(locals, arg);
                (v >= 0 && (v as usize) < self.strings.len()).then_some(v as usize)
            }
            Arg::Text(_) => None,
        };
        idx.ok_or_else(|| SimError::BadTarget { op: op.to_owned(), arg: format!("{arg:?}") })
    }

    fn read_pos_reg(
        &mut self,
        locals: &BTreeMap<String, i64>,
        arg: &Arg,
        op: &str,
    ) -> Result<usize, SimError> {
        let idx = match arg {
            Arg::Name(s) => parse_reg_name(s, "pos"),
            Arg::Int(n) => (*n >= 0 && (*n as usize) < self.positions.len()).then_some(*n as usize),
            Arg::Local(_) | Arg::Global(_) | Arg::Reg(_) => {
                let v = self.read_val(locals, arg);
                (v >= 0 && (v as usize) < self.positions.len()).then_some(v as usize)
            }
            Arg::Text(_) => None,
        };
        idx.ok_or_else(|| SimError::BadTarget { op: op.to_owned(), arg: format!("{arg:?}") })
    }

    fn resolve_string_arg(&self, arg: &Arg) -> String {
        match arg {
            Arg::Text(s) => s.clone(),
            Arg::Name(s) => {
                if let Some(idx) = parse_reg_name(s, "s") {
                    self.strings[idx].clone()
                } else {
                    s.clone()
                }
            }
            other => format!("{other:?}"),
        }
    }
}

fn fp_to_um(val_fp: i64, mult: i64) -> i64 {
    ((val_fp as i128) * 1_000_000 / (mult as i128)) as i64
}

fn um_to_fp(um: i64, mult: i64) -> i64 {
    ((um as i128) * (mult as i128) / 1_000_000) as i64
}

fn require_arity(op: &Op, n: usize) -> Result<(), SimError> {
    if op.args.len() != n {
        return Err(SimError::BadArity {
            op: op.name.clone(),
            expected: match n {
                1 => "1",
                2 => "2",
                3 => "3",
                _ => "exact",
            },
            got: op.args.len(),
        });
    }
    Ok(())
}

fn require_min_arity(op: &Op, min: usize) -> Result<(), SimError> {
    if op.args.len() < min {
        return Err(SimError::BadArity {
            op: op.name.clone(),
            expected: match min {
                1 => ">=1",
                2 => ">=2",
                _ => ">=N",
            },
            got: op.args.len(),
        });
    }
    Ok(())
}
