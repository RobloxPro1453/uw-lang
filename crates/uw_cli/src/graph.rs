//! What leads where: the menus / scripts / dialogs one Native thing leads to, as a tree.

use std::collections::{HashMap, HashSet};

use crate::model::{self, Model, Target};

/// One line of the graph tree: where it sits, what it is and how its parent reaches it.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct TreeLine {
    pub depth: usize,
    pub target: Target,
    pub label: String,
    pub hint: Option<String>,
    /// Operation of the statement that mentions this line under its parent.
    pub op: Option<String>,
    /// True when the target was already shown higher up, so it is not expanded again.
    pub repeat: bool,
}

/// Depth-first tree of the entries `root` leads to, down to `max_depth` (0 = the root only).
#[allow(dead_code)]
pub fn tree(model: &Model, root: &Target, max_depth: usize) -> Vec<TreeLine> {
    let mut lines = Vec::new();
    let mut shown = HashSet::new();
    shown.insert(root.clone());
    lines.push(line(model, 0, root, None, false));
    if max_depth > 0 {
        expand(model, root, 1, max_depth, &mut shown, &mut lines);
    }
    lines
}

/// Draws the tree, one line each: two spaces per depth, then the label, the operation, the
/// in-game name/text and `↺` for a repeat.
#[allow(dead_code)]
pub fn render_text(lines: &[TreeLine]) -> String {
    let mut out = String::new();
    for line in lines {
        for _ in 0..line.depth {
            out.push_str("  ");
        }
        out.push_str(&line.label);
        if let Some(op) = &line.op {
            out.push_str(&format!("  ({op})"));
        }
        if let Some(hint) = &line.hint {
            out.push_str(&format!("  \"{}\"", model::short(hint, 50)));
        }
        if line.repeat {
            out.push_str("  ↺");
        }
        out.push('\n');
    }
    out
}

fn line(model: &Model, depth: usize, target: &Target, op: Option<&str>, repeat: bool) -> TreeLine {
    let hint = match target {
        Target::Entry { table, index } => {
            model::entry_hint(table, &model.atlas.tables[table].entries[*index])
        }
        Target::Global(_) | Target::Op(_) | Target::Const(_) => None,
    };
    TreeLine { depth, target: target.clone(), label: model.label(target), hint, op: op.map(str::to_owned), repeat }
}

/// Adds the entry children of `source` at `depth` and, under each new one, its own children.
fn expand(
    model: &Model,
    source: &Target,
    depth: usize,
    max_depth: usize,
    shown: &mut HashSet<Target>,
    lines: &mut Vec<TreeLine>,
) {
    // Each child once per parent, with the operation of its first mention.
    let mut seen_children = HashSet::new();
    for (child, op) in model.outgoing(source) {
        if !matches!(child, Target::Entry { .. }) || !seen_children.insert(child) {
            continue;
        }
        let repeat = !shown.insert(child.clone());
        lines.push(line(model, depth, child, op.as_deref(), repeat));
        if !repeat && depth < max_depth {
            expand(model, child, depth + 1, max_depth, shown, lines);
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// Core projects (ROADMAP L7): the same tree, drawn from a `uw-flow/1` document (see
// `flow_json::flow_from_lowered`) instead of the atlas model. Node ids are flow ids
// (`mnu_uw_main_a`, `dialog:start`, …); text output and repeat marking match the legacy tree.

/// One line of a flow-document tree: like [`TreeLine`], but addressed by flow node id.
#[derive(Debug, Clone)]
pub struct FlowLine {
    pub depth: usize,
    pub id: String,
    pub hint: Option<String>,
    /// Operation of the edge that reaches this line under its parent.
    pub op: Option<String>,
    /// True when the target was already shown higher up, so it is not expanded again.
    pub repeat: bool,
    /// True when the flow marks this node unreachable from its roots (a stage nothing leads to).
    pub unreachable: bool,
}

fn flow_maps(doc: &serde_json::Value) -> (HashMap<String, Option<String>>, HashMap<String, bool>) {
    use std::collections::HashMap;
    let mut hints = HashMap::new();
    let mut reachable = HashMap::new();
    if let Some(nodes) = doc["nodes"].as_array() {
        for node in nodes {
            let Some(id) = node["id"].as_str() else { continue };
            let text = node["text"].as_str().filter(|t| !t.trim().is_empty()).map(str::to_owned);
            hints.insert(id.to_owned(), text);
            if let Some(flag) = node["reachable"].as_bool() {
                reachable.insert(id.to_owned(), flag);
            }
        }
    }
    (hints, reachable)
}

/// Depth-first tree of the flow nodes `root` leads to, down to `max_depth` (0 = the root only).
/// An unknown root gives an empty tree; resolve it first (`flow_json::core_root`).
#[allow(dead_code)] // wired into `cmd_graph` by the integrator
pub fn tree_from_flow(doc: &serde_json::Value, root: &str, max_depth: usize) -> Vec<FlowLine> {
    use std::collections::{HashMap, HashSet};
    let (hints, reachable) = flow_maps(doc);
    if !hints.contains_key(root) {
        return Vec::new();
    }
    let mut outgoing: HashMap<String, Vec<(String, Option<String>)>> = HashMap::new();
    if let Some(edges) = doc["edges"].as_array() {
        for edge in edges {
            if let (Some(from), Some(to)) = (edge["from"].as_str(), edge["to"].as_str()) {
                outgoing
                    .entry(from.to_owned())
                    .or_default()
                    .push((to.to_owned(), edge["op"].as_str().map(str::to_owned)));
            }
        }
    }
    let line = |id: &str, depth: usize, op: Option<String>, repeat: bool| FlowLine {
        depth,
        id: id.to_owned(),
        hint: hints.get(id).cloned().flatten(),
        op,
        repeat,
        unreachable: reachable.get(id) == Some(&false),
    };
    fn expand_flow(
        id: &str,
        depth: usize,
        max_depth: usize,
        outgoing: &HashMap<String, Vec<(String, Option<String>)>>,
        hints: &HashMap<String, Option<String>>,
        reachable: &HashMap<String, bool>,
        shown: &mut HashSet<String>,
        lines: &mut Vec<FlowLine>,
    ) {
        let mut seen_children = HashSet::new();
        if let Some(children) = outgoing.get(id) {
            for (child, op) in children {
                if !hints.contains_key(child) || !seen_children.insert(child.clone()) {
                    continue;
                }
                let repeat = !shown.insert(child.clone());
                lines.push(FlowLine {
                    depth,
                    id: child.clone(),
                    hint: hints.get(child).cloned().flatten(),
                    op: op.clone(),
                    repeat,
                    unreachable: reachable.get(child) == Some(&false),
                });
                if !repeat && depth < max_depth {
                    expand_flow(child, depth + 1, max_depth, outgoing, hints, reachable, shown, lines);
                }
            }
        }
    }

    let mut lines = vec![line(root, 0, None, false)];
    let mut shown = HashSet::new();
    shown.insert(root.to_owned());
    if max_depth > 0 {
        expand_flow(root, 1, max_depth, &outgoing, &hints, &reachable, &mut shown, &mut lines);
    }
    lines
}

/// Draws a flow tree, one line each: two spaces per depth, then the id, the operation, the node
/// text and `↺` for a repeat, `unreachable` for a stage nothing leads to.
#[allow(dead_code)] // wired into `cmd_graph` by the integrator
pub fn render_flow_text(lines: &[FlowLine]) -> String {
    let mut out = String::new();
    for line in lines {
        for _ in 0..line.depth {
            out.push_str("  ");
        }
        out.push_str(&line.id);
        if let Some(op) = &line.op {
            out.push_str(&format!("  ({op})"));
        }
        if let Some(hint) = &line.hint {
            out.push_str(&format!("  \"{}\"", model::short(hint, 50)));
        }
        if line.repeat {
            out.push_str("  ↺");
        }
        if line.unreachable {
            out.push_str("  unreachable");
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_model() -> Model {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_refs.json");
        Model::new(uw_atlas::Atlas::from_path(path).expect("fixture"))
    }

    fn script(index: usize) -> Target {
        Target::Entry { table: "scripts".into(), index }
    }

    #[test]
    fn game_start_leads_to_its_entries_with_ops() {
        let model = fixture_model();
        let lines = tree(&model, &script(0), 3);
        let got: Vec<(usize, &str, Option<&str>, bool)> =
            lines.iter().map(|l| (l.depth, l.label.as_str(), l.op.as_deref(), l.repeat)).collect();
        assert_eq!(
            got,
            vec![
                (0, "script_game_start", None, false),
                (1, "menu_camp#1", Some("jump_to_menu"), false),
                (1, "menu_start", Some("eq"), false),
                (1, "script_helper", Some("call_script"), false),
                // helper reaches menu_start again: marked, not expanded.
                (2, "menu_start", Some("assign"), true),
            ]
        );
        assert!(lines[1..].iter().all(|l| matches!(l.target, Target::Entry { .. })));
    }

    #[test]
    fn max_depth_zero_is_only_the_root() {
        let model = fixture_model();
        let lines = tree(&model, &script(0), 0);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].depth, 0);
        assert_eq!(lines[0].label, "script_game_start");
        assert_eq!(lines[0].target, script(0));
        assert_eq!(lines[0].op, None);
        assert!(!lines[0].repeat);
    }

    const CALLS_ATLAS: &str = r#"{
      "schema": 1,
      "ops": [{"name":"call_script","code":1,"line":14,"signature":"","lhs":false,"can_fail":false,"global_lhs":false}],
      "hooks": [],
      "ranges": [],
      "tables": {
        "scripts": {"module":"module_scripts","var":"scripts","id_file":"ID_scripts","id_prefix":"script_","ref_tag":"script",
          "entries": [
            {"index":0,"name":"a","id":"script_a","dup":null,"line":10,"value":["a",{"list":[[1,"script_b"]]}]},
            {"index":1,"name":"b","id":"script_b","dup":null,"line":20,"value":["b",{"list":[[1,"script_a"]]}]}
          ]}
      }
    }"#;

    #[test]
    fn scripts_calling_each_other_terminate_and_mark_the_repeat() {
        let model = Model::new(uw_atlas::Atlas::from_str(CALLS_ATLAS).expect("inline atlas"));
        let lines = tree(&model, &script(0), 10);
        let got: Vec<(usize, &str, Option<&str>, bool)> =
            lines.iter().map(|l| (l.depth, l.label.as_str(), l.op.as_deref(), l.repeat)).collect();
        assert_eq!(
            got,
            vec![
                (0, "script_a", None, false),
                (1, "script_b", Some("call_script"), false),
                (2, "script_a", Some("call_script"), true),
            ]
        );
    }

    #[test]
    fn render_text_draws_depth_ops_hints_and_repeat() {
        let lines = vec![
            TreeLine {
                depth: 0,
                target: Target::Op("call_script".into()),
                label: "call_script".into(),
                hint: None,
                op: None,
                repeat: false,
            },
            TreeLine {
                depth: 1,
                target: Target::Entry { table: "menus".into(), index: 0 },
                label: "menu_start".into(),
                hint: Some("Hi".into()),
                op: Some("jump_to_menu".into()),
                repeat: false,
            },
            TreeLine {
                depth: 2,
                target: Target::Entry { table: "menus".into(), index: 1 },
                label: "menu_camp#1".into(),
                hint: Some("x".repeat(60)),
                op: None,
                repeat: true,
            },
        ];
        assert_eq!(
            render_text(&lines),
            format!(
                "call_script\n  menu_start  (jump_to_menu)  \"Hi\"\n    menu_camp#1  \"{}…\"  ↺\n",
                "x".repeat(49)
            )
        );
    }

    const FLOW_DOC: &str = r#"{
      "format": "uw-flow/1", "core": true, "roots": [{"id": "mnu_uw_main_a", "why": "test"}],
      "nodes": [
        {"id": "mnu_uw_main_a", "kind": "menu", "text": "Menu A", "reachable": true},
        {"id": "mnu_uw_main_b", "kind": "menu", "text": "Menu B", "reachable": true},
        {"id": "mnu_uw_main_orphan", "kind": "menu", "text": "Nowhere", "reachable": false}
      ],
      "edges": [
        {"from": "mnu_uw_main_a", "to": "mnu_uw_main_b", "op": "jump_to_menu", "via_option": "mno_go", "option_index": 0},
        {"from": "mnu_uw_main_b", "to": "mnu_uw_main_a", "op": "jump_to_menu", "via_option": "mno_back", "option_index": 0}
      ],
      "unreachable": ["mnu_uw_main_orphan"]
    }"#;

    #[test]
    fn flow_tree_follows_edges_and_marks_repeats_and_unreachable_roots() {
        let doc: serde_json::Value = serde_json::from_str(FLOW_DOC).expect("doc");
        let lines = tree_from_flow(&doc, "mnu_uw_main_a", 4);
        let got: Vec<(usize, &str, Option<&str>, bool, bool)> = lines
            .iter()
            .map(|l| (l.depth, l.id.as_str(), l.op.as_deref(), l.repeat, l.unreachable))
            .collect();
        assert_eq!(
            got,
            vec![
                (0, "mnu_uw_main_a", None, false, false),
                (1, "mnu_uw_main_b", Some("jump_to_menu"), false, false),
                (2, "mnu_uw_main_a", Some("jump_to_menu"), true, false),
            ]
        );
        let text = render_flow_text(&lines);
        assert!(text.starts_with("mnu_uw_main_a"), "{text}");
        assert!(text.contains("mnu_uw_main_b  (jump_to_menu)  \"Menu B\""), "{text}");
        assert!(text.contains("↺"), "{text}");
        assert!(!text.contains("unreachable"), "{text}");

        let orphan = tree_from_flow(&doc, "mnu_uw_main_orphan", 2);
        assert_eq!(orphan.len(), 1);
        assert!(orphan[0].unreachable);
        assert!(render_flow_text(&orphan).contains("unreachable"));
        assert!(tree_from_flow(&doc, "mnu_nope", 2).is_empty());
    }
}
