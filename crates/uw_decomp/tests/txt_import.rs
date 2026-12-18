//! Integration tests for the `.txt` import path (`uw_decomp::txt`): a synthetic compiled mod
//! folder -> id scans -> operation blocks -> `RawOp`s, plus operand decoding, a Raw-mode
//! decompile spot-check, the simple record tables, and an env-gated Native check.
//!
//! Fixture shapes are the kit's own writers, read from `Module_system 1.171` (read-only):
//! - `process_scripts.py`: `scriptsfile version 1`, count, then per script a header line
//!   `<name> -1` (untimed) followed by one `save_statement_block` (`process_operations.py`:
//!   a count, then `code argc operand*` per statement, operands tagged `tag << 56 | index`).
//! - `process_troops.py`: `troopsfile version 2`, count, then per troop: id/name/plural/image and
//!   six integers, 64 inventory `<item> <modifier>` pairs, five attribute numbers, seven weapon
//!   proficiencies (`header_troops.py`), six skill words (`header_skills.py`), eight face numbers.
//! - `process_strings.py`: `stringsfile version 1`, count, `str_<id> <text_with_underscores>`.
//! - `process_skills.py`: count only (no version line), then
//!   `skl_<id> <name> <attribute flags> <max level> <description_with_underscores>`.
//! - `process_operations.py` `save_variables`/`save_quick_strings`: one variable name per line;
//!   quick strings are a count line then `<qstr_name> <text_with_underscores>`.
//!
//! Assertions stay at contract level (counts, ids in order, decoded operand strings, labels) so
//! they do not depend on one implementation's spelling choices (e.g. whether a script id is the
//! bare name or the atlas-style `script_<name>`).

use std::path::{Path, PathBuf};

use uw_atlas::Atlas;
use uw_decomp::decompile::{Mode, decompile};
use uw_decomp::txt::TxtMod;
use uw_decomp::txt::decode::decode_operand;
use uw_decomp::txt::ops::read_block;
use uw_decomp::txt::records_a;
use uw_decomp::txt::records_b;
use uw_decomp::txt::scripts::{parse_scripts, script_ids};
use uw_decomp::{RawArg, RawOp};

const ATLAS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/uw-staging/atlas.json"
);
const GOLDEN_ATLAS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/uw_cli/tests/fixtures/atlas_golden.json"
);

/// A scratch folder under the system temp dir (no tempfile dev-dependency in this crate);
/// the test that makes it removes it again.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-txt-import-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).expect("write fixture file");
}

fn tagged(tag: i64, index: i64) -> i64 {
    (tag << 56) | index
}

/// `process_troops.py` shape for one troop (see module docs): header tokens, 64 inventory
/// pairs, 5 attributes, 7 weapon proficiencies, 6 skill words, 8 face-code numbers.
fn troops_fixture() -> String {
    let inventory = "-1 0 ".repeat(64);
    format!(
        "troopsfile version 2\n1 \n\
         trp_test_troop Test_Troop Test_Troops none 0 0 0 0 0 0\n  {inventory}\n \
         5 6 4 5 3\n 10 10 10 10 10 10 10\n0 0 0 0 0 0 \n  0 0 0 0 0 0 0 0 \n"
    )
}

/// `process_scripts.py` shape for two untimed scripts. The second script calls the first
/// through the tagged operand `(13 << 56) | 0`, assigns a `:local` from the `$global` at
/// variables.txt index 1, and assigns a plain integer to that global.
fn scripts_fixture() -> String {
    let script0 = tagged(13, 0);
    let global_x = tagged(2, 1);
    let local0 = tagged(17, 0);
    format!(
        "scriptsfile version 1\n2\n\
         first_script -1\n 1 2133 2 {global_x} 42\n\
         second_script -1\n 3 1 1 {script0} 2133 2 {local0} {global_x} 2133 2 {global_x} 42\n"
    )
}

/// Writes the synthetic mini-mod (variables, quick strings, scripts, troops) and returns the
/// folder plus the scripts/troops texts. No other table files: `TxtMod::load` tolerates absent
/// files, and the per-table id scans fill the rest.
fn synthetic_folder(name: &str) -> (PathBuf, String, String) {
    let dir = scratch(name);
    write(&dir, "variables.txt", "g_unused\ng_x\ng_y\n");
    write(
        &dir,
        "quick_strings.txt",
        "2\nqstr_hello Hello_there\nqstr_goodbye Goodbye_now\n",
    );
    let scripts = scripts_fixture();
    let troops = troops_fixture();
    write(&dir, "scripts.txt", &scripts);
    write(&dir, "troops.txt", &troops);
    (dir, scripts, troops)
}

/// The synthetic folder loaded, with troop and script ids registered through the public scans
/// (the order the CLI uses before parsing operation blocks).
fn loaded_synthetic(name: &str) -> (PathBuf, TxtMod, String) {
    let (dir, scripts, troops) = synthetic_folder(name);
    let mut m = TxtMod::load(&dir).expect("synthetic folder loads");
    m.set_ids("troops", records_b::ids_troops(&troops));
    m.set_ids("scripts", script_ids(&scripts));
    (dir, m, scripts)
}

fn cleanup(dir: &Path) {
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn synthetic_mini_mod_loads_ids_and_script_blocks() {
    let (dir, scripts_text, troops_text) = synthetic_folder("mini-mod");
    let mut m = TxtMod::load(&dir).expect("synthetic folder loads");

    // variables.txt / quick_strings.txt, in file order (TxtMod::load's contract).
    assert_eq!(m.variables, ["g_unused", "g_x", "g_y"]);
    // The kit writes spaces as underscores; load restores the atlas `@` form (real spaces).
    assert_eq!(m.quick_strings, ["Hello there", "Goodbye now"]);

    // Troop ids come from troops.txt itself: the record's own first token.
    let troop_ids = records_b::ids_troops(&troops_text);
    assert_eq!(troop_ids, ["trp_test_troop"]);
    m.set_ids("troops", troop_ids);

    // Script ids keep file order. The header line carries the bare name; whether the scan
    // returns it bare or atlas-prefixed (`script_first_script`) is the implementer's choice,
    // so order is checked on the name part.
    let script_id_list = script_ids(&scripts_text);
    assert_eq!(script_id_list.len(), 2, "{script_id_list:?}");
    assert!(
        script_id_list[0].ends_with("first_script"),
        "{script_id_list:?}"
    );
    assert!(
        script_id_list[1].ends_with("second_script"),
        "{script_id_list:?}"
    );
    m.set_ids("scripts", script_id_list);

    // A troop-tagged operand resolves through the id list loaded above.
    assert_eq!(
        decode_operand(tagged(5, 0), &m),
        RawArg::Str("trp_test_troop".into())
    );

    let parsed = parse_scripts(&scripts_text, &m).expect("synthetic scripts parse");
    assert_eq!(parsed.table, "scripts");
    assert_eq!(parsed.blocks.len(), 2);

    let first = &parsed.blocks[0];
    assert!(first.id.ends_with("first_script"), "{}", first.id);
    assert!(
        first.label.starts_with("scripts/") && first.label.ends_with("first_script"),
        "{}",
        first.label
    );
    // assign($g_x, 42): tag 2 index 1 -> variables.txt[1], plain integer stays an integer.
    assert_eq!(
        first.ops,
        [RawOp {
            code: 2133,
            args: vec![RawArg::Str("$g_x".into()), RawArg::Int(42)]
        }]
    );

    let second = &parsed.blocks[1];
    assert!(second.id.ends_with("second_script"), "{}", second.id);
    assert!(
        second.label.starts_with("scripts/") && second.label.ends_with("second_script"),
        "{}",
        second.label
    );
    assert_eq!(second.ops.len(), 3);
    // call_script(first) through the tagged script operand (13 << 56) | 0.
    assert_eq!(second.ops[0].code, 1);
    assert_eq!(second.ops[0].args.len(), 1);
    match &second.ops[0].args[0] {
        RawArg::Str(name) => assert!(name.ends_with("first_script"), "{name}"),
        other => panic!("call_script operand must resolve to a script name, got {other:?}"),
    }
    // assign(:l0, $g_x): tag 17 -> `:l<index>`, tag 2 -> `$<variable>`.
    assert_eq!(
        second.ops[1],
        RawOp {
            code: 2133,
            args: vec![RawArg::Str(":l0".into()), RawArg::Str("$g_x".into())]
        }
    );
    // assign($g_x, 42): the plain integer operand is untouched.
    assert_eq!(
        second.ops[2],
        RawOp {
            code: 2133,
            args: vec![RawArg::Str("$g_x".into()), RawArg::Int(42)]
        }
    );

    cleanup(&dir);
}

#[test]
fn decode_operand_resolves_tags_and_keeps_plain_integers() {
    let mut m = TxtMod {
        variables: vec!["g_unused".into(), "g_x".into()],
        quick_strings: vec!["Hello_there".into()],
        ..Default::default()
    };
    m.set_ids(
        "troops",
        vec!["trp_zero".into(), "trp_one".into(), "trp_two".into()],
    );
    m.set_ids("scripts", vec!["script_first_script".into()]);

    // Plain integers (below 1 << 56, negatives included) stay integers.
    assert_eq!(decode_operand(42, &m), RawArg::Int(42));
    assert_eq!(decode_operand(-7, &m), RawArg::Int(-7));

    // Tagged operands resolve through the folder's own lists.
    assert_eq!(
        decode_operand(tagged(5, 2), &m),
        RawArg::Str("trp_two".into())
    );
    assert_eq!(decode_operand(tagged(2, 1), &m), RawArg::Str("$g_x".into()));
    assert_eq!(decode_operand(tagged(17, 0), &m), RawArg::Str(":l0".into()));
    assert_eq!(
        decode_operand(tagged(13, 0), &m),
        RawArg::Str("script_first_script".into())
    );
    assert_eq!(
        decode_operand(tagged(22, 0), &m),
        RawArg::Str("@Hello_there".into())
    );

    // An out-of-range record index yields a `#` placeholder, never a guessed id.
    match decode_operand(tagged(5, 99), &m) {
        RawArg::Str(s) => assert!(s.contains('#'), "{s}"),
        other => panic!("out-of-range troop tag must be a placeholder string, got {other:?}"),
    }
}

#[test]
fn read_block_decodes_a_count_prefixed_block() {
    let mut m = TxtMod {
        variables: vec!["g_unused".into(), "g_x".into()],
        ..Default::default()
    };
    m.set_ids("scripts", vec!["script_first_script".into()]);

    let toks: Vec<i64> = vec![
        2, // statement count
        2133,
        2,
        tagged(2, 1),
        42, // assign($g_x, 42)
        1,
        1,
        tagged(13, 0), // call_script(script_first_script)
    ];
    let mut pos = 0;
    let ops = read_block(&toks, &mut pos, &m).expect("block reads");
    assert_eq!(pos, toks.len());
    assert_eq!(
        ops,
        [
            RawOp {
                code: 2133,
                args: vec![RawArg::Str("$g_x".into()), RawArg::Int(42)]
            },
            RawOp {
                code: 1,
                args: vec![RawArg::Str("script_first_script".into())]
            },
        ]
    );
}

#[test]
fn parsed_block_decompiles_to_raw_text_with_the_same_names() {
    // Spot-check only: `uw_decomp` tests cannot recompile UW text (that needs the syntax/check
    // crates behind `uw_cli`), so there is no full round-trip here. The golden fixture atlas
    // carries the two op codes these blocks use (`assign` = 2133, `call_script` = 1), so the
    // printer names them; a decoded script name the fixture does not know prints quoted, which
    // the substring checks below tolerate.
    let (dir, m, scripts) = loaded_synthetic("raw-text");
    let parsed = parse_scripts(&scripts, &m).expect("synthetic scripts parse");
    let atlas = Atlas::from_path(GOLDEN_ATLAS).expect("golden atlas loads");

    let text = decompile(&atlas, &parsed.blocks[1].ops, Mode::Raw);
    assert!(text.contains("call_script("), "{text}");
    assert!(text.contains("first_script"), "{text}");
    assert!(text.contains("assign("), "{text}");
    assert!(text.contains("$g_x"), "{text}");
    assert!(text.contains(":l0"), "{text}");
    assert!(text.contains("42"), "{text}");

    let first = decompile(&atlas, &parsed.blocks[0].ops, Mode::Raw);
    assert!(
        first.contains("assign(") && first.contains("$g_x") && first.contains("42"),
        "{first}"
    );

    cleanup(&dir);
}

#[test]
fn records_a_strings_and_skills_parse_all() {
    let dir = scratch("records-a");
    // process_strings.py: version line, count, `str_<id> <text>`.
    let strings = "stringsfile version 1\n2\nstr_hello Hello_there\nstr_goodbye Goodbye_now\n";
    // process_skills.py: count line only (no version), `skl_<id> <name> <flags> <max> <desc>`.
    let skills = "2\nskl_trade Trade 4 10 Every_level_reduces_the_trade_penalty\nskl_ironflesh Ironflesh 8 10 Each_point_increases_health\n";
    write(&dir, "strings.txt", strings);
    write(&dir, "skills.txt", skills);

    // The lightweight id scans, in file order.
    assert_eq!(
        records_a::ids_strings(strings).expect("strings ids scan"),
        ["str_hello", "str_goodbye"]
    );
    assert_eq!(
        records_a::ids_skills(skills).expect("skills ids scan"),
        ["skl_trade", "skl_ironflesh"]
    );

    let string_rows = records_a::parse_strings(strings).expect("strings parse");
    assert_eq!(
        string_rows
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>(),
        ["str_hello", "str_goodbye"]
    );
    let skill_rows = records_a::parse_skills(skills).expect("skills parse");
    assert_eq!(
        skill_rows
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>(),
        ["skl_trade", "skl_ironflesh"]
    );

    // parse_all reads the tables present in the folder and registers their id lists.
    let mut m = TxtMod::load(&dir).expect("folder loads");
    let all = records_a::parse_all(&mut m).expect("records_a parse_all");
    let string_ids: Vec<&str> = all["strings"].iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(string_ids, ["str_hello", "str_goodbye"]);
    let skill_ids: Vec<&str> = all["skills"].iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(skill_ids, ["skl_trade", "skl_ironflesh"]);
    assert_eq!(m.id("strings", 1), Some("str_goodbye"));
    assert_eq!(m.id("skills", 0), Some("skl_trade"));

    cleanup(&dir);
}

/// Env-gated Native check: set `UW_NATIVE_TXT` to a compiled mod folder (e.g. Native's
/// `Modules/Native`, which carries `scripts.txt` beside `variables.txt`/`quick_strings.txt`).
/// Without the variable — or without the staging atlas — the test returns silently; no
/// machine-specific path is asserted. With both present, the `.txt` scripts must line up with
/// the atlas script table in count, and the first script (`game_start`) in operation count.
#[test]
fn native_scripts_txt_matches_atlas_when_env_set() {
    let Some(folder) = std::env::var_os("UW_NATIVE_TXT") else {
        return;
    };
    let folder = PathBuf::from(folder);
    if !Path::new(ATLAS).exists() {
        eprintln!("skipped: no atlas at {ATLAS}");
        return;
    }
    let atlas = Atlas::from_path(ATLAS).expect("full atlas loads");
    let text =
        std::fs::read_to_string(folder.join("scripts.txt")).expect("scripts.txt in UW_NATIVE_TXT");

    let mut m = TxtMod::load(&folder).expect("native folder loads");
    m.set_ids("scripts", script_ids(&text));
    let parsed = parse_scripts(&text, &m).expect("native scripts parse");

    let atlas_count = atlas.tables["scripts"].entries.len();
    assert_eq!(
        parsed.blocks.len(),
        atlas_count,
        "one txt block per atlas script"
    );

    let atlas_blocks = uw_decomp::extract::scripts::blocks(&atlas);
    let first = parsed.blocks.first().expect("at least one script block");
    let atlas_first = atlas_blocks
        .first()
        .expect("at least one atlas script block");
    assert!(first.id.ends_with("game_start"), "{}", first.id);
    assert_eq!(
        first.ops.len(),
        atlas_first.ops.len(),
        "game_start operation count"
    );
}
