//! Dialog state machine and dialog table bridge (V11).
//!
//! The kit scans a dialog state's lines from top to bottom
//! (`Module_system 1.171/module_dialogs.py:16-18`): every player line (`plyr`)
//! whose condition block holds is offered as an option, and the first NPC
//! line whose condition block holds is spoken. Picking a line makes its
//! ending state the active state; the preset state `close_window` ends the
//! conversation (`docs/bilgi/anlam/diyaloglar.md` §2–§3, §6–§7).
//!
//! This module runs that scan for real: condition and consequence blocks are
//! ordinary simulator operations, executed on a [`Vm`] through `run_ops`, so
//! their side effects (globals, slots, string registers, menu jumps, …) are
//! observable and errors surface as [`SimError`] values. The entry points are:
//!
//! * [`DialogTable`] — an immutable, validated dialog table. Build one from
//!   hand-written [`DialogLine`]s ([`DialogTable::from_lines`]) or through the
//!   compiler bridge ([`DialogTable::from_records`]), which mirrors
//!   `uw_core::Lowered`: `talk`/`reply` lines go in front of the Native lines
//!   of their state, and `override dialog.<state>[n]` edits ([`DialogEdit`])
//!   patch a Native line.
//! * [`DialogMachine`] — borrows a `&mut Vm` and a `&DialogTable`; start a
//!   conversation in a state ([`DialogMachine::start`], `start` is the kit's
//!   initial state), then either [`DialogMachine::advance`] through selected
//!   NPC lines or [`DialogMachine::select`] one of the offered player
//!   options. [`DialogMachine::run_until_input`] advances NPC lines until a
//!   player choice or an ending is reached.
//!
//! Typical Story Workshop preview use:
//!
//! ```text
//! let table = DialogTable::from_records(&native_lines, &uw_lines, &edits)?;
//! let mut machine = DialogMachine::new(&mut vm, &table);
//! machine.start("start")?;
//! loop {
//!     match machine.phase() {
//!         DialogPhase::Choosing { options, .. } => {
//!             // show the NPC line(s) so far plus `options`, then:
//!             machine.select(&options[0].line_id)?;
//!         }
//!         DialogPhase::NpcLine { .. } => {
//!             // show the NPC line, then:
//!             machine.advance()?;
//!         }
//!         DialogPhase::Ended(_) => break,
//!         DialogPhase::NotStarted => unreachable!(),
//!     }
//! }
//! ```
//!
//! Phases are explicit: an NPC line is selected in `NpcLine` before its
//! consequence runs; `advance` runs that consequence, records the utterance
//! in [`DialogMachine::history`], enters the line's ending state and resolves
//! it. Picking a player option runs its consequence, records the utterance
//! and resolves its ending state in one step. A state with lines but no
//! matching line ends in [`DialogEnd::NoMatchingLine`]. A condition or
//! consequence error (including the step limit) ends the session in
//! [`DialogEnd::Failed`] and is returned to the caller.
//!
//! Rules not settled by the kit are marked "guess" here and in the task
//! report: the scan stops at the first matching NPC line (later condition
//! blocks of that state are not evaluated), and the machine has its own
//! step budget ([`DEFAULT_DIALOG_STEP_LIMIT`]: one per condition block, one
//! per consequence block) that stops runaway NPC-only cycles.

use std::collections::BTreeMap;
use std::fmt;

use crate::{Op, SimError, Vm};

/// The kit's initial dialog state for map encounters and town talks
/// (`Module_system 1.171/module_dialogs.py:32-37`).
pub const DEFAULT_INITIAL_STATE: &str = "start";
/// The kit's preset state that ends a conversation
/// (`Module_system 1.171/process_dialogs.py:68`).
pub const CLOSE_WINDOW: &str = "close_window";
/// Default machine-level step budget (condition blocks + consequence blocks).
pub const DEFAULT_DIALOG_STEP_LIMIT: usize = 10_000;

/// Where a dialog line came from, for the Story Workshop preview.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DialogLineKind {
    /// A line of the kit's dialog table.
    #[default]
    Native,
    /// A `talk` / `reply` line added by UW source.
    Uw,
    /// A Native line changed by an `override dialog.<state>[n]` edit.
    Override,
}

/// One validated dialog line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogLine {
    /// Stable, table-unique line id. Bridge-built tables use
    /// `native:<state>[<n>]` and `uw:<state>:<k>`.
    pub id: String,
    /// True for the player's line (`reply` / `plyr`): matching player lines
    /// are offered as options. False for an NPC line (`talk`): the first
    /// matching NPC line in the state is spoken.
    pub player: bool,
    /// Starting state this line belongs to.
    pub from: String,
    /// Ending state: becomes the active state when the line is picked.
    pub to: String,
    /// Dialog text, as the kit stores it (holes like `{s9}` unexpanded).
    pub text: String,
    /// Condition block: the line is a candidate while this holds (empty
    /// holds). Its side effects are part of the scan.
    pub condition: Vec<Op>,
    /// Consequence block: runs when the line is picked (empty does nothing).
    pub consequence: Vec<Op>,
    /// Source location (`features/x.uw:12`, `module_dialogs.py:5982`).
    pub origin: Option<String>,
    /// Origin kind (Native / UW talk-reply / edited Native).
    pub kind: DialogLineKind,
    /// Zero-based place among the Native lines of `from`, when this line
    /// comes from the kit table (`dialog.<state>[n]`).
    pub native_index: Option<usize>,
    /// The `override dialog.<state>[n]` source location when `kind` is
    /// [`DialogLineKind::Override`].
    pub override_origin: Option<String>,
}

impl DialogLine {
    /// A line with empty condition/consequence blocks. `player` picks a
    /// player option line (true) or an NPC line (false).
    pub fn new(
        id: impl Into<String>,
        player: bool,
        from: impl Into<String>,
        to: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            player,
            from: from.into(),
            to: to.into(),
            text: text.into(),
            condition: Vec::new(),
            consequence: Vec::new(),
            origin: None,
            kind: DialogLineKind::Native,
            native_index: None,
            override_origin: None,
        }
    }

    /// Sets the origin kind (`Native` / `Uw` / `Override`).
    pub fn with_kind(mut self, kind: DialogLineKind) -> Self {
        self.kind = kind;
        self
    }

    /// An NPC line (`talk`).
    pub fn npc(
        id: impl Into<String>,
        from: impl Into<String>,
        to: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        Self::new(id, false, from, to, text)
    }

    /// A player option line (`reply`).
    pub fn player(
        id: impl Into<String>,
        from: impl Into<String>,
        to: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        Self::new(id, true, from, to, text)
    }

    pub fn with_condition(mut self, condition: Vec<Op>) -> Self {
        self.condition = condition;
        self
    }

    pub fn with_consequence(mut self, consequence: Vec<Op>) -> Self {
        self.consequence = consequence;
        self
    }

    pub fn with_origin(mut self, origin: impl Into<String>) -> Self {
        self.origin = Some(origin.into());
        self
    }
}

/// One `talk` / `reply` or Native line as the bridge receives it, in
/// `uw_sim` operand form (the host converts `uw_core::DialogLine` and parsed
/// kit lines with its usual `to_sim_ops` mapping).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DialogLineRecord {
    pub player: bool,
    pub from: String,
    pub to: String,
    pub text: String,
    pub condition: Vec<Op>,
    pub consequence: Vec<Op>,
    pub origin: String,
}

/// One `override dialog.<state>[n]` change, mirroring the pieces of
/// `uw_core::NativeEdit` that target a Native dialog line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogEdit {
    pub state: String,
    /// Zero-based place among the Native lines of `state` in kit order
    /// (`dialog.<state>[n]`).
    pub n: usize,
    pub change: DialogEditChange,
    pub origin: String,
}

/// The change a [`DialogEdit`] applies to one Native line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogEditChange {
    /// `EditChange::Text` on the text field (kit record path `[3]`).
    Text(String),
    /// `EditChange::Ops` with `BlockEdit::Replace` on the condition block
    /// (path `[2]`).
    ReplaceCondition(Vec<Op>),
    /// `EditChange::Ops` with `BlockEdit::Prepend` on the condition block.
    PrependCondition(Vec<Op>),
    /// `EditChange::Ops` with `BlockEdit::Append` on the condition block.
    AppendCondition(Vec<Op>),
    /// `EditChange::Ops` with `BlockEdit::Replace` on the consequence block
    /// (path `[5]`).
    ReplaceConsequence(Vec<Op>),
    /// `EditChange::Ops` with `BlockEdit::Prepend` on the consequence block.
    PrependConsequence(Vec<Op>),
    /// `EditChange::Ops` with `BlockEdit::Append` on the consequence block.
    AppendConsequence(Vec<Op>),
    /// `EditChange::Conditional` on the consequence block: runs `body` when
    /// `cond` holds, otherwise the Native consequence. With `keep_reg0` the
    /// condition may call a UW function that writes `reg0`; `reg0` is saved
    /// before the branch and restored before both arms.
    ConditionalConsequence {
        cond: Vec<Op>,
        body: Vec<Op>,
        keep_reg0: bool,
    },
}

/// Local used by the `ConditionalConsequence` wrapper to save `reg0`.
const SAVED_REG0_LOCAL: &str = ":__uw_dialog_saved_reg0";

/// Wraps a Native consequence the way the compiler applies
/// `EditChange::Conditional`: `try_begin, <cond>, try_begin, <body>,
/// try_end, else_try, <Native>, try_end` (`uw_core::EditChange::Conditional`).
fn wrap_conditional(
    cond: &[Op],
    body: &[Op],
    native_body: &[Op],
    keep_reg0: bool,
) -> Vec<Op> {
    let saved = Op::new(
        "assign",
        vec![
            crate::Arg::Local(SAVED_REG0_LOCAL.to_owned()),
            crate::Arg::Reg(0),
        ],
    );
    let restore = Op::new(
        "assign",
        vec![
            crate::Arg::Reg(0),
            crate::Arg::Local(SAVED_REG0_LOCAL.to_owned()),
        ],
    );
    let mut ops = Vec::new();
    if keep_reg0 {
        ops.push(saved);
    }
    ops.push(Op::new("try_begin", Vec::new()));
    ops.extend(cond.iter().cloned());
    ops.push(Op::new("try_begin", Vec::new()));
    if keep_reg0 {
        ops.push(restore.clone());
    }
    ops.extend(body.iter().cloned());
    ops.push(Op::new("try_end", Vec::new()));
    ops.push(Op::new("else_try", Vec::new()));
    if keep_reg0 {
        ops.push(restore);
    }
    ops.extend(native_body.iter().cloned());
    ops.push(Op::new("try_end", Vec::new()));
    ops
}

/// An immutable, validated dialog table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DialogTable {
    lines: Vec<DialogLine>,
    by_state: BTreeMap<String, Vec<usize>>,
    by_id: BTreeMap<String, usize>,
}

impl DialogTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a table from `lines`, keeping their add order as scan order.
    pub fn from_lines(
        lines: impl IntoIterator<Item = DialogLine>,
    ) -> Result<Self, DialogError> {
        let mut table = Self::new();
        for line in lines {
            table.add_line(line)?;
        }
        Ok(table)
    }

    /// Appends one line, refusing an empty or duplicate id or an empty
    /// starting/ending state name without changing the table. Scan order
    /// inside a state is add order.
    pub fn add_line(&mut self, line: DialogLine) -> Result<(), DialogError> {
        if line.id.is_empty() {
            return Err(DialogError::EmptyLineId);
        }
        if self.by_id.contains_key(&line.id) {
            return Err(DialogError::DuplicateLineId(line.id));
        }
        if line.from.is_empty() {
            return Err(DialogError::EmptyStateName { line_id: line.id, field: "from" });
        }
        if line.to.is_empty() {
            return Err(DialogError::EmptyStateName { line_id: line.id, field: "to" });
        }
        let index = self.lines.len();
        self.by_state.entry(line.from.clone()).or_default().push(index);
        self.by_id.insert(line.id.clone(), index);
        self.lines.push(line);
        Ok(())
    }

    /// Re-checks the table invariants (unique non-empty ids, non-empty state
    /// names). Handy after building a table by other means; the builder
    /// already enforces them.
    pub fn validate(&self) -> Result<(), DialogError> {
        let mut seen_ids = std::collections::BTreeSet::new();
        for line in &self.lines {
            if line.id.is_empty() {
                return Err(DialogError::EmptyLineId);
            }
            if !seen_ids.insert(line.id.as_str()) {
                return Err(DialogError::DuplicateLineId(line.id.clone()));
            }
            if line.from.is_empty() {
                return Err(DialogError::EmptyStateName { line_id: line.id.clone(), field: "from" });
            }
            if line.to.is_empty() {
                return Err(DialogError::EmptyStateName { line_id: line.id.clone(), field: "to" });
            }
        }
        Ok(())
    }

    pub fn line(&self, id: &str) -> Option<&DialogLine> {
        self.by_id.get(id).map(|&index| &self.lines[index])
    }

    pub fn lines(&self) -> &[DialogLine] {
        &self.lines
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Every line whose starting state is `state`, in scan order.
    pub fn state_lines(&self, state: &str) -> Vec<&DialogLine> {
        self.by_state
            .get(state)
            .map(|indices| indices.iter().map(|&i| &self.lines[i]).collect())
            .unwrap_or_default()
    }

    /// True when at least one line starts in `state`.
    pub fn has_state(&self, state: &str) -> bool {
        self.by_state.contains_key(state)
    }

    /// Distinct starting states in first-seen order.
    pub fn states(&self) -> Vec<&str> {
        let mut seen = std::collections::BTreeSet::new();
        let mut out = Vec::new();
        for line in &self.lines {
            if seen.insert(line.from.as_str()) {
                out.push(line.from.as_str());
            }
        }
        out
    }

    /// Assembles the effective dialog table from compiler records:
    ///
    /// * `native` — the kit's lines in kit order (each record names its state
    ///   in `from`; `n` of a [`DialogEdit`] counts records of the same state);
    ///   economy ids are `native:<state>[<n>]`.
    /// * `uw_lines` — `talk` / `reply` lines (`uw_core::Lowered::dialog_lines`)
    ///   in source order; ids are `uw:<state>:<k>`. They go in front of the
    ///   Native lines of their state (`uw_core/src/lower/items.rs:435`,
    ///   `docs/bilgi/anlam/diyaloglar.md` §2), keeping source order.
    /// * `edits` — `override dialog.<state>[n]` changes applied to the Native
    ///   lines before merging.
    ///
    /// The returned table's line order inside a state is: UW lines, then
    /// Native lines (edited ones keep their Native place).
    pub fn from_records(
        native: &[DialogLineRecord],
        uw_lines: &[DialogLineRecord],
        edits: &[DialogEdit],
    ) -> Result<Self, DialogError> {
        // Native lines, numbered per state in kit order.
        let mut per_state: BTreeMap<String, usize> = BTreeMap::new();
        let mut native_effective: Vec<DialogLine> = Vec::with_capacity(native.len());
        let mut native_index: BTreeMap<(String, usize), usize> = BTreeMap::new();
        for record in native {
            let n = *per_state.entry(record.from.clone()).or_insert(0);
            per_state.insert(record.from.clone(), n + 1);
            let id = format!("native:{}[{}]", record.from, n);
            native_index.insert((record.from.clone(), n), native_effective.len());
            native_effective.push(DialogLine {
                id,
                player: record.player,
                from: record.from.clone(),
                to: record.to.clone(),
                text: record.text.clone(),
                condition: record.condition.clone(),
                consequence: record.consequence.clone(),
                origin: origin_of(&record.origin),
                kind: DialogLineKind::Native,
                native_index: Some(n),
                override_origin: None,
            });
        }
        for edit in edits {
            let Some(&index) = native_index.get(&(edit.state.clone(), edit.n)) else {
                return Err(DialogError::UnknownEditTarget {
                    state: edit.state.clone(),
                    n: edit.n,
                });
            };
            let line = &mut native_effective[index];
            match &edit.change {
                DialogEditChange::Text(text) => line.text = text.clone(),
                DialogEditChange::ReplaceCondition(ops) => line.condition = ops.clone(),
                DialogEditChange::PrependCondition(ops) => {
                    let mut combined = ops.clone();
                    combined.extend(line.condition.iter().cloned());
                    line.condition = combined;
                }
                DialogEditChange::AppendCondition(ops) => {
                    line.condition.extend(ops.iter().cloned());
                }
                DialogEditChange::ReplaceConsequence(ops) => line.consequence = ops.clone(),
                DialogEditChange::PrependConsequence(ops) => {
                    let mut combined = ops.clone();
                    combined.extend(line.consequence.iter().cloned());
                    line.consequence = combined;
                }
                DialogEditChange::AppendConsequence(ops) => {
                    line.consequence.extend(ops.iter().cloned());
                }
                DialogEditChange::ConditionalConsequence { cond, body, keep_reg0 } => {
                    line.consequence =
                        wrap_conditional(cond, body, &line.consequence, *keep_reg0);
                }
            }
            line.kind = DialogLineKind::Override;
            line.override_origin = origin_of(&edit.origin);
        }

        // UW talk/reply lines, numbered per state in source order.
        let mut uw_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut uw_effective: Vec<DialogLine> = Vec::with_capacity(uw_lines.len());
        for record in uw_lines {
            let k = *uw_counts.entry(record.from.clone()).or_insert(0);
            uw_counts.insert(record.from.clone(), k + 1);
            uw_effective.push(DialogLine {
                id: format!("uw:{}:{}", record.from, k),
                player: record.player,
                from: record.from.clone(),
                to: record.to.clone(),
                text: record.text.clone(),
                condition: record.condition.clone(),
                consequence: record.consequence.clone(),
                origin: origin_of(&record.origin),
                kind: DialogLineKind::Uw,
                native_index: None,
                override_origin: None,
            });
        }

        let mut table = Self::new();
        for line in uw_effective.into_iter().chain(native_effective) {
            table.add_line(line)?;
        }
        Ok(table)
    }
}

fn origin_of(origin: &str) -> Option<String> {
    if origin.is_empty() {
        None
    } else {
        Some(origin.to_owned())
    }
}

/// Errors from the dialog table builder and state machine. Validation
/// errors leave the table/machine unchanged; a simulator error inside a
/// condition or consequence block (and the step limit) ends the machine in
/// [`DialogEnd::Failed`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogError {
    EmptyLineId,
    DuplicateLineId(String),
    /// A line's `from` or `to` is empty (`field` is `"from"` or `"to"`).
    EmptyStateName { line_id: String, field: &'static str },
    /// The active state has no lines in the table (unknown state).
    UnknownState(String),
    /// A line id is not in the table (or is no longer present).
    UnknownLine(String),
    /// The line exists in the table but is not one of the offered options.
    NotAnOption(String),
    /// The method does not fit the machine's current phase.
    WrongPhase { action: &'static str, phase: &'static str },
    /// The machine-level step budget ran out (runaway NPC-only cycle).
    StepLimitExceeded(usize),
    /// A condition or consequence block returned a simulator error.
    Vm(SimError),
    /// An edit names a Native line that does not exist in the Native input.
    UnknownEditTarget { state: String, n: usize },
}

impl fmt::Display for DialogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DialogError::EmptyLineId => write!(f, "dialog line id is empty"),
            DialogError::DuplicateLineId(id) => write!(f, "dialog line id '{id}' is already used"),
            DialogError::EmptyStateName { line_id, field } => {
                write!(f, "dialog line '{line_id}' has an empty '{field}' state")
            }
            DialogError::UnknownState(state) => write!(f, "unknown dialog state '{state}'"),
            DialogError::UnknownLine(id) => write!(f, "unknown dialog line '{id}'"),
            DialogError::NotAnOption(id) => {
                write!(f, "dialog line '{id}' is not one of the offered options")
            }
            DialogError::WrongPhase { action, phase } => {
                write!(f, "cannot {action} in dialog phase '{phase}'")
            }
            DialogError::StepLimitExceeded(limit) => {
                write!(f, "dialog step limit exceeded ({limit})")
            }
            DialogError::Vm(error) => write!(f, "dialog block failed: {error}"),
            DialogError::UnknownEditTarget { state, n } => {
                write!(f, "dialog edit targets native line {state}[{n}], which does not exist")
            }
        }
    }
}

impl std::error::Error for DialogError {}

impl From<SimError> for DialogError {
    fn from(error: SimError) -> Self {
        DialogError::Vm(error)
    }
}

/// One offered player option in [`DialogPhase::Choosing`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogOption {
    pub line_id: String,
    pub text: String,
    /// Ending state the conversation enters when this option is picked.
    pub to: String,
    pub origin: Option<String>,
    pub kind: DialogLineKind,
}

/// Why a conversation ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogEnd {
    /// The picked/advanced line's ending state was `close_window`.
    CloseWindow,
    /// The active state still has lines, but none matched (no NPC line held
    /// and no player option was offered).
    NoMatchingLine { state: String },
    /// A condition or consequence block failed (a [`DialogError`] was
    /// returned to the caller); the session cannot continue.
    Failed { state: String },
}

/// The machine's current phase. Not started → NPC line (awaiting
/// `advance`) → choosing player option (awaiting `select`) → ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogPhase {
    /// Created but [`DialogMachine::start`] has not succeeded yet.
    NotStarted,
    /// An NPC line in `state` is selected and shown; call `advance` to run
    /// its consequence and continue.
    NpcLine { line_id: String, state: String },
    /// Waiting for the player to pick one of `options` in `state`.
    Choosing { state: String, options: Vec<DialogOption> },
    /// Conversation over.
    Ended(DialogEnd),
}

impl DialogPhase {
    /// Short phase name used in [`DialogError::WrongPhase`].
    pub fn name(&self) -> &'static str {
        match self {
            DialogPhase::NotStarted => "not started",
            DialogPhase::NpcLine { .. } => "npc line",
            DialogPhase::Choosing { .. } => "choosing",
            DialogPhase::Ended(_) => "ended",
        }
    }

    pub fn is_ended(&self) -> bool {
        matches!(self, DialogPhase::Ended(_))
    }
}

/// One line whose consequence has run, in conversation order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogUtterance {
    pub line_id: String,
    pub player: bool,
    pub from: String,
    pub to: String,
    pub text: String,
    pub origin: Option<String>,
    pub kind: DialogLineKind,
}

/// The dialog state machine (see the module documentation for the flow).
#[derive(Debug)]
pub struct DialogMachine<'a> {
    vm: &'a mut Vm,
    table: &'a DialogTable,
    phase: DialogPhase,
    active_state: Option<String>,
    history: Vec<DialogUtterance>,
    steps: usize,
    step_limit: usize,
}

impl<'a> DialogMachine<'a> {
    /// Creates a machine over `vm` and `table` with the default step budget.
    pub fn new(vm: &'a mut Vm, table: &'a DialogTable) -> Self {
        Self::with_step_limit(vm, table, DEFAULT_DIALOG_STEP_LIMIT)
    }

    /// Creates a machine with an explicit step budget.
    pub fn with_step_limit(vm: &'a mut Vm, table: &'a DialogTable, step_limit: usize) -> Self {
        Self {
            vm,
            table,
            phase: DialogPhase::NotStarted,
            active_state: None,
            history: Vec::new(),
            steps: 0,
            step_limit,
        }
    }

    /// Changes the remaining step budget cap (checked before each
    /// condition or consequence block).
    pub fn set_step_limit(&mut self, step_limit: usize) {
        self.step_limit = step_limit;
    }

    pub fn phase(&self) -> &DialogPhase {
        &self.phase
    }

    /// The active dialog state: the state being resolved/waited in, the
    /// ending state `close_window` after it was reached, or the failed state.
    /// `None` before a conversation starts.
    pub fn active_state(&self) -> Option<&str> {
        self.active_state.as_deref()
    }

    /// The selected NPC line while in [`DialogPhase::NpcLine`].
    pub fn active_line(&self) -> Option<&DialogLine> {
        match &self.phase {
            DialogPhase::NpcLine { line_id, .. } => self.table.line(line_id),
            _ => None,
        }
    }

    /// The offered player options while in [`DialogPhase::Choosing`], empty
    /// otherwise.
    pub fn options(&self) -> &[DialogOption] {
        match &self.phase {
            DialogPhase::Choosing { options, .. } => options.as_slice(),
            _ => &[],
        }
    }

    /// Lines whose consequence has run so far, in conversation order.
    pub fn history(&self) -> &[DialogUtterance] {
        &self.history
    }

    pub fn steps(&self) -> usize {
        self.steps
    }

    pub fn step_limit(&self) -> usize {
        self.step_limit
    }

    pub fn is_ended(&self) -> bool {
        self.phase.is_ended()
    }

    /// Formats `template` through the VM's current integer/text registers
    /// (the kit's text-hole expansion, e.g. `{s9}` after a condition block
    /// stored a string). For preview display; the machine itself never
    /// expands line text.
    pub fn format_text(&self, template: &str) -> String {
        crate::str_fmt::format_string(template, &self.vm.regs, &self.vm.strings)
    }

    fn bump_step(&mut self) -> Result<(), DialogError> {
        if self.steps >= self.step_limit {
            return Err(DialogError::StepLimitExceeded(self.step_limit));
        }
        self.steps += 1;
        Ok(())
    }

    fn run_condition(&mut self, ops: &[Op]) -> Result<bool, DialogError> {
        self.bump_step()?;
        self.vm.run_ops(ops).map_err(DialogError::Vm)
    }

    fn run_consequence(&mut self, ops: &[Op]) -> Result<(), DialogError> {
        self.bump_step()?;
        // A top-level false inside a consequence block simply stops the block
        // (kit semantics); it does not fail the dialog line.
        self.vm.run_ops(ops).map_err(DialogError::Vm)?;
        Ok(())
    }

    fn mark_failed(&mut self, state: &str) {
        self.active_state = Some(state.to_owned());
        self.phase = DialogPhase::Ended(DialogEnd::Failed { state: state.to_owned() });
    }

    /// Resolves an existing state: scans its lines in order, running each
    /// condition block. The first matching NPC line wins immediately; player
    /// lines that match are collected as options. No line matched leaves the
    /// state in `Ended(NoMatchingLine)`.
    fn resolve_state(&mut self, state: &str) -> Result<(), DialogError> {
        let table = self.table;
        let Some(indices) = table.by_state.get(state) else {
            return Err(DialogError::UnknownState(state.to_owned()));
        };
        let indices = indices.clone();
        let mut options: Vec<DialogOption> = Vec::new();
        for index in indices {
            let line = &table.lines[index];
            let holds = match self.run_condition(&line.condition) {
                Ok(holds) => holds,
                Err(error) => {
                    self.mark_failed(state);
                    return Err(error);
                }
            };
            if !holds {
                continue;
            }
            if line.player {
                options.push(DialogOption {
                    line_id: line.id.clone(),
                    text: line.text.clone(),
                    to: line.to.clone(),
                    origin: line.origin.clone(),
                    kind: line.kind,
                });
            } else {
                // Guess: the scan stops at the first matching NPC line; the
                // condition blocks of later lines in this state do not run.
                self.active_state = Some(state.to_owned());
                self.phase = DialogPhase::NpcLine {
                    line_id: line.id.clone(),
                    state: state.to_owned(),
                };
                return Ok(());
            }
        }
        self.active_state = Some(state.to_owned());
        if options.is_empty() {
            self.phase = DialogPhase::Ended(DialogEnd::NoMatchingLine { state: state.to_owned() });
        } else {
            self.phase = DialogPhase::Choosing { state: state.to_owned(), options };
        }
        Ok(())
    }

    fn push_history(&mut self, line: &DialogLine) {
        self.history.push(DialogUtterance {
            line_id: line.id.clone(),
            player: line.player,
            from: line.from.clone(),
            to: line.to.clone(),
            text: line.text.clone(),
            origin: line.origin.clone(),
            kind: line.kind,
        });
    }

    /// Starts the conversation in `state` (`DEFAULT_INITIAL_STATE` is the
    /// kit's initial state). Refuses when the machine already left
    /// `NotStarted` or the table has no lines for `state`.
    pub fn start(&mut self, state: &str) -> Result<&DialogPhase, DialogError> {
        if !matches!(self.phase, DialogPhase::NotStarted) {
            return Err(DialogError::WrongPhase { action: "start", phase: self.phase.name() });
        }
        if !self.table.has_state(state) {
            return Err(DialogError::UnknownState(state.to_owned()));
        }
        self.resolve_state(state)?;
        Ok(&self.phase)
    }

    /// Continues from the selected NPC line: validates its ending state, runs
    /// its consequence, records it in the history and resolves the ending
    /// state (or ends with `CloseWindow`).
    pub fn advance(&mut self) -> Result<&DialogPhase, DialogError> {
        let (line_id, state) = match &self.phase {
            DialogPhase::NpcLine { line_id, state } => (line_id.clone(), state.clone()),
            other => {
                return Err(DialogError::WrongPhase { action: "advance", phase: other.name() });
            }
        };
        let table = self.table;
        let Some(line) = table.line(&line_id) else {
            self.mark_failed(&state);
            return Err(DialogError::UnknownLine(line_id));
        };
        if line.to != CLOSE_WINDOW && !table.has_state(&line.to) {
            return Err(DialogError::UnknownState(line.to.clone()));
        }
        if let Err(error) = self.run_consequence(&line.consequence) {
            self.mark_failed(&state);
            return Err(error);
        }
        self.push_history(line);
        let to = line.to.clone();
        if to == CLOSE_WINDOW {
            self.active_state = Some(to);
            self.phase = DialogPhase::Ended(DialogEnd::CloseWindow);
            return Ok(&self.phase);
        }
        self.resolve_state(&to)?;
        Ok(&self.phase)
    }

    /// Picks the offered player option `line_id`: validates that it is one of
    /// the current options (unknown line → `UnknownLine`, line in the table
    /// but not offered → `NotAnOption`, both leave the phase unchanged) and
    /// its ending state exists, then runs its consequence, records it in the
    /// history and resolves the ending state (or ends with `CloseWindow`).
    pub fn select(&mut self, line_id: &str) -> Result<&DialogPhase, DialogError> {
        let state = match &self.phase {
            DialogPhase::Choosing { state, options } => {
                if !options.iter().any(|option| option.line_id == line_id) {
                    let table = self.table;
                    if table.line(line_id).is_none() {
                        return Err(DialogError::UnknownLine(line_id.to_owned()));
                    }
                    return Err(DialogError::NotAnOption(line_id.to_owned()));
                }
                state.clone()
            }
            other => {
                return Err(DialogError::WrongPhase { action: "select", phase: other.name() });
            }
        };
        let table = self.table;
        let Some(line) = table.line(line_id) else {
            return Err(DialogError::UnknownLine(line_id.to_owned()));
        };
        if line.to != CLOSE_WINDOW && !table.has_state(&line.to) {
            return Err(DialogError::UnknownState(line.to.clone()));
        }
        if let Err(error) = self.run_consequence(&line.consequence) {
            self.mark_failed(&state);
            return Err(error);
        }
        self.push_history(line);
        let to = line.to.clone();
        if to == CLOSE_WINDOW {
            self.active_state = Some(to);
            self.phase = DialogPhase::Ended(DialogEnd::CloseWindow);
            return Ok(&self.phase);
        }
        self.resolve_state(&to)?;
        Ok(&self.phase)
    }

    /// Advances NPC lines until a player choice or an ending is reached
    /// (does nothing in any other phase). A cycle of NPC-only lines stops at
    /// the step limit with [`DialogError::StepLimitExceeded`].
    pub fn run_until_input(&mut self) -> Result<&DialogPhase, DialogError> {
        loop {
            match &self.phase {
                DialogPhase::NpcLine { .. } => {
                    self.advance()?;
                }
                _ => return Ok(&self.phase),
            }
        }
    }

    /// [`DialogMachine::start`] followed by [`DialogMachine::run_until_input`].
    pub fn start_and_run(&mut self, state: &str) -> Result<&DialogPhase, DialogError> {
        self.start(state)?;
        self.run_until_input()
    }
}
