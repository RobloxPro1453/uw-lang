//! Loading and validating `uw-flow/1` files. No drawing code here.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

pub const SCHEMA_TEXT: &str = include_str!("../data/uw-flow-1.schema.json");
pub const DEMO_TEXT: &str = include_str!("../data/demo.json");

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Goes {
    pub op: String,
    pub to: String,
}

/// One statement of game code (optional fields, added to uw-flow/1 on 2026-11-15).
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Stmt {
    pub op: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub not: bool,
    #[serde(default)]
    pub or_next: bool,
    #[serde(default)]
    pub text_tr: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Opt {
    pub index: i64,
    pub id: String,
    pub text: String,
    pub conditional: bool,
    pub goes_to: Vec<Goes>,
    /// when the button is shown (empty = always)
    #[serde(default)]
    pub condition: Vec<Stmt>,
    /// what pressing it does
    #[serde(default)]
    pub does: Vec<Stmt>,
}

/// Unknown fields are ignored by serde on purpose (format only ever grows).
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Node {
    pub id: String,
    pub kind: String,
    pub index: i64,
    pub text: String,
    pub source: String,
    pub stub: bool,
    pub on_enter_goes_to: Vec<Goes>,
    pub options: Vec<Opt>,
    #[serde(default)]
    pub text_tr: Option<String>,
    /// plain Turkish: one line / a few sentences / yuksek|orta|dusuk
    #[serde(default)]
    pub summary_tr: String,
    #[serde(default)]
    pub detail_tr: String,
    #[serde(default)]
    pub confidence: String,
    #[serde(default)]
    pub on_enter_does: Vec<Stmt>,
    #[serde(default)]
    pub changed: Option<String>,
    /// BFS depth from the entry points (see `enrich_flow` for the exact rules); 0 = entry.
    #[serde(default)]
    pub level: i64,
    /// Family/component cluster id (see `compute_clusters`); `comp0`, `comp0:x_town`, ...
    #[serde(default)]
    pub cluster: String,
    /// True when nothing (except possibly itself) points at this node and it points
    /// somewhere: this node can be a starting point of a walk through the graph.
    #[serde(default)]
    pub is_entry: bool,
    /// True for isolated nodes and for nodes no entry point can reach.
    #[serde(default)]
    pub is_orphan: bool,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub op: String,
    pub via_option: Option<String>,
    pub option_index: Option<i64>,
    #[serde(default)]
    pub changed: Option<String>,
    /// True when BFS level assignment first discovered the target through this edge;
    /// false for cross-links, parallel duplicates and self-loops.
    #[serde(default)]
    pub is_tree_edge: bool,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Root {
    pub id: String,
    pub why: String,
}

/// Metadata of one cluster (see `compute_clusters`): enough for the UI to draw a
/// labelled group box without re-deriving anything.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct ClusterMeta {
    pub id: String,
    /// Human label: title-cased family prefix (`x_town` -> "X Town"), else `Component N`.
    pub label: String,
    pub node_count: usize,
    /// Distinct node kinds in the cluster, sorted.
    pub kinds: Vec<String>,
    pub min_level: i64,
    pub max_level: i64,
}

/// Whole-graph structure summary, derived generically from ids/kinds/edges only.
/// `orphans` = isolated nodes plus nodes unreachable from any entry point
/// (excluding the entries themselves); `unreachable` is the plain unreachable set
/// (it contains every orphan except that entries are by definition reachable).
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct FlowSummary {
    pub node_count: usize,
    pub edge_count: usize,
    pub max_level: i64,
    /// Ids of entry points (zero inbound excluding self-loops, some outbound),
    /// menu-kind first, then node order.
    pub entry_points: Vec<String>,
    pub orphans: Vec<String>,
    pub unreachable: Vec<String>,
    pub component_count: usize,
    pub cluster_count: usize,
    pub by_kind: BTreeMap<String, usize>,
    pub clusters: Vec<ClusterMeta>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
struct RawFlow {
    roots: Vec<Root>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    #[serde(default)]
    impact: Vec<Root>,
}

/// A loaded file plus lookup tables.
pub struct Flow {
    pub roots: Vec<Root>,
    pub nodes: Vec<Node>,
    /// Edges whose both ends exist.
    pub edges: Vec<(usize, usize, Edge)>,
    pub impact: Vec<Root>,
    pub by_id: HashMap<String, usize>,
    pub out_edges: Vec<Vec<usize>>,
    pub in_edges: Vec<Vec<usize>>,
    /// Unique children (targets) per node, in edge order, self-loops removed.
    pub children: Vec<Vec<usize>>,
}

pub fn op_label(op: &str) -> String {
    match op {
        "jump_to_menu" => "açar".into(),
        "change_screen_map" => "dünya haritası".into(),
        "change_screen_return" => "menüyü kapatır".into(),
        "call_script" => "çalıştırır".into(),
        "start_presentation" => "gösterir".into(),
        "jump_to_scene" | "set_jump_mission" => "sahne başlatır".into(),
        o if o.starts_with("change_screen_") => format!("ekran: {}", &o["change_screen_".len()..]),
        o => o.to_string(),
    }
}

/// Parse text, check version, validate with the JSON Schema, build the tables.
/// The error is a message for the person, never a panic.
pub fn parse_flow(text: &str) -> Result<Flow, String> {
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Dosya geçerli bir JSON değil: {e}"))?;
    let obj = value
        .as_object()
        .ok_or("Dosyanın en üstünde bir JSON nesnesi olmalı (`{ ... }`).")?;
    match obj.get("format") {
        None => return Err("`format` alanı eksik: dosya `uw-flow/1` biçiminde olmalı.".into()),
        Some(Value::String(f)) if f == "uw-flow/1" => {}
        Some(Value::String(f)) => {
            return Err(format!(
                "Bu dosya daha yeni bir biçimde ({f}), uygulamayı güncelle."
            ))
        }
        Some(_) => return Err("`format` alanı metin olmalı (`\"uw-flow/1\"`).".into()),
    }
    let schema: Value = serde_json::from_str(SCHEMA_TEXT).map_err(|e| e.to_string())?;
    let validator = jsonschema::validator_for(&schema).map_err(|e| e.to_string())?;
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .take(6)
        .map(|e| {
            let p = e.instance_path().to_string();
            let p = if p.is_empty() { "(kök)".to_string() } else { p };
            format!("• {p}: {}", describe_error(&e.to_string()))
        })
        .collect();
    if !errors.is_empty() {
        return Err(format!(
            "Dosya `uw-flow/1` şemasına uymuyor:\n{}",
            errors.join("\n")
        ));
    }
    let raw: RawFlow = serde_json::from_value(value).map_err(|e| format!("Dosya okunamadı: {e}"))?;
    build(raw)
}

fn describe_error(m: &str) -> String {
    // jsonschema already says things like `"nodes" is a required property`.
    if let Some(name) = m.strip_suffix(" is a required property") {
        return format!("zorunlu alan eksik: {name}");
    }
    m.to_string()
}

fn build(raw: RawFlow) -> Result<Flow, String> {
    let mut by_id = HashMap::new();
    for (i, n) in raw.nodes.iter().enumerate() {
        if by_id.insert(n.id.clone(), i).is_some() {
            return Err(format!(
                "nodes[{i}].id: `{}` birden fazla düğümde kullanılmış; kimlikler tekil olmalı.",
                n.id
            ));
        }
    }
    let mut edges = Vec::new();
    let mut out_edges = vec![Vec::new(); raw.nodes.len()];
    let mut in_edges = vec![Vec::new(); raw.nodes.len()];
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); raw.nodes.len()];
    for e in raw.edges {
        match (by_id.get(&e.from), by_id.get(&e.to)) {
            (Some(&a), Some(&b)) => {
                let k = edges.len();
                out_edges[a].push(k);
                in_edges[b].push(k);
                if a != b && !children[a].contains(&b) {
                    children[a].push(b);
                }
                edges.push((a, b, e));
            }
            _ => eprintln!("uyarı: ok çizilmedi, uç bulunamadı: {} -> {}", e.from, e.to),
        }
    }
    let mut flow = Flow {
        roots: raw.roots,
        nodes: raw.nodes,
        edges,
        impact: raw.impact,
        by_id,
        out_edges,
        in_edges,
        children,
    };
    enrich_flow(&mut flow);
    Ok(flow)
}

/// Kind priority for entry/root ordering: menus first, real nodes before stubs.
fn kind_rank(kind: &str, stub: bool) -> (u8, u8) {
    (if kind == "menu" { 0 } else { 1 }, if stub { 1 } else { 0 })
}

/// In/out degree per node, ignoring self-loops (a self-loop neither makes its node
/// hosted nor keeps it from being a root of its component).
fn degrees_excl_self(n: usize, edges: &[(usize, usize, Edge)]) -> (Vec<usize>, Vec<usize>) {
    let mut indeg = vec![0usize; n];
    let mut outdeg = vec![0usize; n];
    for &(a, b, _) in edges {
        if a != b {
            outdeg[a] += 1;
            indeg[b] += 1;
        }
    }
    (indeg, outdeg)
}

/// Entry points: zero inbound (excluding self-loops) and at least one outbound.
/// Ordered kind-prioritised (menu kind when present, non-stub first), then node order.
fn ordered_entries(nodes: &[Node], indeg: &[usize], outdeg: &[usize]) -> Vec<usize> {
    let mut v: Vec<usize> =
        (0..nodes.len()).filter(|&i| indeg[i] == 0 && outdeg[i] > 0).collect();
    v.sort_by_key(|&i| (kind_rank(&nodes[i].kind, nodes[i].stub), i));
    v
}

fn bfs_drain(
    queue: &mut VecDeque<usize>,
    level: &mut [i64],
    tree: &mut [bool],
    edges: &[(usize, usize, Edge)],
    out_edges: &[Vec<usize>],
) {
    while let Some(a) = queue.pop_front() {
        for &k in &out_edges[a] {
            let b = edges[k].1;
            if b == a || level[b] >= 0 {
                continue;
            }
            level[b] = level[a] + 1;
            tree[k] = true; // first edge to discover b in BFS order
            queue.push_back(b);
        }
    }
}

/// Derives `level`, `cluster`, `is_entry`, `is_orphan` (nodes) and `is_tree_edge`
/// (edges) in place, generically from ids/kinds/edges — nothing mod-specific.
///
/// Level rule: entry points (see `ordered_entries`) seed a multi-source BFS at
/// level 0, so in a diamond A->B, A->C, B->D, C->D the levels are 0,1,1,2 and the
/// edge that first discovers each node is its tree edge. Components no entry can
/// reach (cycles, disconnected pieces, isolated nodes) are then seeded one at a
/// time: the best root of the still-unreached set (menu kind, then non-stub, then
/// node order) gets `(current maximum level) + 1` (0 when nothing is assigned yet)
/// and BFS continues from it. Hence unreachable pieces always sit *below* the main
/// tree instead of interleaving with it, and the assignment is fully deterministic.
fn enrich_flow(flow: &mut Flow) {
    let n = flow.nodes.len();
    if n == 0 {
        return;
    }
    let (indeg, outdeg) = degrees_excl_self(n, &flow.edges);
    let entries = ordered_entries(&flow.nodes, &indeg, &outdeg);
    let entry_set: HashSet<usize> = entries.iter().copied().collect();

    let mut level = vec![-1i64; n];
    let mut tree = vec![false; flow.edges.len()];
    let mut queue: VecDeque<usize> = VecDeque::new();
    for &e in &entries {
        level[e] = 0;
        queue.push_back(e);
    }
    bfs_drain(&mut queue, &mut level, &mut tree, &flow.edges, &flow.out_edges);
    // Snapshot: what the entries themselves can reach (for orphan flags below).
    let reached_from_entry: Vec<bool> = level.iter().map(|&l| l >= 0).collect();

    while let Some(root) = (0..n)
        .filter(|&i| level[i] < 0)
        .min_by_key(|&i| (kind_rank(&flow.nodes[i].kind, flow.nodes[i].stub), i))
    {
        level[root] = level.iter().copied().max().map(|m| m + 1).unwrap_or(0);
        queue.push_back(root);
        bfs_drain(&mut queue, &mut level, &mut tree, &flow.edges, &flow.out_edges);
    }

    let clusters = compute_clusters(&flow.nodes, &flow.edges);
    for i in 0..n {
        flow.nodes[i].level = level[i];
        flow.nodes[i].cluster = clusters[i].clone();
        flow.nodes[i].is_entry = entry_set.contains(&i);
        flow.nodes[i].is_orphan = (indeg[i] == 0 && outdeg[i] == 0)
            || (!reached_from_entry[i] && !entry_set.contains(&i));
    }
    for (k, (_, _, e)) in flow.edges.iter_mut().enumerate() {
        e.is_tree_edge = tree[k];
    }
}

/// Weakly-connected components (direction ignored, self-loops ignored), numbered
/// `0, 1, ...` in order of their first (lowest-index) member. Members sorted.
fn weak_components(n: usize, edges: &[(usize, usize, Edge)]) -> (Vec<usize>, Vec<Vec<usize>>) {
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b, _) in edges {
        if a != b {
            adj[a].push(b);
            adj[b].push(a);
        }
    }
    let mut comp_of = vec![usize::MAX; n];
    let mut comps: Vec<Vec<usize>> = Vec::new();
    for s in 0..n {
        if comp_of[s] != usize::MAX {
            continue;
        }
        let ci = comps.len();
        let mut members = vec![s];
        comp_of[s] = ci;
        let mut stack = vec![s];
        while let Some(a) = stack.pop() {
            for &b in &adj[a] {
                if comp_of[b] == usize::MAX {
                    comp_of[b] = ci;
                    members.push(b);
                    stack.push(b);
                }
            }
        }
        members.sort_unstable();
        comps.push(members);
    }
    (comp_of, comps)
}

/// Label tokens of a node id for family grouping: `normalize_ref` form (known
/// prefixes such as `menu_`/`script_` stripped, lowercased), split on any
/// non-alphanumeric, trailing all-digit tokens dropped (`town_12` -> `[town]`).
fn family_tokens(id: &str) -> Vec<String> {
    let norm = crate::engine::normalize_ref(id);
    let mut toks: Vec<String> = norm
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    while matches!(toks.last(), Some(t) if t.chars().all(|c| c.is_ascii_digit())) {
        toks.pop();
    }
    toks
}

/// Cluster id per node: within each weak component, the longest token prefix of
/// the node's (digit-stripped) id shared by at least 3 labels of that component
/// becomes its family, giving `comp{ci}:{prefix}`; nodes without such a family
/// keep the plain component id `comp{ci}`. Deterministic, label-derived only.
fn compute_clusters(nodes: &[Node], edges: &[(usize, usize, Edge)]) -> Vec<String> {
    let (_, comps) = weak_components(nodes.len(), edges);
    let mut out = vec![String::new(); nodes.len()];
    for (ci, members) in comps.iter().enumerate() {
        let comp_id = format!("comp{ci}");
        let toks: Vec<Vec<String>> =
            members.iter().map(|&i| family_tokens(&nodes[i].id)).collect();
        let mut counts: BTreeMap<Vec<String>, usize> = BTreeMap::new();
        for t in &toks {
            for l in 1..=t.len() {
                *counts.entry(t[..l].to_vec()).or_insert(0) += 1;
            }
        }
        for (pos, &i) in members.iter().enumerate() {
            let t = &toks[pos];
            let mut family: Option<String> = None;
            for l in (1..=t.len()).rev() {
                if counts.get(&t[..l].to_vec()).copied().unwrap_or(0) >= 3 {
                    family = Some(t[..l].join("_"));
                    break;
                }
            }
            out[i] = match family {
                Some(f) => format!("{comp_id}:{f}"),
                None => comp_id.clone(),
            };
        }
    }
    out
}

fn cluster_label(id: &str) -> String {
    if let Some((_, fam)) = id.split_once(':') {
        let title: Vec<String> = fam
            .split('_')
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut c = w.chars();
                match c.next() {
                    Some(first) => first.to_ascii_uppercase().to_string() + c.as_str(),
                    None => String::new(),
                }
            })
            .collect();
        if !title.is_empty() {
            return title.join(" ");
        }
    }
    if let Some(rest) = id.strip_prefix("comp") {
        if let Ok(k) = rest.parse::<usize>() {
            return format!("Component {}", k + 1);
        }
    }
    id.to_string()
}

/// Metadata per cluster of `flow`, in first-appearance (node) order. Works on any
/// `Flow`; when the stored per-node cluster ids are absent they are re-derived.
pub fn cluster_metas(flow: &Flow) -> Vec<ClusterMeta> {
    if flow.nodes.is_empty() {
        return Vec::new();
    }
    let ids: Vec<String> = if flow.nodes.iter().any(|n| n.cluster.is_empty()) {
        compute_clusters(&flow.nodes, &flow.edges)
    } else {
        flow.nodes.iter().map(|n| n.cluster.clone()).collect()
    };
    let mut metas: Vec<ClusterMeta> = Vec::new();
    let mut kind_sets: Vec<BTreeSet<String>> = Vec::new();
    let mut pos: HashMap<String, usize> = HashMap::new();
    for (i, node) in flow.nodes.iter().enumerate() {
        let at = *pos.entry(ids[i].clone()).or_insert_with(|| {
            metas.push(ClusterMeta {
                id: ids[i].clone(),
                label: cluster_label(&ids[i]),
                node_count: 0,
                kinds: Vec::new(),
                min_level: node.level,
                max_level: node.level,
            });
            kind_sets.push(BTreeSet::new());
            metas.len() - 1
        });
        metas[at].node_count += 1;
        metas[at].min_level = metas[at].min_level.min(node.level);
        metas[at].max_level = metas[at].max_level.max(node.level);
        kind_sets[at].insert(node.kind.clone());
    }
    for (meta, set) in metas.iter_mut().zip(kind_sets) {
        meta.kinds = set.into_iter().collect();
    }
    metas
}

/// Whole-graph summary of `flow` (see `FlowSummary`); recomputed from topology and
/// ids/kinds, so it is correct whether or not `enrich_flow` already ran.
pub fn flow_summary(flow: &Flow) -> FlowSummary {
    let n = flow.nodes.len();
    let (indeg, outdeg) = degrees_excl_self(n, &flow.edges);
    let entries = ordered_entries(&flow.nodes, &indeg, &outdeg);
    let entry_set: HashSet<usize> = entries.iter().copied().collect();

    let mut reached = vec![false; n];
    let mut queue: VecDeque<usize> = VecDeque::new();
    for &e in &entries {
        reached[e] = true;
        queue.push_back(e);
    }
    while let Some(a) = queue.pop_front() {
        for &b in &flow.children[a] {
            if !reached[b] {
                reached[b] = true;
                queue.push_back(b);
            }
        }
    }

    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    for node in &flow.nodes {
        *by_kind.entry(node.kind.clone()).or_insert(0) += 1;
    }
    let clusters = cluster_metas(flow);
    let (_, comps) = weak_components(n, &flow.edges);
    let ids_of = |set: &[usize]| set.iter().map(|&i| flow.nodes[i].id.clone()).collect::<Vec<_>>();

    let unreached: Vec<usize> = (0..n).filter(|&i| !reached[i]).collect();
    let orphans_idx: Vec<usize> = (0..n)
        .filter(|&i| {
            (indeg[i] == 0 && outdeg[i] == 0) || (!reached[i] && !entry_set.contains(&i))
        })
        .collect();

    FlowSummary {
        node_count: n,
        edge_count: flow.edges.len(),
        max_level: flow.nodes.iter().map(|x| x.level).max().unwrap_or(0),
        entry_points: ids_of(&entries),
        orphans: ids_of(&orphans_idx),
        unreachable: ids_of(&unreached),
        component_count: comps.len(),
        cluster_count: clusters.len(),
        by_kind,
        clusters,
    }
}

/// Projects the `menus` table of a decompiled mod (`crate::engine::RawopsDoc`) into this
/// module's `Flow` model, so the canvas can draw a decompiled mod's menu flow with the same
/// code paths as a `uw-flow/1` file.
///
/// Conversion rules:
/// - one non-stub `menu` node per menu id (the `Block::id` of menus-table blocks), in
///   first-appearance order, `index` = that position; `text` is the bare name (id without its
///   `menu_`/`mnu_` prefix). The real menu/option display texts are not in this document
///   (blocks carry ops only), so option text is the option token itself.
/// - options come from `menus/<menu>/<option>/condition|consequence` labels (the
///   `menus/<menu>/option <option>/...` spelling is accepted too); `conditional` is true when
///   the condition block has ops. The `<menu>/enter` block fills `on_enter_does`.
/// - edges mirror `engine`'s `menu_edges` semantics: `jump_to_menu` / `change_screen_*` ops
///   whose first operand is a string point at that string; an arg-less `change_screen_*`
///   instead points at a synthetic `screen:<rest>` stub (as `flow_json` does), because screen
///   changes carry no operand in the kit. Targets resolve to nodes by `engine::normalize_ref`
///   on both sides; unresolved ones become stub nodes whose kind comes from the id prefix
///   (`script`/`mst`/`scn`/`prsnt`/`menu`/`screen:`, else `other`; a bare `jump_to_menu`
///   target counts as a menu).
/// - statements are the ops themselves; `not`/`or_next` stay false because the dump keeps only
///   the resolved op name — which code bit is the `neg`/`this_or_next` flag needs the atlas op
///   table, which `RawopsDoc` does not carry. Turkish text fields stay empty.
/// - roots: the first menu, plus every menu whose id contains `start`.
/// - finally `enrich_flow` derives per-node `level`/`cluster`/`is_entry`/`is_orphan` and
///   per-edge `is_tree_edge` generically from ids/kinds/edges (see that function), so the
///   canvas can show levels/groups instead of a flat hairball. No mod-specific names.
///
/// Note: `Flow` has no `format` field (the canvas never reads one; `parse_flow` checks the
/// file text before building), so `doc.format` (`uw-rawops/1`) is not stored in the result.
pub fn flow_from_rawops(doc: &crate::engine::RawopsDoc) -> Flow {
    let empty: &[crate::engine::Block] = &[];
    let blocks: &[crate::engine::Block] =
        doc.tables.get("menus").map(Vec::as_slice).unwrap_or(empty);

    // Pass 1: one real menu node per menu id, in first-appearance order.
    let mut nodes: Vec<Node> = Vec::new();
    let mut node_by_id: HashMap<String, usize> = HashMap::new();
    let mut by_norm: HashMap<String, usize> = HashMap::new();
    for block in blocks {
        let Some(menu_id) = menu_id_of(block) else { continue };
        if node_by_id.contains_key(&menu_id) {
            continue;
        }
        let idx = nodes.len();
        by_norm.entry(crate::engine::normalize_ref(&menu_id)).or_insert(idx);
        node_by_id.insert(menu_id.clone(), idx);
        nodes.push(Node {
            id: menu_id.clone(),
            kind: "menu".to_string(),
            index: idx as i64,
            text: bare_menu_name(&menu_id),
            ..Default::default()
        });
    }

    // Pass 2: enter blocks and option blocks fill the nodes; jumps become edges (stubs for
    // targets no menu node matches).
    let mut raw_edges: Vec<Edge> = Vec::new();
    let mut opt_slots: HashMap<(usize, String), Vec<usize>> = HashMap::new();
    let mut condition_seen: HashSet<(usize, usize)> = HashSet::new();
    let mut consequence_seen: HashSet<(usize, usize)> = HashSet::new();
    for block in blocks {
        let Some(menu_id) = menu_id_of(block) else { continue };
        let Some(&src) = node_by_id.get(&menu_id) else { continue };
        match parse_menu_label(&block.label) {
            MenuLabel::Enter => {
                nodes[src].on_enter_does.extend(block.ops.iter().map(stmt_of));
                for op in &block.ops {
                    if let Some((op_name, target)) = jump_target(op) {
                        let (_, canonical) =
                            resolve_or_stub(&mut nodes, &mut by_norm, &target, &op_name);
                        nodes[src]
                            .on_enter_goes_to
                            .push(Goes { op: op_name.clone(), to: canonical.clone() });
                        raw_edges.push(Edge {
                            from: nodes[src].id.clone(),
                            to: canonical,
                            op: op_name,
                            via_option: None,
                            option_index: None,
                            changed: None,
                            is_tree_edge: false,
                        });
                    }
                }
            }
            MenuLabel::OptionCondition(token) => {
                let pos = option_slot(
                    &mut nodes,
                    &mut opt_slots,
                    &mut condition_seen,
                    src,
                    &token,
                );
                nodes[src].options[pos]
                    .condition
                    .extend(block.ops.iter().map(stmt_of));
            }
            MenuLabel::OptionConsequence(token) => {
                let pos = option_slot(
                    &mut nodes,
                    &mut opt_slots,
                    &mut consequence_seen,
                    src,
                    &token,
                );
                nodes[src].options[pos].does.extend(block.ops.iter().map(stmt_of));
                for op in &block.ops {
                    if let Some((op_name, target)) = jump_target(op) {
                        let (_, canonical) =
                            resolve_or_stub(&mut nodes, &mut by_norm, &target, &op_name);
                        nodes[src].options[pos]
                            .goes_to
                            .push(Goes { op: op_name.clone(), to: canonical.clone() });
                        let oi = nodes[src].options[pos].index;
                        raw_edges.push(Edge {
                            from: nodes[src].id.clone(),
                            to: canonical,
                            op: op_name,
                            via_option: Some(token.clone()),
                            option_index: Some(oi),
                            changed: None,
                            is_tree_edge: false,
                        });
                    }
                }
            }
            MenuLabel::Other => {}
        }
    }
    for node in &mut nodes {
        for opt in &mut node.options {
            opt.conditional = !opt.condition.is_empty();
        }
    }

    let mut roots: Vec<Root> = Vec::new();
    if let Some(first) = nodes.first() {
        roots.push(Root {
            id: first.id.clone(),
            why: "menu #0: the engine opens it on New Game".to_string(),
        });
    }
    for node in nodes.iter().skip(1) {
        if !node.stub
            && node.id.to_lowercase().contains("start")
            && roots.iter().all(|r| r.id != node.id)
        {
            roots.push(Root { id: node.id.clone(), why: "menu id contains `start`".to_string() });
        }
    }

    // Same lookup tables `build` makes for parsed files.
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        by_id.insert(n.id.clone(), i);
    }
    let mut edges: Vec<(usize, usize, Edge)> = Vec::new();
    let mut out_edges = vec![Vec::new(); nodes.len()];
    let mut in_edges = vec![Vec::new(); nodes.len()];
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for e in raw_edges {
        if let (Some(&a), Some(&b)) = (by_id.get(&e.from), by_id.get(&e.to)) {
            let k = edges.len();
            out_edges[a].push(k);
            in_edges[b].push(k);
            if a != b && !children[a].contains(&b) {
                children[a].push(b);
            }
            edges.push((a, b, e));
        }
    }
    let mut flow =
        Flow { roots, nodes, edges, impact: Vec::new(), by_id, out_edges, in_edges, children };
    enrich_flow(&mut flow);
    flow
}

enum MenuLabel {
    Enter,
    OptionCondition(String),
    OptionConsequence(String),
    Other,
}

/// `menus/camp/enter`, `menus/camp/go/condition`, `menus/camp/option go/consequence`.
fn parse_menu_label(label: &str) -> MenuLabel {
    let parts: Vec<&str> = label.split('/').collect();
    match parts.as_slice() {
        ["menus", _, "enter"] => MenuLabel::Enter,
        ["menus", _, opt, "condition"] => MenuLabel::OptionCondition(option_token(opt)),
        ["menus", _, opt, "consequence"] => MenuLabel::OptionConsequence(option_token(opt)),
        _ => MenuLabel::Other,
    }
}

fn option_token(seg: &str) -> String {
    seg.strip_prefix("option ").unwrap_or(seg).to_string()
}

/// The menu a block belongs to: its `id`, or (id-less blocks) the label's menu segment
/// re-prefixed the way the txt producer strips it (`camp` -> `menu_camp`).
fn menu_id_of(block: &crate::engine::Block) -> Option<String> {
    if !block.id.is_empty() {
        return Some(block.id.clone());
    }
    let mut parts = block.label.split('/');
    if parts.next() == Some("menus") {
        if let Some(seg) = parts.next() {
            if !seg.is_empty() {
                return Some(if seg.starts_with("menu_") || seg.starts_with("mnu_") {
                    seg.to_string()
                } else {
                    format!("menu_{seg}")
                });
            }
        }
    }
    None
}

fn bare_menu_name(id: &str) -> String {
    for prefix in ["menu_", "mnu_"] {
        if let Some(rest) = id.strip_prefix(prefix) {
            return rest.to_string();
        }
    }
    id.to_string()
}

/// The position of the option a condition/consequence block belongs to.
///
/// `seen` holds the slots that already received a block of this kind (condition
/// or consequence). The block joins the first slot for `token` that has no block
/// of its kind yet, else a new slot: a repeated token after its consequence was
/// answered is the next option with that id, and a condition arriving after its
/// consequence (out-of-order dump) still lands on the same option instead of
/// spawning an orphan with no consequence. The slot is marked seen for this
/// kind before returning.
fn option_slot(
    nodes: &mut Vec<Node>,
    slots: &mut HashMap<(usize, String), Vec<usize>>,
    seen: &mut HashSet<(usize, usize)>,
    src: usize,
    token: &str,
) -> usize {
    let key = (src, token.to_string());
    if let Some(list) = slots.get(&key) {
        if let Some(&pos) = list.iter().find(|&&pos| !seen.contains(&(src, pos))) {
            seen.insert((src, pos));
            return pos;
        }
    }
    let pos = nodes[src].options.len();
    nodes[src].options.push(Opt {
        index: pos as i64,
        id: token.to_string(),
        text: token.to_string(),
        conditional: false,
        goes_to: Vec::new(),
        condition: Vec::new(),
        does: Vec::new(),
    });
    slots.entry(key).or_default().push(pos);
    seen.insert((src, pos));
    pos
}

fn stmt_of(op: &crate::engine::Op) -> Stmt {
    Stmt {
        op: op.name.clone(),
        args: op
            .args
            .iter()
            .map(|a| match a {
                crate::engine::Arg::Int(n) => n.to_string(),
                crate::engine::Arg::Str(s) => s.clone(),
            })
            .collect(),
        // The dump keeps only the resolved op name; which code bit is the neg/this_or_next
        // flag needs the atlas op table, which RawopsDoc does not carry.
        not: false,
        or_next: false,
        text_tr: String::new(),
    }
}

/// `(op, target as written)` for a jump op: `menu_edges` semantics (first operand when it is
/// a string), plus a synthetic `screen:<rest>` target for arg-less `change_screen_*`.
fn jump_target(op: &crate::engine::Op) -> Option<(String, String)> {
    let name = op.name.as_str();
    if name != "jump_to_menu" && !name.starts_with("change_screen_") {
        return None;
    }
    if let Some(crate::engine::Arg::Str(s)) = op.args.first() {
        return Some((op.name.clone(), s.clone()));
    }
    let rest = name.strip_prefix("change_screen_").unwrap_or("");
    if rest.is_empty() {
        None
    } else {
        Some((op.name.clone(), format!("screen:{rest}")))
    }
}

/// The node a jump target names (by `normalize_ref`), creating a stub node when none matches.
/// Returns the node index and its canonical id.
fn resolve_or_stub(
    nodes: &mut Vec<Node>,
    by_norm: &mut HashMap<String, usize>,
    target: &str,
    op: &str,
) -> (usize, String) {
    let key = crate::engine::normalize_ref(target);
    if let Some(&i) = by_norm.get(&key) {
        return (i, nodes[i].id.clone());
    }
    let idx = nodes.len();
    by_norm.insert(key, idx);
    nodes.push(Node {
        id: target.to_string(),
        kind: stub_kind(target, op).to_string(),
        index: -1,
        stub: true,
        ..Default::default()
    });
    (idx, target.to_string())
}

/// Stub kind from the id's prefix (mirrors `flow_json`'s `stub_kind`); a `jump_to_menu`
/// target is a menu even in bare spelling.
fn stub_kind(id: &str, op: &str) -> &'static str {
    if id.starts_with("screen:") {
        return "screen";
    }
    match id.split('_').next().unwrap_or("") {
        "script" => "script",
        "mst" => "mission_template",
        "scn" => "scene",
        "prsnt" => "presentation",
        "menu" | "mnu" => "menu",
        _ if op == "jump_to_menu" => "menu",
        _ => "other",
    }
}

impl Flow {
    /// Root list restricted to ids that exist; falls back to the first menu.
    pub fn valid_roots(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self
            .roots
            .iter()
            .filter_map(|r| self.by_id.get(&r.id).copied())
            .collect();
        if v.is_empty() && !self.nodes.is_empty() {
            let first = self.nodes.iter().position(|n| !n.stub).unwrap_or(0);
            v.push(first);
        }
        v
    }
    pub fn title_text(&self, i: usize) -> &str {
        let n = &self.nodes[i];
        match &n.text_tr {
            Some(t) if !t.is_empty() => t,
            _ => &n.text,
        }
    }
    pub fn is_impact(&self, id: &str) -> bool {
        self.impact.iter().any(|r| r.id == id)
    }
    /// Structure summary (entry points, orphans, kind counts, clusters); see `flow_summary`.
    pub fn summary(&self) -> FlowSummary {
        flow_summary(self)
    }
    /// Per-cluster metadata in first-appearance order; see `cluster_metas`.
    pub fn clusters(&self) -> Vec<ClusterMeta> {
        cluster_metas(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_passes_schema() {
        let f = parse_flow(DEMO_TEXT).expect("demo must validate");
        assert_eq!(f.nodes.len(), 13);
        assert_eq!(f.edges.len(), 16);
    }

    #[test]
    fn newer_format_gives_update_message() {
        let e = parse_flow(r#"{"format":"uw-flow/2","roots":[],"nodes":[],"edges":[]}"#)
            .err()
            .unwrap();
        assert!(e.contains("daha yeni bir biçimde (uw-flow/2)"), "{e}");
    }

    #[test]
    fn missing_nodes_gives_clear_error() {
        let e = parse_flow(r#"{"format":"uw-flow/1","roots":[],"edges":[]}"#)
            .err()
            .unwrap();
        assert!(e.contains("nodes"), "{e}");
    }

    #[test]
    fn unknown_fields_kinds_ops_do_not_crash() {
        let t = r#"{"format":"uw-flow/1","zzz":1,"roots":[{"id":"a","why":"","x":1}],
          "nodes":[{"id":"a","kind":"brand_new","index":0,"text":"","source":"","stub":false,
            "on_enter_goes_to":[{"op":"weird","to":"a"}],"options":[],"extra":[1]}],
          "edges":[{"from":"a","to":"a","op":"weird","via_option":null,"option_index":null,"q":2}]}"#;
        let f = parse_flow(t).unwrap();
        assert_eq!(op_label("weird"), "weird");
        assert_eq!(f.edges.len(), 1);
    }

    #[test]
    fn op_labels() {
        assert_eq!(op_label("jump_to_menu"), "açar");
        assert_eq!(op_label("change_screen_quit"), "ekran: quit");
        assert_eq!(op_label("change_screen_map"), "dünya haritası");
    }

    fn raw_op(name: &str, args: Vec<crate::engine::Arg>) -> crate::engine::Op {
        crate::engine::Op { code: 0, name: name.to_string(), args }
    }

    fn raw_block(
        id: &str,
        label: &str,
        ops: Vec<crate::engine::Op>,
    ) -> crate::engine::Block {
        crate::engine::Block { id: id.to_string(), label: label.to_string(), ops }
    }

    fn doc_with_menu_blocks(
        blocks: Vec<crate::engine::Block>,
    ) -> crate::engine::RawopsDoc {
        use std::collections::BTreeMap;
        let mut tables = BTreeMap::new();
        tables.insert("menus".to_string(), blocks);
        crate::engine::RawopsDoc {
            format: "uw-rawops/1".to_string(),
            tables,
            ..Default::default()
        }
    }

    #[test]
    fn flow_from_rawops_projects_menus_options_and_stubs() {
        use crate::engine::Arg;
        let doc = doc_with_menu_blocks(vec![
            raw_block(
                "menu_camp",
                "menus/camp/enter",
                vec![
                    raw_op("assign", vec![Arg::Str("$g_x".into()), Arg::Int(3)]),
                    raw_op("jump_to_menu", vec![Arg::Str("start_town".into())]),
                ],
            ),
            raw_block(
                "menu_camp",
                "menus/camp/go/condition",
                vec![raw_op("eq", vec![Arg::Str("$g_x".into()), Arg::Int(3)])],
            ),
            raw_block(
                "menu_camp",
                "menus/camp/go/consequence",
                vec![
                    raw_op("jump_to_menu", vec![Arg::Str("menu_start_town".into())]),
                    raw_op("display_message", vec![Arg::Str("str_camp".into())]),
                ],
            ),
            raw_block("menu_camp", "menus/camp/back/condition", vec![]),
            raw_block(
                "menu_camp",
                "menus/camp/back/consequence",
                vec![raw_op("change_screen_map", vec![])],
            ),
            raw_block("menu_start_town", "menus/start_town/enter", vec![]),
            raw_block(
                "menu_start_town",
                "menus/start_town/leave/consequence",
                vec![raw_op("jump_to_menu", vec![Arg::Str("menu_nowhere".into())])],
            ),
        ]);
        let f = flow_from_rawops(&doc);

        // Two real menus, then stubs in discovery order (screen stub, then missing menu).
        let ids: Vec<&str> = f.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["menu_camp", "menu_start_town", "screen:map", "menu_nowhere"]);
        assert_eq!(f.nodes[0].kind, "menu");
        assert_eq!(f.nodes[0].index, 0);
        assert_eq!(f.nodes[0].text, "camp", "bare name, real text is not in the dump");
        assert!(!f.nodes[0].stub);
        assert_eq!(f.nodes[1].text, "start_town");
        assert!(f.nodes[2].stub && f.nodes[2].kind == "screen" && f.nodes[2].index == -1);
        assert!(f.nodes[3].stub && f.nodes[3].kind == "menu");

        // Enter block: ALL statements kept (like flow_json's `statements()`), jump also
        // resolved by bare name into goes_to.
        let camp = &f.nodes[0];
        assert_eq!(camp.on_enter_does.len(), 2);
        assert_eq!(camp.on_enter_does[0].op, "assign");
        assert_eq!(camp.on_enter_does[0].args, ["$g_x", "3"]);
        assert!(!camp.on_enter_does[0].not && !camp.on_enter_does[0].or_next);
        assert_eq!(camp.on_enter_goes_to.len(), 1);
        assert_eq!(camp.on_enter_goes_to[0].op, "jump_to_menu");
        assert_eq!(camp.on_enter_goes_to[0].to, "menu_start_town");

        // Options: token id/text, conditional from a non-empty condition block.
        assert_eq!(camp.options.len(), 2);
        let go = &camp.options[0];
        assert_eq!((go.index, go.id.as_str(), go.text.as_str()), (0, "go", "go"));
        assert!(go.conditional);
        assert_eq!(go.condition.len(), 1);
        assert_eq!(go.condition[0].args, ["$g_x", "3"]);
        assert_eq!(go.does.len(), 2);
        assert_eq!(go.goes_to.len(), 1);
        assert_eq!(go.goes_to[0].to, "menu_start_town");
        let back = &camp.options[1];
        assert_eq!((back.index, back.id.as_str()), (1, "back"));
        assert!(!back.conditional && back.condition.is_empty());
        assert_eq!(back.goes_to.len(), 1);
        assert_eq!(back.goes_to[0].op, "change_screen_map");
        assert_eq!(back.goes_to[0].to, "screen:map");

        // Edges: enter (via None), go, back, then the town's leave into the stub.
        assert_eq!(f.edges.len(), 4);
        let edge = |k: usize| (f.nodes[f.edges[k].0].id.clone(), f.nodes[f.edges[k].1].id.clone());
        assert_eq!(edge(0), ("menu_camp".into(), "menu_start_town".into()));
        assert_eq!(f.edges[0].2.via_option, None);
        assert_eq!(f.edges[0].2.option_index, None);
        assert_eq!(edge(1), ("menu_camp".into(), "menu_start_town".into()));
        assert_eq!(f.edges[1].2.via_option.as_deref(), Some("go"));
        assert_eq!(f.edges[1].2.option_index, Some(0));
        assert_eq!(edge(2), ("menu_camp".into(), "screen:map".into()));
        assert_eq!(f.edges[2].2.via_option.as_deref(), Some("back"));
        assert_eq!(f.edges[2].2.option_index, Some(1));
        assert_eq!(edge(3), ("menu_start_town".into(), "menu_nowhere".into()));
        assert_eq!(f.edges[3].2.via_option.as_deref(), Some("leave"));
        assert_eq!(f.edges[3].2.op, "jump_to_menu");

        // Children are unique targets in edge order; lookup tables agree.
        let town = f.by_id["menu_start_town"];
        let screen = f.by_id["screen:map"];
        assert_eq!(f.children[0], [town, screen]);
        assert_eq!(f.out_edges[0].len(), 3);
        assert_eq!(f.in_edges[town].len(), 2);

        // Roots: first menu, plus the `start` menu.
        let root_ids: Vec<&str> = f.roots.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(root_ids, ["menu_camp", "menu_start_town"]);
        assert_eq!(f.valid_roots(), [0, town]);
    }

    #[test]
    fn flow_from_rawops_accepts_option_prefixed_labels_and_self_jump() {
        use crate::engine::Arg;
        let doc = doc_with_menu_blocks(vec![raw_block(
            "menu_camp",
            "menus/camp/option go/consequence",
            vec![raw_op("jump_to_menu", vec![Arg::Str("camp".into())])],
        )]);
        let f = flow_from_rawops(&doc);
        assert_eq!(f.nodes.len(), 1, "bare self-jump resolves to the menu itself");
        let opt = &f.nodes[0].options[0];
        assert_eq!(opt.id, "go", "`option ` prefix is not part of the token");
        assert_eq!(f.edges.len(), 1);
        assert_eq!(f.edges[0].2.via_option.as_deref(), Some("go"));
        assert!(f.children[0].is_empty(), "self-loops are not children");
        assert_eq!(f.roots.len(), 1);
    }

    #[test]
    fn flow_from_rawops_duplicate_tokens_and_out_of_order_blocks() {
        use crate::engine::Arg;
        // Same option token twice (cond+cons, cond+cons) -> two options; and a
        // consequence whose condition arrives after it -> one option, not an orphan.
        let doc = doc_with_menu_blocks(vec![
            raw_block(
                "menu_camp",
                "menus/camp/go/condition",
                vec![raw_op("eq", vec![Arg::Int(1)])],
            ),
            raw_block(
                "menu_camp",
                "menus/camp/go/consequence",
                vec![raw_op("assign", vec![Arg::Int(2)])],
            ),
            raw_block(
                "menu_camp",
                "menus/camp/go/condition",
                vec![raw_op("eq", vec![Arg::Int(3)])],
            ),
            raw_block(
                "menu_camp",
                "menus/camp/go/consequence",
                vec![raw_op("assign", vec![Arg::Int(4)])],
            ),
            raw_block(
                "menu_camp",
                "menus/camp/back/consequence",
                vec![raw_op("assign", vec![Arg::Int(5)])],
            ),
            raw_block(
                "menu_camp",
                "menus/camp/back/condition",
                vec![raw_op("eq", vec![Arg::Int(6)])],
            ),
        ]);
        let f = flow_from_rawops(&doc);
        let opts = &f.nodes[0].options;
        assert_eq!(opts.len(), 3, "two `go` options plus one `back`");
        assert_eq!((opts[0].id.as_str(), opts[0].condition[0].args[0].as_str()), ("go", "1"));
        assert_eq!(opts[0].does[0].args[0], "2");
        assert_eq!((opts[1].id.as_str(), opts[1].condition[0].args[0].as_str()), ("go", "3"));
        assert_eq!(opts[1].does[0].args[0], "4");
        assert_eq!(opts[1].index, 1);
        let back = &opts[2];
        assert_eq!(back.id, "back", "late condition joins the existing option");
        assert!(back.conditional && !back.condition.is_empty() && !back.does.is_empty());
        assert_eq!(back.does[0].args[0], "5");
        assert_eq!(back.condition[0].args[0], "6");
    }

    #[test]
    fn flow_from_rawops_empty_doc_is_empty_flow() {
        let f = flow_from_rawops(&crate::engine::RawopsDoc::default());
        assert!(f.nodes.is_empty() && f.edges.is_empty() && f.roots.is_empty());
        assert!(f.valid_roots().is_empty());
        let f = flow_from_rawops(&doc_with_menu_blocks(vec![]));
        assert!(f.nodes.is_empty() && f.valid_roots().is_empty());
    }

    // -- enrichment: levels / clusters / summary / tree edges (synthetic ids only) --

    fn flow_of(specs: &[(&str, &str)], edges: &[(&str, &str)]) -> Flow {
        let nodes: Vec<String> = specs
            .iter()
            .enumerate()
            .map(|(i, (id, kind))| {
                format!(
                    r#"{{"id":"{id}","kind":"{kind}","index":{i},"text":"","source":"","stub":false,"on_enter_goes_to":[],"options":[]}}"#
                )
            })
            .collect();
        let edges: Vec<String> = edges
            .iter()
            .map(|(a, b)| {
                format!(
                    r#"{{"from":"{a}","to":"{b}","op":"jump_to_menu","via_option":null,"option_index":null}}"#
                )
            })
            .collect();
        parse_flow(&format!(
            r#"{{"format":"uw-flow/1","roots":[],"nodes":[{}],"edges":[{}]}}"#,
            nodes.join(","),
            edges.join(",")
        ))
        .expect("synthetic flow parses")
    }

    fn level_of(f: &Flow, id: &str) -> i64 {
        f.nodes[f.by_id[id]].level
    }

    fn cluster_of<'a>(f: &'a Flow, id: &str) -> &'a str {
        &f.nodes[f.by_id[id]].cluster
    }

    fn tree_flags(f: &Flow) -> Vec<bool> {
        f.edges.iter().map(|(_, _, e)| e.is_tree_edge).collect()
    }

    #[test]
    fn enrich_diamond_levels_and_tree_edges() {
        // a->b, a->b (parallel duplicate), a->c, b->d, c->d
        let f = flow_of(
            &[("a", "menu"), ("b", "menu"), ("c", "menu"), ("d", "menu")],
            &[("a", "b"), ("a", "b"), ("a", "c"), ("b", "d"), ("c", "d")],
        );
        assert_eq!((level_of(&f, "a"), level_of(&f, "b"), level_of(&f, "c"), level_of(&f, "d")), (0, 1, 1, 2));
        // First-discovered edges are tree edges; the parallel duplicate and the
        // second arrival at d are cross-links.
        assert_eq!(tree_flags(&f), [true, false, true, true, false]);
        assert!(f.nodes[f.by_id["a"]].is_entry && !f.nodes[f.by_id["a"]].is_orphan);
        assert!(!f.nodes[f.by_id["d"]].is_entry && !f.nodes[f.by_id["d"]].is_orphan);

        let s = f.summary();
        assert_eq!((s.node_count, s.edge_count, s.max_level), (4, 5, 2));
        assert_eq!(s.entry_points, ["a"]);
        assert!(s.orphans.is_empty() && s.unreachable.is_empty());
        assert_eq!(s.by_kind.get("menu"), Some(&4));
        assert_eq!((s.component_count, s.cluster_count), (1, 1));
    }

    #[test]
    fn enrich_entry_points_prefer_menu_kind() {
        let f = flow_of(
            &[("s_root", "script"), ("s_child", "script"), ("m_root", "menu"), ("m_child", "menu")],
            &[("s_root", "s_child"), ("m_root", "m_child")],
        );
        assert_eq!(level_of(&f, "s_root"), 0);
        assert_eq!(level_of(&f, "m_root"), 0);
        // Both are entries; the menu one is listed first regardless of node order.
        assert_eq!(f.summary().entry_points, ["m_root", "s_root"]);
    }

    #[test]
    fn enrich_cluster_groups_prefix_family_and_falls_back_to_component() {
        let f = flow_of(
            &[
                ("x_town_1", "menu"),
                ("x_town_2", "menu"),
                ("x_town_3", "menu"),
                ("menu_solo", "menu"),
            ],
            &[("x_town_1", "x_town_2"), ("x_town_2", "x_town_3"), ("x_town_3", "menu_solo")],
        );
        // Trailing _digits stripped: the three town nodes share prefix `x_town` (>= 3).
        assert_eq!(cluster_of(&f, "x_town_1"), "comp0:x_town");
        assert_eq!(cluster_of(&f, "x_town_2"), "comp0:x_town");
        assert_eq!(cluster_of(&f, "x_town_3"), "comp0:x_town");
        // A lone label in the same component keeps the plain component id.
        assert_eq!(cluster_of(&f, "menu_solo"), "comp0");

        let metas = f.clusters();
        assert_eq!(metas.len(), 2);
        let fam = metas.iter().find(|m| m.id == "comp0:x_town").expect("family meta");
        assert_eq!(fam.label, "X Town");
        assert_eq!(fam.node_count, 3);
        assert_eq!(fam.kinds, ["menu"]);
        assert_eq!((fam.min_level, fam.max_level), (0, 2));
        let solo = metas.iter().find(|m| m.id == "comp0").expect("component meta");
        assert_eq!(solo.label, "Component 1");
        assert_eq!((solo.node_count, solo.min_level, solo.max_level), (1, 3, 3));
    }

    #[test]
    fn enrich_orphan_and_entry_detection() {
        let f = flow_of(
            &[("a", "menu"), ("b", "menu"), ("alone", "menu")],
            &[("a", "b")],
        );
        assert_eq!((level_of(&f, "a"), level_of(&f, "b"), level_of(&f, "alone")), (0, 1, 2));
        assert!(f.nodes[f.by_id["a"]].is_entry);
        assert!(f.nodes[f.by_id["alone"]].is_orphan && !f.nodes[f.by_id["alone"]].is_entry);
        assert!(!f.nodes[f.by_id["b"]].is_orphan);

        let s = f.summary();
        assert_eq!(s.entry_points, ["a"]);
        assert_eq!(s.orphans, ["alone"]);
        assert_eq!(s.unreachable, ["alone"]);
        assert_eq!(s.component_count, 2);
    }

    #[test]
    fn enrich_disconnected_components_and_cycle_sit_below_main_tree() {
        // {a->b}, cycle {c->d->c} with no entry, {e->f}
        let f = flow_of(
            &[
                ("a", "menu"),
                ("b", "menu"),
                ("c", "menu"),
                ("d", "menu"),
                ("e", "menu"),
                ("f", "menu"),
            ],
            &[("a", "b"), ("c", "d"), ("d", "c"), ("e", "f")],
        );
        assert_eq!((level_of(&f, "a"), level_of(&f, "e")), (0, 0));
        assert_eq!((level_of(&f, "b"), level_of(&f, "f")), (1, 1));
        // Cycle seeded at max_level + 1 = 2, its child one deeper.
        assert_eq!((level_of(&f, "c"), level_of(&f, "d")), (2, 3));
        assert_eq!(
            (cluster_of(&f, "a"), cluster_of(&f, "c"), cluster_of(&f, "e")),
            ("comp0", "comp1", "comp2")
        );

        let s = f.summary();
        assert_eq!(s.entry_points, ["a", "e"]);
        assert_eq!(s.unreachable, ["c", "d"]);
        assert_eq!(s.orphans, ["c", "d"], "unreachable non-entries count as orphans");
        assert_eq!(s.component_count, 3);
        assert!(f.nodes[f.by_id["c"]].is_orphan && f.nodes[f.by_id["d"]].is_orphan);
    }

    #[test]
    fn enrich_empty_graph_is_all_zeros() {
        let f = flow_of(&[], &[]);
        assert_eq!(f.summary(), FlowSummary::default());
        assert!(f.clusters().is_empty());
        let g = flow_from_rawops(&crate::engine::RawopsDoc::default());
        assert_eq!(g.summary().node_count, 0);
        assert_eq!(g.summary().max_level, 0);
    }

    #[test]
    fn enrich_rawops_projection_levels_and_summary() {
        use crate::engine::Arg;
        let doc = doc_with_menu_blocks(vec![
            raw_block(
                "menu_a",
                "menus/a/go/consequence",
                vec![raw_op("jump_to_menu", vec![Arg::Str("menu_b".into())])],
            ),
            raw_block(
                "menu_b",
                "menus/b/go/consequence",
                vec![raw_op("jump_to_menu", vec![Arg::Str("menu_c".into())])],
            ),
        ]);
        let f = flow_from_rawops(&doc);
        assert_eq!((level_of(&f, "menu_a"), level_of(&f, "menu_b"), level_of(&f, "menu_c")), (0, 1, 2));
        assert!(f.nodes[f.by_id["menu_c"]].stub);
        let s = f.summary();
        assert_eq!(s.entry_points, ["menu_a"]);
        assert_eq!((s.component_count, s.cluster_count), (1, 1));
        assert_eq!(s.clusters[0].node_count, 3);
    }
}
