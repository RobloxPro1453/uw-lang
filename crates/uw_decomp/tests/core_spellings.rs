//! W7-7 round-trip audit, locked in: printer output re-parses with the core reader
//! (`uw_core::parse`; raw block lines inside `ms { }`, record field values under a
//! `new … like …` header) and the records reader (`records::parse`).
//!
//! The old block reader (`uw_syntax::parse_block`) half of this comparison retired
//! with legacy step 1 (2026-12-11): the production legacy reader still lives in
//! `uw_syntax` for the legacy build path, but this test no longer pins printer
//! output against it, so `uw_decomp` dev-depends on the core reader only.
//!
//! What this does NOT cover (known dialect gaps, G3/G4 territory — see the lane report):
//! structured block lines (`require`, `attempt`, `for :i in …`) are old-syntax
//! statements the core parser refuses (assignments print as `assign(…)`, W8-17, and do
//! reparse in both — see the `decompile` unit tests); a dumped record's `<kind> <id>` header and its
//! `ops { … }` blocks are the project dialect `records::parse` / `project::load` read;
//! texts holding an unbalanced `{` parse in the old readers but not in core strings.

use serde_json::json;
use uw_atlas::Atlas;
use uw_decomp::decompile::{decompile, Mode};
use uw_decomp::records::{parse, parse_with_blocks, print, print_with_blocks, Schema};
use uw_decomp::{RawArg, RawOp};

fn atlas() -> Atlas {
    let text = r#"{
      "schema": 1, "kit_hash": "t",
      "ops": [
        {"name":"neg","code":2147483648,"line":440,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
        {"name":"this_or_next","code":1073741824,"line":441,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
        {"name":"try_end","code":3,"line":16,"signature":"(try_end),","lhs":false,"can_fail":false,"global_lhs":false},
        {"name":"try_begin","code":4,"line":17,"signature":"(try_begin),","lhs":false,"can_fail":false,"global_lhs":false},
        {"name":"eq","code":31,"line":31,"signature":"(eq,<value>,<value>),","lhs":false,"can_fail":true,"global_lhs":false},
        {"name":"ge","code":30,"line":30,"signature":"(ge,<value>,<value>),","lhs":false,"can_fail":true,"global_lhs":false},
        {"name":"display_message","code":1106,"line":482,"signature":"","lhs":false,"can_fail":false,"global_lhs":false},
        {"name":"assign","code":2133,"line":40,"signature":"","lhs":true,"can_fail":false,"global_lhs":false}
      ],
      "hooks": [], "ranges": [], "constants": [],
      "tables": {
        "parties": {"module":"m","var":"parties","id_file":"","id_prefix":"p_","ref_tag":"p","entries":[
          {"index":26,"name":"town_6","id":"p_town_6","dup":null,"line":1,"value":[]}]},
        "menus": {"module":"m","var":"menus","id_file":"","id_prefix":"menu_","entries":[
          {"index":0,"name":"start","id":"menu_start","dup":null,"line":1,
           "value":[{"list":[[31,"$g_x",1],[1106,"@hi \"you\"\nbye\tthere"]]}]}]},
        "factions": {"module":"m","var":"factions","id_file":"","id_prefix":"fac_","entries":[
          {"index":0,"name":"x","id":"fac_x","dup":null,"line":1,
           "value":[-7,0.5,"He said \"hi\"\nbye\ttab",[56],[3,"in,ner"],[]]}]}
      }
    }"#;
    Atlas::from_str(text).expect("fixture atlas")
}

fn op(code: u64, args: Vec<RawArg>) -> RawOp { RawOp { code, args } }
fn txt(s: &str) -> RawArg { RawArg::Str(s.to_owned()) }
fn int(n: i64) -> RawArg { RawArg::Int(n) }

/// The core reader takes a raw block inside `ms { … }` (DIL_V1 §18).
fn core_ms(text: &str) -> Result<(), String> {
    let wrapped = format!("fn probe() {{\nms {{\n{text}\n}}\n}}\n");
    uw_core::parse("probe", "probe.uw", &wrapped).map(|_| ()).map_err(|es| format!("{es:?}"))
}

#[test]
fn raw_block_text_reparses_in_core_reader() {
    let atlas = atlas();
    let ops = vec![
        op(4, vec![]),
        op(2147483648 | 31, vec![txt("$g_x"), int(1)]),
        op(1073741824 | 31, vec![txt(":a"), txt("p_town_6")]),
        // No bare spelling either reader takes: placeholders and digit-first locals print quoted.
        op(31, vec![txt("$g#883"), txt(":400_x")]),
        op(1106, vec![txt("@he said \"hi\"\\bye\n\tnext")]),
        op(3, vec![]),
    ];
    let text = decompile(&atlas, &ops, Mode::Raw);
    assert!(text.contains("eq(\"$g#883\", \":400_x\")"), "{text}");
    core_ms(&text).unwrap_or_else(|e| panic!("core reader refused the raw block: {e}\n{text}"));
}

#[test]
fn record_values_reparse_in_both_readers() {
    let atlas = atlas();
    let schema = Schema::from_toml(
        "table = \"factions\"\nkind = \"faction\"\nid_prefix = \"fac_\"\n\
         [[fields]]\nname = \"signed\"\nty = \"raw\"\nsource = \"m:1\"\n\
         [[fields]]\nname = \"ratio\"\nty = \"raw\"\nsource = \"m:1\"\n\
         [[fields]]\nname = \"title\"\nty = \"raw\"\nsource = \"m:1\"\n\
         [[fields]]\nname = \"one\"\nty = \"raw\"\nsource = \"m:1\"\n\
         [[fields]]\nname = \"pair\"\nty = \"raw\"\nsource = \"m:1\"\n\
         [[fields]]\nname = \"empty\"\nty = \"raw\"\nsource = \"m:1\"\n",
    )
    .expect("schema");
    let entry = &atlas.tables["factions"].entries[0];
    let text = print(&schema, entry);
    // The one-element tuple prints `(56)`, never `(56,)`: the core reader refuses the comma.
    assert!(text.contains("one (56)\n"), "{text}");
    assert!(!text.contains("(56,)"), "{text}");
    // The records reader takes it straight back to the identical atlas value.
    let (id, value) = parse(&schema, &text).expect("records reader");
    assert_eq!(id, "x");
    assert_eq!(value, entry.value);
    // And the core reader takes the same field values under a `new … like …` header.
    let wrapped = text.replacen("faction x {", "new faction x like x {", 1);
    let parsed = uw_core::parse("probe", "probe.uw", &wrapped);
    assert!(parsed.is_ok(), "core reader: {:?}\n{wrapped}", parsed.err());
}

#[test]
fn ops_block_inside_a_record_reparses_in_core_reader() {
    let atlas = atlas();
    let schema = Schema::from_toml(
        "table = \"menus\"\nkind = \"menu\"\nid_prefix = \"menu_\"\n\
         [[fields]]\nname = \"enter\"\nty = \"raw\"\nsource = \"m:1\"\n",
    )
    .expect("schema");
    let entry = &atlas.tables["menus"].entries[0];
    let mut print_block = |value: &serde_json::Value| {
        let ops = uw_decomp::parse_ops(value).expect("fixture block");
        decompile(&atlas, &ops, Mode::Raw)
    };
    let text = print_with_blocks(&atlas, &schema, entry, &[vec![0]], &mut print_block);
    assert!(text.contains("ops {\n"), "{text}");
    assert!(text.contains("eq($g_x, 1)"), "{text}");
    // Reading back: `compile` stands in for the build's block compiler; here it proves the
    // extracted block body parses in the core reader and hands back a sentinel value.
    let mut compile = |inner: &str| -> Result<serde_json::Value, String> {
        core_ms(inner)?;
        Ok(json!("sentinel"))
    };
    let (id, value) = parse_with_blocks(&atlas, &schema, &text, &mut compile).expect("records reader");
    assert_eq!(id, "start");
    assert_eq!(value, json!(["sentinel"]));
}
