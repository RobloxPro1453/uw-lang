//! B0.6: the static register-window *plan*, consumed by lowering pass 2, which mints
//! text/pos virtual registers from it and turns plan warnings into build errors.
//!
//! From the UIR trace ([`crate::uir`]) and the lowered scripts this builds the call
//! graph (`call_script` arguments, `script_`/`cf_` stripped as in `lower::purity`),
//! finds the recursive sets (strongly connected components: a loop of calls, or a
//! function calling itself), and gives every recorded `fn` a static window: a slice
//! of the measured text/position pools (`kit-meta/registers.toml`, [`Pools`]).
//!
//! Needs are *liveness*, not lifetime counts (B0.6 M2 retry). A value occupies a
//! register only while it is live, so a function's need is the largest number of
//! its counted values live at one program point:
//!
//! - Named locals: each counted def's interval `[def, last use]` is read from the
//!   UIR body (`Def`/`Use`, branches flattened in order, a use before its def — a
//!   loop-carried read — stretched to the end of the function). Sequential locals
//!   that never overlap therefore share the need of one.
//! - Ephemeral mints: the recorder writes a `Mint` statement per mint (W8-2:
//!   fresh vreg, kind, Native register, at the mint point) and counts them
//!   (`extra_mints`). Mint deaths are recorded as a `Use` of the mint's vreg
//!   by the pin-truncate hooks in `lower` (W9-6): the drained pin segment is
//!   ended at the emit that consumed it. SAL-A01 completes the inventory:
//!   `inline_call`'s pinned `pos` argument copies end when the body scope
//!   closes, and an in-place text argument of `emit_user_call` (`src == dst`,
//!   retained away by `move_text_args`) ends at that call's pin drain. Pins
//!   whose values escape their drain stay open on purpose -- property-call
//!   position bindings (`lower/props`), text-run reads and loop variables
//!   (`lower/text_runs`), tuple elements (`lower/tuple`): their consuming
//!   site owns the death, or the ops segment below remains the bound. A mint
//!   a bind def consumed (token
//!   pairing: a later non-synthetic `Def` of the same `(kind, native)` takes
//!   the most recent unmatched mint, mirroring the recorder) is that def,
//!   counted once as a named interval — never as def + mint. Every other
//!   mint with a recorded death gets an exact interval `[mint, death]` in
//!   the same sweep as the named defs; a mint whose death is unknown (no
//!   death recorded, or a same-register reuse inside its span demotes it)
//!   keeps the ops mention-segment bound for its register: a pool register
//!   is live from its first to its last mention in the script (arguments and
//!   `{reg}` interpolations in text). That bound never under-counts a
//!   mentioned value, but it merges sequential reuses of one register, so it
//!   over-counts (safe). A register whose every unconsumed mint has an exact
//!   death (and no synthetic def) drops its segment — the exact intervals
//!   replace it. `text_mints`/`pos_mints` stay the lifetime diagnostic count
//!   and are *not* summed into the need.
//!
//! The call chain is likewise live-across, not whole-window: a callee's window
//! starts at the largest number of ancestor values live across the calls into it
//! (per call site, longest path over the call graph's condensation), so a caller
//! value that is dead at the call — or dead before the callee runs — reserves
//! nothing. At any moment the live registers are ancestors live across the calls
//! plus the callee's own live values plus its channels.
//!
//! Param/return channels are excluded from a window's need: text parameters travel
//! in the pool's tail registers (`lower::text`: the `k`-th parameter in the `k`-th
//! register from the end, a `-> text` answer in the last one). A `pos` parameter is
//! built again from four numbers in a register of the function's own: `pos_param`
//! records that build as a real head def (K2), and a head synthetic `pos` def — a
//! parameter read in a recording made before that hook — still counts as a param
//! need. Channel registers therefore never count towards a slice, and (K4) a
//! function's own slice is checked against the pool prefix left after its own text
//! channels: entry (ancestors live across) + own need must fit that prefix — with
//! the real pool `s27 s28 s29 s36 s37`, a third text parameter travels in `s29`, so
//! such a function's entry + need may use only `s27`/`s28`, while a caller whose
//! texts are all dead at the call contributes an entry of 0 and fits.
//!
//! Validation is report-only in this step: a recursive function keeping a text/pos
//! local gets an E5-shaped warning, and a window (entry + own need) that does not
//! fit its pool prefix gets a pool-full-shaped warning. Nothing here mints a
//! register or rewrites an operation; `lower` surfaces the warnings in `finish`.

use std::collections::{BTreeMap, BTreeSet};

use crate::uir::{RegKind, UirBlock, UirFn, UirStmt, VReg};
use crate::{Arg, Error, Op, ScriptOrigin};

/// The measured register pools a window is sliced from: text (`sN`) and position
/// (`posN`) register numbers, as in `kit-meta/registers.toml` (`uw_pool`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pools {
    pub text: Vec<usize>,
    pub pos: Vec<usize>,
}

impl Pools {
    /// A plan over explicit pools (the synthetic-pool tests use this).
    pub fn new(text: Vec<usize>, pos: Vec<usize>) -> Pools {
        Pools { text, pos }
    }

    /// The committed pools of a build (`registers.toml` via [`crate::lower::RegisterPools`]).
    pub fn builtin(registers: &crate::lower::RegisterPools) -> Pools {
        Pools::new(registers.string.uw_pool.clone(), registers.position.uw_pool.clone())
    }

    /// The `index`-th text register's Native name (`s27`), if the pool has one.
    pub fn text_reg(&self, index: usize) -> Option<String> {
        self.text.get(index).map(|n| format!("s{n}"))
    }

    /// The `index`-th position register's Native name (`pos53`), if the pool has one.
    pub fn pos_reg(&self, index: usize) -> Option<String> {
        self.pos.get(index).map(|n| format!("pos{n}"))
    }

    /// The most text parameters a function may take, mirroring `lower::text`
    /// (`text_param_max` = pool size − 2; two registers always stay free).
    pub fn text_param_max(&self) -> usize {
        self.text.len().saturating_sub(2)
    }

    /// The text param/return channel registers (Native names): the pool's tail,
    /// mirroring `lower::text` (the `k`-th text parameter in the `k`-th register
    /// from the end). A `-> text` answer uses the first of these, so the return
    /// channel is inside this set. This is the *maximum* channel set (every
    /// register some function may carry a parameter in); a function's own
    /// channels are the last `text_channels` of it (see [`Pools::text_limit`]).
    pub fn text_channel_regs(&self) -> BTreeSet<String> {
        let channels = self.text_param_max().min(self.text.len());
        self.text[self.text.len() - channels..]
            .iter()
            .map(|n| format!("s{n}"))
            .collect()
    }

    /// K4 layout rule: the pool indices a function with `channels` text
    /// parameters may slice its window from — the pool prefix
    /// `pool[0..len − channels]`. Its parameters travel in the tail registers
    /// `pool[len − channels..]` (the `k`-th from the end), so a slice inside the
    /// prefix can never reuse a register one of its parameters still lives in.
    /// `channels` varies per function (0..= [`Pools::text_param_max`]).
    pub fn text_limit(&self, channels: usize) -> usize {
        self.text.len().saturating_sub(channels)
    }
}

/// One function's slice of the pools: where its text/pos locals may live.
///
/// `text_range`/`pos_range` are indices into [`Pools::text`]/[`Pools::pos`]; the
/// range starts at this function's *entry* (the largest number of ancestor values
/// live across the calls into it) and ends at entry + its own need, which is what
/// pool capacity is checked against. For text the capacity is this function's own
/// [`FnWindow::text_limit`] (K4: the pool minus its text channels), not the whole
/// pool. `text_regs`/`pos_regs` are the Native names inside the pool (empty past
/// its end, when the chain already overflowed — the warning says so); `text_regs`
/// is additionally clamped to the prefix below `text_limit`, so it never contains
/// one of this function's channel registers. M2 mints a virtual register to the
/// register at the same offset in these lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnWindow {
    /// The plain script name (`uw_<module>_<name>`, no `script_`/`cf_` prefix).
    pub script: String,
    /// UW source line of the `fn`, 0 when unknown.
    pub line: u32,
    /// Text/pos values of its own (channels excluded) live *simultaneously* at
    /// the busiest program point: the UIR named + exact-mint interval bound,
    /// raised to the ops mention-segment bound that covers mints whose death
    /// is unknown (see module doc).
    pub text_need: usize,
    pub pos_need: usize,
    /// This function's own text parameters (distinct head channel defs, 0..=3
    /// on the real pool), and the recorder's lifetime `extra_mints` counts
    /// (lane W5-2 — diagnostic only; needs are liveness bounds, not sums).
    pub text_channels: usize,
    pub text_mints: usize,
    pub pos_mints: usize,
    /// K4 capacity for this function's text slice: the first `text_limit`
    /// pool indices are free for its own texts; the tail beyond it carries its
    /// `text_channels` parameters. A non-empty slice reaching into that tail
    /// warns (see `Plan::warnings`).
    pub text_limit: usize,
    /// Pool-index slices `[start, start + need)`; `end` is the chain total.
    pub text_range: std::ops::Range<usize>,
    pub pos_range: std::ops::Range<usize>,
    /// Native register names minted for the slice (clamped to the pool, and
    /// for text to the channel-free prefix below `text_limit`).
    pub text_regs: Vec<String>,
    pub pos_regs: Vec<String>,
    /// True when the function can call itself again (directly or through others).
    pub recursive: bool,
    /// Its first text/pos local, phrased for a message (`the text 't'`), if any.
    pub held: Option<String>,
}

/// The M1 plan: every recorded function's window, the recursive set, and the call
/// graph it was computed from. Built by [`plan`]; [`Plan::warnings`] is the only
/// surface `lower` consumes in this step.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// One window per recorded `fn`, sorted by script name.
    pub windows: Vec<FnWindow>,
    /// Scripts that can call themselves again (cyclic SCCs, self-calls included).
    pub recursive: BTreeSet<String>,
    /// Plain callee names per plain script name (the lowered `call_script` edges).
    pub calls: BTreeMap<String, Vec<String>>,
    /// The pool sizes the windows were sliced from (overflow checks of [`Plan::warnings`]).
    pool_lens: (usize, usize),
}

impl Plan {
    /// The window of `script` (plain name), if the function was recorded.
    pub fn window(&self, script: &str) -> Option<&FnWindow> {
        self.windows.iter().find(|w| w.script == script)
    }

    /// True when `script` (plain name) can call itself again.
    pub fn is_recursive(&self, script: &str) -> bool {
        self.recursive.contains(script)
    }

    /// The validation reports (report-only): `E5`-shaped for a recursive function
    /// keeping a text/pos local, pool-full-shaped for a window whose call chain
    /// does not fit its pool. `origins` give each script its `file:line`; a script
    /// without one falls back to its name and the `fn` line.
    pub fn warnings(&self, origins: &[ScriptOrigin]) -> Vec<Error> {
        let where_of = |w: &FnWindow| -> (String, u32) {
            origins
                .iter()
                .find(|o| o.script == w.script)
                .map_or_else(|| (w.script.clone(), w.line), |o| (o.file.clone(), o.line))
        };
        let mut out = Vec::new();
        for w in &self.windows {
            let (file, line) = where_of(w);
            if w.recursive {
                if let Some(held) = &w.held {
                    out.push(Error {
                        code: crate::error::E5_REGISTER_LIFETIME,
                        file: file.clone(),
                        line,
                        message: format!(
                            "`{}` calls itself again (directly or through another function), but it keeps \
                             {held}: a text or a pos lives in a shared register, so the inner call would \
                             overwrite it\n  \
                             keep only numbers and objects in a function that calls itself, or keep the \
                             value in a `var`",
                            w.script
                        ),
                        ..Default::default()
                    });
                }
            }
            // K4/liveness: warn when entry (ancestors live across the calls into
            // this fn) + this fn's own simultaneous need exceeds the pool prefix
            // its channels leave free. A fn minting nothing of its own (a callee
            // holding only its parameters) does not warn: it occupies no prefix
            // register, whatever its entry is.
            let overlaps_channels = w.text_channels > 0 && w.text_range.end > w.text_limit;
            if w.text_need > 0 && w.text_range.end > w.text_limit {
                let message = if overlaps_channels {
                    format!(
                        "`{}` needs {} text registers in its window (its call chain needs {}), but the \
                         text pool has only {} of its {} string registers free for its own texts ({} carry \
                         its text parameters): the pool is full for it; keep fewer texts alive \
                         across calls, or keep one in a `var … : text`",
                        w.script,
                        w.text_need,
                        w.text_range.end,
                        w.text_limit,
                        self.pool_lens.0,
                        w.text_channels
                    )
                } else {
                    format!(
                        "`{}` needs {} text registers in its window (its call chain needs {}), but the \
                         text pool has only {} string registers: the pool is full; keep fewer texts alive \
                         across calls, or keep one in a `var … : text`",
                        w.script,
                        w.text_need,
                        w.text_range.end,
                        self.pool_lens.0
                    )
                };
                out.push(Error { code: crate::error::E5_REGISTER_LIFETIME, file: file.clone(), line, message, ..Default::default() });
            }
            if w.pos_need > 0 && w.pos_range.end > self.pool_lens.1 {
                out.push(Error {
                    code: crate::error::E5_REGISTER_LIFETIME,
                    file,
                    line,
                    message: format!(
                        "`{}` needs {} pos registers in its window (its call chain needs {}), but the \
                         pos pool has only {} position registers: the pool is full; keep fewer positions \
                         alive across calls, or keep one in a `var … : pos`",
                        w.script,
                        w.pos_need,
                        w.pos_range.end,
                        self.pool_lens.1
                    ),
                    ..Default::default()
                });
            }
        }
        out
    }

}

/// What a recorded `fn` needs, before windows are laid out.
#[derive(Debug, Clone, Default)]
struct FnInfo {
    line: u32,
    /// Simultaneous-live maxima: UIR named + exact-mint intervals first,
    /// raised in `plan` by the ops mention-segment bound (unknown-death mints).
    text_need: usize,
    pos_need: usize,
    /// Pool registers whose ops mention segment is replaced by exact mint
    /// intervals (every unconsumed mint of the register has a trusted death
    /// and no synthetic def shares the register); see module doc.
    text_exact_regs: BTreeSet<String>,
    pos_exact_regs: BTreeSet<String>,
    /// Distinct head text channel defs (its text parameters, 0..=3).
    text_channels: usize,
    /// Lifetime recorded mints per kind (lane W5-2 `extra_mints`, diagnostic
    /// only — never summed into a need; see `mint_counts`).
    text_mints: usize,
    pos_mints: usize,
    /// Plain callee → most of this fn's counted values live across a call to it
    /// (UIR named + exact-mint intervals, raised in `plan` by the ops segments).
    text_across: BTreeMap<String, usize>,
    pos_across: BTreeMap<String, usize>,
    held: Option<String>,
}

/// The plain script name of a lowered script or call target: `script_` stripped,
/// then `cf_` when what follows is a UW function (the `lower::purity` pattern, so a
/// `cf_` condition copy edges to the function it copies).
fn plain_script(raw: &str) -> String {
    let script = raw.trim_start_matches("script_");
    match script.strip_prefix("cf_") {
        Some(rest) if rest.starts_with("uw_") => rest.to_owned(),
        _ => script.to_owned(),
    }
}

/// Records, per virtual register, whether its definition sits in the function's
/// head (before the first non-`Leaf`/`Def` statement): the parameter setup
/// `take_params` emits before the body — the channel definitions.
fn defs_at_head(block: &UirBlock, head: &mut bool, at_head: &mut BTreeMap<VReg, bool>) {
    for stmt in &block.stmts {
        match stmt {
            UirStmt::Leaf(_) => {}
            UirStmt::Def { reg } => {
                at_head.insert(*reg, *head);
            }
            // A mint is no channel def and does not end the head (it
            // recorded no statement before W8-2, so the head is unchanged).
            UirStmt::Mint { .. } => {}
            UirStmt::Block(inner) => {
                *head = false;
                defs_at_head(inner, head, at_head);
            }
            UirStmt::If { then, otherwise, .. } => {
                *head = false;
                defs_at_head(then, head, at_head);
                if let Some(otherwise) = otherwise {
                    defs_at_head(otherwise, head, at_head);
                }
            }
            UirStmt::Loop { body, .. } => {
                *head = false;
                defs_at_head(body, head, at_head);
            }
            UirStmt::Call { .. } | UirStmt::Use { .. } | UirStmt::Return { .. } => *head = false,
        }
    }
}

/// The lifetime temporary-register mints recorded for `fun` (lane W5-2): the
/// recorder's `extra_mints` — mints no bind def consumed. Diagnostic only: a
/// lifetime sum (or a live-to-end interval, tried and reverted in W8-2) would
/// charge sequential temporaries as if simultaneous (the `alex_story` E5).
/// Mint pressure enters the need through exact `[mint, death]` intervals
/// where a death is recorded, and through the ops mention segments in `plan`
/// where it is not (see [`fn_info`]).
fn mint_counts(fun: &UirFn) -> (usize, usize) {
    (
        fun.extra_mint_count(RegKind::Text) as usize,
        fun.extra_mint_count(RegKind::Pos) as usize,
    )
}

/// One `Mint` statement flattened to its program point (W9-6 mint liveness).
struct MintPoint {
    vreg: VReg,
    kind: RegKind,
    native: String,
    at: usize,
}

/// Flattens a UIR body into program points in execution order (branches in
/// order, loops once): each `Def`/`Use`/`Call`/`Leaf`/`Return`/`Mint` takes one point.
/// Records first-def and last-use points per register, every mint, and every
/// call site's plain callee, for the interval computation in [`fn_info`].
/// A mint's death (recorded by the pin hooks as a `Use` of its vreg) lands in
/// `last_use` like any other use.
fn collect_points(
    block: &UirBlock,
    next: &mut usize,
    def_at: &mut BTreeMap<VReg, usize>,
    last_use: &mut BTreeMap<VReg, usize>,
    mints: &mut Vec<MintPoint>,
    defs_in_order: &mut Vec<(VReg, usize)>,
    calls: &mut Vec<(usize, String)>,
) {
    for stmt in &block.stmts {
        match stmt {
            UirStmt::Def { reg } => {
                def_at.entry(*reg).or_insert(*next);
                defs_in_order.push((*reg, *next));
                *next += 1;
            }
            UirStmt::Mint { vreg, kind, native } => {
                mints.push(MintPoint { vreg: *vreg, kind: *kind, native: native.clone(), at: *next });
                *next += 1;
            }
            UirStmt::Use { reg } => {
                last_use.insert(*reg, *next);
                *next += 1;
            }
            UirStmt::Call { callee, .. } => {
                calls.push((*next, plain_script(callee)));
                *next += 1;
            }
            UirStmt::Block(inner) => {
                collect_points(inner, next, def_at, last_use, mints, defs_in_order, calls)
            }
            UirStmt::If { then, otherwise, .. } => {
                collect_points(then, next, def_at, last_use, mints, defs_in_order, calls);
                if let Some(otherwise) = otherwise {
                    collect_points(otherwise, next, def_at, last_use, mints, defs_in_order, calls);
                }
            }
            UirStmt::Loop { body, .. } => {
                collect_points(body, next, def_at, last_use, mints, defs_in_order, calls)
            }
            UirStmt::Leaf(_) | UirStmt::Return { .. } => *next += 1,
        }
    }
}

/// The largest number of `[start, end]` intervals (inclusive) covering one
/// point — the simultaneous-live maximum for a set of values.
fn sweep_max(intervals: &[(usize, usize)]) -> usize {
    let mut events: BTreeMap<usize, i64> = BTreeMap::new();
    for &(start, end) in intervals {
        *events.entry(start).or_insert(0) += 1;
        *events.entry(end.saturating_add(1)).or_insert(0) -= 1;
    }
    let (mut cur, mut best) = (0i64, 0usize);
    for (_, delta) in events {
        cur += delta;
        best = best.max(cur.max(0) as usize);
    }
    best
}

/// How many `[start, end]` intervals cover `at`.
fn covering_count(intervals: &[(usize, usize)], at: usize) -> usize {
    intervals.iter().filter(|&&(a, b)| a <= at && at <= b).count()
}

/// One recorded function's UIR needs: simultaneous-live maxima of its counted
/// intervals (channels excluded, K2 head synthetic `pos` params included),
/// its live-across-call counts per callee, and its first held text/pos.
fn fn_info(fun: &UirFn, pools: &Pools) -> FnInfo {
    let (text_mints, pos_mints) = mint_counts(fun);
    let channels = pools.text_channel_regs();
    let mut at_head: BTreeMap<VReg, bool> = BTreeMap::new();
    let mut head = true;
    defs_at_head(&fun.body, &mut head, &mut at_head);
    let mut info = FnInfo { line: fun.line, text_mints, pos_mints, ..Default::default() };
    // Distinct defs per kind (a `VReg` recorded twice counts once).
    let mut text_defs: BTreeSet<VReg> = BTreeSet::new();
    let mut channel_defs: BTreeSet<VReg> = BTreeSet::new();
    let mut pos_defs: BTreeSet<VReg> = BTreeSet::new();
    for reg in &fun.regs {
        if info.held.is_none() {
            let name = if reg.name.is_empty() { reg.native.as_str() } else { reg.name.as_str() };
            info.held = Some(match reg.kind {
                RegKind::Text => format!("the text '{name}'"),
                RegKind::Pos => format!("the pos '{name}'"),
            });
        }
        let at_head_reg = at_head.get(&reg.reg).copied().unwrap_or(false);
        if reg.synthetic {
            // A synthetic def is a use whose definition lowering never showed
            // the recorder. A `pos` one at the head is a pos parameter read in
            // a recording made before `pos_param`'s hook (K2): the parameter
            // lives in a register of the function's own, so it counts as a
            // param need. Every other synthetic — a text read from outside
            // the hooks, a `pos` first read past the head (a tuple/inline
            // element value whose def was never recorded) — stays excluded:
            // it is an external value, not a window local of this plan.
            if reg.kind == RegKind::Pos && at_head_reg {
                pos_defs.insert(reg.reg);
            }
            continue;
        }
        match reg.kind {
            RegKind::Text => {
                if at_head_reg && channels.contains(&reg.native) {
                    channel_defs.insert(reg.reg);
                } else {
                    text_defs.insert(reg.reg);
                }
            }
            // A real head `pos` def is a `pos` parameter (the K2 hook in
            // `pos_param`); later ones are `let` positions. Both live in the
            // window, so both count.
            RegKind::Pos => {
                pos_defs.insert(reg.reg);
            }
        }
    }
    info.text_channels = channel_defs.len();
    // Liveness: each counted def is live on [def, last use] (a def with no
    // recorded use dies at its def point; a use before the def in flattened
    // order is a loop-carried read, stretched to the function's end). The
    // need is the simultaneous maximum, not the distinct-def count.
    let (mut def_at, mut last_use, mut calls) =
        (BTreeMap::new(), BTreeMap::new(), Vec::new());
    let (mut mints, mut defs_in_order) = (Vec::new(), Vec::new());
    let mut next = 0usize;
    collect_points(
        &fun.body,
        &mut next,
        &mut def_at,
        &mut last_use,
        &mut mints,
        &mut defs_in_order,
        &mut calls,
    );
    let interval = |reg: &VReg| -> (usize, usize) {
        let start = def_at.get(reg).copied().unwrap_or(0);
        let end = match last_use.get(reg) {
            Some(&u) if u >= start => u,
            Some(_) => next,
            None => start,
        };
        (start, end)
    };
    // Exact ephemeral-mint intervals (W9-6). Bound mints are excluded: token
    // pairing mirrors the recorder — a non-synthetic def consumes the most
    // recent earlier unmatched mint of its `(kind, native)`, and that def's
    // named interval already carries the value. A remaining mint with a
    // recorded death (`Use` of its vreg) is live on `[mint, death]`, unless
    // the register was reused inside that span (another mint/def of the same
    // `(kind, native)`), which demotes it to unknown: the death then ended a
    // stale stack entry, not this value. Mints in this fn's own text channel
    // registers are skipped outright (the ops bound excludes them likewise).
    let info_by_reg: BTreeMap<VReg, &crate::uir::VRegInfo> =
        fun.regs.iter().map(|r| (r.reg, r)).collect();
    let mut bound_mint = vec![false; mints.len()];
    {
        let mut stacks: BTreeMap<(RegKind, String), Vec<usize>> = BTreeMap::new();
        let mut seen = 0usize;
        for (reg, at) in &defs_in_order {
            while seen < mints.len() && mints[seen].at < *at {
                let m = &mints[seen];
                stacks.entry((m.kind, m.native.clone())).or_default().push(seen);
                seen += 1;
            }
            let Some(def) = info_by_reg.get(reg) else { continue };
            if def.synthetic {
                continue;
            }
            if let Some(stack) = stacks.get_mut(&(def.kind, def.native.clone())) {
                if let Some(i) = stack.pop() {
                    bound_mint[i] = true;
                }
            }
        }
    }
    let mut reuse_at: BTreeMap<(RegKind, String), Vec<usize>> = BTreeMap::new();
    for m in &mints {
        reuse_at.entry((m.kind, m.native.clone())).or_default().push(m.at);
    }
    for (reg, at) in &defs_in_order {
        if let Some(def) = info_by_reg.get(reg) {
            reuse_at.entry((def.kind, def.native.clone())).or_default().push(*at);
        }
    }
    let fn_channel_regs: BTreeSet<String> = {
        let n = info.text_channels.min(pools.text.len());
        pools.text[pools.text.len() - n..].iter().map(|r| format!("s{r}")).collect()
    };
    let synthetic_natives: BTreeSet<(RegKind, String)> = fun
        .regs
        .iter()
        .filter(|r| r.synthetic)
        .map(|r| (r.kind, r.native.clone()))
        .collect();
    let (mut exact_text, mut exact_pos): (Vec<(usize, usize)>, Vec<(usize, usize)>) =
        (Vec::new(), Vec::new());
    // Per `(kind, native)`: every unconsumed mint seen so far had a trusted death.
    let mut native_exact: BTreeMap<(RegKind, String), bool> = BTreeMap::new();
    for (i, m) in mints.iter().enumerate() {
        if bound_mint[i] {
            continue;
        }
        if m.kind == RegKind::Text && fn_channel_regs.contains(&m.native) {
            continue;
        }
        let exact = last_use.get(&m.vreg).and_then(|&death| {
            let reused = reuse_at.get(&(m.kind, m.native.clone())).is_some_and(|points| {
                points.iter().any(|&p| m.at < p && p <= death)
            });
            (death >= m.at && !reused).then_some((m.at, death))
        });
        let slot = native_exact.entry((m.kind, m.native.clone())).or_insert(true);
        match exact {
            Some(iv) => match m.kind {
                RegKind::Text => exact_text.push(iv),
                RegKind::Pos => exact_pos.push(iv),
            },
            None => *slot = false,
        }
    }
    for ((kind, native), all_exact) in &native_exact {
        if *all_exact && !synthetic_natives.contains(&(*kind, native.clone())) {
            match kind {
                RegKind::Text => {
                    info.text_exact_regs.insert(native.clone());
                }
                RegKind::Pos => {
                    info.pos_exact_regs.insert(native.clone());
                }
            }
        }
    }
    let mut text_intervals: Vec<(usize, usize)> = text_defs.iter().map(interval).collect();
    text_intervals.extend(exact_text);
    let mut pos_intervals: Vec<(usize, usize)> = pos_defs.iter().map(interval).collect();
    pos_intervals.extend(exact_pos);
    info.text_need = sweep_max(&text_intervals);
    info.pos_need = sweep_max(&pos_intervals);
    for (at, callee) in &calls {
        let across_text = covering_count(&text_intervals, *at);
        let slot = info.text_across.entry(callee.clone()).or_insert(0);
        *slot = (*slot).max(across_text);
        let across_pos = covering_count(&pos_intervals, *at);
        let slot = info.pos_across.entry(callee.clone()).or_insert(0);
        *slot = (*slot).max(across_pos);
    }
    info
}

/// Whether `text` mentions the pool register `reg` as a whole word (an
/// interpolation `"{s27}"`), not as part of a longer name or number.
fn text_mentions(text: &str, reg: &str) -> bool {
    if reg.is_empty() || text.len() < reg.len() {
        return false;
    }
    let (hay, needle) = (text.as_bytes(), reg.as_bytes());
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    (0..=hay.len() - needle.len()).any(|i| {
        &hay[i..i + needle.len()] == needle
            && (i == 0 || !word(hay[i - 1]))
            && (i + needle.len() >= hay.len() || !word(hay[i + needle.len()]))
    })
}

/// Mention segments of one pool in one script: each register (excluded ones
/// aside) is live from its first to its last mention — a named argument or a
/// `{reg}` interpolation inside a text argument. This is the fallback bound
/// for ephemeral mints whose death is unknown (and for values the recorder
/// missed); merging sequential reuses of a register only over-counts (safe).
/// Registers in `exact_regs` are excluded too: their mints carry exact
/// intervals in [`fn_info`], which replace the segment.
fn mention_segments(ops: &[Op], pool_names: &[String], excluded: &BTreeSet<String>) -> Vec<(usize, usize)> {
    let pool: BTreeSet<&str> = pool_names.iter().map(String::as_str).collect();
    let (mut first, mut last): (BTreeMap<String, usize>, BTreeMap<String, usize>) =
        (BTreeMap::new(), BTreeMap::new());
    for (i, op) in ops.iter().enumerate() {
        let mut hit: BTreeSet<&str> = BTreeSet::new();
        for arg in &op.args {
            match arg {
                Arg::Name(name) if pool.contains(name.as_str()) => {
                    hit.insert(name.as_str());
                }
                Arg::Text(text) => {
                    for reg in pool_names {
                        if text_mentions(text, reg) {
                            hit.insert(reg.as_str());
                        }
                    }
                }
                _ => {}
            }
        }
        for reg in hit {
            if excluded.contains(reg) {
                continue;
            }
            first.entry(reg.to_owned()).or_insert(i);
            last.insert(reg.to_owned(), i);
        }
    }
    first.iter().map(|(reg, &f)| (f, last[reg])).collect()
}

/// The ops-side liveness pressure of one script: simultaneous mention-segment
/// maxima per kind and, per `call_script` target, the segments live across it.
#[derive(Debug, Default)]
struct OpsPressure {
    text_need: usize,
    pos_need: usize,
    text_across: BTreeMap<String, usize>,
    pos_across: BTreeMap<String, usize>,
}

fn ops_pressure(
    ops: &[Op],
    pools: &Pools,
    text_channels: usize,
    text_exact_regs: &BTreeSet<String>,
    pos_exact_regs: &BTreeSet<String>,
) -> OpsPressure {
    let text_names: Vec<String> = pools.text.iter().map(|n| format!("s{n}")).collect();
    let pos_names: Vec<String> = pools.pos.iter().map(|n| format!("pos{n}")).collect();
    let channels = text_channels.min(text_names.len());
    let mut excluded: BTreeSet<String> =
        text_names[text_names.len() - channels..].iter().cloned().collect();
    excluded.extend(text_exact_regs.iter().cloned());
    let text_segs = mention_segments(ops, &text_names, &excluded);
    let pos_segs = mention_segments(ops, &pos_names, pos_exact_regs);
    let mut out = OpsPressure::default();
    for i in 0..ops.len() {
        out.text_need = out.text_need.max(covering_count(&text_segs, i));
        out.pos_need = out.pos_need.max(covering_count(&pos_segs, i));
    }
    for (i, op) in ops.iter().enumerate() {
        if op.name != "call_script" {
            continue;
        }
        if let Some(Arg::Name(target)) = op.args.first() {
            let callee = plain_script(target);
            let slot = out.text_across.entry(callee.clone()).or_insert(0);
            *slot = (*slot).max(covering_count(&text_segs, i));
            let slot = out.pos_across.entry(callee).or_insert(0);
            *slot = (*slot).max(covering_count(&pos_segs, i));
        }
    }
    out
}

/// Strongly connected components (Kosaraju, iterative — explicit stacks, so a call chain
/// thousands deep cannot overflow the thread stack) over `nodes`; each component is one
/// recursive-always-together set of scripts.
fn components(nodes: &BTreeSet<String>, edges: &BTreeMap<String, BTreeSet<String>>) -> Vec<Vec<String>> {
    // Pass 1: finishing order by iterative DFS (a node is pushed to `order` after all its
    // callees, exactly like the recursive walk).
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut order: Vec<String> = Vec::new();
    for start in nodes {
        if seen.contains(start) {
            continue;
        }
        let mut stack: Vec<(String, bool)> = vec![(start.clone(), false)];
        while let Some((node, expanded)) = stack.pop() {
            if expanded {
                order.push(node);
                continue;
            }
            if !seen.insert(node.clone()) {
                continue;
            }
            stack.push((node.clone(), true));
            if let Some(next) = edges.get(&node) {
                for callee in next {
                    if !seen.contains(callee) {
                        stack.push((callee.clone(), false));
                    }
                }
            }
        }
    }
    // Reverse graph, then walk it in reverse finishing order (iterative flood fill).
    let mut reverse: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (from, tos) in edges {
        for to in tos {
            reverse.entry(to.clone()).or_default().insert(from.clone());
        }
    }
    let mut assigned: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    for node in order.iter().rev() {
        if assigned.contains(node) {
            continue;
        }
        let mut comp = Vec::new();
        let mut stack: Vec<String> = vec![node.clone()];
        while let Some(current) = stack.pop() {
            if !assigned.insert(current.clone()) {
                continue;
            }
            comp.push(current.clone());
            if let Some(next) = reverse.get(&current) {
                for caller in next {
                    if !assigned.contains(caller) {
                        stack.push(caller.clone());
                    }
                }
            }
        }
        comp.sort();
        out.push(comp);
    }
    out
}

/// Builds the M1 plan over the recorded functions `fns` and the lowered `scripts`
/// (the call graph's edges), sliced from `pools`. Deterministic: windows and calls
/// come out sorted, and a repeated recording of one script keeps the largest need.
pub fn plan(fns: &[UirFn], scripts: &[(String, Vec<Op>)], pools: &Pools) -> Plan {
    // Per-function needs from the UIR (named recordings only).
    let mut infos: BTreeMap<String, FnInfo> = BTreeMap::new();
    for fun in fns {
        if fun.name.is_empty() {
            continue;
        }
        let got = fn_info(fun, pools);
        match infos.get_mut(&fun.name) {
            Some(old) => {
                old.text_need = old.text_need.max(got.text_need);
                old.pos_need = old.pos_need.max(got.pos_need);
                // K4 reserve and the mint seam merge conservatively (largest wins).
                // Exact-mint registers merge by union (a register exact in any
                // recording of this script reads exact; needs merge by max).
                old.text_exact_regs.extend(got.text_exact_regs.iter().cloned());
                old.pos_exact_regs.extend(got.pos_exact_regs.iter().cloned());
                old.text_channels = old.text_channels.max(got.text_channels);
                old.text_mints = old.text_mints.max(got.text_mints);
                old.pos_mints = old.pos_mints.max(got.pos_mints);
                for (callee, n) in &got.text_across {
                    let slot = old.text_across.entry(callee.clone()).or_insert(0);
                    *slot = (*slot).max(*n);
                }
                for (callee, n) in &got.pos_across {
                    let slot = old.pos_across.entry(callee.clone()).or_insert(0);
                    *slot = (*slot).max(*n);
                }
                if old.held.is_none() {
                    old.held = got.held;
                }
            }
            None => {
                infos.insert(fun.name.clone(), got);
            }
        }
    }
    // Raise the UIR needs with the ops mention-segment bound: mints whose
    // death is unknown (and any value the recorder missed) are only visible
    // as pool-register mentions in the lowered ops; registers with exact
    // mint intervals are excluded there (their segment is replaced, never
    // added to). Duplicate script entries (`cf_` copies) merge by the same
    // largest-wins rule as recordings.
    {
        let mut ops_by_plain: BTreeMap<String, Vec<&Vec<Op>>> = BTreeMap::new();
        for (name, ops) in scripts {
            ops_by_plain.entry(plain_script(name)).or_default().push(ops);
        }
        for (script, info) in infos.iter_mut() {
            if let Some(entries) = ops_by_plain.get(script) {
                for ops in entries {
                    let pressure = ops_pressure(
                        ops,
                        pools,
                        info.text_channels,
                        &info.text_exact_regs,
                        &info.pos_exact_regs,
                    );
                    info.text_need = info.text_need.max(pressure.text_need);
                    info.pos_need = info.pos_need.max(pressure.pos_need);
                    for (callee, n) in &pressure.text_across {
                        let slot = info.text_across.entry(callee.clone()).or_insert(0);
                        *slot = (*slot).max(*n);
                    }
                    for (callee, n) in &pressure.pos_across {
                        let slot = info.pos_across.entry(callee.clone()).or_insert(0);
                        *slot = (*slot).max(*n);
                    }
                }
            }
        }
    }
    // The call graph over plain script names.
    let mut nodes: BTreeSet<String> = infos.keys().cloned().collect();
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (name, ops) in scripts {
        let from = plain_script(name);
        nodes.insert(from.clone());
        let entry = edges.entry(from).or_default();
        for op in ops.iter().filter(|op| op.name == "call_script") {
            if let Some(Arg::Name(target)) = op.args.first() {
                let callee = plain_script(target);
                nodes.insert(callee.clone());
                entry.insert(callee);
            }
        }
    }
    for name in &nodes {
        edges.entry(name.clone()).or_default();
    }
    let calls: BTreeMap<String, Vec<String>> =
        edges.iter().map(|(from, tos)| (from.clone(), tos.iter().cloned().collect())).collect();
    // Recursive sets: a component of two or more, or one node calling itself.
    let comps = components(&nodes, &edges);
    let comp_of: BTreeMap<String, usize> =
        comps.iter().enumerate().flat_map(|(i, comp)| comp.iter().map(move |n| (n.clone(), i))).collect();
    let mut recursive: BTreeSet<String> = BTreeSet::new();
    for comp in &comps {
        let self_call = comp.len() == 1
            && edges.get(&comp[0]).is_some_and(|tos| tos.contains(&comp[0]));
        if comp.len() > 1 || self_call {
            recursive.extend(comp.iter().cloned());
        }
    }
    // Window entries over the condensation: a component's entry is the most
    // ancestor values live across the calls into it (longest path of per-edge
    // live-across weights), so only values actually held across a call reserve
    // registers against the callee.
    let mut preds: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); comps.len()];
    let mut succs: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); comps.len()];
    for (from, tos) in &edges {
        let Some(&a) = comp_of.get(from) else { continue };
        for to in tos {
            let Some(&b) = comp_of.get(to) else { continue };
            if a != b {
                preds[b].insert(a);
                succs[a].insert(b);
            }
        }
    }
    let topo = {
        let mut indegree: Vec<usize> = preds.iter().map(BTreeSet::len).collect();
        let mut ready: BTreeSet<usize> = indegree
            .iter()
            .enumerate()
            .filter(|(_, d)| **d == 0)
            .map(|(i, _)| i)
            .collect();
        let mut order = Vec::new();
        while let Some(&next) = ready.iter().next() {
            ready.remove(&next);
            order.push(next);
            for &b in &succs[next].clone() {
                indegree[b] -= 1;
                if indegree[b] == 0 {
                    ready.insert(b);
                }
            }
        }
        order
    };
    // Per-edge live-across weights between components (intra-component edges
    // are the recursive sets, warned separately; their entry stays shared).
    let comp_edges = |text: bool| -> BTreeMap<(usize, usize), usize> {
        let mut weights: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for (from, tos) in &edges {
            let Some(&a) = comp_of.get(from) else { continue };
            for to in tos {
                let Some(&b) = comp_of.get(to) else { continue };
                if a != b {
                    let w = infos
                        .get(from)
                        .and_then(|info| {
                            (if text { &info.text_across } else { &info.pos_across }).get(to)
                        })
                        .copied()
                        .unwrap_or(0);
                    let slot = weights.entry((a, b)).or_insert(0);
                    *slot = (*slot).max(w);
                }
            }
        }
        weights
    };
    let entries = |weights: &BTreeMap<(usize, usize), usize>| -> Vec<usize> {
        let mut entry = vec![0usize; comps.len()];
        for &comp in &topo {
            entry[comp] = preds[comp]
                .iter()
                .filter_map(|p| weights.get(&(*p, comp)).map(|w| entry[*p] + w))
                .max()
                .unwrap_or(0);
        }
        entry
    };
    let text_offsets = entries(&comp_edges(true));
    let pos_offsets = entries(&comp_edges(false));
    let slice = |range: &std::ops::Range<usize>, pos: bool| -> Vec<String> {
        range
            .clone()
            .filter_map(|i| if pos { pools.pos_reg(i) } else { pools.text_reg(i) })
            .collect()
    };
    let windows = infos
        .iter()
        .map(|(script, info)| {
            let comp = comp_of.get(script).copied();
            let text_start = comp.map_or(0, |c| text_offsets[c]);
            let pos_start = comp.map_or(0, |c| pos_offsets[c]);
            let text_range = text_start..text_start + info.text_need;
            let pos_range = pos_start..pos_start + info.pos_need;
            // K4: this fn's text slice may only mint from the pool prefix left
            // after its own channels; clamp the register list to it (the range
            // end keeps the chain total, so the overflow warning still fires).
            let text_limit = pools.text_limit(info.text_channels);
            let text_free_end = text_range.end.min(text_limit);
            let text_slice = text_range.start.min(text_free_end)..text_free_end;
            FnWindow {
                script: script.clone(),
                line: info.line,
                text_need: info.text_need,
                pos_need: info.pos_need,
                text_channels: info.text_channels,
                text_mints: info.text_mints,
                pos_mints: info.pos_mints,
                text_limit,
                text_regs: slice(&text_slice, false),
                pos_regs: slice(&pos_range, true),
                text_range,
                pos_range,
                recursive: recursive.contains(script),
                held: info.held.clone(),
            }
        })
        .collect();
    Plan { windows, recursive, calls, pool_lens: (pools.text.len(), pools.pos.len()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uir::Recorder;

    fn pools() -> Pools {
        Pools::new(vec![27, 28, 29, 36, 37], vec![53, 54, 55, 56, 57, 58, 59])
    }

    #[test]
    fn components_handle_a_deep_call_chain_without_recursion() {
        // 20k-deep chain: the old recursive walk overflowed a default thread stack here.
        let n = 20_000usize;
        let nodes: BTreeSet<String> = (0..n).map(|i| format!("f{i}")).collect();
        let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for i in 0..n - 1 {
            edges.entry(format!("f{i}")).or_default().insert(format!("f{}", i + 1));
        }
        let comps = components(&nodes, &edges);
        assert_eq!(comps.len(), n);
        assert!(comps.iter().all(|c| c.len() == 1));
        // Closing the loop makes one big component.
        edges.entry(format!("f{}", n - 1)).or_default().insert("f0".to_owned());
        let comps = components(&nodes, &edges);
        assert_eq!(comps.len(), 1);
        assert_eq!(comps[0].len(), n);
    }

    fn call_op(target: &str) -> Op {
        Op {
            name: "call_script".to_owned(),
            args: vec![Arg::Name(format!("script_{target}"))],
            neg: false,
            this_or_next: false,
        }
    }

    fn script(name: &str, callees: &[&str]) -> (String, Vec<Op>) {
        (name.to_owned(), callees.iter().map(|c| call_op(c)).collect())
    }

    fn raw_op(name: &str, args: Vec<Arg>) -> Op {
        Op { name: name.to_owned(), args, neg: false, this_or_next: false }
    }

    /// Records one function through the real recorder hooks.
    fn recorded(name: &str, build: impl FnOnce(&mut Recorder)) -> Vec<UirFn> {
        let mut rec = Recorder::new();
        rec.begin_fn(name, 1);
        build(&mut rec);
        rec.end_fn();
        rec.fns().to_vec()
    }

    #[test]
    fn caller_and_callee_windows_are_disjoint() {
        // Both caller texts are still live at the call (read after it), so
        // both reserve a register against the callee: disjoint windows.
        let mut fns = recorded("uw_m_caller", |r| {
            let a = r.def_text("a", "s27", 2);
            let b = r.def_text("b", "s28", 3);
            r.record_call("script_uw_m_callee", 4);
            r.record_use_reg(a);
            r.record_use_reg(b);
        });
        fns.extend(recorded("uw_m_callee", |r| {
            r.def_text("c", "s27", 2);
        }));
        let scripts = vec![script("uw_m_caller", &["uw_m_callee"]), script("uw_m_callee", &[])];
        let plan = plan(&fns, &scripts, &pools());
        let caller = plan.window("uw_m_caller").expect("caller window");
        let callee = plan.window("uw_m_callee").expect("callee window");
        assert_eq!(caller.text_range, 0..2);
        assert_eq!(callee.text_range, 2..3, "the callee starts past the caller's window");
        assert_eq!(caller.text_regs, ["s27", "s28"]);
        assert_eq!(callee.text_regs, ["s29"]);
        assert!(
            caller.text_regs.iter().all(|reg| !callee.text_regs.contains(reg)),
            "caller and callee share no text register: {:?} vs {:?}",
            caller.text_regs,
            callee.text_regs
        );
        assert!(plan.warnings(&[]).is_empty(), "{:?}", plan.warnings(&[]));
    }

    #[test]
    fn recursive_text_fn_is_detected() {
        let fns = recorded("uw_m_rec", |r| {
            r.def_text("t", "s27", 2);
        });
        let scripts = vec![script("uw_m_rec", &["uw_m_rec"])];
        let plan = plan(&fns, &scripts, &pools());
        assert!(plan.is_recursive("uw_m_rec"));
        let warnings = plan.warnings(&[]);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(!warnings[0].message.contains("E5:"), "the code rides the code field, not the message: {}", warnings[0].message);
        assert!(warnings[0].message.contains("calls itself again"), "{}", warnings[0].message);
        assert!(warnings[0].message.contains("the text 't'"), "{}", warnings[0].message);
        assert_eq!(warnings[0].code, "E5", "the recursive register report carries the E5 catalog code");
    }

    #[test]
    fn mutual_recursion_with_a_pos_local_is_detected() {
        let mut fns = recorded("uw_m_a", |r| {
            r.def_pos("p", "pos53", 2);
        });
        fns.extend(recorded("uw_m_b", |_r| {}));
        let scripts =
            vec![script("uw_m_a", &["uw_m_b"]), script("uw_m_b", &["uw_m_a"])];
        let plan = plan(&fns, &scripts, &pools());
        assert!(plan.is_recursive("uw_m_a") && plan.is_recursive("uw_m_b"));
        let warnings = plan.warnings(&[]);
        assert_eq!(warnings.len(), 1, "only the pos holder warns: {warnings:?}");
        assert!(warnings[0].message.contains("uw_m_a"), "{}", warnings[0].message);
        assert!(warnings[0].message.contains("the pos 'p'"), "{}", warnings[0].message);
        // The plan's own offset for a recursive pair is shared (unavoidable, warned above).
        assert_eq!(plan.window("uw_m_a").expect("a").pos_range.start, plan.window("uw_m_b").expect("b").pos_range.start);
    }

    #[test]
    fn overflow_is_detected_on_a_pool_of_one() {
        let fns = recorded("uw_m_wide", |r| {
            let a = r.def_text("a", "s27", 2);
            let b = r.def_text("b", "s28", 3);
            r.record_use_reg(a);
            r.record_use_reg(b);
            let p = r.def_pos("p", "pos53", 4);
            let q = r.def_pos("q", "pos54", 5);
            r.record_use_reg(p);
            r.record_use_reg(q);
        });
        let scripts = vec![script("uw_m_wide", &[])];
        let tiny = Pools::new(vec![27], vec![53]);
        let wide_plan = plan(&fns, &scripts, &tiny);
        let wide = wide_plan.window("uw_m_wide").expect("window");
        assert_eq!((wide.text_need, wide.pos_need), (2, 2));
        let warnings = wide_plan.warnings(&[]);
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(
            warnings.iter().any(|w| w.message.contains("text pool") && w.message.contains("pool is full")),
            "{warnings:?}"
        );
        assert!(
            warnings.iter().any(|w| w.message.contains("pos pool") && w.message.contains("pool is full")),
            "{warnings:?}"
        );
        // A chain can overflow a pool no single function does: the outer text
        // is live across the call, the inner needs one of its own.
        let mut fns = recorded("uw_m_outer", |r| {
            let a = r.def_text("a", "s27", 2);
            r.record_call("script_uw_m_inner", 3);
            r.record_use_reg(a);
        });
        fns.extend(recorded("uw_m_inner", |r| {
            let b = r.def_text("b", "s28", 2);
            r.record_use_reg(b);
        }));
        let scripts = vec![script("uw_m_outer", &["uw_m_inner"]), script("uw_m_inner", &[])];
        let chain = plan(&fns, &scripts, &tiny);
        let warnings = chain.warnings(&[]);
        assert_eq!(warnings.len(), 1, "the inner chain total 2 overflows a pool of 1: {warnings:?}");
        assert!(warnings[0].message.contains("uw_m_inner"), "{}", warnings[0].message);
        assert!(warnings[0].message.contains("call chain needs 2"), "{}", warnings[0].message);
    }

    #[test]
    fn text_param_channels_are_excluded_from_the_window() {
        // `s37`/`s36` at the head are the param channels (pool tail); the local
        // made after a call is the window's own.
        let fns = recorded("uw_m_fn", |r| {
            r.def_text("p", "s37", 2);
            r.def_text("q", "s36", 2);
            r.record_call("script_uw_m_other", 3);
            r.def_text("t", "s27", 4);
        });
        let scripts = vec![script("uw_m_fn", &["uw_m_other"])];
        let plan = plan(&fns, &scripts, &pools());
        let window = plan.window("uw_m_fn").expect("window");
        assert_eq!(window.text_need, 1, "only the local counts, got {window:?}");
        assert_eq!(window.text_regs, ["s27"]);
    }

    #[test]
    fn pos_param_counts_as_a_pos_need() {
        // K2 hook shape: `pos_param` records a real head def for the parameter
        // it builds in its own register; the parameter and a `let` pos both count.
        let fns = recorded("uw_m_fn", |r| {
            let p = r.def_pos("p", "pos53", 2);
            let q = r.def_pos("q", "pos54", 4);
            r.record_use_reg(p);
            r.record_use_reg(q);
        });
        let scripts = vec![script("uw_m_fn", &[])];
        let first_plan = plan(&fns, &scripts, &pools());
        let window = first_plan.window("uw_m_fn").expect("window");
        assert_eq!(window.pos_need, 2, "param + let pos, got {window:?}");
        assert_eq!(window.pos_regs, ["pos53", "pos54"]);

        // Pre-hook recording shape: the first read mints a head synthetic def;
        // it is still the parameter's register and counts as the param need.
        let fns = recorded("uw_m_old", |r| {
            r.record_use(RegKind::Pos, "pos53", "p", 2);
        });
        let scripts = vec![script("uw_m_old", &[])];
        let old_plan = plan(&fns, &scripts, &pools());
        let window = old_plan.window("uw_m_old").expect("window");
        assert_eq!(window.pos_need, 1, "head synthetic pos param counts, got {window:?}");
        assert!(old_plan.warnings(&[]).is_empty(), "{:?}", old_plan.warnings(&[]));
    }

    #[test]
    fn non_head_synthetic_pos_is_not_a_param_need() {
        // A synthetic `pos` first read past the head is an unrecorded element
        // value (tuple/inline), not a parameter: only head synthetics count.
        let fns = recorded("uw_m_fn", |r| {
            r.record_call("script_uw_m_other", 2);
            r.record_use(RegKind::Pos, "pos53", "p", 3);
        });
        let scripts = vec![script("uw_m_fn", &["uw_m_other"])];
        let plan = plan(&fns, &scripts, &pools());
        let window = plan.window("uw_m_fn").expect("window");
        assert_eq!(window.pos_need, 0, "got {window:?}");
    }

    #[test]
    fn three_text_params_never_yield_the_third_channel_to_the_window() {
        // K4, concrete: on pool [s27 s28 s29 s36 s37] a 3-text-param fn's
        // parameters travel in s37, s36, s29. Its own texts may mint only the
        // free prefix s27/s28 — s29 is window[2] in the old layout and collides.
        let fns = recorded("uw_m_fn", |r| {
            r.def_text("a", "s37", 2);
            r.def_text("b", "s36", 2);
            r.def_text("c", "s29", 2);
            r.record_call("script_uw_m_other", 3);
            let t1 = r.def_text("t1", "s27", 4);
            let t2 = r.def_text("t2", "s28", 5);
            let t3 = r.def_text("t3", "s27", 6); // distinct def, register reused later
            r.record_use_reg(t1);
            r.record_use_reg(t2);
            r.record_use_reg(t3);
        });
        let scripts = vec![script("uw_m_fn", &["uw_m_other"])];
        let plan = plan(&fns, &scripts, &pools());
        let window = plan.window("uw_m_fn").expect("window");
        assert_eq!(window.text_channels, 3, "{window:?}");
        assert_eq!(window.text_limit, 2, "pool of 5 minus this fn's 3 channels");
        assert_eq!(window.text_need, 3, "{window:?}");
        assert_eq!(window.text_range, 0..3, "the range keeps the chain total");
        assert_eq!(window.text_regs, ["s27", "s28"], "clamped to the channel-free prefix");
        for channel in ["s29", "s36", "s37"] {
            assert!(!window.text_regs.iter().any(|reg| reg == channel), "{channel} must never be minted");
        }
        let warnings = plan.warnings(&[]);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].message.contains("text pool"), "{}", warnings[0].message);
        assert!(warnings[0].message.contains("pool is full"), "{}", warnings[0].message);
        assert!(warnings[0].message.contains("only 2 of its 5"), "{}", warnings[0].message);
    }

    #[test]
    fn three_text_params_two_locals_fit_the_free_prefix() {
        let fns = recorded("uw_m_fn", |r| {
            r.def_text("a", "s37", 2);
            r.def_text("b", "s36", 2);
            r.def_text("c", "s29", 2);
            r.record_call("script_uw_m_other", 3);
            let t1 = r.def_text("t1", "s27", 4);
            let t2 = r.def_text("t2", "s28", 5);
            r.record_use_reg(t1);
            r.record_use_reg(t2);
        });
        let scripts = vec![script("uw_m_fn", &["uw_m_other"])];
        let plan = plan(&fns, &scripts, &pools());
        let window = plan.window("uw_m_fn").expect("window");
        assert_eq!((window.text_channels, window.text_limit, window.text_need), (3, 2, 2));
        assert_eq!(window.text_regs, ["s27", "s28"]);
        assert!(plan.warnings(&[]).is_empty(), "{:?}", plan.warnings(&[]));
    }

    #[test]
    fn one_text_param_reserves_only_the_last_register() {
        // K4 is per-fn, not a global reserve: with one text parameter (in s37)
        // the window may still use s29 and s36.
        let fns = recorded("uw_m_fn", |r| {
            r.def_text("a", "s37", 2);
            r.record_call("script_uw_m_other", 3);
            let t1 = r.def_text("t1", "s27", 4);
            let t2 = r.def_text("t2", "s28", 5);
            let t3 = r.def_text("t3", "s29", 6);
            let t4 = r.def_text("t4", "s36", 7);
            r.record_use_reg(t1);
            r.record_use_reg(t2);
            r.record_use_reg(t3);
            r.record_use_reg(t4);
        });
        let scripts = vec![script("uw_m_fn", &["uw_m_other"])];
        let plan = plan(&fns, &scripts, &pools());
        let window = plan.window("uw_m_fn").expect("window");
        assert_eq!((window.text_channels, window.text_limit, window.text_need), (1, 4, 4));
        assert_eq!(window.text_regs, ["s27", "s28", "s29", "s36"]);
        assert!(!window.text_regs.iter().any(|reg| reg == "s37"));
        assert!(plan.warnings(&[]).is_empty(), "{:?}", plan.warnings(&[]));
    }

    #[test]
    fn callee_with_no_text_locals_is_not_warned_for_its_channels() {
        // The caller makes five simultaneous texts, but only *after* its call:
        // nothing is live across the call, so the callee's entry is 0. The
        // callee mints nothing of its own anyway — only a slice reaching into
        // its own channel tail warns, and an empty slice does not.
        let mut fns = recorded("uw_m_outer", |r| {
            r.record_call("script_uw_m_inner", 2);
            let a = r.def_text("a", "s27", 3);
            let b = r.def_text("b", "s28", 3);
            let c = r.def_text("c", "s29", 3);
            let d = r.def_text("d", "s36", 3);
            let e = r.def_text("e", "s37", 3);
            r.record_use_reg(a);
            r.record_use_reg(b);
            r.record_use_reg(c);
            r.record_use_reg(d);
            r.record_use_reg(e);
        });
        fns.extend(recorded("uw_m_inner", |r| {
            r.def_text("p", "s37", 2);
            r.def_text("q", "s36", 2);
        }));
        let scripts = vec![script("uw_m_outer", &["uw_m_inner"]), script("uw_m_inner", &[])];
        let plan = plan(&fns, &scripts, &pools());
        let inner = plan.window("uw_m_inner").expect("inner window");
        assert_eq!((inner.text_channels, inner.text_need), (2, 0));
        assert_eq!(inner.text_range, 0..0, "entry counts only values live across the call (none here)");
        assert!(inner.text_regs.is_empty());
        assert!(plan.warnings(&[]).is_empty(), "{:?}", plan.warnings(&[]));
    }

    #[test]
    fn extra_mints_are_diagnostic_not_lifetime_need() {
        // W5-2 recorder counts stay visible on the window, but a need is a
        // simultaneous-live maximum: an unconsumed mint is not summed over the
        // defs (its pressure arrives via the ops segments when ops exist).
        let fns = recorded("uw_m_fn", |r| {
            r.note_mint(RegKind::Text, "s28");
            r.note_mint(RegKind::Pos, "pos54");
            r.def_text("t", "s27", 2);
            r.def_pos("p", "pos53", 3);
        });
        let scripts = vec![script("uw_m_fn", &[])];
        let plan = plan(&fns, &scripts, &pools());
        let window = plan.window("uw_m_fn").expect("window");
        assert_eq!((window.text_mints, window.pos_mints), (1, 1), "{window:?}");
        assert_eq!((window.text_need, window.pos_need), (1, 1), "one live def each kind, got {window:?}");

        // A mint its bind def consumes stays consumed: no extra, need is the def.
        let fns = recorded("uw_m_bound", |r| {
            r.note_mint(RegKind::Text, "s27");
            r.def_text("t", "s27", 2);
        });
        let fun = &fns[0];
        assert_eq!(fun.extra_mint_count(RegKind::Text), 0);
        let info = fn_info(fun, &pools());
        assert_eq!((info.text_mints, info.text_need), (0, 1));
    }

    #[test]
    fn sequential_locals_do_not_sum() {
        // Two distinct defs that never overlap are a need of one, not two.
        let fns = recorded("uw_m_seq", |r| {
            let a = r.def_text("a", "s27", 2);
            r.record_use_reg(a);
            let b = r.def_text("b", "s28", 3);
            r.record_use_reg(b);
        });
        let scripts = vec![script("uw_m_seq", &[])];
        let plan = plan(&fns, &scripts, &pools());
        assert_eq!(plan.window("uw_m_seq").expect("window").text_need, 1);
    }

    #[test]
    fn a_local_live_around_a_loop_body_overlaps_the_bodies_local() {
        let fns = recorded("uw_m_loop", |r| {
            let a = r.def_text("a", "s27", 2);
            r.begin_loop(3);
            let b = r.def_text("b", "s28", 4);
            r.record_use_reg(a);
            r.record_use_reg(b);
            r.end_loop();
            r.record_use_reg(a);
        });
        let scripts = vec![script("uw_m_loop", &[])];
        let plan = plan(&fns, &scripts, &pools());
        assert_eq!(plan.window("uw_m_loop").expect("window").text_need, 2, "a spans the loop, b lives inside it");
    }

    #[test]
    fn sequential_ephemeral_mints_do_not_sum() {
        // The `alex_story` shape (W6-1 evidence): one `fn` mints eleven
        // ephemeral texts one after another, each consumed at once. Lifetime
        // counting charged 11 against a pool of 5; liveness charges only what
        // is simultaneously open — here the five mention segments that the
        // rotating reuse keeps open at the busiest point (conservative bound).
        let mut ops = Vec::new();
        for i in 0..11 {
            let reg = ["s27", "s28", "s29", "s36", "s37"][i % 5];
            ops.push(raw_op("str_store_string", vec![Arg::Name(reg.to_owned()), Arg::Text("\"@x\"".to_owned())]));
            ops.push(raw_op("overlay_set_text", vec![Arg::Local(":line".to_owned()), Arg::Name(reg.to_owned())]));
        }
        let fns = recorded("uw_m_show", |r| {
            for _ in 0..11 {
                r.note_mint(RegKind::Text, "s27");
            }
        });
        let scripts = vec![("uw_m_show".to_owned(), ops)];
        let plan = plan(&fns, &scripts, &pools());
        let window = plan.window("uw_m_show").expect("window");
        assert_eq!(window.text_mints, 11, "lifetime diagnostic stays, got {window:?}");
        assert_eq!(window.text_need, 5, "five registers' mention segments open at once, got {window:?}");
        assert!(plan.warnings(&[]).is_empty(), "{:?}", plan.warnings(&[]));
    }

    #[test]
    fn exact_mint_deaths_replace_mention_segments() {
        // W9-6: two sequential ephemeral texts, each dead before the next is
        // minted. Their ops mention segments overlap (peak 2, the old bound),
        // but the exact intervals never do — and with exact deaths on both
        // registers the segments are replaced, so the need is 1.
        let fns = recorded("uw_m_fn", |r| {
            let a = r.note_mint(RegKind::Text, "s27");
            r.record_mint_dead(a);
            let b = r.note_mint(RegKind::Text, "s28");
            r.record_mint_dead(b);
        });
        let mention = |reg: &str| raw_op("display_message", vec![Arg::Name(reg.to_owned())]);
        let scripts = vec![(
            "uw_m_fn".to_owned(),
            vec![mention("s27"), mention("s28"), mention("s27"), mention("s28")],
        )];
        let plan = plan(&fns, &scripts, &pools());
        let window = plan.window("uw_m_fn").expect("window");
        assert_eq!(window.text_mints, 2, "{window:?}");
        assert_eq!(window.text_need, 1, "exact sequential deaths, not the segment peak, got {window:?}");
        assert!(plan.warnings(&[]).is_empty(), "{:?}", plan.warnings(&[]));
    }

    #[test]
    fn overlapping_exact_mints_count_and_a_bound_mint_does_not() {
        // Two mints live at once (both dead after the second opens) are a
        // need of two even when no ops carry the pressure.
        let fns = recorded("uw_m_fn", |r| {
            let a = r.note_mint(RegKind::Text, "s27");
            let b = r.note_mint(RegKind::Text, "s28");
            r.record_mint_dead(b);
            r.record_mint_dead(a);
        });
        let scripts = vec![("uw_m_fn".to_owned(), Vec::new())];
        let plan = plan(&fns, &scripts, &pools());
        let window = plan.window("uw_m_fn").expect("window");
        assert_eq!((window.text_mints, window.text_need), (2, 2), "{window:?}");

        // K1: a mint its bind def consumes is the def — counted once, as the
        // named interval, never as def + mint.
        let fns = recorded("uw_m_bound", |r| {
            r.note_mint(RegKind::Text, "s27");
            let t = r.def_text("t", "s27", 2);
            r.record_use_reg(t);
        });
        let info = fn_info(&fns[0], &pools());
        assert_eq!((info.text_mints, info.text_need), (0, 1), "{info:?}");
    }

    #[test]
    fn exact_mint_live_across_a_call_reserves_against_the_callee() {
        // The mint opens before the call and dies after it, so it is live
        // across: the callee's window starts one register in.
        let mut fns = recorded("uw_m_caller", |r| {
            let a = r.note_mint(RegKind::Pos, "pos53");
            r.record_call("script_uw_m_callee", 3);
            r.record_mint_dead(a);
        });
        fns.extend(recorded("uw_m_callee", |_r| {}));
        let scripts = vec![script("uw_m_caller", &["uw_m_callee"]), script("uw_m_callee", &[])];
        let plan = plan(&fns, &scripts, &pools());
        assert_eq!(plan.window("uw_m_caller").expect("caller").pos_range, 0..1);
        assert_eq!(
            plan.window("uw_m_callee").expect("callee").pos_range,
            1..1,
            "entry counts the exact mint live across the call"
        );
    }

    #[test]
    fn a_reused_register_demotes_a_stale_mint_death_to_the_fallback() {
        // Both mints name s27: the second mint reused the register inside
        // the first mint's span, so the first death ended a stale stack
        // entry — it is demoted to the ops segment bound (peak 1) instead
        // of an exact interval overlapping the second mint (would read 2).
        let fns = recorded("uw_m_fn", |r| {
            let a = r.note_mint(RegKind::Text, "s27");
            let b = r.note_mint(RegKind::Text, "s27");
            r.record_mint_dead(a);
            r.record_mint_dead(b);
        });
        let scripts = vec![(
            "uw_m_fn".to_owned(),
            vec![raw_op("display_message", vec![Arg::Name("s27".to_owned())])],
        )];
        let plan = plan(&fns, &scripts, &pools());
        let window = plan.window("uw_m_fn").expect("window");
        assert_eq!(window.text_mints, 2, "{window:?}");
        assert_eq!(window.text_need, 1, "fallback segment, not the stale exact overlap, got {window:?}");
    }

    #[test]
    fn simultaneous_ephemeral_mints_from_ops_count() {
        // Two staging texts alive together (then copied into channel regs)
        // plus the first copy destination: three mention segments overlap.
        let mut fns = recorded("uw_m_fn", |r| {
            r.note_mint(RegKind::Text, "s27");
            r.note_mint(RegKind::Text, "s28");
        });
        fns.extend(recorded("uw_m_callee", |_r| {}));
        let ops = vec![
            raw_op("str_store_string", vec![Arg::Name("s27".to_owned()), Arg::Text("\"@left\"".to_owned())]),
            raw_op("str_store_string", vec![Arg::Name("s28".to_owned()), Arg::Text("\"@right\"".to_owned())]),
            raw_op("str_store_string_reg", vec![Arg::Name("s37".to_owned()), Arg::Name("s27".to_owned())]),
            raw_op("str_store_string_reg", vec![Arg::Name("s36".to_owned()), Arg::Name("s28".to_owned())]),
            call_op("uw_m_callee"),
        ];
        let scripts = vec![("uw_m_fn".to_owned(), ops), script("uw_m_callee", &[])];
        let plan = plan(&fns, &scripts, &pools());
        let window = plan.window("uw_m_fn").expect("window");
        assert_eq!(window.text_mints, 2, "{window:?}");
        assert_eq!(window.text_need, 3, "s27 + s28 + first copy dest s37 overlap, got {window:?}");
        assert!(plan.warnings(&[]).is_empty(), "{:?}", plan.warnings(&[]));
    }

    #[test]
    fn live_across_chain_fits_the_callee_channels() {
        // The `text_temp_calls` shape (W6-1 evidence): `show` (need 4 by ops
        // segments) calls `flip` (2 text params, limit 3, one scratch mint),
        // which calls `both` (2 params, one temp). The old chain charged the
        // caller's whole window against the callee: 4 + 1 > 3 warned on flip.
        // Live-across charges only what is held at the call — show's texts are
        // all dead (staged into the channels) by then, so flip's entry is 0.
        let mut fns = recorded("uw_m_greet", |r| {
            r.def_text("who", "s37", 4);
            r.note_mint(RegKind::Text, "s37");
        });
        fns.extend(recorded("uw_m_both", |r| {
            r.def_text("a", "s37", 8);
            r.def_text("b", "s36", 8);
            r.note_mint(RegKind::Text, "s27");
        }));
        fns.extend(recorded("uw_m_flip", |r| {
            r.def_text("a", "s37", 12);
            r.def_text("b", "s36", 12);
            r.note_mint(RegKind::Text, "s28");
            r.record_call("script_uw_m_both", 13);
        }));
        fns.extend(recorded("uw_m_show", |r| {
            let line = r.def_text("line", "s27", 17);
            r.record_use_reg(line);
            r.note_mint(RegKind::Text, "s36");
            r.note_mint(RegKind::Text, "s37");
            r.record_call("script_uw_m_greet", 20);
            let g = r.def_text("g", "s37", 21);
            r.record_use_reg(g);
            r.record_call("script_uw_m_flip", 22);
        }));
        let text_op = |dest: &str, body: &str| {
            raw_op("str_store_string", vec![Arg::Name(dest.to_owned()), Arg::Text(body.to_owned())])
        };
        let copy_op = |dst: &str, src: &str| {
            raw_op("str_store_string_reg", vec![Arg::Name(dst.to_owned()), Arg::Name(src.to_owned())])
        };
        let scripts = vec![
            ("uw_m_greet".to_owned(), vec![text_op("s37", "\"@Hello {s37} x{reg52}\"")]),
            (
                "uw_m_both".to_owned(),
                vec![
                    text_op("s27", "\"@{s37} / {s36}\""),
                    raw_op("display_message", vec![Arg::Name("s27".to_owned())]),
                ],
            ),
            (
                "uw_m_flip".to_owned(),
                vec![copy_op("s28", "s36"), copy_op("s36", "s37"), copy_op("s37", "s28"), call_op("uw_m_both")],
            ),
            (
                "uw_m_show".to_owned(),
                vec![
                    text_op("s27", "\"@Gold\""),
                    text_op("s27", "\"@{s27}!\""),
                    raw_op("display_message", vec![Arg::Name("s27".to_owned())]),
                    raw_op("str_store_troop_name", vec![Arg::Name("s36".to_owned()), Arg::Name("trp_player".to_owned())]),
                    text_op("s37", "\"@{s36}\""),
                    raw_op("call_script", vec![Arg::Name("script_uw_m_greet".to_owned()), Arg::Int(2000)]),
                    raw_op("display_message", vec![Arg::Name("s37".to_owned())]),
                    text_op("s27", "\"@left\""),
                    text_op("s28", "\"@right\""),
                    copy_op("s37", "s27"),
                    copy_op("s36", "s28"),
                    call_op("uw_m_flip"),
                ],
            ),
        ];
        let plan = plan(&fns, &scripts, &pools());
        assert!(plan.warnings(&[]).is_empty(), "{:?}", plan.warnings(&[]));
        let show = plan.window("uw_m_show").expect("show window");
        assert_eq!(show.text_need, 4, "ops segments peak at the flip staging, got {show:?}");
        let flip = plan.window("uw_m_flip").expect("flip window");
        assert_eq!((flip.text_channels, flip.text_limit, flip.text_need), (2, 3, 1), "{flip:?}");
        assert_eq!(flip.text_range, 0..1, "entry 0: show holds nothing across the flip call, got {flip:?}");
        let both = plan.window("uw_m_both").expect("both window");
        assert_eq!((both.text_need, both.text_range.clone()), (1, 0..1), "{both:?}");
    }

    #[test]
    fn cf_copies_edge_to_the_plain_function() {
        let fns = recorded("uw_m_boolfn", |_r| {});
        let scripts = vec![
            script("uw_m_caller", &["cf_uw_m_boolfn"]),
            script("cf_uw_m_boolfn", &[]),
            script("uw_m_boolfn", &[]),
        ];
        let plan = plan(&fns, &scripts, &pools());
        assert_eq!(plan.calls["uw_m_caller"], ["uw_m_boolfn"], "{:?}", plan.calls);
        assert!(plan.window("uw_m_boolfn").is_some());
    }

    #[test]
    fn no_recordings_no_plan() {
        let plan = plan(&[], &[], &pools());
        assert!(plan.windows.is_empty() && plan.recursive.is_empty());
        assert!(plan.warnings(&[]).is_empty());
    }
}
