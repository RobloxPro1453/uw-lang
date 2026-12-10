//! `uw graph --json`: the whole menu flow in the `uw-flow/1` format that graph_viewer reads
//!. Same rules as py/flow_export.py, which it replaces:
//!
//! * every menu is a node with its in-game text and its options (buttons) in display order;
//! * arrows come from operations in the menu's opening code (field 4) and in each option's
//!   condition and consequence blocks: `jump_to_menu`, `call_script`, `start_presentation`,
//!   `jump_to_scene`, `set_jump_mission` (to the entry they name) and `change_screen_*`
//!   (to `screen:<rest>`); a condition is scanned too because it runs to decide whether the
//!   button shows (many Native conditions call a script to compute that), and an option's
//!   `(op, to)` arrows are first-mention deduped across the two blocks;
//! * every arrow target that is not a menu becomes a small `stub` node, so `from`/`to` always
//!   name a node; a stub script's own outgoing arrows are emitted one hop (its body is in the
//!   atlas), without making every Native script a node.
//!
//! Operation codes come from the atlas' own op list (flags cleared), never typed in.
//! Compatibility: within `uw-flow/1` fields are only added; see DATA.md.

use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use uw_atlas::Atlas;
use uw_core::{Arg, Lowered, MenuOpt, Op};

/// Plain-language descriptions (kit-meta/aciklama/<table>.json, written by py/describe.py from
/// the kit's source): node id or op name -> (short, long, confidence).
#[derive(Default)]
pub struct Descriptions {
    pub nodes: HashMap<String, (String, String, String)>,
    pub ops: HashMap<String, (String, String, String)>,
}

impl Descriptions {
    /// Reads every `*.json` of the folder; `ops.json` describes operations. Missing folder = empty.
    pub fn load(dir: &Path) -> Descriptions {
        let mut d = Descriptions::default();
        let Ok(read) = std::fs::read_dir(dir) else { return d };
        for file in read.flatten() {
            let path = file.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) else { continue };
            let is_ops = path.file_stem().and_then(|s| s.to_str()) == Some("ops");
            for (id, v) in map {
                let get = |k: &str| v[k].as_str().unwrap_or("").to_owned();
                let entry = (get("kisa"), get("uzun"), get("guven"));
                if is_ops { d.ops.insert(id, entry) } else { d.nodes.insert(id, entry) };
            }
        }
        d
    }
}

pub const FORMAT: &str = "uw-flow/1";

/// Operations whose first argument names the thing the arrow points to.
const EDGE_OPS: [&str; 5] = ["jump_to_menu", "call_script", "start_presentation", "jump_to_scene", "set_jump_mission"];

/// Menu layout (module_game_menus.py:20): id, flags, text, mesh, opening code, options.
/// Option layout (module_game_menus.py:28): id, condition block, text, consequence block.
const MENU_TEXT: usize = 2;
const MENU_ON_ENTER: usize = 4;
const MENU_OPTIONS: usize = 5;

/// One root: where a view starts and why.
pub struct Root {
    pub id: String,
    pub why: String,
}

/// The default roots: menu #0 (the engine opens it on New Game) and start_phase_2 (the engine
/// opens it after character creation, proven in game: D4). Only roots that exist are returned.
pub fn default_roots(atlas: &Atlas) -> Vec<Root> {
    let mut roots = Vec::new();
    if let Some(first) = atlas.tables.get("menus").and_then(|t| t.entries.first()) {
        roots.push(Root { id: menu_label(first), why: "menu #0: the engine opens it on New Game".into() });
    }
    if let Some((_, entry)) = atlas.entry_by_id("menu_start_phase_2") {
        let id = menu_label(entry);
        if roots.iter().all(|r| r.id != id) {
            roots.push(Root { id, why: "the engine opens it after character creation (D4)".into() });
        }
    }
    roots
}

/// The node id of a menu: its kit id, or `menu_<name>#<dup>` for a shadowed duplicate.
fn menu_label(entry: &uw_atlas::Entry) -> String {
    match &entry.id {
        Some(id) => id.clone(),
        None => {
            let name = entry.name.as_deref().unwrap_or("").to_lowercase();
            match entry.dup {
                Some(dup) => format!("menu_{name}#{dup}"),
                None => format!("menu_{name}"),
            }
        }
    }
}

/// `{"list": [...]}` -> the list; a bare list stays as it is; anything else is empty.
fn block(value: &Value) -> &[Value] {
    match value {
        Value::Object(map) => map.get("list").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]),
        Value::Array(items) => items,
        _ => &[],
    }
}

/// The node id an operation argument points to, as the kit resolves it: the FIRST entry with
/// that name (`find_object`). A shadowed duplicate has no kit id; it gets `<prefix><name>#<dup>`,
/// the same label its own node carries.
fn target_id(atlas: &Atlas, text: &str) -> Option<String> {
    let (table, entry) = atlas.resolve_ref(text)?;
    if let Some(id) = &entry.id {
        return Some(id.clone());
    }
    let prefix = atlas.tables.get(table)?.id_prefix.clone().unwrap_or_default();
    let name = entry.name.as_deref()?.to_lowercase();
    Some(match entry.dup {
        Some(dup) => format!("{prefix}{name}#{dup}"),
        None => format!("{prefix}{name}"),
    })
}

/// The arrows (`{op, to}`) leaving an operation block, in statement order.
fn goes_of(atlas: &Atlas, ops: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for statement in block(ops) {
        let Some(items) = statement.as_array() else { continue };
        let Some(code) = items.first().and_then(Value::as_u64) else { continue };
        let Some(op) = atlas.op_for_code(code) else { continue };
        let name = op.name.as_str();
        if let Some(screen) = name.strip_prefix("change_screen_") {
            out.push((name.to_owned(), format!("screen:{screen}")));
        } else if EDGE_OPS.contains(&name) {
            if let Some(to) = items.get(1).and_then(Value::as_str).and_then(|t| target_id(atlas, t)) {
                out.push((name.to_owned(), to));
            }
        }
    }
    out
}

/// First-mention dedup of arrows by `(op, to)`, order preserved: the same call/jump named in a
/// condition and again in the consequence (or twice in one block) is one arrow, not two.
fn dedup_goes(goes: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut out = Vec::new();
    for go in goes {
        if seen.insert(go.clone()) {
            out.push(go);
        }
    }
    out
}

/// Every statement of an operation block as `{op, args, not, or_next, text_tr}`: what a button
/// does or when it is shown, in order. `args` are written as in the kit (`"$x"`, `"trp_player"`,
/// numbers as digits); `text_tr` is the operation's short description, if known.
fn statements(atlas: &Atlas, ops: &Value, desc: &Descriptions) -> Value {
    let flag = |name: &str| atlas.op(name).map(|op| op.code).unwrap_or(0);
    let (neg, or_next) = (flag("neg"), flag("this_or_next"));
    let mut out = Vec::new();
    for statement in block(ops) {
        let Some(items) = statement.as_array() else { continue };
        let Some(code) = items.first().and_then(Value::as_u64) else { continue };
        let Some(op) = atlas.op_for_code(code) else { continue };
        let args: Vec<Value> = items[1..]
            .iter()
            .map(|a| Value::String(match a {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.as_u64().and_then(|n| decode_tagged(atlas, n)).unwrap_or_else(|| n.to_string()),
                other => other.to_string(),
            }))
            .collect();
        let text = desc.ops.get(&op.name).map(|d| d.0.clone()).unwrap_or_default();
        out.push(json!({
            "op": op.name,
            "args": args,
            "not": neg != 0 && code & neg != 0,
            "or_next": or_next != 0 && code & or_next != 0,
            "text_tr": text,
        }));
    }
    Value::Array(out)
}

/// A number the kit encoded with a type tag in its high bits (`reg3` is written as
/// `tag_register << op_num_value_bits | 3`), decoded with the kit's own constants from
/// header_common: `reg3`, `:local#2`, `troop#5`... `None` = a plain number.
fn decode_tagged(atlas: &Atlas, n: u64) -> Option<String> {
    let bits = atlas.constant("op_num_value_bits")?.value.as_u64()?;
    if bits == 0 || bits >= 64 {
        return None;
    }
    let tag = n >> bits;
    if tag == 0 {
        return None;
    }
    let value = n & ((1u64 << bits) - 1);
    let name = atlas
        .constants
        .iter()
        .find(|c| c.name.starts_with("tag_") && c.value.as_u64() == Some(tag))?
        .name
        .clone();
    Some(match name.as_str() {
        "tag_register" => format!("reg{value}"),
        "tag_local_variable" => format!(":local#{value}"),
        other => format!("{}#{value}", &other["tag_".len()..]),
    })
}

/// The description fields every node carries (empty strings when unknown).
fn describe_node(node: &mut Value, desc: &Descriptions) {
    let id = node["id"].as_str().unwrap_or("").to_owned();
    // a screen stub is described by the operation that opens it (`screen:map` <- change_screen_map)
    let found = match id.strip_prefix("screen:") {
        Some(rest) => desc.ops.get(&format!("change_screen_{rest}")),
        None => desc.nodes.get(&id),
    };
    let (short, long, conf) = found.cloned().unwrap_or_default();
    node["summary_tr"] = Value::String(short);
    node["detail_tr"] = Value::String(long);
    node["confidence"] = Value::String(conf);
}

fn goes_json(goes: &[(String, String)]) -> Value {
    Value::Array(goes.iter().map(|(op, to)| json!({"op": op, "to": to})).collect())
}

/// Stub kind from the id's prefix; unknown prefixes are `other` (the viewer draws them generically).
fn stub_kind(id: &str) -> &'static str {
    if id.starts_with("screen:") {
        return "screen";
    }
    match id.split('_').next().unwrap_or("") {
        "script" => "script",
        "mst" => "mission_template",
        "scn" => "scene",
        "prsnt" => "presentation",
        "menu" => "menu",
        _ => "other",
    }
}

/// One-hop expansion of stub scripts (atlas-only flow): every script id an existing edge
/// already names gets that script's outgoing arrows, read from its body in the atlas
/// (`scripts` entry field 1, the `{"list": [...]}` block next to its name). Scripts nothing
/// references never become nodes (the doc-bloat decision stands), and targets this hop
/// creates are not expanded again. Per script, arrows are first-mention deduped by `(op, to)`.
fn expand_stub_scripts(atlas: &Atlas, edges: &mut Vec<Value>) {
    let mut referenced: Vec<String> = Vec::new();
    for edge in edges.iter() {
        let to = edge["to"].as_str().unwrap_or_default();
        if stub_kind(to) == "script" && !referenced.iter().any(|id| id == to) {
            referenced.push(to.to_owned());
        }
    }
    if referenced.is_empty() {
        return;
    }
    let Some(scripts) = atlas.tables.get("scripts") else { return };
    // The node id of a script entry, as `target_id` labels it (first entry wins).
    let prefix = scripts.id_prefix.clone().unwrap_or_default();
    let mut by_id: HashMap<String, &uw_atlas::Entry> = HashMap::new();
    for entry in &scripts.entries {
        let label = match &entry.id {
            Some(id) => id.clone(),
            None => {
                let Some(name) = entry.name.as_deref() else { continue };
                let name = name.to_lowercase();
                match entry.dup {
                    Some(dup) => format!("{prefix}{name}#{dup}"),
                    None => format!("{prefix}{name}"),
                }
            }
        };
        by_id.entry(label).or_insert(entry);
    }
    for id in referenced {
        let Some(entry) = by_id.get(&id) else { continue };
        let fields = block(&entry.value);
        let Some(body) = fields.get(1) else { continue };
        for (op, to) in dedup_goes(goes_of(atlas, body)) {
            edges.push(json!({"from": id, "to": to, "op": op, "via_option": null, "option_index": null}));
        }
    }
}

/// The whole flow document. `roots` empty = [`default_roots`].
pub fn flow(atlas: &Atlas, roots: Vec<Root>, generator: &str, desc: &Descriptions) -> Value {
    let roots = if roots.is_empty() { default_roots(atlas) } else { roots };
    let mut nodes: Vec<Value> = Vec::new();
    let mut edges: Vec<Value> = Vec::new();
    let empty = Vec::new();
    let menus = atlas.tables.get("menus").map(|t| &t.entries).unwrap_or(&empty);
    for entry in menus {
        let fields = block(&entry.value);
        let label = menu_label(entry);
        let mut options = Vec::new();
        if let Some(list) = fields.get(MENU_OPTIONS) {
            for option in block(list) {
                let parts = block(option);
                if parts.len() < 4 {
                    continue;
                }
                let index = options.len();
                let id = format!("mno_{}", scalar_text(&parts[0]));
                // Condition first (it runs to decide whether the button shows), then the
                // consequence; first-mention dedup across the two blocks.
                let mut goes = goes_of(atlas, &parts[1]);
                goes.extend(goes_of(atlas, &parts[3]));
                let goes = dedup_goes(goes);
                for (op, to) in &goes {
                    edges.push(json!({"from": label, "to": to, "op": op, "via_option": id, "option_index": index}));
                }
                options.push(json!({
                    "index": index,
                    "id": id,
                    "text": parts[2].as_str().unwrap_or(""),
                    "conditional": !block(&parts[1]).is_empty(),
                    "goes_to": goes_json(&goes),
                    "condition": statements(atlas, &parts[1], desc),
                    "does": statements(atlas, &parts[3], desc),
                }));
            }
        }
        let on_enter = fields.get(MENU_ON_ENTER).map(|ops| goes_of(atlas, ops)).unwrap_or_default();
        for (op, to) in &on_enter {
            edges.push(json!({"from": label, "to": to, "op": op, "via_option": null, "option_index": null}));
        }
        let source = match entry.line {
            Some(line) => format!("module_game_menus.py:{line}"),
            None => "module_game_menus.py".to_owned(),
        };
        nodes.push(json!({
            "id": label,
            "kind": "menu",
            "index": entry.index,
            "text": fields.get(MENU_TEXT).and_then(Value::as_str).unwrap_or(""),
            "source": source,
            "stub": false,
            "on_enter_goes_to": goes_json(&on_enter),
            "on_enter_does": fields.get(MENU_ON_ENTER).map(|ops| statements(atlas, ops, desc)).unwrap_or(json!([])),
            "options": options,
        }));
    }
    // Referenced stub scripts contribute their own arrows (one hop), then every arrow
    // target gets a node: what is not a menu becomes a small stub.
    expand_stub_scripts(atlas, &mut edges);
    let mut known: HashSet<String> = nodes.iter().filter_map(|n| n["id"].as_str().map(str::to_owned)).collect();
    let mut stubs = Vec::new();
    for edge in &edges {
        let to = edge["to"].as_str().unwrap_or_default();
        if known.insert(to.to_owned()) {
            stubs.push(json!({
                "id": to, "kind": stub_kind(to), "index": -1, "text": "", "source": "", "stub": true,
                "on_enter_goes_to": [], "on_enter_does": [], "options": [],
            }));
        }
    }
    nodes.extend(stubs);
    for node in &mut nodes {
        describe_node(node, desc);
    }
    let mut doc = Map::new();
    doc.insert("format".into(), FORMAT.into());
    doc.insert("generator".into(), generator.into());
    doc.insert("kit_hash".into(), atlas.kit_hash.clone().map(Value::from).unwrap_or(Value::Null));
    doc.insert(
        "roots".into(),
        Value::Array(roots.into_iter().map(|r| json!({"id": r.id, "why": r.why})).collect()),
    );
    doc.insert("nodes".into(), Value::Array(nodes));
    doc.insert("edges".into(), Value::Array(edges));
    Value::Object(doc)
}

/// Option ids are written bare in the kit (`"start_male"`); numbers are kept as their digits.
fn scalar_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Short summary line for the terminal: `nodes N, options N, edges N`.
pub fn summary(doc: &Value) -> String {
    let nodes = doc["nodes"].as_array().map(Vec::len).unwrap_or(0);
    let options: usize = doc["nodes"]
        .as_array()
        .map(|ns| ns.iter().map(|n| n["options"].as_array().map(Vec::len).unwrap_or(0)).sum())
        .unwrap_or(0);
    let edges = doc["edges"].as_array().map(Vec::len).unwrap_or(0);
    format!("nodes {nodes}, options {options}, edges {edges}")
}

// ---------------------------------------------------------------------------------------------------
// Core projects (ROADMAP L7): the same uw-flow/1 document, built from a lowered core project
// (`main.uw` + `features/`) instead of the atlas alone. Native menus come from the atlas as above;
// the mod's own menus, the options it adds to Native menus (`extend menu.x`), the code it appends
// to a Native menu's opening (`on menu.x.enter`) and its dialog lines (`talk`/`reply`) are merged
// on top. Fields are only added (`core`, `reachable`, `unreachable`, dialog `lines`), never renamed.

/// Lowers a core project exactly as `uw check` does (check.rs `check_core` setup: `slots.lock` when
/// present, a fresh lock otherwise), without writing the lock back or touching the kit. The caller
/// owns atlas loading (`crate::atlas_path` + `Atlas::from_path`), like `check_core`/`report`.
#[allow(dead_code)] // wired into `cmd_graph` by the integrator
pub fn lower_core_project(dir: &Path, atlas: &Atlas) -> Result<Lowered, String> {
    let lock = match std::fs::read_to_string(dir.join("slots.lock")) {
        Ok(text) => uw_core::slots::SlotLock::parse(&text)?,
        Err(_) => uw_core::slots::SlotLock::new(),
    };
    crate::core_build::lower_project(dir, atlas, &lock, false)
        .map_err(|problems| problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"))
}

/// True when `dir` is a core project (`main.uw`, not an old-syntax folder); see
/// `core_build::is_core_project`. Checked before calling [`flow_for_core_project`].
#[allow(dead_code)] // wired into `cmd_graph` by the integrator
pub fn is_core_project(dir: &Path) -> bool {
    crate::core_build::is_core_project(dir)
}

/// The whole flow of one core project: lower it, then [`flow_from_lowered`].
#[allow(dead_code)] // wired into `cmd_graph` by the integrator
pub fn flow_for_core_project(
    dir: &Path,
    atlas: &Atlas,
    roots: Vec<Root>,
    generator: &str,
    desc: &Descriptions,
) -> Result<Value, String> {
    let lowered = lower_core_project(dir, atlas)?;
    Ok(flow_from_lowered(&lowered, atlas, roots, generator, desc))
}

/// The ids in `doc["unreachable"]` (menus/dialog states nothing leads to), in node order.
#[allow(dead_code)] // wired into `cmd_graph` by the integrator
pub fn unreachable_ids(doc: &Value) -> Vec<String> {
    doc["unreachable"]
        .as_array()
        .map(|ids| ids.iter().filter_map(|id| id.as_str().map(str::to_owned)).collect())
        .unwrap_or_default()
}

/// Finds the flow node a command-line root names: an exact id (`mnu_uw_main_a`), a menu id without
/// its tag (`uw_main_a`), or a bare menu name (`a`) when exactly one menu ends with `_<name>`.
#[allow(dead_code)] // wired into `cmd_graph` by the integrator
pub fn core_root(doc: &Value, query: &str) -> Option<Root> {
    let query = query.trim();
    let nodes = doc["nodes"].as_array()?;
    let menus: Vec<&str> = nodes
        .iter()
        .filter(|n| n["kind"] == "menu")
        .filter_map(|n| n["id"].as_str())
        .collect();
    let found = menus.iter().find(|id| **id == query || **id == format!("mnu_{query}")).cloned().or_else(|| {
        let suffix = format!("_{query}");
        let mut hits = menus.iter().filter(|id| id.ends_with(&suffix));
        match (hits.next(), hits.next()) {
            (Some(hit), None) => Some(*hit),
            _ => None,
        }
    });
    found.map(|id| Root { id: id.to_owned(), why: "chosen on the command line".into() })
}

/// An operation's argument as the kit writes it, for statement display.
fn arg_text(arg: &Arg) -> String {
    match arg {
        Arg::Int(n) => n.to_string(),
        Arg::Local(s) | Arg::Global(s) | Arg::Name(s) | Arg::Text(s) => s.clone(),
        Arg::Reg(n) => format!("reg{n}"),
    }
}

/// Lowered operations as legacy statements (`{op, args, not, or_next, text_tr}`).
fn statements_lowered(ops: &[Op], desc: &Descriptions) -> Value {
    Value::Array(
        ops.iter()
            .map(|op| {
                json!({
                    "op": op.name,
                    "args": op.args.iter().map(arg_text).collect::<Vec<_>>(),
                    "not": op.neg,
                    "or_next": op.this_or_next,
                    "text_tr": desc.ops.get(&op.name).map(|d| d.0.clone()).unwrap_or_default(),
                })
            })
            .collect(),
    )
}

/// The node id a lowered operation's first argument points to: the atlas entry the kit resolves it
/// to, or the written id itself for project-generated entries (`mnu_uw_<feature>_<name>`,
/// `script_uw_…`) that the atlas cannot know. Quick strings are never targets.
fn lowered_target_id(atlas: &Atlas, arg: &Arg) -> Option<String> {
    let text = match arg {
        Arg::Name(s) | Arg::Text(s) if !s.starts_with('@') => s,
        _ => return None,
    };
    Some(target_id(atlas, text).unwrap_or_else(|| text.clone()))
}

/// The arrows (`{op, to}`) leaving a lowered operation block, in statement order.
fn goes_of_lowered(atlas: &Atlas, ops: &[Op]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for op in ops {
        if let Some(screen) = op.name.strip_prefix("change_screen_") {
            out.push((op.name.clone(), format!("screen:{screen}")));
        } else if EDGE_OPS.contains(&op.name.as_str()) {
            if let Some(to) = op.args.first().and_then(|a| lowered_target_id(atlas, a)) {
                out.push((op.name.clone(), to));
            }
        }
    }
    out
}

/// Every edge target in a lowered block, for reachability seeding (code outside the menu graph —
/// scripts, triggers — can open a menu the menu edges never reach).
fn seed_targets(atlas: &Atlas, ops: &[Op], seeds: &mut HashSet<String>) {
    for (_, to) in goes_of_lowered(atlas, ops) {
        seeds.insert(to);
    }
}

/// Every edge target named by any atlas entry, recursively: Native scripts open many menus, and a
/// menu only a script opens is still reachable even though no menu option leads to it.
fn atlas_edge_seeds(atlas: &Atlas) -> HashSet<String> {
    fn walk(value: &Value, atlas: &Atlas, out: &mut HashSet<String>) {
        match value {
            Value::Array(items) => {
                if items.len() >= 2 {
                    if let (Some(code), Some(text)) = (items[0].as_u64(), items[1].as_str()) {
                        if let Some(op) = atlas.op_for_code(code) {
                            if EDGE_OPS.contains(&op.name.as_str()) {
                                if let Some(to) = target_id(atlas, text) {
                                    out.insert(to);
                                }
                            }
                        }
                    }
                }
                for item in items {
                    walk(item, atlas, out);
                }
            }
            Value::Object(map) => {
                for item in map.values() {
                    walk(item, atlas, out);
                }
            }
            _ => {}
        }
    }
    let mut out = HashSet::new();
    for table in atlas.tables.values() {
        for entry in &table.entries {
            walk(&entry.value, atlas, &mut out);
        }
    }
    out
}

fn node_pos(nodes: &[Value], id: &str) -> Option<usize> {
    nodes.iter().position(|n| n["id"] == id)
}

/// A fresh menu node for a project menu (or a Native menu only named by `extend`/`on …enter`).
fn bare_menu_node(id: &str) -> Value {
    json!({
        "id": id, "kind": "menu", "index": -1, "text": "", "source": "core", "stub": false,
        "on_enter_goes_to": [], "on_enter_does": [], "options": [], "core": true,
    })
}

/// One lowered menu option as a flow option, with its arrows.
fn option_json(opt: &MenuOpt, index: usize, atlas: &Atlas, desc: &Descriptions) -> (Value, Vec<(String, String)>) {
    let id = format!("mno_{}", opt.id);
    // Condition first (it runs to decide whether the button shows), then the consequence;
    // first-mention dedup across the two blocks, as in `flow`.
    let mut goes = goes_of_lowered(atlas, &opt.condition);
    goes.extend(goes_of_lowered(atlas, &opt.consequence));
    let goes = dedup_goes(goes);
    let value = json!({
        "index": index,
        "id": id,
        "text": opt.text,
        "conditional": !opt.condition.is_empty(),
        "goes_to": goes_json(&goes),
        "condition": statements_lowered(&opt.condition, desc),
        "does": statements_lowered(&opt.consequence, desc),
    });
    (value, goes)
}

/// The `uw-flow/1` document of a lowered core project: Native menus (from the atlas, as in
/// [`flow`]) with the mod's menus/options/dialogs merged in, every arrow target on a node, and
/// `reachable`/`unreachable` computed from the roots plus everything any lowered or Native code
/// block jumps to. A node with `reachable: false` is a stage nothing leads to (ROADMAP L7).
#[allow(dead_code)] // wired into `cmd_graph` by the integrator
pub fn flow_from_lowered(
    lowered: &Lowered,
    atlas: &Atlas,
    roots: Vec<Root>,
    generator: &str,
    desc: &Descriptions,
) -> Value {
    let mut doc = flow(atlas, roots, generator, desc);
    let obj = doc.as_object_mut().expect("flow root object");
    obj.insert("core".into(), Value::Bool(true));
    let mut nodes = match obj.remove("nodes") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };
    let mut edges = match obj.remove("edges") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };

    // The mod's own menus.
    for menu in &lowered.menus {
        let id = format!("mnu_{}", menu.name);
        let on_enter = goes_of_lowered(atlas, &menu.enter);
        let mut options = Vec::new();
        for (index, opt) in menu.options.iter().enumerate() {
            let (value, goes) = option_json(opt, index, atlas, desc);
            let option_id = value["id"].as_str().unwrap_or_default().to_owned();
            for (op, to) in &goes {
                edges.push(json!({"from": id, "to": to, "op": op, "via_option": option_id, "option_index": index}));
            }
            options.push(value);
        }
        for (op, to) in &on_enter {
            edges.push(json!({"from": id, "to": to, "op": op, "via_option": null, "option_index": null}));
        }
        let node = json!({
            "id": id, "kind": "menu", "index": -1, "text": menu.text, "source": "core", "stub": false,
            "on_enter_goes_to": goes_json(&on_enter),
            "on_enter_does": statements_lowered(&menu.enter, desc),
            "options": options, "core": true,
        });
        if let Some(pos) = node_pos(&nodes, &id) {
            nodes[pos] = node;
        } else {
            nodes.push(node);
        }
    }

    // Options added to a Native (or project) menu, at their written place.
    for (menu_name, opt) in &lowered.menu_options {
        let id = format!("mnu_{menu_name}");
        let pos = match node_pos(&nodes, &id) {
            Some(pos) => pos,
            None => {
                nodes.push(bare_menu_node(&id));
                nodes.len() - 1
            }
        };
        let options = nodes[pos]["options"].as_array_mut().expect("menu options");
        let insert_at = match &opt.place {
            uw_core::OptionPlace::After(anchor) => options
                .iter()
                .position(|o| o["id"] == format!("mno_{anchor}"))
                .map_or(options.len(), |at| at + 1),
            uw_core::OptionPlace::Before(anchor) => {
                options.iter().position(|o| o["id"] == format!("mno_{anchor}")).unwrap_or(options.len())
            }
            uw_core::OptionPlace::End => options.len(),
        };
        let (value, goes) = option_json(opt, insert_at, atlas, desc);
        let option_id = value["id"].as_str().unwrap_or_default().to_owned();
        options.insert(insert_at, value);
        for (index, option) in options.iter_mut().enumerate() {
            option["index"] = json!(index);
        }
        for (op, to) in &goes {
            edges.push(json!({"from": id, "to": to, "op": op, "via_option": option_id, "option_index": insert_at}));
        }
    }

    // Code appended to a Native menu's opening block (`on menu.x.enter`).
    for (menu_name, ops) in &lowered.menu_appends {
        let id = format!("mnu_{menu_name}");
        let pos = match node_pos(&nodes, &id) {
            Some(pos) => pos,
            None => {
                nodes.push(bare_menu_node(&id));
                nodes.len() - 1
            }
        };
        let goes = goes_of_lowered(atlas, ops);
        for (op, to) in &goes {
            edges.push(json!({"from": id, "to": to, "op": op, "via_option": null, "option_index": null}));
        }
        if let Some(list) = nodes[pos]["on_enter_goes_to"].as_array_mut() {
            list.extend(goes_values(&goes));
        }
        if let (Some(list), Value::Array(stmts)) =
            (nodes[pos]["on_enter_does"].as_array_mut(), statements_lowered(ops, desc))
        {
            list.extend(stmts);
        }
    }

    // Menus and dialog states changed by `override`: their arrows join the graph (the operations
    // themselves stay on the Native node, as `flow` drew it).
    for edit in &lowered.native_edits {
        use uw_core::{EditAt, EditChange};
        let blocks: Vec<&[Op]> = match &edit.change {
            EditChange::Ops { ops, .. } => vec![ops.as_slice()],
            EditChange::Conditional { cond, body, .. } => vec![cond.as_slice(), body.as_slice()],
            _ => Vec::new(),
        };
        let Some(from) = (match &edit.at {
            EditAt::Entry { table, name } if table == "menus" => Some(format!("mnu_{name}")),
            EditAt::Line { state, .. } => Some(format!("dialog:{state}")),
            _ => None,
        }) else {
            continue;
        };
        for block_ops in blocks {
            for (op, to) in goes_of_lowered(atlas, block_ops) {
                edges.push(json!({"from": from, "to": to, "op": op, "via_option": null, "option_index": null}));
            }
        }
        if node_pos(&nodes, &from).is_none() && from.starts_with("dialog:") {
            nodes.push(json!({
                "id": from, "kind": "dialog", "index": -1, "text": "", "source": edit.origin, "stub": false,
                "on_enter_goes_to": [], "on_enter_does": [], "options": [], "lines": [], "core": true,
            }));
        }
    }

    // Dialog lines, grouped by the state they speak from: one node per state, its lines as
    // `lines`, and an arrow per line to the state it hands over to (op `talk`/`reply`).
    let mut states: Vec<(String, Vec<&uw_core::DialogLine>)> = Vec::new();
    for line in &lowered.dialog_lines {
        match states.iter_mut().find(|(state, _)| state == &line.from) {
            Some((_, lines)) => lines.push(line),
            None => states.push((line.from.clone(), vec![line])),
        }
    }
    for (state, lines) in &states {
        let from_id = format!("dialog:{state}");
        let mut line_values = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            let id = format!("dlga_{state}_{index}");
            let to_id = format!("dialog:{}", line.to);
            let goes = goes_of_lowered(atlas, &line.consequence);
            edges.push(json!({
                "from": from_id, "to": to_id, "op": if line.player { "reply" } else { "talk" },
                "via_option": id, "option_index": index,
            }));
            for (op, to) in &goes {
                edges.push(json!({"from": from_id, "to": to, "op": op, "via_option": id, "option_index": index}));
            }
            line_values.push(json!({
                "index": index, "id": id, "player": line.player, "from": line.from, "to": line.to,
                "text": line.text, "conditional": !line.condition.is_empty(),
                "goes_to": goes_json(&goes),
                "condition": statements_lowered(&line.condition, desc),
                "does": statements_lowered(&line.consequence, desc),
                "origin": line.origin,
            }));
        }
        let node = json!({
            "id": from_id, "kind": "dialog", "index": -1, "text": "", "source": lines[0].origin,
            "stub": false, "on_enter_goes_to": [], "on_enter_does": [], "options": [],
            "lines": line_values, "core": true,
        });
        if let Some(pos) = node_pos(&nodes, &from_id) {
            nodes[pos]["lines"] = node["lines"].clone();
        } else {
            nodes.push(node);
        }
    }

    // The mod's own scripts (`fn`s lowered to `script_uw_<feature>_<name>`, event handlers and
    // the engine dispatchers): one node each, plus an arrow for every jump/call in the body.
    // Without this a `menu -> call_script helper -> jump_to_menu` chain stops at the helper
    // stub in the tree, and a script nothing calls is absent from the flow instead of marked
    // unreachable. Appends/prepends to a Native script contribute the same arrows from that
    // script's id.
    for (name, ops) in &lowered.scripts {
        // `lowered.scripts` names are the bare `uw_<feature>_<name>`; the arrows that call
        // them use the full id (`script_uw_…`, as the kit writes it), so the node takes that.
        let id = if name.starts_with("script_") { name.clone() } else { format!("script_{name}") };
        let source = lowered
            .script_origins
            .iter()
            .find(|o| o.script == *name || o.script == id)
            .map(|o| format!("{}:{}", o.file, o.line))
            .unwrap_or_else(|| "core".to_owned());
        let node = json!({
            "id": id, "kind": "script", "index": -1, "text": "", "source": source, "stub": false,
            "on_enter_goes_to": [], "on_enter_does": [], "options": [], "lines": [], "core": true,
        });
        match node_pos(&nodes, &id) {
            Some(pos) => nodes[pos] = node,
            None => nodes.push(node),
        }
        // Seeded with arrows already on the flow from this id (the atlas base flow now
        // expands referenced Native stub scripts one hop): first mention wins, no duplicates.
        let mut seen: HashSet<(String, String)> = edges
            .iter()
            .filter(|e| e["from"] == id)
            .filter_map(|e| Some((e["op"].as_str()?.to_owned(), e["to"].as_str()?.to_owned())))
            .collect();
        for (op, to) in goes_of_lowered(atlas, ops) {
            if seen.insert((op.clone(), to.clone())) {
                edges.push(json!({"from": id, "to": to, "op": op, "via_option": null, "option_index": null}));
            }
        }
    }
    for (name, ops) in lowered.script_appends.iter().chain(&lowered.script_prepends) {
        let from = target_id(atlas, name).unwrap_or_else(|| name.clone());
        let mut seen: HashSet<(String, String)> = edges
            .iter()
            .filter(|e| e["from"] == from)
            .filter_map(|e| Some((e["op"].as_str()?.to_owned(), e["to"].as_str()?.to_owned())))
            .collect();
        for (op, to) in goes_of_lowered(atlas, ops) {
            if seen.insert((op.clone(), to.clone())) {
                edges.push(json!({"from": from, "to": to, "op": op, "via_option": null, "option_index": null}));
            }
        }
    }

    // Reachability seeds: everything any code block jumps to opens its target, menus included.
    // Script bodies are not seeds themselves any more: their targets are reached through the
    // script node's own arrows when the script is reached (a root, a menu/dialog edge, or a
    // seed from a trigger/presentation/append block that calls it), so a menu only a dead
    // script jumps to stays honestly unreachable.
    let mut seeds = atlas_edge_seeds(atlas);
    for (_, ops) in lowered.script_appends.iter().chain(&lowered.script_prepends) {
        seed_targets(atlas, ops, &mut seeds);
    }
    for trigger in &lowered.mission_triggers {
        seed_targets(atlas, &trigger.conditions, &mut seeds);
        seed_targets(atlas, &trigger.body, &mut seeds);
    }
    for trigger in &lowered.simple_triggers {
        seed_targets(atlas, &trigger.body, &mut seeds);
    }
    for presentation in &lowered.presentations {
        seed_targets(atlas, &presentation.on_load, &mut seeds);
        seed_targets(atlas, &presentation.on_run, &mut seeds);
        for (_, ops) in &presentation.others {
            seed_targets(atlas, ops, &mut seeds);
        }
    }
    for (_, _, ops) in &lowered.scene_prop_triggers {
        seed_targets(atlas, ops, &mut seeds);
    }
    for (_, _, ops) in &lowered.overrides {
        if let Some(ops) = ops {
            seed_targets(atlas, ops, &mut seeds);
        }
    }

    // Every arrow target gets a node, as in `flow`.
    let mut known: HashSet<String> =
        nodes.iter().filter_map(|n| n["id"].as_str().map(str::to_owned)).collect();
    let mut stubs = Vec::new();
    for edge in &edges {
        let to = edge["to"].as_str().unwrap_or_default();
        if known.insert(to.to_owned()) {
            let kind = if to.starts_with("dialog:") { "dialog" } else { stub_kind(to) };
            stubs.push(json!({
                "id": to, "kind": kind, "index": -1, "text": "", "source": "", "stub": true,
                "on_enter_goes_to": [], "on_enter_does": [], "options": [], "lines": [],
            }));
        }
    }
    nodes.extend(stubs);
    for node in &mut nodes {
        describe_node(node, desc);
    }

    // Reachable = from a root (or `dialog:start`, the state dialogs open in), along the arrows,
    // plus every seed target. Everything else is an unreachable stage.
    let mut adjacency: HashMap<String, Vec<String>> = HashMap::new();
    for edge in &edges {
        if let (Some(from), Some(to)) = (edge["from"].as_str(), edge["to"].as_str()) {
            adjacency.entry(from.to_owned()).or_default().push(to.to_owned());
        }
    }
    let mut visited: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    let seed = |id: &str, visited: &mut HashSet<String>, queue: &mut VecDeque<String>| {
        if visited.insert(id.to_owned()) {
            queue.push_back(id.to_owned());
        }
    };
    if let Some(roots) = doc["roots"].as_array() {
        for root in roots {
            if let Some(id) = root["id"].as_str() {
                let id = id.to_owned();
                seed(&id, &mut visited, &mut queue);
            }
        }
    }
    for id in &seeds {
        seed(id, &mut visited, &mut queue);
    }
    seed("dialog:start", &mut visited, &mut queue);
    while let Some(id) = queue.pop_front() {
        if let Some(tos) = adjacency.get(&id) {
            for to in tos {
                seed(to, &mut visited, &mut queue);
            }
        }
    }
    let mut unreachable = Vec::new();
    for node in &mut nodes {
        let id = node["id"].as_str().unwrap_or_default().to_owned();
        let reachable = visited.contains(&id);
        node["reachable"] = json!(reachable);
        if !reachable && node["stub"] != json!(true) {
            unreachable.push(id);
        }
    }

    let obj = doc.as_object_mut().expect("flow root object");
    obj.insert("nodes".into(), Value::Array(nodes));
    obj.insert("edges".into(), Value::Array(edges));
    obj.insert("unreachable".into(), Value::Array(unreachable.into_iter().map(Value::from).collect()));
    doc
}

/// `goes_of_lowered` arrows as legacy `{op, to}` values (a `goes_json` twin for owned pairs).
fn goes_values(goes: &[(String, String)]) -> Vec<Value> {
    goes.iter().map(|(op, to)| json!({"op": op, "to": to})).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn kit_atlas() -> Atlas {
        Atlas::from_path(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../uw_core/tests/fixtures/atlas_kit.json"
        ))
        .expect("kit atlas fixture")
    }

    fn temp_project(files: &[(&str, &str)]) -> std::path::PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "uw_flow_core_test_{}_{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in files {
            let full = dir.join(path);
            std::fs::create_dir_all(full.parent().expect("parent")).expect("mkdir");
            std::fs::write(&full, text).expect("write fixture");
        }
        dir
    }

    fn find<'a>(doc: &'a Value, id: &str) -> &'a Value {
        doc["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .find(|n| n["id"] == id)
            .unwrap_or_else(|| panic!("no node {id}"))
    }

    #[test]
    fn a_core_project_menu_jump_dialog_and_orphan_are_on_the_flow() {
        let dir = temp_project(&[(
            "main.uw",
            "menu a {\n  text = \"Menu A\"\n  option go \"Go to B\" {\n    b.jump()\n  }\n}\n\
             menu b {\n  text = \"Menu B\"\n  option stay \"Stay\" {\n  }\n}\n\
             menu orphan {\n  text = \"Nowhere\"\n  option stay \"Stay\" {\n  }\n}\n\
             talk start -> hall \"Hello in the hall.\"\n\
             reply hall -> start \"Back to the start.\"\n",
        )]);
        assert!(is_core_project(&dir));
        let atlas = kit_atlas();
        let doc = flow_for_core_project(
            &dir,
            &atlas,
            vec![Root { id: "mnu_uw_main_a".into(), why: "test root".into() }],
            "uw graph --json",
            &Descriptions::default(),
        )
        .expect("core flow");

        assert_eq!(doc["format"], "uw-flow/1");
        assert_eq!(doc["core"], true);
        let a = find(&doc, "mnu_uw_main_a");
        assert_eq!(a["kind"], "menu");
        assert_eq!(a["stub"], false);
        assert!(a["text"].as_str().unwrap_or_default().contains("Menu A"), "{a}");
        let go = &a["options"][0];
        assert_eq!(go["text"], "Go to B");
        assert_eq!(go["goes_to"][0]["to"], "mnu_uw_main_b");
        assert_eq!(go["goes_to"][0]["op"], "jump_to_menu");
        assert!(doc["edges"].as_array().unwrap().iter().any(|e| {
            e["from"] == "mnu_uw_main_a" && e["to"] == "mnu_uw_main_b" && e["via_option"] == go["id"]
        }));

        let b = find(&doc, "mnu_uw_main_b");
        assert_eq!(b["reachable"], true);
        let orphan = find(&doc, "mnu_uw_main_orphan");
        assert_eq!(orphan["reachable"], false);
        assert!(unreachable_ids(&doc).contains(&"mnu_uw_main_orphan".to_owned()));

        let start = find(&doc, "dialog:start");
        assert_eq!(start["kind"], "dialog");
        assert_eq!(start["lines"][0]["to"], "hall");
        assert_eq!(start["lines"][0]["player"], false);
        let hall = find(&doc, "dialog:hall");
        assert_eq!(hall["reachable"], true);
        assert!(doc["edges"].as_array().unwrap().iter().any(|e| {
            e["from"] == "dialog:start" && e["to"] == "dialog:hall" && e["op"] == "talk"
        }));

        assert_eq!(core_root(&doc, "mnu_uw_main_b").map(|r| r.id).as_deref(), Some("mnu_uw_main_b"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_menu_calling_a_helper_script_keeps_the_chain_and_a_dead_script_is_unreachable() {
        let dir = temp_project(&[(
            "main.uw",
            "menu a {\n  text = \"Menu A\"\n  option go \"Go\" {\n    helper()\n  }\n}\n\
             menu b {\n  text = \"Menu B\"\n  option stay \"Stay\" {\n  }\n}\n\
             menu orphan {\n  text = \"Nowhere\"\n  option stay \"Stay\" {\n  }\n}\n\
             fn helper() {\n  b.jump()\n}\n\
             fn dead() {\n  orphan.jump()\n}\n",
        )]);
        let atlas = kit_atlas();
        let doc = flow_for_core_project(
            &dir,
            &atlas,
            vec![Root { id: "mnu_uw_main_a".into(), why: "test root".into() }],
            "uw graph --json",
            &Descriptions::default(),
        )
        .expect("core flow");

        // The helper is a node of its own, reached from the menu, and its jump arrow to
        // menu B is on the flow (before this, the chain stopped at the helper stub).
        let helper = find(&doc, "script_uw_main_helper");
        assert_eq!(helper["kind"], "script");
        assert_eq!(helper["stub"], false);
        assert_eq!(helper["reachable"], true);
        let edges = doc["edges"].as_array().expect("edges");
        assert!(edges.iter().any(|e| {
            e["from"] == "mnu_uw_main_a" && e["to"] == "script_uw_main_helper" && e["op"] == "call_script"
        }), "{edges:?}");
        assert!(edges.iter().any(|e| {
            e["from"] == "script_uw_main_helper" && e["to"] == "mnu_uw_main_b" && e["op"] == "jump_to_menu"
        }), "{edges:?}");
        assert_eq!(find(&doc, "mnu_uw_main_b")["reachable"], true);

        // A script nothing calls is on the flow as unreachable, and the menu only it
        // jumps to is not promoted to reachable by its seeding.
        let dead = find(&doc, "script_uw_main_dead");
        assert_eq!(dead["reachable"], false);
        assert!(unreachable_ids(&doc).contains(&"script_uw_main_dead".to_owned()));
        assert_eq!(find(&doc, "mnu_uw_main_orphan")["reachable"], false);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atlas_condition_calls_and_one_hop_stub_scripts_are_on_the_flow() {
        // A menu option whose condition calls a script, the same call repeated in its
        // consequence, a referenced script whose body jumps/call onward, a script it calls
        // (second hop: must NOT be expanded) and a script nothing references (never a node).
        let fixture = r#"{
          "schema": 1, "kit_hash": "cond", "hooks": [], "ranges": [], "globals": [],
          "ops": [
            {"name":"call_script","code":1,"line":10,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"jump_to_menu","code":2060,"line":30,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"neg","code":2147483648,"line":1,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
            {"name":"this_or_next","code":1073741824,"line":2,"signature":"","lhs":false,"can_fail":false,"global_lhs":false}
          ],
          "constants": [
            {"name":"op_num_value_bits","value":56,"module":"header_common","line":1},
            {"name":"tag_register","value":1,"module":"header_common","line":2}
          ],
          "tables": {
            "menus": {"module":"module_game_menus","var":"game_menus","id_file":"ID_menus","id_prefix":"menu_","ref_tag":"mnu",
              "entries": [
                {"index":0,"name":"start","id":"menu_start","dup":null,"line":10,"value":["start",0,"Start","none",{"list":[]},{"list":[
                  ["check",{"list":[[1,"script_give"]]},"Check",{"list":[[2060,"mnu_town"]]}],
                  ["dup",{"list":[[1,"script_give"],[1,"script_give"]]},"Dup",{"list":[[1,"script_give"],[2060,"mnu_town"]]}]
                ]}]},
                {"index":1,"name":"town","id":"menu_town","dup":null,"line":20,"value":["town",0,"Town","none",{"list":[]},{"list":[]}]}
              ]},
            "scripts": {"module":"module_scripts","var":"scripts","id_file":"ID_scripts","id_prefix":"script_","ref_tag":"script",
              "entries": [
                {"index":0,"name":"give","id":"script_give","dup":null,"line":5,"value":["give",{"list":[[2060,"mnu_town"],[2060,"mnu_town"],[1,"script_other"]]}]},
                {"index":1,"name":"other","id":"script_other","dup":null,"line":15,"value":["other",{"list":[[2060,"mnu_start"]]}]},
                {"index":2,"name":"idle","id":"script_idle","dup":null,"line":25,"value":["idle",{"list":[[2060,"mnu_town"]]}]}
              ]}
          }
        }"#;
        let dir = temp_project(&[("atlas.json", fixture)]);
        let atlas = Atlas::from_path(&dir.join("atlas.json")).expect("fixture atlas");
        let doc = flow(
            &atlas,
            vec![Root { id: "menu_start".into(), why: "test root".into() }],
            "uw graph --json",
            &Descriptions::default(),
        );
        let edges = doc["edges"].as_array().expect("edges");
        let count = |from: &str, to: &str, via: Option<&str>| {
            edges
                .iter()
                .filter(|e| {
                    e["from"] == from && e["to"] == to && via.is_none_or(|v| e["via_option"] == v)
                })
                .count()
        };
        // Condition call is an edge from the menu, via its option (condition first in goes_to).
        assert_eq!(count("menu_start", "script_give", Some("mno_check")), 1, "{edges:?}");
        let start = find(&doc, "menu_start");
        assert_eq!(start["options"][0]["goes_to"][0]["op"], "call_script");
        assert_eq!(start["options"][0]["goes_to"][0]["to"], "script_give");
        assert_eq!(start["options"][0]["goes_to"][1]["to"], "menu_town");
        // First-mention dedup: the dup option mentions script_give three times, one edge.
        assert_eq!(count("menu_start", "script_give", Some("mno_dup")), 1, "{edges:?}");
        assert_eq!(start["options"][1]["goes_to"].as_array().unwrap().len(), 2, "{start}");
        // One hop: the referenced stub script's own arrows, deduped, with new stub targets.
        assert_eq!(count("script_give", "menu_town", None), 1, "{edges:?}");
        assert_eq!(count("script_give", "script_other", None), 1, "{edges:?}");
        let other = find(&doc, "script_other");
        assert_eq!((other["kind"].as_str(), other["stub"].as_bool()), (Some("script"), Some(true)));
        // Second hop stops, and unreferenced scripts never become nodes.
        assert_eq!(count("script_other", "menu_start", None), 0, "{edges:?}");
        assert!(doc["nodes"].as_array().unwrap().iter().all(|n| n["id"] != "script_idle"), "{doc}");
        assert_eq!(edges.len(), 6, "{edges:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_lowered_menu_condition_call_is_an_edge_and_reaches_the_helper() {
        let dir = temp_project(&[(
            "main.uw",
            "menu a {\n  text = \"Menu A\"\n  option go \"Go\" when helper() == 1 {\n    b.jump()\n  }\n}\n\
             menu b {\n  text = \"Menu B\"\n  option stay \"Stay\" {\n  }\n}\n\
             fn helper() {\n  return 1\n}\n",
        )]);
        let atlas = kit_atlas();
        let doc = flow_for_core_project(
            &dir,
            &atlas,
            vec![Root { id: "mnu_uw_main_a".into(), why: "test root".into() }],
            "uw graph --json",
            &Descriptions::default(),
        )
        .expect("core flow");
        let edges = doc["edges"].as_array().expect("edges");
        assert!(edges.iter().any(|e| {
            e["from"] == "mnu_uw_main_a"
                && e["to"] == "script_uw_main_helper"
                && e["op"] == "call_script"
                && e["via_option"] == "mno_uw_main_go"
        }), "{edges:?}");
        let a = find(&doc, "mnu_uw_main_a");
        assert_eq!(a["options"][0]["goes_to"][0]["to"], "script_uw_main_helper");
        assert_eq!(a["options"][0]["goes_to"][1]["to"], "mnu_uw_main_b");
        assert_eq!(find(&doc, "script_uw_main_helper")["reachable"], true);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_core_project_is_an_error_not_a_flow() {
        let dir = temp_project(&[("main.uw", "menu m {\n  option x \"X\" {\n  }\n}\n")]);
        assert!(is_core_project(&dir));
        let err = flow_for_core_project(
            &dir,
            &kit_atlas(),
            Vec::new(),
            "uw graph --json",
            &Descriptions::default(),
        )
        .expect_err("menu without text must fail");
        assert!(err.contains("text"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
