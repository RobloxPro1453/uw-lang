//! Loading and validating `uw-flow/1` files. No drawing code here.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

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
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Root {
    pub id: String,
    pub why: String,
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
    Ok(Flow {
        roots: raw.roots,
        nodes: raw.nodes,
        edges,
        impact: raw.impact,
        by_id,
        out_edges,
        in_edges,
        children,
    })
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
    Flow { roots, nodes, edges, impact: Vec::new(), by_id, out_edges, in_edges, children }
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
}
