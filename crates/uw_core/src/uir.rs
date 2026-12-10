//! UIR (B0.6, M0 recorder-only): a pure-data trace of the structure lowering already
//! walks — text/position virtual registers, nested blocks, `if`/`for`/`while` bodies,
//! calls and the plain Native operations in between (`Leaf`).
//!
//! Recording never changes emission: [`Recorder`] only observes hooks in `lower`
//! (`block`, `bind_text`, text/position local reads, `call_script` at the emit
//! chokepoint) and Ctx's op stream. The recorded tree is not exposed in `Lowered`
//! yet and no allocator reads it (that is `regalloc.rs`, a later B0.6 step, wired
//! by the integrator together with the `fn` boundaries in `lower/items.rs`).
//!
//! `OpRange` indices are per-function *emission* indices (the order `Ctx::push`
//! appended operations, including speculative blocks that are later dropped or
//! spliced), not indices into a finished script's operation vector.
//!
//! Mint invariant (B0.6 M2, K1): a *mint* is one successful `str_reg`/`pos_reg`
//! pool allocation in `lower/expr.rs`, reported to [`Recorder::note_mint`]. Not
//! every mint becomes a recorded [`UirStmt::Def`]: ephemeral getter/vector/
//! troop-name temps and call-arg staging are consumed in place. A non-synthetic
//! def (a `bind_text` def or a statement position-let def) whose native register
//! was minted earlier in the same function *is* that mint becoming a named
//! local, so the def consumes one pending mint token for its `(kind, native)`
//! and is counted once, as a def — never as def + mint. Tokens never consumed
//! are the function's `extra_mints`; see [`Recorder::note_mint`]. Recording a
//! mint never alters emission.
//!
//! Exact mint liveness (W8-2, W7-1 K1 spec): every mint also writes a
//! [`UirStmt::Mint`] into the body at the mint point, carrying a fresh
//! ephemeral [`VReg`] (same per-function counter as defs, so ids never
//! collide, but not a `regs` entry and not in the by-native map:
//! named-local lookups stay def-only), the [`RegKind`], and the chosen
//! Native register. [`Recorder::record_mint_dead`] ends one mint's liveness
//! by recording a [`UirStmt::Use`] for its vreg at the death point; the
//! pin-truncate hook that will call it lives in `lower/expr.rs` (another
//! lane this wave), so today no death is recorded from real lowering and a
//! mint's interval is unbounded in the trace. Death never touches the
//! mint counts: `extra_mints` stays the lifetime tally above.

use std::collections::BTreeMap;

/// A virtual text/position register of one function, numbered from 0 in def order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct VReg(pub u32);

impl VReg {
    pub fn index(self) -> u32 {
        self.0
    }
}

/// What a [`VReg`] holds. Numbers stay on the old `:_uwN` locals in this tier (B0.6
/// kademe kararı): only text and position values get virtual registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RegKind {
    Text,
    Pos,
}

impl RegKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RegKind::Text => "text",
            RegKind::Pos => "pos",
        }
    }
}

/// Per-function mint tallies by [`RegKind`]: `total` counts every
/// [`Recorder::note_mint`] call; `extra` counts the mints no bind def consumed
/// (see the module-level mint invariant). Needs are `defs + extra`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MintCounts {
    pub text: u32,
    pub pos: u32,
}

impl MintCounts {
    pub fn get(self, kind: RegKind) -> u32 {
        match kind {
            RegKind::Text => self.text,
            RegKind::Pos => self.pos,
        }
    }

    fn add(&mut self, kind: RegKind, n: u32) {
        match kind {
            RegKind::Text => self.text = self.text.saturating_add(n),
            RegKind::Pos => self.pos = self.pos.saturating_add(n),
        }
    }
}

/// One virtual register: where it was defined and the Native register it was bound to
/// at recording time (`s37`, `pos3`, …). Later phases may rebind it; this is the
/// record of the definition lowering made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VRegInfo {
    pub reg: VReg,
    pub kind: RegKind,
    /// The source local's name (`t` in `let t = "…"`), empty when unknown.
    pub name: String,
    /// The Native register the value was bound to (`s37` / `pos3`).
    pub native: String,
    /// UW source line of the definition, 0 when unknown.
    pub line: u32,
    /// True when a use was recorded for a register whose definition lowering never
    /// showed the recorder (a synthetic def was created so the use has a target).
    pub synthetic: bool,
}

/// A run of emitted operations `[start, start + len)` in one function's emission
/// order (see the module note on indices).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpRange {
    pub start: u32,
    pub len: u32,
}

impl OpRange {
    pub fn new(start: u32, len: u32) -> OpRange {
        OpRange { start, len }
    }

    /// One past the last index.
    pub fn end(self) -> u32 {
        self.start.saturating_add(self.len)
    }

    pub fn is_empty(self) -> bool {
        self.len == 0
    }

    pub fn contains(self, index: u32) -> bool {
        index >= self.start && index < self.end()
    }
}

/// A structured block of UIR statements.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UirBlock {
    pub stmts: Vec<UirStmt>,
}

impl UirBlock {
    pub fn new() -> UirBlock {
        UirBlock { stmts: Vec::new() }
    }

    pub fn from_stmts(stmts: Vec<UirStmt>) -> UirBlock {
        UirBlock { stmts }
    }

    pub fn len(&self) -> usize {
        self.stmts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.stmts.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, UirStmt> {
        self.stmts.iter()
    }
}

/// One recorded statement, in the order lowering produced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UirStmt {
    /// A nested block (`Ctx::block`).
    Block(UirBlock),
    /// An `if` (condition operations precede it in the parent, as a `Leaf`/calls).
    If { line: u32, then: UirBlock, otherwise: Option<UirBlock> },
    /// A loop body (`for`/`while`, recorded at `loop_body`).
    Loop { line: u32, body: UirBlock },
    /// A `call_script`: `ops` is the single operation it anticipated at the emit
    /// chokepoint (the holder `assign` of the rare Int/Reg callee lands just after).
    Call { callee: String, line: u32, ops: OpRange },
    /// A virtual register is defined (bound) here.
    Def { reg: VReg },
    /// A fresh pool mint: an ephemeral `str_reg`/`pos_reg` allocation of
    /// `native` for a `kind` value, at this point of the body. `vreg` is a
    /// fresh ephemeral id (never a named-local def); its death — a
    /// [`UirStmt::Use`] of the same vreg via `Recorder::record_mint_dead` —
    /// is this value's last use. No recorded death means the value's
    /// liveness is unknown (to the end of the function, conservatively).
    Mint { vreg: VReg, kind: RegKind, native: String },
    /// A virtual register is read here.
    Use { reg: VReg },
    /// A `return` statement (recorded at the head of the arm, before its value's
    /// own ops are lowered).
    Return { line: u32 },
    /// A run of plain Native operations with no structure recorded inside it.
    Leaf(OpRange),
}

/// One function (or, until the integrator wires `fn` boundaries, the anonymous
/// function the recorder lazily opens) and everything recorded inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UirFn {
    pub name: String,
    /// UW source line of the `fn`, 0 when unknown.
    pub line: u32,
    pub regs: Vec<VRegInfo>,
    pub body: UirBlock,
    /// Every mint reported in this function, by kind (diagnostics).
    pub total_mints: MintCounts,
    /// Mints no bind def consumed, by kind (finalized by [`Recorder::end_fn`];
    /// during recording use the recorder's `extra_mint_count`). A function's
    /// register needs are its counted defs plus `extra_mints`.
    pub extra_mints: MintCounts,
}

impl UirFn {
    pub fn new(name: impl Into<String>, line: u32) -> UirFn {
        UirFn {
            name: name.into(),
            line,
            regs: Vec::new(),
            body: UirBlock::new(),
            total_mints: MintCounts::default(),
            extra_mints: MintCounts::default(),
        }
    }

    pub fn total_mint_count(&self, kind: RegKind) -> u32 {
        self.total_mints.get(kind)
    }

    pub fn extra_mint_count(&self, kind: RegKind) -> u32 {
        self.extra_mints.get(kind)
    }

    pub fn reg(&self, reg: VReg) -> Option<&VRegInfo> {
        self.regs.iter().find(|info| info.reg == reg)
    }

    /// The live definition a recorded use of `native` would refer to (latest def).
    pub fn latest(&self, kind: RegKind, native: &str) -> Option<VReg> {
        self.regs.iter().rev().find(|info| info.kind == kind && info.native == native).map(|info| info.reg)
    }
}

/// An open recording frame. The bottom frame is always the function's root block.
enum Frame {
    Block(Vec<UirStmt>),
    If { line: u32, then: Vec<UirStmt>, otherwise: Vec<UirStmt>, in_else: bool },
    Loop { line: u32, body: Vec<UirStmt> },
}

impl Frame {
    fn current(&mut self) -> &mut Vec<UirStmt> {
        match self {
            Frame::Block(stmts) => stmts,
            Frame::If { then, otherwise, in_else, .. } => {
                if *in_else {
                    otherwise
                } else {
                    then
                }
            }
            Frame::Loop { body, .. } => body,
        }
    }

    fn into_stmt(self) -> UirStmt {
        match self {
            Frame::Block(stmts) => UirStmt::Block(UirBlock { stmts }),
            Frame::If { line, then, otherwise, in_else } => UirStmt::If {
                line,
                then: UirBlock { stmts: then },
                otherwise: in_else.then_some(UirBlock { stmts: otherwise }),
            },
            Frame::Loop { line, body } => UirStmt::Loop { line, body: UirBlock { stmts: body } },
        }
    }
}

/// The M0 builder/recorder. Hooks call the `begin_*`/`end_*`/`def_*`/`record_*`
/// methods; plain operations are counted with [`Recorder::note_op`] (one call per
/// operation `Ctx::push` appends) and flushed as [`UirStmt::Leaf`] runs in front of
/// the next structured statement. Nothing here can fail or panic on unbalanced
/// hooks: a mismatched close converts whatever frame is open.
#[derive(Default)]
pub struct Recorder {
    fns: Vec<UirFn>,
    cur: Option<UirFn>,
    frames: Vec<Frame>,
    by_native: BTreeMap<(RegKind, String), VReg>,
    next_reg: u32,
    ops: u32,
    leaf_start: Option<u32>,
    /// The next counted operation is the `call_script` [`Recorder::record_call`]
    /// already accounted for (it is recorded at the emit chokepoint, before the
    /// operation is pushed).
    skip_next_op: bool,
    /// Unconsumed mints of the current function, as a multiset per
    /// `(kind, native)`: pool names rotate and recur within one function, so a
    /// second mint of the same native while the first is still pending is a
    /// second token, and one bind def consumes exactly one token.
    pending_mints: BTreeMap<(RegKind, String), u32>,
    /// Live mint vregs per `(kind, native)`, in mint order: mints no bind
    /// def has consumed and [`Recorder::record_mint_dead`] has not ended.
    /// Death removes from here only — `pending_mints` (the lifetime
    /// `extra_mints` tally) is untouched by death.
    mint_regs: BTreeMap<(RegKind, String), Vec<VReg>>,
    minted: MintCounts,
}

impl Recorder {
    pub fn new() -> Recorder {
        Recorder::default()
    }

    /// Completed functions, in the order `fn` boundaries closed them.
    pub fn fns(&self) -> &[UirFn] {
        &self.fns
    }

    /// The function currently being recorded, if one was opened (lazily or not).
    pub fn current_fn(&self) -> Option<&UirFn> {
        self.cur.as_ref()
    }

    /// Operations counted in the current function so far.
    pub fn ops_emitted(&self) -> u32 {
        self.ops
    }

    fn reset_mints(&mut self) {
        self.pending_mints.clear();
        self.mint_regs.clear();
        self.minted = MintCounts::default();
    }

    /// Mints reported so far in the current function, by kind.
    pub fn total_mint_count(&self, kind: RegKind) -> u32 {
        self.minted.get(kind)
    }

    /// Mints no bind def has consumed yet in the current function, by kind.
    pub fn extra_mint_count(&self, kind: RegKind) -> u32 {
        self.pending_mints.iter().filter(|((k, _), _)| *k == kind).map(|(_, n)| *n).sum()
    }

    /// Reports one fresh pool allocation: the register `native` was just minted
    /// for a value of `kind` (`str_reg`/`pos_reg` in `lower/expr.rs` are the
    /// only mint sites; every caller of theirs is covered centrally there).
    /// Writes a [`UirStmt::Mint`] into the current body at this point and
    /// returns its fresh ephemeral vreg (for [`Recorder::record_mint_dead`]);
    /// emission is unchanged.
    ///
    /// Dedup against binds: a following non-synthetic def of the same
    /// `(kind, native)` consumes one pending token (that def is this mint
    /// becoming a named local, counted once as a def). Synthetic defs from
    /// [`Recorder::record_use`] never consume. Tokens left at `end_fn` become
    /// the function's `extra_mints`; needs are `defs + extra_mints`.
    pub fn note_mint(&mut self, kind: RegKind, native: &str) -> VReg {
        self.ensure_cur();
        self.minted.add(kind, 1);
        let count = self.pending_mints.entry((kind, native.to_owned())).or_insert(0);
        *count = count.saturating_add(1);
        let vreg = VReg(self.next_reg);
        self.next_reg = self.next_reg.saturating_add(1);
        self.mint_regs.entry((kind, native.to_owned())).or_default().push(vreg);
        self.push_stmt(UirStmt::Mint { vreg, kind, native: native.to_owned() });
        vreg
    }

    /// The still-live mint of `native` minted most recently (not yet bound
    /// by a def and not yet ended by [`Recorder::record_mint_dead`]), if any:
    /// the vreg a pin-release site ends when it holds only the Native name.
    pub fn latest_mint(&self, kind: RegKind, native: &str) -> Option<VReg> {
        self.mint_regs.get(&(kind, native.to_owned())).and_then(|stack| stack.last().copied())
    }

    /// Ends the liveness of the ephemeral mint `vreg` here: records a
    /// [`UirStmt::Use`] of it at this point (its last use). A no-op when
    /// `vreg` is not a live mint — unknown, already dead, or already bound
    /// by a def (whose own uses then track the value). Never changes the
    /// mint counts.
    pub fn record_mint_dead(&mut self, vreg: VReg) {
        let mut found = false;
        for stack in self.mint_regs.values_mut() {
            if let Some(at) = stack.iter().position(|&reg| reg == vreg) {
                stack.remove(at);
                found = true;
                break;
            }
        }
        self.mint_regs.retain(|_, stack| !stack.is_empty());
        if found {
            self.push_stmt(UirStmt::Use { reg: vreg });
        }
    }

    fn consume_mint(&mut self, kind: RegKind, native: &str) {
        let key = (kind, native.to_owned());
        match self.pending_mints.get(&key).copied() {
            Some(0) | None => {}
            Some(1) => {
                self.pending_mints.remove(&key);
            }
            Some(count) => {
                self.pending_mints.insert(key.clone(), count - 1);
            }
        }
        // The bound mint lives on as the def, so it leaves the live-mint
        // stack (a later `record_mint_dead` for it is a no-op). The stack
        // top is the most recent mint of this register — the one this bind
        // just allocated. A mint already ended by death is simply absent.
        if let Some(stack) = self.mint_regs.get_mut(&key) {
            stack.pop();
            if stack.is_empty() {
                self.mint_regs.remove(&key);
            }
        }
    }

    fn ensure_cur(&mut self) {
        if self.cur.is_none() {
            self.cur = Some(UirFn::new("", 0));
            self.next_reg = 0;
            self.by_native.clear();
            self.reset_mints();
        }
        if self.frames.is_empty() {
            self.frames.push(Frame::Block(Vec::new()));
        }
    }

    /// Opens a function; a still-open one is closed first.
    pub fn begin_fn(&mut self, name: impl Into<String>, line: u32) {
        if self.cur.is_some() {
            self.end_fn();
        }
        self.cur = Some(UirFn::new(name, line));
        self.next_reg = 0;
        self.by_native.clear();
        self.reset_mints();
        self.ops = 0;
        self.leaf_start = None;
        self.skip_next_op = false;
        self.frames.clear();
        self.frames.push(Frame::Block(Vec::new()));
    }

    /// Closes the current function (any open frames fold into its body) and
    /// returns it; `None` when no function was opened.
    pub fn end_fn(&mut self) -> Option<UirFn> {
        let mut fun = self.cur.take()?;
        self.flush_leaf();
        while self.frames.len() > 1 {
            let frame = self.frames.pop().expect("len > 1");
            let stmt = frame.into_stmt();
            self.raw_append(stmt);
        }
        let root = self.frames.pop();
        fun.body = match root {
            Some(Frame::Block(stmts)) => UirBlock { stmts },
            Some(frame) => UirBlock { stmts: vec![frame.into_stmt()] },
            None => UirBlock::new(),
        };
        fun.total_mints = self.minted;
        let mut extra = MintCounts::default();
        for ((kind, _), count) in &self.pending_mints {
            extra.add(*kind, *count);
        }
        fun.extra_mints = extra;
        self.fns.push(fun);
        self.reset_mints();
        self.next_reg = 0;
        self.by_native.clear();
        self.ops = 0;
        self.leaf_start = None;
        self.skip_next_op = false;
        self.fns.last().cloned()
    }

    fn raw_append(&mut self, stmt: UirStmt) {
        self.ensure_cur();
        // `ensure_cur` only fills an empty stack, so a last frame exists here.
        let frame = self.frames.last_mut().expect("root frame");
        frame.current().push(stmt);
    }

    /// Appends a statement, flushing any pending plain operations as a `Leaf` first.
    pub fn push_stmt(&mut self, stmt: UirStmt) {
        self.ensure_cur();
        self.flush_leaf();
        self.raw_append(stmt);
    }

    fn flush_leaf(&mut self) {
        if let Some(start) = self.leaf_start.take() {
            if self.ops > start {
                let range = OpRange { start, len: self.ops - start };
                self.raw_append(UirStmt::Leaf(range));
            }
        }
    }

    /// Counts one emitted operation. Called by `Ctx::push`; `Leaf` runs are made
    /// of these counts.
    pub fn note_op(&mut self) {
        if self.skip_next_op {
            self.skip_next_op = false;
            return;
        }
        if self.leaf_start.is_none() {
            self.leaf_start = Some(self.ops);
        }
        self.ops = self.ops.saturating_add(1);
    }

    pub fn note_ops(&mut self, n: u32) {
        for _ in 0..n {
            self.note_op();
        }
    }

    /// An explicit leaf (builder use); pending counted operations flush first, in
    /// their own `Leaf`, unless `range` is that same run.
    pub fn record_leaf(&mut self, range: OpRange) {
        self.push_stmt(UirStmt::Leaf(range));
    }

    /// Opens a nested block; pending plain operations stay with the parent.
    pub fn begin_block(&mut self) {
        self.ensure_cur();
        self.flush_leaf();
        self.frames.push(Frame::Block(Vec::new()));
    }

    /// Closes the innermost block and appends it to its parent. Returns the block
    /// (for a mismatched `If`/`Loop` frame, a block holding that one statement).
    pub fn end_block(&mut self) -> UirBlock {
        self.ensure_cur();
        self.flush_leaf();
        match self.frames.pop() {
            Some(Frame::Block(stmts)) => {
                let block = UirBlock { stmts };
                self.raw_append(UirStmt::Block(block.clone()));
                block
            }
            Some(frame) => {
                let stmt = frame.into_stmt();
                let block = UirBlock { stmts: vec![stmt.clone()] };
                self.raw_append(stmt);
                block
            }
            None => UirBlock::new(),
        }
    }

    /// Opens an `if` frame at `line`.
    pub fn begin_if(&mut self, line: u32) {
        self.ensure_cur();
        self.flush_leaf();
        self.frames.push(Frame::If { line, then: Vec::new(), otherwise: Vec::new(), in_else: false });
    }

    /// Switches the innermost `if` frame to its `else` arm (no-op otherwise).
    pub fn begin_else(&mut self) {
        self.ensure_cur();
        self.flush_leaf();
        if let Some(Frame::If { in_else, .. }) = self.frames.last_mut() {
            *in_else = true;
        }
    }

    /// Closes the innermost frame as an `If` statement.
    pub fn end_if(&mut self) {
        self.ensure_cur();
        self.flush_leaf();
        match self.frames.pop() {
            Some(frame) => {
                let stmt = frame.into_stmt();
                self.raw_append(stmt);
            }
            None => {}
        }
    }

    /// Opens a loop frame at `line`.
    pub fn begin_loop(&mut self, line: u32) {
        self.ensure_cur();
        self.flush_leaf();
        self.frames.push(Frame::Loop { line, body: Vec::new() });
    }

    /// Closes the innermost frame as a `Loop` statement.
    pub fn end_loop(&mut self) {
        self.end_if();
    }

    fn def_inner(&mut self, kind: RegKind, name: &str, native: &str, line: u32, synthetic: bool) -> VReg {
        self.ensure_cur();
        // Mint dedup (see `note_mint`): a real bind of a minted register is
        // that mint's allocation counted as a def; a synthetic use placeholder
        // (`record_use` fallback) is no allocation and consumes nothing.
        if !synthetic {
            self.consume_mint(kind, native);
        }
        let reg = VReg(self.next_reg);
        self.next_reg = self.next_reg.saturating_add(1);
        let info = VRegInfo { reg, kind, name: name.to_owned(), native: native.to_owned(), line, synthetic };
        self.cur.as_mut().expect("ensure_cur").regs.push(info);
        self.by_native.insert((kind, native.to_owned()), reg);
        self.push_stmt(UirStmt::Def { reg });
        reg
    }

    /// Records the definition of a virtual register bound to `native` now.
    pub fn def(&mut self, kind: RegKind, name: &str, native: &str, line: u32) -> VReg {
        self.def_inner(kind, name, native, line, false)
    }

    pub fn def_text(&mut self, name: &str, native: &str, line: u32) -> VReg {
        self.def(RegKind::Text, name, native, line)
    }

    pub fn def_pos(&mut self, name: &str, native: &str, line: u32) -> VReg {
        self.def(RegKind::Pos, name, native, line)
    }

    /// Records a read of the register currently bound to `native`. When lowering
    /// never showed a definition (a position local declared outside the recorded
    /// hooks), a synthetic def is recorded first so the use has a target; the
    /// returned register is the one read.
    pub fn record_use(&mut self, kind: RegKind, native: &str, name: &str, line: u32) -> VReg {
        self.ensure_cur();
        match self.by_native.get(&(kind, native.to_owned())).copied() {
            Some(reg) => {
                self.push_stmt(UirStmt::Use { reg });
                reg
            }
            None => {
                let reg = self.def_inner(kind, name, native, line, true);
                self.push_stmt(UirStmt::Use { reg });
                reg
            }
        }
    }

    /// Records a read of an already-known register.
    pub fn record_use_reg(&mut self, reg: VReg) {
        self.push_stmt(UirStmt::Use { reg });
    }

    /// Records a `call_script` at the emit chokepoint: the operation is counted
    /// here (its push follows) and marked so [`Recorder::note_op`] does not count
    /// it a second time into a `Leaf`.
    pub fn record_call(&mut self, callee: &str, line: u32) {
        let ops = OpRange { start: self.ops, len: 1 };
        self.push_stmt(UirStmt::Call { callee: callee.to_owned(), line, ops });
        self.ops = self.ops.saturating_add(1);
        self.skip_next_op = true;
    }

    pub fn record_return(&mut self, line: u32) {
        self.push_stmt(UirStmt::Return { line });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(block: &UirBlock) -> Vec<&'static str> {
        block
            .stmts
            .iter()
            .map(|stmt| match stmt {
                UirStmt::Block(_) => "Block",
                UirStmt::If { .. } => "If",
                UirStmt::Loop { .. } => "Loop",
                UirStmt::Call { .. } => "Call",
                UirStmt::Def { .. } => "Def",
                UirStmt::Mint { .. } => "Mint",
                UirStmt::Use { .. } => "Use",
                UirStmt::Return { .. } => "Return",
                UirStmt::Leaf(_) => "Leaf",
            })
            .collect()
    }

    #[test]
    fn builder_records_def_use_call_in_order() {
        let mut rec = Recorder::new();
        rec.begin_fn("f", 1);
        let text = rec.def_text("t", "s37", 2);
        rec.note_ops(2);
        let used = rec.record_use(RegKind::Text, "s37", "t", 3);
        rec.record_call("script_uw_g_h", 4);
        rec.note_op(); // the call's own push: already accounted for by record_call
        rec.note_op(); // one plain operation after the call
        rec.record_return(5);

        let fun = rec.end_fn().expect("open fn");
        assert_eq!(used, text);
        assert_eq!(kinds(&fun.body), vec!["Def", "Leaf", "Use", "Call", "Leaf", "Return"]);
        let info = fun.reg(text).expect("reg info");
        assert_eq!((info.kind, info.name.as_str(), info.native.as_str(), info.line), (RegKind::Text, "t", "s37", 2));
        assert!(!info.synthetic);
        match &fun.body.stmts[1] {
            UirStmt::Leaf(range) => assert_eq!(*range, OpRange::new(0, 2)),
            other => panic!("expected the two plain ops as a leaf, got {other:?}"),
        }
        match &fun.body.stmts[3] {
            UirStmt::Call { callee, line, ops } => {
                assert_eq!(callee, "script_uw_g_h");
                assert_eq!(*line, 4);
                assert_eq!(*ops, OpRange::new(2, 1));
            }
            other => panic!("expected call, got {other:?}"),
        }
        match &fun.body.stmts[4] {
            UirStmt::Leaf(range) => assert_eq!(*range, OpRange::new(3, 1)),
            other => panic!("expected trailing leaf, got {other:?}"),
        }
        assert_eq!(rec.fns().len(), 1);
    }

    #[test]
    fn leaf_wraps_op_range() {
        let mut rec = Recorder::new();
        rec.begin_fn("g", 10);
        rec.note_ops(3);
        rec.record_return(12);
        let fun = rec.end_fn().expect("open fn");
        match &fun.body.stmts[..] {
            [UirStmt::Leaf(range), UirStmt::Return { line: 12 }]
                if *range == OpRange::new(0, 3) && range.end() == 3 && range.contains(2) && !range.contains(3) =>
            {
            }
            other => panic!("expected Leaf(0..3) then Return, got {other:?}"),
        }
    }

    #[test]
    fn nested_block_if_and_loop_record_structurally() {
        let mut rec = Recorder::new();
        rec.begin_fn("h", 1);
        rec.begin_block();
        let pos = rec.def_pos("p", "pos3", 2);
        rec.begin_if(3);
        rec.record_use(RegKind::Pos, "pos3", "p", 3);
        rec.begin_else();
        rec.def_text("u", "s36", 4);
        rec.end_if();
        rec.begin_loop(5);
        rec.record_use_reg(pos);
        rec.end_loop();
        rec.end_block();
        let fun = rec.end_fn().expect("open fn");

        assert_eq!(kinds(&fun.body), vec!["Block"]);
        let UirStmt::Block(inner) = &fun.body.stmts[0] else { panic!("root block") };
        assert_eq!(kinds(inner), vec!["Def", "If", "Loop"]);
        let UirStmt::If { line, then, otherwise } = &inner.stmts[1] else { panic!("if stmt") };
        assert_eq!(*line, 3);
        assert_eq!(kinds(then), vec!["Use"]);
        let otherwise = otherwise.as_ref().expect("else arm");
        assert_eq!(kinds(otherwise), vec!["Def"]);
        let UirStmt::Loop { line, body } = &inner.stmts[2] else { panic!("loop stmt") };
        assert_eq!(*line, 5);
        assert_eq!(kinds(body), vec!["Use"]);
        assert_eq!(fun.latest(RegKind::Pos, "pos3"), Some(pos));
    }

    #[test]
    fn use_without_seen_def_is_synthetic_and_fn_numbering_resets() {
        let mut rec = Recorder::new();
        rec.begin_fn("a", 1);
        let reg = rec.record_use(RegKind::Pos, "pos9", "q", 2);
        assert_eq!(reg, VReg(0));
        assert!(rec.current_fn().expect("fn").reg(reg).expect("info").synthetic);
        rec.end_fn();

        rec.begin_fn("b", 5);
        let again = rec.def_text("t", "s30", 6);
        assert_eq!(again, VReg(0), "vreg numbering is per function");
        let fun = rec.end_fn().expect("second fn");
        assert_eq!(fun.name, "b");
        assert_eq!(kinds(&fun.body), vec!["Def"]);
        assert_eq!(rec.fns().len(), 2);
    }

    #[test]
    fn mint_counts_accumulate_per_fn_and_reset_at_begin_fn() {
        let mut rec = Recorder::new();
        rec.begin_fn("a", 1);
        rec.note_mint(RegKind::Text, "s29");
        rec.note_mint(RegKind::Text, "s29");
        rec.note_mint(RegKind::Pos, "pos53");
        assert_eq!(rec.total_mint_count(RegKind::Text), 2);
        assert_eq!(rec.extra_mint_count(RegKind::Text), 2);
        assert_eq!(rec.extra_mint_count(RegKind::Pos), 1);
        let fun = rec.end_fn().expect("first fn");
        assert_eq!(fun.total_mints, MintCounts { text: 2, pos: 1 });
        assert_eq!(fun.extra_mints, MintCounts { text: 2, pos: 1 });
        assert_eq!(fun.extra_mint_count(RegKind::Text), 2);

        rec.begin_fn("b", 5);
        assert_eq!(rec.total_mint_count(RegKind::Text), 0, "mints reset per function");
        assert_eq!(rec.extra_mint_count(RegKind::Pos), 0, "mints reset per function");
        rec.note_mint(RegKind::Pos, "pos54");
        let fun = rec.end_fn().expect("second fn");
        assert_eq!(fun.extra_mints, MintCounts { text: 0, pos: 1 });
        assert_eq!(rec.fns()[0].extra_mints, MintCounts { text: 2, pos: 1 }, "first fn unchanged");
    }

    #[test]
    fn bind_def_consumes_matching_mint_without_double_counting() {
        let mut rec = Recorder::new();
        rec.begin_fn("f", 1);
        // `let t = "…"`: the fallback `str_reg` mint becomes the `bind_text` def.
        rec.note_mint(RegKind::Text, "s29");
        rec.def_text("t", "s29", 2);
        assert_eq!(rec.total_mint_count(RegKind::Text), 1);
        assert_eq!(rec.extra_mint_count(RegKind::Text), 0, "bind def is the mint, counted once");

        // Pool rotation reuses the name: a second mint of `s29` is a second
        // allocation; binding it consumes the second token, not the first.
        rec.note_mint(RegKind::Text, "s29");
        assert_eq!(rec.extra_mint_count(RegKind::Text), 1);
        rec.def_text("u", "s29", 3);
        assert_eq!(rec.extra_mint_count(RegKind::Text), 0);

        // A def of a register nobody minted (a text channel passed in) finds
        // no token and steals nothing from a pending ephemeral mint.
        rec.note_mint(RegKind::Text, "s28");
        rec.def_text("param", "s37", 4);
        assert_eq!(rec.extra_mint_count(RegKind::Text), 1, "ephemeral s28 mint stays extra");

        // Position mirror: a statement pos-let def consumes its mint.
        rec.note_mint(RegKind::Pos, "pos53");
        rec.def_pos("p", "pos53", 5);
        assert_eq!(rec.extra_mint_count(RegKind::Pos), 0);

        let fun = rec.end_fn().expect("fn");
        // needs = defs + extra: text defs 3 (t, u, param) + extra 1; pos 1 + 0.
        assert_eq!(fun.total_mints, MintCounts { text: 3, pos: 1 });
        assert_eq!(fun.extra_mints, MintCounts { text: 1, pos: 0 });
    }

    #[test]
    fn synthetic_use_def_never_consumes_a_mint() {
        let mut rec = Recorder::new();
        rec.begin_fn("f", 1);
        rec.note_mint(RegKind::Pos, "pos53");
        // A use whose def lowering never showed the recorder creates a
        // synthetic def; it is no bind and must not eat the pending mint.
        rec.record_use(RegKind::Pos, "pos53", "p", 2);
        assert_eq!(rec.extra_mint_count(RegKind::Pos), 1);
        let fun = rec.end_fn().expect("fn");
        assert_eq!(fun.extra_mints, MintCounts { text: 0, pos: 1 });
        assert!(fun.regs.iter().all(|info| info.synthetic));
    }

    #[test]
    fn mint_stmt_carries_fresh_ephemeral_vreg_kind_and_native() {
        let mut rec = Recorder::new();
        rec.begin_fn("f", 1);
        let text_mint = rec.note_mint(RegKind::Text, "s27");
        let pos_mint = rec.note_mint(RegKind::Pos, "pos53");
        assert_eq!((text_mint, pos_mint), (VReg(0), VReg(1)), "fresh ids from the shared per-fn counter");
        assert_eq!(rec.latest_mint(RegKind::Text, "s27"), Some(text_mint));
        // The bind def is a distinct fresh id (never the mint's), and it
        // consumes the text mint: the mint leaves the live stack but its
        // Mint statement stays in the body.
        let def = rec.def_text("t", "s27", 2);
        assert_eq!(def, VReg(2));
        assert_eq!(rec.latest_mint(RegKind::Text, "s27"), None, "bound mint is no longer live");
        assert_eq!(rec.latest_mint(RegKind::Pos, "pos53"), Some(pos_mint));

        // Death ends the pos mint as a Use of its vreg; counts are lifetime
        // tallies and do not move. A bound mint's death and repeats no-op.
        rec.record_mint_dead(pos_mint);
        rec.record_mint_dead(pos_mint);
        rec.record_mint_dead(text_mint);
        rec.record_mint_dead(VReg(999));
        assert_eq!(rec.latest_mint(RegKind::Pos, "pos53"), None);

        let fun = rec.end_fn().expect("fn");
        assert_eq!(kinds(&fun.body), vec!["Mint", "Mint", "Def", "Use"]);
        match &fun.body.stmts[0] {
            UirStmt::Mint { vreg, kind, native } => {
                assert_eq!((*vreg, *kind, native.as_str()), (text_mint, RegKind::Text, "s27"));
            }
            other => panic!("expected Mint, got {other:?}"),
        }
        match &fun.body.stmts[3] {
            UirStmt::Use { reg } => assert_eq!(*reg, pos_mint),
            other => panic!("expected the death Use, got {other:?}"),
        }
        // Mint vregs are ephemeral-only: no named-local info, one def only.
        assert_eq!(fun.reg(text_mint), None);
        assert_eq!(fun.reg(pos_mint), None);
        assert_eq!(fun.regs.len(), 1);
        assert_eq!(fun.total_mints, MintCounts { text: 1, pos: 1 });
        assert_eq!(fun.extra_mints, MintCounts { text: 0, pos: 1 }, "death is not consumption");
    }

    #[test]
    fn mint_and_death_record_inside_nested_blocks() {
        let mut rec = Recorder::new();
        rec.begin_fn("f", 1);
        rec.begin_block();
        let mint = rec.note_mint(RegKind::Text, "s28");
        rec.record_mint_dead(mint);
        rec.end_block();
        let fun = rec.end_fn().expect("fn");
        let UirStmt::Block(inner) = &fun.body.stmts[0] else { panic!("root block") };
        assert_eq!(kinds(inner), vec!["Mint", "Use"]);
    }

    #[test]
    fn unbalanced_closes_do_not_panic() {
        let mut rec = Recorder::new();
        rec.begin_block();
        rec.end_block();
        rec.end_block();
        rec.end_if();
        rec.end_loop();
        let fun = rec.end_fn().expect("lazily opened fn");
        assert_eq!(fun.name, "");
    }
}
