//! Engine layer: the decompiled-mod model and its rules. No window, no disk.
//!
//! Everything here is computed from the `rawops.json` document `uw decompile` writes
//! (format `uw-rawops/1`): operation blocks per table, records, and the cross-references
//! between them (who calls a script, who jumps to a menu, who mentions a record).
//! The UI renders this model; a future language change only touches the loader
//! (`storage`) and the printers that produced the dump — block identity here is the
//! stable `label` string, never a text offset.
//!
//! Invariants the UI may rely on:
//! - A block's identity is its producer-assigned `label` (`scripts/game_start`,
//!   `menus/camp/go/consequence`): table + owning record + block role. Labels are
//!   derived from the mod's structure, so they survive reprinting the dump and any
//!   reformatting of the generated UW text. Text offsets would shift under both,
//!   which is why offsets are never used as identity anywhere in this layer.
//! - Stored ids are kept verbatim as written in the dump (`menu_camp` as a menus.txt
//!   token, `mnu_camp` as a jump operand). Cross-form equality is only ever decided
//!   through `normalize_ref` comparisons in `xrefs`, never by rewriting stored ids.
//! - `tables`/`records` iterate in alphabetical table order (`BTreeMap`); entries
//!   within a table keep file order, and `xrefs` hits follow that order.
//! - `xrefs` emits at most one hit per operation, classified by operation name.
//! - A `format` this build does not understand (including a non-string `format`)
//!   is rejected loudly rather than misread as an older dump.

use std::collections::BTreeMap;

use serde_json::Value;

/// One operand as the dump holds it: a plain integer, or a resolved name.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Int(i64),
    Str(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Op {
    pub code: u64,
    pub name: String,
    pub args: Vec<Arg>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub id: String,
    pub label: String,
    pub ops: Vec<Op>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub id: String,
    pub value: Value,
}

/// The whole decompiled folder as a model.
#[derive(Debug, Clone, Default)]
pub struct RawopsDoc {
    pub format: String,
    pub folder: String,
    pub variables: Vec<String>,
    pub quick_strings: Vec<String>,
    pub ids: BTreeMap<String, Vec<String>>,
    /// table -> blocks in file order
    pub tables: BTreeMap<String, Vec<Block>>,
    /// table -> records in file order
    pub records: BTreeMap<String, Vec<Record>>,
}

/// How one block mentions a target id.
#[derive(Debug, Clone, PartialEq)]
pub enum HitKind {
    /// `call_script` operand.
    CallsScript,
    /// `jump_to_menu` / `change_screen_*` / menu option flow.
    JumpsToMenu,
    /// Any other operand equal to the target.
    Mentions,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XrefHit {
    pub table: String,
    pub block_label: String,
    pub op_name: String,
    pub kind: HitKind,
}

impl RawopsDoc {
    /// Parses the `rawops.json` value. A missing `format` key is read as the pre-version
    /// dump (`uw-rawops/0`); a newer major version is rejected loudly, never misread.
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let obj = v.as_object().ok_or("rawops.json: root is not an object")?;
        let format = match obj.get("format") {
            None => "uw-rawops/0".to_string(),
            Some(Value::String(s)) => s.clone(),
            Some(_) => return Err("rawops.json: `format` is present but not a string".to_string()),
        };
        if format != "uw-rawops/1" && format != "uw-rawops/0" {
            return Err(format!(
                "rawops.json: unsupported format `{format}` (this UW Studio understands uw-rawops/0 and uw-rawops/1)"
            ));
        }
        let strings = |key: &str| -> Vec<String> {
            obj.get(key)
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                .unwrap_or_default()
        };
        let mut ids = BTreeMap::new();
        if let Some(map) = obj.get("ids").and_then(Value::as_object) {
            for (table, list) in map {
                let v: Vec<String> = list
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                    .unwrap_or_default();
                ids.insert(table.clone(), v);
            }
        }
        let mut tables = BTreeMap::new();
        if let Some(map) = obj.get("tables").and_then(Value::as_object) {
            for (table, entry) in map {
                let mut blocks = Vec::new();
                if let Some(arr) = entry.get("blocks").and_then(Value::as_array) {
                    for b in arr {
                        let id = b.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
                        let label = b.get("label").and_then(Value::as_str).unwrap_or_default().to_string();
                        let mut ops = Vec::new();
                        if let Some(ops_arr) = b.get("ops").and_then(Value::as_array) {
                            for o in ops_arr {
                                let code = o.get("code").and_then(Value::as_u64).unwrap_or(0);
                                let name = o.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
                                let args = o
                                    .get("args")
                                    .and_then(Value::as_array)
                                    .map(|a| {
                                        a.iter()
                                            .map(|x| match x {
                                                Value::String(s) => Arg::Str(s.clone()),
                                                Value::Number(n) => Arg::Int(n.as_i64().unwrap_or(0)),
                                                _ => Arg::Str(x.to_string()),
                                            })
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                ops.push(Op { code, name, args });
                            }
                        }
                        blocks.push(Block { id, label, ops });
                    }
                }
                tables.insert(table.clone(), blocks);
            }
        }
        let mut records = BTreeMap::new();
        if let Some(map) = obj.get("records").and_then(Value::as_object) {
            for (table, entry) in map {
                let mut recs = Vec::new();
                if let Some(arr) = entry.as_array() {
                    for r in arr {
                        let id = r.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
                        let value = r.get("value").cloned().unwrap_or(Value::Null);
                        recs.push(Record { id, value });
                    }
                }
                records.insert(table.clone(), recs);
            }
        }
        Ok(Self {
            format,
            folder: obj.get("folder").and_then(Value::as_str).unwrap_or_default().to_string(),
            variables: strings("variables"),
            quick_strings: strings("quick_strings"),
            ids,
            tables,
            records,
        })
    }

    /// Every block mentioning `target` (a script id, menu id, record id...), in table order.
    /// Both `target` and each string operand are compared through `normalize_ref`, so any
    /// known prefix/case form of the target finds the others. Integer operands never match.
    pub fn xrefs(&self, target: &str) -> Vec<XrefHit> {
        let want = normalize_ref(target);
        let mut out = Vec::new();
        for (table, blocks) in &self.tables {
            for block in blocks {
                for op in &block.ops {
                    for arg in &op.args {
                        if let Arg::Str(s) = arg {
                            if normalize_ref(s) == want {
                                let kind = match op.name.as_str() {
                                    "call_script" => HitKind::CallsScript,
                                    "jump_to_menu" | "change_screen_map" | "change_screen_troop"
                                    | "change_screen_start" | "change_screen_game_troop"
                                    | "change_screen_game_party" | "change_screen_game_menu" => {
                                        HitKind::JumpsToMenu
                                    }
                                    _ => HitKind::Mentions,
                                };
                                out.push(XrefHit {
                                    table: table.clone(),
                                    block_label: block.label.clone(),
                                    op_name: op.name.clone(),
                                    kind,
                                });
                                break; // one hit per operation
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Menu flow edges from the menus table: (from menu id, to target as written).
    pub fn menu_edges(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if let Some(blocks) = self.tables.get("menus") {
            for block in blocks {
                for op in &block.ops {
                    let is_jump = matches!(
                        op.name.as_str(),
                        "jump_to_menu"
                            | "change_screen_map"
                            | "change_screen_troop"
                            | "change_screen_start"
                            | "change_screen_game_troop"
                            | "change_screen_game_party"
                            | "change_screen_game_menu"
                    );
                    if is_jump {
                        if let Some(Arg::Str(s)) = op.args.first() {
                            out.push((block.id.clone(), s.clone()));
                        }
                    }
                }
            }
        }
        out
    }

    /// The record with exactly this stored `id` in `table` (no `normalize_ref` rewriting:
    /// record ids are looked up as stored, e.g. `trp_x`). First match wins on duplicates.
    pub fn record_by_id(&self, table: &str, id: &str) -> Option<&Record> {
        self.records.get(table)?.iter().find(|r| r.id == id)
    }

    pub fn block_by_label(&self, label: &str) -> Option<(&str, &Block)> {
        for (table, blocks) in &self.tables {
            for block in blocks {
                if block.label == label {
                    return Some((table, block));
                }
            }
        }
        None
    }
}

/// Cross-form comparison key: `menu_camp`, `mnu_camp` and `camp` (as a bare header token)
/// must find each other, likewise `script_x`/`x` and `mt_x`/`mst_x`. Lowercases and strips
/// one known id prefix.
pub fn normalize_ref(s: &str) -> String {
    let lower = s.to_lowercase();
    for prefix in ["script_", "menu_", "mnu_", "mst_", "mt_", "tab_", "tableau_"] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            return rest.to_string();
        }
    }
    lower
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> RawopsDoc {
        let v = json!({
            "format": "uw-rawops/1",
            "folder": "some/mod",
            "variables": ["g_x"],
            "quick_strings": [],
            "ids": {"scripts": ["script_a"]},
            "tables": {"scripts": {"blocks": [
                {"id": "script_a", "label": "scripts/a", "ops": [
                    {"code": 1, "name": "call_script", "args": ["script_b"]},
                    {"code": 2133, "name": "assign", "args": ["$g_x", 3]}
                ]}
            ]}},
            "records": {"troops": [{"id": "trp_x", "value": ["x"]}]}
        });
        RawopsDoc::from_json(&v).expect("sample parses")
    }

    #[test]
    fn xrefs_find_callers_across_prefix_forms() {
        let doc = sample();
        let hits = doc.xrefs("b");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, HitKind::CallsScript);
        assert_eq!(hits[0].block_label, "scripts/a");
    }

    #[test]
    fn newer_format_is_rejected() {
        let v = json!({"format": "uw-rawops/9"});
        assert!(RawopsDoc::from_json(&v).is_err());
    }

    // -- helpers for direct-construction tests --------------------------------

    fn s(v: &str) -> Arg {
        Arg::Str(v.to_string())
    }

    fn op(name: &str, args: Vec<Arg>) -> Op {
        Op { code: 0, name: name.to_string(), args }
    }

    fn block(id: &str, label: &str, ops: Vec<Op>) -> Block {
        Block { id: id.to_string(), label: label.to_string(), ops }
    }

    fn doc(tables: Vec<(&str, Vec<Block>)>) -> RawopsDoc {
        RawopsDoc {
            tables: tables.into_iter().map(|(t, b)| (t.to_string(), b)).collect(),
            ..Default::default()
        }
    }

    // -- from_json: versions and shape -----------------------------------------

    #[test]
    fn v0_missing_format_key_parses_as_uw_rawops_0() {
        let v = json!({
            "folder": "old/mod",
            "variables": ["$g_x"],
            "tables": {"scripts": {"blocks": [
                {"id": "script_a", "label": "scripts/a", "ops": [
                    {"code": 2133, "name": "assign", "args": ["$g_x", 3]}
                ]}
            ]}}
        });
        let doc = RawopsDoc::from_json(&v).expect("v0 (no format key) parses");
        assert_eq!(doc.format, "uw-rawops/0");
        assert_eq!(doc.folder, "old/mod");
        assert_eq!(doc.variables, vec!["$g_x".to_string()]);
        assert!(doc.quick_strings.is_empty());
        assert!(doc.ids.is_empty());
        assert!(doc.records.is_empty());
        let b = &doc.tables["scripts"][0];
        assert_eq!((b.id.as_str(), b.label.as_str()), ("script_a", "scripts/a"));
        assert_eq!(b.ops[0].code, 2133);
        assert_eq!(b.ops[0].name, "assign");
        assert_eq!(b.ops[0].args, vec![s("$g_x"), Arg::Int(3)]);
    }

    #[test]
    fn v0_explicit_format_is_accepted() {
        let v = json!({"format": "uw-rawops/0", "folder": "old/mod"});
        let doc = RawopsDoc::from_json(&v).expect("explicit v0 parses");
        assert_eq!(doc.format, "uw-rawops/0");
        assert_eq!(doc.folder, "old/mod");
    }

    #[test]
    fn v1_full_shape_parses_tables_records_and_ids() {
        let v = json!({
            "format": "uw-rawops/1",
            "folder": "some/mod",
            "variables": ["$g_x", ":local"],
            "quick_strings": ["@hello"],
            "ids": {"scripts": ["script_a", "script_b"], "menus": ["menu_camp"]},
            "tables": {"scripts": {"blocks": [
                {"id": "script_a", "label": "scripts/a", "ops": [
                    {"code": 1, "name": "call_script", "args": ["script_b", -5]},
                    {"code": 2133, "name": "assign", "args": ["$g_x", 3]}
                ]},
                {"id": "script_b", "label": "scripts/b", "ops": []}
            ]}},
            "records": {
                "troops": [
                    {"id": "trp_x", "value": ["x", 10]},
                    {"id": "trp_y"}
                ],
                "factions": [{"id": "fac_z", "value": {"hp": 10}}]
            }
        });
        let doc = RawopsDoc::from_json(&v).expect("v1 full shape parses");
        assert_eq!(doc.format, "uw-rawops/1");
        assert_eq!(doc.folder, "some/mod");
        assert_eq!(doc.variables, vec!["$g_x".to_string(), ":local".to_string()]);
        assert_eq!(doc.quick_strings, vec!["@hello".to_string()]);
        assert_eq!(doc.ids["scripts"], vec!["script_a".to_string(), "script_b".to_string()]);
        assert_eq!(doc.ids["menus"], vec!["menu_camp".to_string()]);

        let scripts = &doc.tables["scripts"];
        assert_eq!(scripts.len(), 2);
        assert_eq!(scripts[0].ops[0].args, vec![s("script_b"), Arg::Int(-5)]);
        assert_eq!(scripts[0].ops[1].args, vec![s("$g_x"), Arg::Int(3)]);
        assert!(scripts[1].ops.is_empty());

        let troops = &doc.records["troops"];
        assert_eq!(troops.len(), 2);
        assert_eq!(troops[0].id, "trp_x");
        assert_eq!(troops[0].value, json!(["x", 10]));
        // A record without a `value` key reads as Null, never panics or drops the record.
        assert_eq!(troops[1].id, "trp_y");
        assert_eq!(troops[1].value, json!(null));
        assert_eq!(doc.records["factions"][0].value, json!({"hp": 10}));
    }

    #[test]
    fn v1_with_only_format_defaults_everything_else() {
        let v = json!({"format": "uw-rawops/1"});
        let doc = RawopsDoc::from_json(&v).expect("bare v1 parses");
        assert_eq!(doc.format, "uw-rawops/1");
        assert_eq!(doc.folder, "");
        assert!(doc.variables.is_empty());
        assert!(doc.quick_strings.is_empty());
        assert!(doc.ids.is_empty());
        assert!(doc.tables.is_empty());
        assert!(doc.records.is_empty());
    }

    #[test]
    fn unknown_format_strings_are_rejected() {
        for format in ["uw-rawops/2", "uw-rawops/1.1", "something-else", "", "UW-RAWOPS/1"] {
            let v = json!({"format": format});
            let err = RawopsDoc::from_json(&v).expect_err("unknown format must fail");
            assert!(err.contains("unsupported format"), "{format}: {err}");
        }
    }

    #[test]
    fn non_string_format_is_rejected_not_misread_as_v0() {
        // Regression: a present-but-non-string `format` used to fall through to the
        // v0 default, silently misreading a document of unknown version.
        for v in [json!({"format": 1}), json!({"format": null}), json!({"format": ["uw-rawops/1"]})] {
            assert!(RawopsDoc::from_json(&v).is_err(), "{v}");
        }
    }

    #[test]
    fn non_object_root_is_rejected() {
        for v in [json!([]), json!("rawops"), json!(3), json!(null)] {
            let err = RawopsDoc::from_json(&v).expect_err("non-object root must fail");
            assert!(err.contains("root is not an object"), "{v}: {err}");
        }
    }

    // -- normalize_ref ----------------------------------------------------------

    #[test]
    fn normalize_strips_script_prefix_and_lowercases() {
        assert_eq!(normalize_ref("script_x"), "x");
        assert_eq!(normalize_ref("x"), "x");
        assert_eq!(normalize_ref("SCRIPT_X"), "x");
        assert_eq!(normalize_ref("Script_Game_Start"), "game_start");
        assert_eq!(normalize_ref("GameStart"), "gamestart");
    }

    #[test]
    fn normalize_menu_prefix_forms_agree() {
        for form in ["menu_camp", "mnu_camp", "camp", "MENU_CAMP", "Mnu_Camp"] {
            assert_eq!(normalize_ref(form), "camp", "{form}");
        }
    }

    #[test]
    fn normalize_scene_prefix_forms_agree() {
        for form in ["mst_camp_scene", "mt_camp_scene", "camp_scene", "MST_CAMP_SCENE"] {
            assert_eq!(normalize_ref(form), "camp_scene", "{form}");
        }
    }

    #[test]
    fn normalize_tableau_prefix_forms_agree() {
        for form in ["tab_party", "tableau_party", "party", "TABLEAU_PARTY"] {
            assert_eq!(normalize_ref(form), "party", "{form}");
        }
    }

    #[test]
    fn normalize_leaves_unlisted_prefixes_and_near_misses_alone() {
        // Only the seven known prefixes strip; other Warband id prefixes stay verbatim.
        assert_eq!(normalize_ref("trp_knight"), "trp_knight");
        assert_eq!(normalize_ref("p_town_6"), "p_town_6");
        assert_eq!(normalize_ref("fac_kingdom_1"), "fac_kingdom_1");
        // `scripts_` is not `script_`, and a bare `mtown` has no prefix to strip.
        assert_eq!(normalize_ref("scripts_x"), "scripts_x");
        assert_eq!(normalize_ref("mtown"), "mtown");
    }

    #[test]
    fn normalize_strips_exactly_one_prefix() {
        assert_eq!(normalize_ref("script_script_x"), "script_x");
        assert_eq!(normalize_ref("script_menu_x"), "menu_x");
        assert_eq!(normalize_ref("menu_"), "");
        assert_eq!(normalize_ref(""), "");
    }

    // -- xrefs ------------------------------------------------------------------

    #[test]
    fn xrefs_classify_jump_ops_and_report_hit_fields() {
        let doc = doc(vec![("menus", vec![block(
            "menu_start",
            "menus/start/go/consequence",
            vec![
                op("jump_to_menu", vec![s("mnu_camp")]),
                op("change_screen_map", vec![s("mnu_camp")]),
            ],
        )])]);
        let hits = doc.xrefs("menu_camp");
        assert_eq!(
            hits,
            vec![
                XrefHit {
                    table: "menus".to_string(),
                    block_label: "menus/start/go/consequence".to_string(),
                    op_name: "jump_to_menu".to_string(),
                    kind: HitKind::JumpsToMenu,
                },
                XrefHit {
                    table: "menus".to_string(),
                    block_label: "menus/start/go/consequence".to_string(),
                    op_name: "change_screen_map".to_string(),
                    kind: HitKind::JumpsToMenu,
                },
            ]
        );
    }

    #[test]
    fn xrefs_classifies_other_ops_as_mentions() {
        let doc = doc(vec![("scripts", vec![block(
            "script_a",
            "scripts/a",
            vec![
                op("assign", vec![s("$g_hero"), s("trp_knight")]),
                op("call_script", vec![s("script_b")]),
            ],
        )])]);
        let hits = doc.xrefs("trp_knight");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, HitKind::Mentions);
        assert_eq!(hits[0].op_name, "assign");
        assert_eq!(hits[0].block_label, "scripts/a");
        assert_eq!(hits[0].table, "scripts");
    }

    #[test]
    fn xrefs_matches_any_prefix_or_case_form_of_the_target() {
        let sample_doc = sample();
        for target in ["b", "script_b", "SCRIPT_B", "Script_B"] {
            let hits = sample_doc.xrefs(target);
            assert_eq!(hits.len(), 1, "{target}");
            assert_eq!(hits[0].kind, HitKind::CallsScript);
        }
        let menus = doc(vec![("menus", vec![block(
            "menu_start",
            "menus/start/enter",
            vec![op("jump_to_menu", vec![s("mnu_camp")])],
        )])]);
        for target in ["camp", "menu_camp", "mnu_camp", "MENU_CAMP"] {
            assert_eq!(menus.xrefs(target).len(), 1, "{target}");
        }
    }

    #[test]
    fn xrefs_emits_one_hit_per_operation_even_if_the_arg_repeats() {
        let doc = doc(vec![("scripts", vec![block(
            "script_a",
            "scripts/a",
            vec![
                op("call_script", vec![s("script_b"), s("script_b")]),
                op("call_script", vec![s("script_b")]),
            ],
        )])]);
        let hits = doc.xrefs("script_b");
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|h| h.kind == HitKind::CallsScript));
    }

    #[test]
    fn xrefs_ignores_integer_operands_and_non_matches() {
        let doc = doc(vec![("scripts", vec![block(
            "script_a",
            "scripts/a",
            vec![
                op("assign", vec![s("$g_x"), Arg::Int(3)]),
                op("call_script", vec![s("script_z")]),
            ],
        )])]);
        assert!(doc.xrefs("3").is_empty());
        assert!(doc.xrefs("script_missing").is_empty());
        assert!(doc.xrefs("").is_empty());
    }

    #[test]
    fn xrefs_orders_hits_by_table_then_block_file_order() {
        // Insertion order is scripts-first; BTreeMap table order (menus < scripts) wins.
        let doc = doc(vec![
            ("scripts", vec![block("script_a", "scripts/a", vec![op("call_script", vec![s("script_b")])])]),
            ("menus", vec![block(
                "menu_start",
                "menus/start/enter",
                vec![op("jump_to_menu", vec![s("mnu_b")])],
            )]),
        ]);
        let hits = doc.xrefs("b");
        assert_eq!(hits.len(), 2);
        assert_eq!((hits[0].table.as_str(), hits[0].kind.clone()), ("menus", HitKind::JumpsToMenu));
        assert_eq!((hits[1].table.as_str(), hits[1].kind.clone()), ("scripts", HitKind::CallsScript));
    }

    #[test]
    fn xrefs_on_empty_doc_is_empty() {
        assert!(RawopsDoc::default().xrefs("anything").is_empty());
    }

    // -- menu_edges --------------------------------------------------------------

    #[test]
    fn menu_edges_collect_only_jump_ops_first_arg_verbatim() {
        let doc = doc(vec![("menus", vec![
            block("menu_start", "menus/start/go/consequence", vec![
                op("jump_to_menu", vec![s("mnu_camp"), s("mno_go")]),
                op("call_script", vec![s("script_a")]),
            ]),
            block("menu_camp", "menus/camp/leave/consequence", vec![
                op("change_screen_map", vec![s("mnu_start")]),
                op("assign", vec![s("mnu_start")]),
            ]),
        ])]);
        // First arg only (`mno_go` is not an edge), stored form kept verbatim,
        // non-jump ops ignored even when they mention a menu.
        assert_eq!(
            doc.menu_edges(),
            vec![
                ("menu_start".to_string(), "mnu_camp".to_string()),
                ("menu_camp".to_string(), "mnu_start".to_string()),
            ]
        );
    }

    #[test]
    fn menu_edges_skip_int_first_arg_and_argless_jump_ops() {
        // Real `change_screen_map` carries no operand at all; such ops (and jump
        // ops whose first operand is an integer, target hiding in a later arg)
        // must not fabricate an edge.
        let doc = doc(vec![("menus", vec![block(
            "menu_start",
            "menus/start/enter",
            vec![
                op("change_screen_map", vec![]),
                op("jump_to_menu", vec![]),
                op("jump_to_menu", vec![Arg::Int(7)]),
                op("jump_to_menu", vec![Arg::Int(7), s("mnu_camp")]),
            ],
        )])]);
        assert!(doc.menu_edges().is_empty());
    }

    #[test]
    fn menu_edges_only_come_from_the_menus_table() {
        let doc = doc(vec![("scripts", vec![block(
            "script_a",
            "scripts/a",
            vec![op("jump_to_menu", vec![s("mnu_camp")])],
        )])]);
        assert!(doc.menu_edges().is_empty());
        assert!(RawopsDoc::default().menu_edges().is_empty());
    }

    // -- block_by_label ------------------------------------------------------------

    #[test]
    fn block_by_label_hit_returns_table_and_block() {
        let d = sample();
        let (table, b) = d.block_by_label("scripts/a").expect("label exists");
        assert_eq!(table, "scripts");
        assert_eq!(b.id, "script_a");
        assert_eq!(b.label, "scripts/a");
        assert_eq!(b.ops.len(), 2);
    }

    #[test]
    fn block_by_label_miss_and_case_sensitivity() {
        let d = sample();
        assert!(d.block_by_label("scripts/missing").is_none());
        assert!(d.block_by_label("Scripts/A").is_none());
        assert!(d.block_by_label("").is_none());
        assert!(RawopsDoc::default().block_by_label("scripts/a").is_none());
    }

    #[test]
    fn block_by_label_duplicate_label_returns_first_table_in_order() {
        let doc = doc(vec![
            ("b_table", vec![block("from_b", "x/same", vec![])]),
            ("a_table", vec![block("from_a", "x/same", vec![])]),
        ]);
        let (table, b) = doc.block_by_label("x/same").expect("label exists");
        assert_eq!(table, "a_table");
        assert_eq!(b.id, "from_a");
    }

    // -- record_by_id ------------------------------------------------------------

    #[test]
    fn record_by_id_hit_and_misses() {
        let mut d = sample();
        d.records.insert(
            "scripts".to_string(),
            vec![Record { id: "script_a".to_string(), value: json!({"ops": 2}) }],
        );
        let rec = d.record_by_id("troops", "trp_x").expect("record exists");
        assert_eq!(rec.id, "trp_x");
        assert_eq!(rec.value, json!(["x"]));
        assert_eq!(d.record_by_id("scripts", "script_a").expect("record exists").value, json!({"ops": 2}));
        // Exact stored-id lookup: no prefix normalization, unknown table/id miss.
        assert!(d.record_by_id("troops", "x").is_none());
        assert!(d.record_by_id("troops", "trp_missing").is_none());
        assert!(d.record_by_id("no_such_table", "trp_x").is_none());
        assert!(RawopsDoc::default().record_by_id("troops", "trp_x").is_none());
    }
}
