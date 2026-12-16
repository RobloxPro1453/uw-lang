//! Native as the core language, read-only (ROADMAP D8a): one Native operation written back as a line of the
//! language, with the same kit words the lowering reads (`lower::kit`), turned the other way round.
//!
//! `(jump_to_menu, "mnu_start_phase_2")` → `menu.start_phase_2.jump()`,
//! `(troop_set_name, "trp_player", "@Alex")` → `troop.player.name = "Alex"`,
//! `(troop_raise_attribute, "trp_player", ca_strength, 3)` → `troop.player.raise_attribute(ca.strength, 3)`.
//!
//! An operation whose shape or arguments the language cannot write yet (a Native global, a string register,
//! a condition) gives `None`: the view shows it as it is in the kit, and the share of `None`s is the measure
//! of what is left.

use std::cell::RefCell;
use std::collections::HashMap;

use uw_atlas::Atlas;

use crate::lower::kit::{kit_ops, kit_properties};
use crate::lower::{singular, Property};
use crate::view_f4::{F4Viewer, Scope};
use crate::view_h1::H1Viewer;
use crate::view_text::TextPosView;
use crate::{Arg, Op};

/// The kit words by Native operation, ready to write operations back as lines.
pub struct Viewer {
    /// Native operation → the kit word that writes or runs it.
    by_native: HashMap<String, Property>,
    /// Native constant → its easy name (`ca_strength` → `ca.strength`).
    constants: HashMap<String, String>,
    /// Native condition → the yes/no kit word that tests it (`agent_is_alive` → `agent.is_alive`).
    conditions: HashMap<String, Property>,
    /// The assignment/arithmetic family (F4), text/position family (F8) and the remaining-ops
    /// fallback (H1), tried by [`Viewer::line`] after the kit-word reading below.
    f4: F4Viewer,
    h1: H1Viewer,
    text_view: TextPosView,
    /// The slot vocabulary over one atlas, built once and reused (keyed by the atlas hash and
    /// shape counts) instead of re-reading the slot table for every slot operation.
    slots: RefCell<Option<(String, crate::view_f6::SlotView)>>,
    /// Role-split `word` → `Some(subject)` maps when only one subject carries that word with `{object}`.
    unique_subjects: crate::view_h1::UniqueSubjects,
}

/// One line of a block written back: its indentation depth, its text, and whether the language wrote it
/// (`false`: the kit's own form, `(op, args…)`).
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub depth: usize,
    pub text: String,
    pub written: bool,
}

/// Exact block-level readability summary for one operation block (ROADMAP F2).
///
/// Every raw operation that `Viewer::block` could not render in the core language is recorded
/// by its kit operation name in `left`; `written` is `total - left.len()`. `fully_written` is
/// true iff every rendered line of the block is written in the core language (no raw ops and no
/// malformed control-flow markers).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockMeasure {
    pub total: usize,
    pub written: usize,
    pub left: Vec<String>,
    pub fully_written: bool,
}

impl Viewer {
    /// The viewer of the committed kit vocabulary.
    pub fn new() -> Viewer {
        let mut by_native = HashMap::new();
        let mut conditions = HashMap::new();
        let props = kit_properties(&kit_ops());
        let unique_subjects = crate::view_h1::build_unique_subjects(&props);
        for prop in props {
            for step in prop.run.iter().chain(&prop.set) {
                by_native.entry(step.op.clone()).or_insert_with(|| prop.clone());
            }
            if let [step] = prop.cond.as_slice() {
                conditions.entry(step.op.clone()).or_insert_with(|| prop.clone());
            }
        }
        Viewer {
            by_native,
            constants: crate::lower::kit::kit_constant_names(),
            conditions,
            f4: F4Viewer::new(),
            h1: H1Viewer::new(),
            text_view: TextPosView,
            slots: RefCell::new(None),
            unique_subjects,
        }
    }

    /// One operation as a line of the language, or `None` when the language cannot write it yet.
    /// The readings are tried in order: the kit word the lowering wrote it with, a `call_script`
    /// (F5), a slot access (F6), the text/position families (F8), assignment/arithmetic (F4) and
    /// finally the remaining-ops fallback (H1). Each earlier reading is the more specific shape.
    pub fn line(&self, atlas: &Atlas, op: &Op) -> Option<String> {
        if op.neg || op.this_or_next {
            return None;
        }
        if let Some(text) = self.line_kit_word(atlas, op) {
            return Some(text);
        }
        if let Some(text) = crate::view_f5::call_script_line(atlas, op) {
            return Some(text);
        }
        if crate::view_f6::slot_op(&op.name).is_some() {
            let render = |arg: &Arg| self.arg(atlas, arg);
            if let Some(text) = self.slot_view(atlas).line(op, &render) {
                return Some(text);
            }
        }
        let render = |arg: &Arg| self.arg(atlas, arg);
        if let Some(text) = self.text_view.line(op, &render) {
            return Some(text);
        }
        if let Some(text) = self.f4.line(atlas, op) {
            return Some(text);
        }
        self.h1.line(atlas, op)
    }

    /// The slot vocabulary over `atlas`, cached across lines of one measure/block run.
    fn slot_view(&self, atlas: &Atlas) -> std::cell::RefMut<'_, crate::view_f6::SlotView> {
        // The atlas's identity plus a content sample: `kit_hash` alone is empty for atlases
        // built from text, and lengths alone collide between different atlases — the address
        // (same object across a run) and the first/last op keep the key honest.
        let first_op = atlas.ops.first().map_or("", |op| op.name.as_str());
        let last_op = atlas.ops.last().map_or("", |op| op.name.as_str());
        let key = format!(
            "{}:{}:{}:{}:{}:{}:{}",
            atlas as *const Atlas as usize,
            atlas.kit_hash.as_deref().unwrap_or(""),
            atlas.ops.len(),
            atlas.tables.len(),
            atlas.constants.len(),
            first_op,
            last_op
        );
        let mut cache = self.slots.borrow_mut();
        let hit = cache.as_ref().is_some_and(|(cached, _)| cached == &key);
        if !hit {
            *cache = Some((key, crate::view_f6::SlotView::new(atlas)));
        }
        std::cell::RefMut::map(cache, |cache: &mut Option<(String, crate::view_f6::SlotView)>| {
            &mut cache.as_mut().expect("just filled").1
        })
    }

    /// One operation through its kit word, as before the F/H1 families joined the viewer.
    fn line_kit_word(&self, atlas: &Atlas, op: &Op) -> Option<String> {
        if op.neg || op.this_or_next {
            return None;
        }
        let prop = self.by_native.get(&op.name)?;
        let (step, is_set) = match prop.run.iter().find(|s| s.op == op.name) {
            Some(step) => (step, false),
            None => (prop.set.iter().find(|s| s.op == op.name)?, true),
        };
        if step.args.len() != op.args.len() {
            return None; // trailing optional parameters given: not a shape the word takes
        }
        let mut object = None;
        let mut value = None;
        let mut call_args = Vec::new();
        for (template, arg) in step.args.iter().zip(&op.args) {
            // K1: a `*_fixed_point` milli parameter is written in thousandths (`1.5` for the
            // engine's 1500); a `position` setter renders integer register indices 0..=63 as
            // `pos{n}` so `overlay_set_size(obj, 1)` reads as `obj.size = pos1` and round-trips.
            let pos_setter = is_set
                && template == "{value}"
                && prop.set_unit.as_deref().or(prop.unit.as_deref()) == Some("position");
            let text = if pos_setter {
                match arg {
                    Arg::Int(n) if (0..=63).contains(n) => format!("pos{n}"),
                    _ => self.arg(atlas, arg)?,
                }
            } else if template == "{value}" && is_set {
                milli_set_value(&op.name, arg).or_else(|| self.arg(atlas, arg))?
            } else if template != "{object}" {
                milli_fixed_value(&op.name, template, arg).or_else(|| self.arg(atlas, arg))?
            } else {
                self.arg(atlas, arg)?
            };
            match template.as_str() {
                "{object}" => object = Some(text),
                "{value}" if is_set => value = Some(text),
                _ => call_args.push(text),
            }
        }
        // `troop.raise_attribute({attribute_id}, {value})` → name `raise_attribute`, subject `troop`.
        let pattern = prop.path.split('(').next().unwrap_or(&prop.path);
        let (subject, name) = pattern.rsplit_once('.')?;
        let role = if is_set {
            crate::view_h1::ViewRole::Set
        } else {
            crate::view_h1::ViewRole::Run
        };
        let target = match object {
            Some(object) => {
                if !crate::view_h1::object_ok_for(&self.unique_subjects, role, subject, name, &object) {
                    return None;
                }
                format!("{object}.{name}")
            }
            None => pattern.to_owned(),
        };
        if is_set {
            Some(format!("{target} = {}", value?))
        } else {
            Some(format!("{target}({})", call_args.join(", ")))
        }
    }

    /// One argument as the language writes it: a kit thing (`party.town_6`), a kit constant (`ca.strength`),
    /// a number in the engine's units, a quick string.
    fn arg(&self, atlas: &Atlas, arg: &Arg) -> Option<String> {
        match arg {
            Arg::Int(n) => Some(n.to_string()),
            Arg::Text(text) => {
                if let Some(stripped) = text.strip_prefix('@') {
                    if !stripped.contains(['"', '{']) {
                        return Some(format!("\"{stripped}\""));
                    }
                }
                // Escaped spelling (F8): what the parser reads back byte-for-byte, holes refused.
                self.text_view.text_arg(arg)
            }
            Arg::Name(name) => {
                if crate::view_h1::is_register_name(name) {
                    return Some(name.clone());
                }
                if let Some(easy) = self.constants.get(name) {
                    if atlas.constant(name).is_some() {
                        return Some(easy.clone());
                    }
                }
                let (table, entry) = atlas.resolve_ref(name)?;
                let entry_name = entry.name.as_deref()?;
                // Only a name the language can read back as one path part.
                if !entry_name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return None;
                }
                Some(format!("{}.{}", singular(table), entry_name.to_lowercase()))
            }
            // A local of the block (`:town` → `town`).
            Arg::Local(name) => Some(name.trim_start_matches(':').to_owned()),
            // A carried script index is a lowering-only shape; the view never writes it.
            Arg::ScriptIndex(_) => None,
            // A Native global (`$g_x` → `global.g_x`) or a register (`reg2`, `s5`, `pos1`): the
            // remaining-ops reader writes both (H1); the kit-word shapes above never took them.
            Arg::Global(_) | Arg::Reg(_) => self.h1.arg(atlas, arg),
        }
    }

    /// A condition as an expression: a comparison (`eq`, `gt`, `ge` and their `neg|` forms), a range test
    /// (`is_between`), a slot test (`party.town_6.lord == 5`, through the slot view), or a yes/no kit word (`agent.is_alive`).
    pub fn condition(&self, atlas: &Atlas, op: &Op) -> Option<String> {
        if let Some(text) = self.slot_condition(atlas, op) {
            return Some(text);
        }
        let args = op.args.iter().map(|arg| self.arg(atlas, arg)).collect::<Option<Vec<_>>>()?;
        // The full comparison set (F3): `lt`/`le`/`neq` and a negated `is_between` included.
        if let Some(part) = crate::view_f3::condition_part(&op.name, op.neg, &args) {
            return Some(part.text);
        }
        if let Some(text) = self.text_view.condition(op, &|arg| self.arg(atlas, arg)) {
            return Some(text);
        }
        let compare = |sign: &str, negated: &str| -> Option<String> {
            match args.as_slice() {
                [a, b] => Some(format!("{a} {} {b}", if op.neg { negated } else { sign })),
                _ => None,
            }
        };
        match op.name.as_str() {
            "eq" => compare("==", "!="),
            "gt" => compare(">", "<="),
            "ge" => compare(">=", "<"),
            "is_between" => match args.as_slice() {
                [value, lo, hi] if !op.neg => Some(format!("{value} >= {lo} and {value} < {hi}")),
                _ => None,
            },
            name => {
                let prop = self.conditions.get(name)?;
                let [step] = prop.cond.as_slice() else { return None };
                if step.args.len() != args.len() {
                    return None;
                }
                let mut object = None;
                let mut call_args = Vec::new();
                for (at, (template, arg)) in step.args.iter().zip(&op.args).enumerate() {
                    // K1, as in `line_kit_word`: a `*_fixed_point` milli argument reads in
                    // thousandths; the already-rendered text stands for everything else.
                    let text = if template == "{object}" {
                        args[at].clone()
                    } else {
                        milli_fixed_value(name, template, arg).unwrap_or_else(|| args[at].clone())
                    };
                    if template == "{object}" {
                        object = Some(text);
                    } else {
                        call_args.push(text);
                    }
                }
                let pattern = prop.path.split('(').next().unwrap_or(&prop.path);
                let (subject, word) = pattern.rsplit_once('.')?;
                let target = match object {
                    Some(object) => {
                        if !crate::view_h1::object_ok_for(
                            &self.unique_subjects,
                            crate::view_h1::ViewRole::Cond,
                            subject,
                            word,
                            &object,
                        ) {
                            return None;
                        }
                        format!("{object}.{word}")
                    }
                    None => pattern.to_owned(),
                };
                let text = if prop.path.contains('(') {
                    format!("{target}({})", call_args.join(", "))
                } else {
                    target
                };
                Some(if op.neg { format!("not {text}") } else { text })
            }
        }
    }

    /// A slot test as a comparison of the slot's value: `(party_slot_eq, p_town_6, slot_town_lord, 5)`
    /// reads `party.town_6.lord == 5` (through the shared slot view, families included), and
    /// `slot_ge` likewise; `neg|` flips the sign. The reading lowers to a get plus a compare —
    /// the same test, written the way a modder writes it — never to a thing the language cannot say.
    fn slot_condition(&self, atlas: &Atlas, op: &Op) -> Option<String> {
        let (family, sign, negated) = if let Some(family) = op.name.strip_suffix("_slot_eq") {
            (family, "==", "!=")
        } else if let Some(family) = op.name.strip_suffix("_slot_ge") {
            (family, ">=", "<")
        } else {
            return None;
        };
        let [object, slot, value] = op.args.as_slice() else { return None };
        let object = self.arg(atlas, object)?;
        let access = {
            let view = self.slot_view(atlas);
            view.access(&object, &format!("{family}_get_slot"), slot)?
        };
        let value = self.arg(atlas, value)?;
        Some(format!("{access} {} {value}", if op.neg { negated } else { sign }))
    }

    /// A condition standing in a body (not at an arm's head) as `require <condition>`: its
    /// failure ends the enclosing block in Native exactly as a failing `require` ends the
    /// core block — in a loop body (next turn), an if/attempt arm, or the script body. The
    /// reading relowers to the same condition operation in the same place.
    ///
    /// Deliberately not rendered: a `this_or_next` condition or the second half of one (the
    /// `or` grouping is the head joiner's, and a lone `require` would silently turn `or` into
    /// `and`), a condition over a register operand (`reg0` is a place the fused call reading
    /// owns, not a value a `require` can name), and a condition over the atlas' magic reg0
    /// constant (`72057594037927936` — the dump's encoding of the register, not a number a
    /// reader or the relowering can use; the fused call reading owns that idiom).
    fn require_line(&self, atlas: &Atlas, ops: &[Op], at: usize) -> Option<String> {
        let op = &ops[at];
        if op.this_or_next || ops.get(at.wrapping_sub(1)).is_some_and(|prev| prev.this_or_next) {
            return None;
        }
        if op.args.iter().any(|arg| matches!(arg, Arg::Reg(_))) {
            return None;
        }
        if !Self::is_condition(atlas, op) {
            return None;
        }
        let text = self.condition(atlas, op)?;
        if text.contains("72057594037927936") {
            return None;
        }
        Some(format!("require {text}"))
    }

    /// A contiguous `this_or_next|` OR-chain standing in a body (such as dialog condition blocks
    /// or mid-script guards): `this_or_next|A, B` renders as `require A or B`, which lowers back
    /// through `Stmt::Require` -> `Ctx::cond` to the exact same `this_or_next|A, B` pair.
    fn require_or_chain(&self, atlas: &Atlas, ops: &[Op], at: usize) -> Option<(String, usize)> {
        if !ops[at].this_or_next {
            return None;
        }
        let mut end = at;
        while end < ops.len() && ops[end].this_or_next {
            end += 1;
        }
        if end >= ops.len() {
            return None; // dangling this_or_next with nothing to OR against
        }
        let slice = &ops[at..=end];
        if slice.iter().any(|o| !Self::is_condition(atlas, o)) {
            return None;
        }
        if slice.iter().any(|o| o.args.iter().any(|a| matches!(a, Arg::Reg(_)))) {
            return None;
        }
        let text = self.conditions_text(atlas, slice)?;
        if text.contains("72057594037927936") {
            return None;
        }
        Some((format!("require {text}"), slice.len()))
    }

    /// A whole operation block as lines of the language: `try_begin … else_try … try_end` become
    /// `if … { } else if … { } else { }`, `this_or_next` conditions join with `or`. What the language
    /// cannot write stays in the kit's form, one line each, so nothing is hidden.
    pub fn block(&self, atlas: &Atlas, ops: &[Op]) -> Vec<Line> {
        let mut out = Vec::new();
        let mut i = 0;
        // One `let` scope for the whole block (F4): the first write to a local reads `let`.
        let mut scope = Scope::new();
        self.statements(atlas, ops, &mut i, 0, &mut out, &mut scope);
        // An unbalanced `else_try`/`try_end` at the top: show the rest as it is.
        while i < ops.len() {
            out.push(Line { depth: 0, text: raw(&ops[i]), written: false });
            i += 1;
        }
        out
    }

    /// Block-level readability measurement (ROADMAP F2): renders `ops` through [`Self::block`]
    /// and counts the exact kit operations left unwritten (`raw(op)` or `// (raw op)` lines).
    pub fn block_measure(&self, atlas: &Atlas, ops: &[Op]) -> BlockMeasure {
        let lines = self.block(atlas, ops);
        let mut left = Vec::new();
        for line in &lines {
            if line.written {
                continue;
            }
            if let Some(op_name) = raw_line_op_name(&line.text) {
                left.push(op_name.to_owned());
            }
        }
        let total = ops.len();
        let left_capped = left.len().min(total);
        BlockMeasure {
            total,
            written: total - left_capped,
            left,
            fully_written: lines.iter().all(|l| l.written),
        }
    }

    fn is_condition(atlas: &Atlas, op: &Op) -> bool {
        op.neg || op.this_or_next || atlas.op(&op.name).is_some_and(|o| o.can_fail)
    }

    /// Statements until an `else_try`/`try_end` of the enclosing block (left at `i`) or the end.
    fn statements(
        &self,
        atlas: &Atlas,
        ops: &[Op],
        i: &mut usize,
        depth: usize,
        out: &mut Vec<Line>,
        scope: &mut Scope,
    ) {
        while *i < ops.len() {
            let op = &ops[*i];
            match op.name.as_str() {
                "else_try" | "try_end" => return,
                "try_begin" => {
                    *i += 1;
                    self.try_block(atlas, ops, i, depth, out, scope);
                }
                name if crate::view_f7::is_loop_op(name) => {
                    self.loop_block(atlas, ops, i, depth, out, scope);
                }
                _ => {
                    // A `call_script` whose `reg0` answer is assigned next reads as one `let` (F5),
                    // only behind a kit-known answer channel.
                    if let Some(next) = ops.get(*i + 1) {
                        if let Some(text) = crate::view_f5::fuse_assign_line(atlas, op, next) {
                            out.push(Line { depth, text, written: true });
                            *i += 2;
                            continue;
                        }
                    }
                    if let Some((text, consumed)) = self.require_or_chain(atlas, ops, *i) {
                        out.push(Line { depth, text, written: true });
                        *i += consumed;
                        continue;
                    }
                    let text = scope
                        .line(&self.f4, atlas, op)
                        .or_else(|| self.line(atlas, op))
                        .or_else(|| self.require_line(atlas, ops, *i));
                    out.push(Line { depth, written: text.is_some(), text: text.unwrap_or_else(|| raw(op)) });
                    *i += 1;
                }
            }
        }
    }

    /// One `try_for_*` loop (head at `i`): the head as `for … {`, the body one depth in, and `}`
    /// at the matching `try_end` (F7). An unwritable head stays raw with its `try_end`.
    fn loop_block(
        &self,
        atlas: &Atlas,
        ops: &[Op],
        i: &mut usize,
        depth: usize,
        out: &mut Vec<Line>,
        scope: &mut Scope,
    ) {
        match crate::view_f7::loop_head_at(self, atlas, ops, *i) {
            Some(head) => {
                out.push(Line { depth, text: format!("{} {{", head.head_text()), written: true });
                *i += head.consumed;
                self.statements(atlas, ops, i, depth + 1, out, scope);
                match ops.get(*i).map(|op| op.name.as_str()) {
                    Some("try_end") => {
                        *i += 1;
                        out.push(Line { depth, text: "}".to_owned(), written: true });
                    }
                    _ => out.push(Line { depth, text: "} // (no try_end)".to_owned(), written: false }),
                }
            }
            None => {
                out.push(Line { depth, text: raw(&ops[*i]), written: false });
                *i += 1;
                self.statements(atlas, ops, i, depth + 1, out, scope);
                if matches!(ops.get(*i).map(|op| op.name.as_str()), Some("try_end")) {
                    out.push(Line { depth, text: raw(&ops[*i]), written: false });
                    *i += 1;
                }
            }
        }
    }

    /// The branches of a `try_begin` (already passed), through its `try_end`.
    fn try_block(
        &self,
        atlas: &Atlas,
        ops: &[Op],
        i: &mut usize,
        depth: usize,
        out: &mut Vec<Line>,
        scope: &mut Scope,
    ) {
        let mut first = true;
        loop {
            // The branch's leading conditions.
            let start = *i;
            while *i < ops.len() && Self::is_condition(atlas, &ops[*i]) {
                *i += 1;
            }
            let head = self.conditions_text(atlas, &ops[start..*i]);
            let keyword = if first { "if" } else { "} else if" };
            if first && start == *i {
                // A `try` whose first arm carries no condition is the core `attempt` form:
                // `attempt { body } else attempt { require …; body } else { body }`. A later
                // arm's leading conditions become its arm's `require`; a conditionless arm
                // that ends the chain is the plain trailing `else`. (Before this, the whole
                // rest of such a try — every else arm included — dumped raw.)
                let attempt_at = out.len();
                out.push(Line { depth, text: "attempt {".to_owned(), written: true });
                self.statements(atlas, ops, i, depth + 1, out, scope);
                // Arm scoping: a `let` born in the first arm is invisible in the later
                // ones (the core checker scopes arms apart), but the kit's `:l0` is one
                // local for the whole script. Hoist those lets above the attempt and
                // leave plain assigns inside, so the reading (and a re-lowering) sees
                // one variable everywhere.
                let mut hoisted: Vec<String> = Vec::new();
                for line in &mut out[attempt_at + 1..] {
                    if line.depth == depth + 1 {
                        if let Some(rest) = line.text.strip_prefix("let ") {
                            let name = rest.split(|c: char| c == ' ' || c == '=').next().unwrap_or_default();
                            if !name.is_empty() && !hoisted.iter().any(|h| h == name) {
                                hoisted.push(name.to_owned());
                            }
                            line.text = rest.to_owned();
                        }
                    }
                }
                for (offset, name) in hoisted.iter().enumerate() {
                    out.insert(
                        attempt_at + offset,
                        Line { depth, text: format!("let {name} = 0"), written: true },
                    );
                }
                loop {
                    match ops.get(*i).map(|op| op.name.as_str()) {
                        Some("else_try") => {
                            *i += 1;
                            let arm_start = *i;
                            while *i < ops.len() && Self::is_condition(atlas, &ops[*i]) {
                                *i += 1;
                            }
                            let head = self.conditions_text(atlas, &ops[arm_start..*i]);
                            // Is another arm behind this one? (scan to this try's terminator)
                            let mut level = 1i32;
                            let mut last = true;
                            let mut j = *i;
                            while j < ops.len() {
                                match ops[j].name.as_str() {
                                    "try_begin" | "try_for_range" | "try_for_range_backwards"
                                    | "try_for_agents" | "try_for_parties" | "try_for_players" => level += 1,
                                    "try_end" => {
                                        level -= 1;
                                        if level == 0 {
                                            break;
                                        }
                                    }
                                    "else_try" if level == 1 => {
                                        last = false;
                                        break;
                                    }
                                    _ => {}
                                }
                                j += 1;
                            }
                            match (&head, arm_start == *i, last) {
                                (_, true, true) => {
                                    out.push(Line { depth, text: "} else {".to_owned(), written: true })
                                }
                                (Some(head), false, _) => {
                                    out.push(Line { depth, text: "} else attempt {".to_owned(), written: true });
                                    out.push(Line {
                                        depth: depth + 1,
                                        text: format!("require {head}"),
                                        written: true,
                                    });
                                }
                                (_, true, false) => {
                                    out.push(Line { depth, text: "} else attempt {".to_owned(), written: true })
                                }
                                (None, false, _) => {
                                    out.push(Line { depth, text: "} else attempt {".to_owned(), written: false });
                                    for op in &ops[arm_start..*i] {
                                        out.push(Line {
                                            depth: depth + 1,
                                            text: format!("// {}", raw(op)),
                                            written: false,
                                        });
                                    }
                                }
                            }
                            self.statements(atlas, ops, i, depth + 1, out, scope);
                        }
                        Some("try_end") => {
                            *i += 1;
                            out.push(Line { depth, text: "}".to_owned(), written: true });
                            return;
                        }
                        _ => {
                            out.push(Line { depth, text: "} // (no try_end)".to_owned(), written: false });
                            return;
                        }
                    }
                }
            }
            match (&head, start == *i) {
                (_, true) => out.push(Line { depth, text: "} else {".to_owned(), written: true }),
                (Some(head), false) => out.push(Line { depth, text: format!("{keyword} {head} {{"), written: true }),
                (None, false) => {
                    out.push(Line { depth, text: format!("{keyword} (kit conditions) {{"), written: false });
                    for op in &ops[start..*i] {
                        out.push(Line { depth: depth + 1, text: format!("// {}", raw(op)), written: false });
                    }
                }
            }
            self.statements(atlas, ops, i, depth + 1, out, scope);
            first = false;
            match ops.get(*i).map(|op| op.name.as_str()) {
                Some("else_try") => *i += 1,
                Some("try_end") => {
                    *i += 1;
                    out.push(Line { depth, text: "}".to_owned(), written: true });
                    return;
                }
                _ => {
                    out.push(Line { depth, text: "} // (no try_end)".to_owned(), written: false });
                    return;
                }
            }
        }
    }

    /// Leading conditions as one expression: `and` between them, `or` after a `this_or_next` one.
    /// Grouping and precedence are the F3 joiner's, with each part's precedence carried by type
    /// instead of searched for in its text; a trailing `this_or_next` (nothing joined after it)
    /// refuses the whole heading rather than silently dropping the relation.
    fn conditions_text(&self, atlas: &Atlas, ops: &[Op]) -> Option<String> {
        let mut parts = Vec::with_capacity(ops.len());
        for op in ops {
            let mut plain = op.clone();
            plain.this_or_next = false;
            let rendered: Option<Vec<String>> =
                plain.args.iter().map(|arg| self.arg(atlas, arg)).collect();
            let part = match rendered.and_then(|args| crate::view_f3::condition_part(&plain.name, plain.neg, &args)) {
                Some(part) => part,
                None => crate::view_f3::CondPart::atom(self.condition(atlas, &plain)?),
            };
            parts.push(part.with_this_or_next(op.this_or_next));
        }
        crate::view_f3::join_conditions(&parts)
    }
}

/// Extracts the bare kit operation name from a raw line produced by [`raw`] (`(op, ...)` or
/// `// (neg|this_or_next|op, ...)`), ignoring synthetic structural markers like `if (kit conditions) {`.
fn raw_line_op_name(text: &str) -> Option<&str> {
    let body = text.strip_prefix("// ").unwrap_or(text);
    let inner = body.strip_prefix('(')?.strip_suffix(')')?;
    let head = inner.split(',').next()?.trim();
    let bare = head.rsplit('|').next()?.trim();
    if bare.is_empty() || !bare.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    Some(bare)
}

/// An operation in the kit's own form: `(neg|eq, $g_x, 1)`.
pub fn raw(op: &Op) -> String {
    let mut name = op.name.clone();
    if op.this_or_next {
        name = format!("this_or_next|{name}");
    }
    if op.neg {
        name = format!("neg|{name}");
    }
    let mut parts = vec![name];
    parts.extend(op.args.iter().map(|arg| match arg {
        Arg::Int(n) => n.to_string(),
        Arg::Local(s) | Arg::Global(s) | Arg::Name(s) | Arg::ScriptIndex(s) => s.clone(),
        Arg::Reg(n) => format!("reg{n}"),
        Arg::Text(s) => format!("\"{s}\""),
    }));
    format!("({})", parts.join(", "))
}

impl Default for Viewer {
    fn default() -> Viewer {
        Viewer::new()
    }
}

/// K1 (literal scale): a `*_fixed_point` parameter whose `scales.toml` row is `milli` (or the
/// name rule fixes it milli) is written back in thousandths as a decimal (`1500` → `1.5`),
/// because the lowering passes a fixed-point literal's thousandths through as the engine
/// value. Every other parameter — `raw`, and the `time_*` units whose factors differ — keeps
/// the engine number as it stands, which is exactly how a written literal lowers back there.
/// Only an integer literal is scaled; a name/local/global already carries its own value.
pub(crate) fn milli_fixed_value(native: &str, template: &str, arg: &Arg) -> Option<String> {
    let Arg::Int(n) = arg else { return None };
    let param = template.trim_matches(|c| c == '{' || c == '}');
    if !param.ends_with("_fixed_point") {
        return None;
    }
    if crate::ty::KitData::embedded().param_scale_by_name(native, param)
        == Some(crate::ty::Scale::Milli)
    {
        Some(crate::ty::record_milli(*n))
    } else {
        None
    }
}

/// K1 for a setter's generic `{value}`: the value parameter is the operation's last scale
/// row, so a `*_fixed_point` milli last row scales the written literal the same way.
pub(crate) fn milli_set_value(native: &str, arg: &Arg) -> Option<String> {
    let (param, scale) = crate::ty::KitData::embedded().param_rows(native).last()?;
    if *scale == crate::ty::Scale::Milli && param.ends_with("_fixed_point") {
        milli_fixed_value(native, param, arg)
    } else {
        None
    }
}
