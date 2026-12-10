//! B0.6 M1: the static register-window *plan* (report-only, no behaviour change).
//!
//! From the UIR trace ([`crate::uir`]) and the lowered scripts this builds the call
//! graph (`call_script` arguments, `script_`/`cf_` stripped as in `lower::purity`),
//! finds the recursive sets (strongly connected components: a loop of calls, or a
//! function calling itself), and gives every recorded `fn` a static window: a slice
//! of the measured text/position pools (`kit-meta/registers.toml`, [`Pools`]) sized
//! by the function's own text/pos locals. A callee's window starts after its
//! callers' windows end (longest call chain), so a caller and a callee never share a
//! register of the plan — the disjointness register minting (M2) builds on.
//!
//! Param/return channels are excluded from a window's need: text parameters travel
//! in the pool's tail registers (`lower::text`: the `k`-th parameter in the `k`-th
//! register from the end, a `-> text` answer in the last one). A `pos` parameter is
//! built again from four numbers in a register of the function's own: `pos_param`
//! records that build as a real head def (K2), and a head synthetic `pos` def — a
//! parameter read in a recording made before that hook — still counts as a param
//! need. Channel registers therefore never count towards a slice, and (K4) a
//! function's own slice is clamped to the pool prefix left after its own text
//! channels: with the real pool `s27 s28 s29 s36 s37`, a third text parameter
//! travels in `s29`, so a window of such a function may mint only `s27`/`s28` —
//! never `s29`, `s36` or `s37`. Fns with fewer text parameters reserve fewer tail
//! registers (a 1-parameter fn may use `s29` and `s36`, just not `s37`).
//!
//! Validation is report-only in this step: a recursive function keeping a text/pos
//! local gets an E5-shaped warning, and a window (or call chain) that does not fit
//! its pool gets a pool-full-shaped warning. Nothing here mints a register or
//! rewrites an operation; `lower` surfaces the warnings in `finish` and M2 mints.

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
/// range end is the call-chain total (ancestors' windows plus this function's own
/// need), which is what pool capacity is checked against. For text the capacity
/// is this function's own [`FnWindow::text_limit`] (K4: the pool minus its text
/// channels), not the whole pool. `text_regs`/`pos_regs` are the Native names
/// inside the pool (empty past its end, when the chain already overflowed — the
/// warning says so); `text_regs` is additionally clamped to the prefix below
/// `text_limit`, so it never contains one of this function's channel registers.
/// M2 mints a virtual register to the register at the same offset in these lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnWindow {
    /// The plain script name (`uw_<module>_<name>`, no `script_`/`cf_` prefix).
    pub script: String,
    /// UW source line of the `fn`, 0 when unknown.
    pub line: u32,
    /// Text/pos locals of its own (channels excluded): the slice sizes. Each is
    /// the distinct recorded defs (head synthetic `pos` params included, K2)
    /// plus the recorded mint count of the kind (see `mint_counts`).
    pub text_need: usize,
    pub pos_need: usize,
    /// This function's own text parameters (distinct head channel defs, 0..=3
    /// on the real pool) and the temporary-register mint counts its needs
    /// include (the recorder's `extra_mints`, lane W5-2 — see `mint_counts`).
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
                        file: file.clone(),
                        line,
                        message: format!(
                            "E5: `{}` calls itself again (directly or through another function), but it keeps \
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
            // K4: warn when this function's own slice actually reaches into its
            // channel tail (the pool indices at/after `text_limit`), or past the
            // pool altogether. A slice that is empty (a callee holding only its
            // parameters, placed past the prefix by its callers' windows) mints
            // no channel register and does not warn.
            let overlaps_channels = w.text_channels > 0
                && w.text_range.end > w.text_range.start
                && w.text_range.start < self.pool_lens.0
                && w.text_range.end > w.text_limit;
            let past_pool = w.text_range.end > self.pool_lens.0;
            if overlaps_channels || past_pool {
                let message = if overlaps_channels {
                    format!(
                        "E5: `{}` needs {} text registers in its window (its call chain needs {}), but the \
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
                        "E5: `{}` needs {} text registers in its window (its call chain needs {}), but the \
                         text pool has only {} string registers: the pool is full; keep fewer texts alive \
                         across calls, or keep one in a `var … : text`",
                        w.script,
                        w.text_need,
                        w.text_range.end,
                        self.pool_lens.0
                    )
                };
                out.push(Error { file: file.clone(), line, message, ..Default::default() });
            }
            if w.pos_range.end > self.pool_lens.1 {
                out.push(Error {
                    file,
                    line,
                    message: format!(
                        "E5: `{}` needs {} pos registers in its window (its call chain needs {}), but the \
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
    text_need: usize,
    pos_need: usize,
    /// Distinct head text channel defs (its text parameters, 0..=3).
    text_channels: usize,
    /// Recorded temporary-register mints per kind (lane W5-2 `extra_mints`,
    /// see `mint_counts`): needs are the counted defs plus these.
    text_mints: usize,
    pos_mints: usize,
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

/// The temporary text/pos register mints recorded for `fun` (lane W5-2): the
/// recorder's `extra_mints` — mints no bind def consumed (`str_reg`/`pos_reg`
/// temporaries that never became a named local, so they never appear as defs
/// in `fun.regs` yet M2 must give them window registers too). Needs are the
/// counted defs plus these extras (the recorder's mint invariant).
fn mint_counts(fun: &UirFn) -> (usize, usize) {
    (
        fun.extra_mint_count(RegKind::Text) as usize,
        fun.extra_mint_count(RegKind::Pos) as usize,
    )
}

/// One recorded function's needs: its distinct text/pos defs (channels excluded,
/// K2 head synthetic `pos` params included) plus its mint counts, and its first
/// held text/pos for messages.
fn fn_info(fun: &UirFn, pools: &Pools) -> FnInfo {
    let (text_mints, pos_mints) = mint_counts(fun);
    fn_info_with_mints(fun, pools, text_mints, pos_mints)
}

/// [`fn_info`] with explicit mint counts (kept separate so a test can pin the
/// defs + mints arithmetic without a recorder).
fn fn_info_with_mints(fun: &UirFn, pools: &Pools, text_mints: usize, pos_mints: usize) -> FnInfo {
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
    info.text_need = text_defs.len() + text_mints;
    info.pos_need = pos_defs.len() + pos_mints;
    info
}

/// Strongly connected components (Kosaraju, iterative) over `nodes`; each
/// component is one recursive-always-together set of scripts.
fn components(nodes: &BTreeSet<String>, edges: &BTreeMap<String, BTreeSet<String>>) -> Vec<Vec<String>> {
    fn visit(
        node: &str,
        edges: &BTreeMap<String, BTreeSet<String>>,
        seen: &mut BTreeSet<String>,
        order: &mut Vec<String>,
    ) {
        if !seen.insert(node.to_owned()) {
            return;
        }
        if let Some(next) = edges.get(node) {
            for callee in next.clone() {
                visit(&callee, edges, seen, order);
            }
        }
        order.push(node.to_owned());
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut order: Vec<String> = Vec::new();
    for node in nodes {
        visit(node, edges, &mut seen, &mut order);
    }
    // Reverse graph, then walk it in reverse finishing order.
    let mut reverse: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (from, tos) in edges {
        for to in tos {
            reverse.entry(to.clone()).or_default().insert(from.clone());
        }
    }
    fn gather(
        node: &str,
        reverse: &BTreeMap<String, BTreeSet<String>>,
        seen: &mut BTreeSet<String>,
        into: &mut Vec<String>,
    ) {
        if !seen.insert(node.to_owned()) {
            return;
        }
        into.push(node.to_owned());
        if let Some(next) = reverse.get(node) {
            for caller in next.clone() {
                gather(&caller, reverse, seen, into);
            }
        }
    }
    let mut assigned: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    for node in order.iter().rev() {
        if assigned.contains(node) {
            continue;
        }
        let mut comp = Vec::new();
        gather(node, &reverse, &mut assigned, &mut comp);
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
                old.text_channels = old.text_channels.max(got.text_channels);
                old.text_mints = old.text_mints.max(got.text_mints);
                old.pos_mints = old.pos_mints.max(got.pos_mints);
                if old.held.is_none() {
                    old.held = got.held;
                }
            }
            None => {
                infos.insert(fun.name.clone(), got);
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
    // Window offsets over the condensation: a component's offset is past every
    // caller's window, so ancestor and descendant windows never overlap.
    let need_of = |comp: &[String], text: bool| -> usize {
        comp.iter()
            .map(|n| infos.get(n).map_or(0, |info| if text { info.text_need } else { info.pos_need }))
            .max()
            .unwrap_or(0)
    };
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
    let offsets = |text: bool| -> Vec<usize> {
        let mut offset = vec![0usize; comps.len()];
        for &comp in &topo {
            offset[comp] = preds[comp]
                .iter()
                .map(|&p| offset[p] + need_of(&comps[p], text))
                .max()
                .unwrap_or(0);
        }
        offset
    };
    let text_offsets = offsets(true);
    let pos_offsets = offsets(false);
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
            let text_slice = text_range.start..text_free_end;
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
        let mut fns = recorded("uw_m_caller", |r| {
            r.def_text("a", "s27", 2);
            r.def_text("b", "s28", 3);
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
        assert!(warnings[0].message.contains("E5"), "{}", warnings[0].message);
        assert!(warnings[0].message.contains("calls itself again"), "{}", warnings[0].message);
        assert!(warnings[0].message.contains("the text 't'"), "{}", warnings[0].message);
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
            r.def_text("a", "s27", 2);
            r.def_text("b", "s28", 3);
            r.def_pos("p", "pos53", 4);
            r.def_pos("q", "pos54", 5);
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
        // A chain can overflow a pool no single function does.
        let mut fns = recorded("uw_m_outer", |r| {
            r.def_text("a", "s27", 2);
        });
        fns.extend(recorded("uw_m_inner", |r| {
            r.def_text("b", "s28", 2);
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
            r.def_pos("p", "pos53", 2);
            r.record_use(RegKind::Pos, "pos53", "p", 3);
            r.def_pos("q", "pos54", 4);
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
            r.def_text("t1", "s27", 4);
            r.def_text("t2", "s28", 5);
            r.def_text("t3", "s27", 6); // distinct def, register reused later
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
            r.def_text("t1", "s27", 4);
            r.def_text("t2", "s28", 5);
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
            r.def_text("t1", "s27", 4);
            r.def_text("t2", "s28", 5);
            r.def_text("t3", "s29", 6);
            r.def_text("t4", "s36", 7);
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
        // The caller's window fills the pool, so the callee's (empty) slice sits
        // past its channel-free prefix — but it mints nothing, so no K4 warning:
        // only a slice reaching into its own channel tail warns.
        let mut fns = recorded("uw_m_outer", |r| {
            r.record_call("script_uw_m_inner", 2);
            r.def_text("a", "s27", 3);
            r.def_text("b", "s28", 3);
            r.def_text("c", "s29", 3);
            r.def_text("d", "s36", 3);
            r.def_text("e", "s37", 3);
        });
        fns.extend(recorded("uw_m_inner", |r| {
            r.def_text("p", "s37", 2);
            r.def_text("q", "s36", 2);
        }));
        let scripts = vec![script("uw_m_outer", &["uw_m_inner"]), script("uw_m_inner", &[])];
        let plan = plan(&fns, &scripts, &pools());
        let inner = plan.window("uw_m_inner").expect("inner window");
        assert_eq!((inner.text_channels, inner.text_need), (2, 0));
        assert_eq!(inner.text_range, 5..5, "placed past the caller's full window");
        assert!(inner.text_regs.is_empty());
        assert!(plan.warnings(&[]).is_empty(), "{:?}", plan.warnings(&[]));
    }

    #[test]
    fn needs_include_mint_counts() {
        // W5-2 (landed): needs are distinct recorded defs + the recorder's
        // unconsumed mints (`extra_mints`). An ephemeral mint no bind def
        // consumed is an extra register the window must hold.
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
        assert_eq!((window.text_need, window.pos_need), (2, 2), "1 def + 1 extra mint each kind");

        // A mint its bind def consumes is counted once, as the def (no double).
        let fns = recorded("uw_m_bound", |r| {
            r.note_mint(RegKind::Text, "s27");
            r.def_text("t", "s27", 2);
        });
        let fun = &fns[0];
        assert_eq!(fun.extra_mint_count(RegKind::Text), 0);
        let info = fn_info(fun, &pools());
        assert_eq!((info.text_mints, info.text_need), (0, 1));

        // And the arithmetic itself, mints fed in explicitly.
        let with_mints = fn_info_with_mints(&fns[0], &pools(), 2, 3);
        assert_eq!(
            (with_mints.text_need, with_mints.pos_need),
            (3, 3),
            "1 text def + 2 mints, 0 pos defs + 3 mints"
        );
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
