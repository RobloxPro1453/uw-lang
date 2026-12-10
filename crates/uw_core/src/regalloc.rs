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
//! register from the end, a `-> text` answer in the last one) and a `pos` parameter
//! is built again from four numbers (its first read shows up only as a synthetic
//! recorder def). Channel registers therefore never count towards a slice.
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

    /// The text param/return channel registers (Native names): the pool's tail,
    /// mirroring `lower::text` (`text_param_max` = pool size − 2, the `k`-th text
    /// parameter in the `k`-th register from the end). A `-> text` answer uses the
    /// first of these, so the return channel is inside this set.
    pub fn text_channel_regs(&self) -> BTreeSet<String> {
        let channels = self.text.len().saturating_sub(2).min(self.text.len());
        self.text[self.text.len() - channels..]
            .iter()
            .map(|n| format!("s{n}"))
            .collect()
    }
}

/// One function's slice of the pools: where its text/pos locals may live.
///
/// `text_range`/`pos_range` are indices into [`Pools::text`]/[`Pools::pos`]; the
/// range end is the call-chain total (ancestors' windows plus this function's own
/// need), which is what pool capacity is checked against. `text_regs`/`pos_regs`
/// are the Native names inside the pool (empty past its end, when the chain already
/// overflowed — the warning says so). M2 mints a virtual register to the register
/// at the same offset in these lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnWindow {
    /// The plain script name (`uw_<module>_<name>`, no `script_`/`cf_` prefix).
    pub script: String,
    /// UW source line of the `fn`, 0 when unknown.
    pub line: u32,
    /// Text/pos locals of its own (channels excluded): the slice sizes.
    pub text_need: usize,
    pub pos_need: usize,
    /// Pool-index slices `[start, start + need)`; `end` is the chain total.
    pub text_range: std::ops::Range<usize>,
    pub pos_range: std::ops::Range<usize>,
    /// Native register names minted for the slice (clamped to the pool).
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
            if w.text_range.end > self.pool_lens.0 {
                out.push(Error {
                    file: file.clone(),
                    line,
                    message: format!(
                        "E5: `{}` needs {} text registers in its window (its call chain needs {}), but the \
                         text pool has only {} string registers: the pool is full; keep fewer texts alive \
                         across calls, or keep one in a `var … : text`",
                        w.script,
                        w.text_need,
                        w.text_range.end,
                        self.pool_lens.0
                    ),
                    ..Default::default()
                });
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

/// One recorded function's needs: its text/pos locals (channels and synthetic
/// recorder defs excluded) and its first held text/pos for messages.
fn fn_info(fun: &UirFn, pools: &Pools) -> FnInfo {
    let channels = pools.text_channel_regs();
    let mut at_head: BTreeMap<VReg, bool> = BTreeMap::new();
    let mut head = true;
    defs_at_head(&fun.body, &mut head, &mut at_head);
    let mut info = FnInfo { line: fun.line, ..Default::default() };
    for reg in &fun.regs {
        if info.held.is_none() {
            let name = if reg.name.is_empty() { reg.native.as_str() } else { reg.name.as_str() };
            info.held = Some(match reg.kind {
                RegKind::Text => format!("the text '{name}'"),
                RegKind::Pos => format!("the pos '{name}'"),
            });
        }
        // A synthetic def is a use whose definition lowering never showed the
        // recorder (a pos parameter read, a text read from outside the hooks):
        // a channel/external value, never a local of the window.
        if reg.synthetic {
            continue;
        }
        match reg.kind {
            RegKind::Text => {
                let channel = at_head.get(&reg.reg).copied().unwrap_or(false) && channels.contains(&reg.native);
                if !channel {
                    info.text_need += 1;
                }
            }
            RegKind::Pos => info.pos_need += 1,
        }
    }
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
            FnWindow {
                script: script.clone(),
                line: info.line,
                text_need: info.text_need,
                pos_need: info.pos_need,
                text_regs: slice(&text_range, false),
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
