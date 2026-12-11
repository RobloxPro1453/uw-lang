//! T-104: `uw words --json` lists the project's game names, the `fn` words of `lib/` and `fns/`,
//! the object fields those fns define and the language keywords.

use std::path::{Path, PathBuf};
use std::process::Command;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_golden.json");

/// A scratch folder under the system temp dir; the test that makes it removes it again.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("uw-words-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir.canonicalize().expect("canonical scratch folder")
}

fn words(dir: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("words")
        .arg(dir)
        .args(["--json", "--atlas", FIXTURE])
        .output()
        .expect("uw runs");
    (out.status.success(), String::from_utf8(out.stdout).expect("utf-8 stdout"))
}

/// The one JSON line with this label, if there is one.
fn find<'a>(out: &'a str, label: &str) -> Option<serde_json::Value> {
    out.lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|item| item["label"] == label)
}

#[test]
fn a_lib_word_a_project_fn_and_an_object_field_are_listed() {
    let dir = scratch("fns");
    std::fs::create_dir_all(dir.join("lib")).expect("lib folder");
    std::fs::create_dir_all(dir.join("fns")).expect("fns folder");
    std::fs::write(
        dir.join("lib/words.uw"),
        "fn shout(:text) {\n    display_message(:text)\n}\n\nfn hero.gold.get(:out) {\n    assign(:out, 0)\n}\n",
    )
    .expect("lib/words.uw");
    std::fs::write(dir.join("fns/mine.uw"), "fn greet() {\n    display_message(\"hi\")\n}\n").expect("fns/mine.uw");

    let (ok, out) = words(&dir);
    assert!(ok, "words must succeed:\n{out}");

    let shout = find(&out, "shout").expect("the lib fn `shout` is offered");
    assert_eq!(shout["kind"], "word");
    assert!(!shout["detail"].as_str().unwrap_or("").is_empty(), "{shout}");

    let greet = find(&out, "greet").expect("the project fn `greet` is offered");
    assert_eq!(greet["kind"], "word");

    let field = find(&out, "hero.gold").expect("the object field `hero.gold` is offered");
    assert_eq!(field["kind"], "field");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_game_name_and_a_keyword_are_listed() {
    let dir = scratch("names");
    std::fs::write(dir.join("input.uw"), "mod words\n").expect("input.uw");

    let (ok, out) = words(&dir);
    assert!(ok, "words must succeed:\n{out}");

    // `uw new`'s rule on the fixture: `p_town_6` shows "Praven" -> `praven`.
    let name = find(&out, "praven").expect("the game name `praven` is offered");
    assert_eq!(name["kind"], "name");
    assert!(!name["detail"].as_str().unwrap_or("").is_empty(), "{name}");

    let keyword = find(&out, "override").expect("the keyword `override` is offered");
    assert_eq!(keyword["kind"], "keyword");

    std::fs::remove_dir_all(&dir).ok();
}

/// `uw words --core`: every line parsed as JSON, for the schema and new-class checks below.
fn core_words() -> Vec<serde_json::Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("words")
        .arg("--core")
        .output()
        .expect("uw runs");
    assert!(out.status.success(), "words --core must succeed");
    let text = String::from_utf8(out.stdout).expect("utf-8 stdout");
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("one JSON object per line"))
        .collect()
}

#[test]
fn core_lines_share_one_widened_schema_and_keep_the_old_fields() {
    let words = core_words();
    assert!(words.len() > 1142, "the widened vocabulary outgrows the old 1142 lines: {}", words.len());
    let keys = [
        "path", "subject", "name", "params", "uses", "unit", "set_unit", "vector", "on_object", "native",
        "natives", "param_units", "aliases", "positions", "kit", "note", "long", "traps",
    ];
    for word in &words {
        for key in keys {
            assert!(word.get(key).is_some(), "every core line carries `{key}`: {word}");
        }
        assert_eq!(
            word["params"].as_array().expect("params array").len(),
            word["param_units"].as_array().expect("param_units array").len(),
            "one unit per parameter: {word}"
        );
        match word["natives"].as_array().expect("natives array").first() {
            Some(first) => assert_eq!(&word["native"], first, "native stays the first operation: {word}"),
            None => assert_eq!(word["native"], "", "no operation means an empty native: {word}"),
        }
    }
    // The old reading of a known word is unchanged.
    let hp = words
        .iter()
        .find(|w| w["path"] == "agent.hit_points" && w["uses"].as_array().is_some_and(|u| u.iter().any(|u| u == "value")))
        .expect("agent.hit_points is offered");
    assert_eq!(hp["unit"], "int");
    assert_eq!(hp["native"], "store_agent_hit_points");
    assert!(hp["positions"].as_array().is_some_and(|p| p.iter().any(|p| p == "value" && p != "event")));
}

#[test]
fn core_properties_carry_their_setter_unit_all_operations_and_aliases() {
    let words = core_words();
    let find_path = |path: &str| words.iter().find(|w| w["path"] == path).unwrap_or_else(|| panic!("{path} is offered"));

    // A colour: read as a raw value, written as an id — the setter has its own unit.
    let color = find_path("faction.color");
    assert_eq!(color["set_unit"], "id", "{color}");
    assert!(color["natives"].as_array().is_some_and(|n| n.len() >= 2), "getter and setter operations: {color}");

    // A getter/setter pair lists both operations, the old `native` first.
    let hp = find_path("agent.hit_points");
    let natives: Vec<&str> = hp["natives"].as_array().expect("natives").iter().filter_map(|n| n.as_str()).collect();
    assert!(natives.contains(&"store_agent_hit_points") && natives.contains(&"agent_set_hit_points"), "{hp}");

    // The hand-made key words carry their call-argument spelling.
    let held = find_path("key.held({key})");
    assert_eq!(held["aliases"]["alt"], "left_alt", "{held}");

    // Parameter units come from the kit's own parameter names.
    let jump = words.iter().find(|w| w["path"] == "scene.jump({entry_no})").expect("scene.jump is offered");
    assert_eq!(jump["param_units"], serde_json::json!(["id"]), "{jump}");
    assert!(words.iter().any(|w| w["param_units"].as_array().is_some_and(|u| u.iter().any(|u| u == "int"))), "some word takes a whole-unit parameter");
    assert!(words.iter().any(|w| w["param_units"].as_array().is_some_and(|u| u.iter().any(|u| u == "position"))), "some word takes a position parameter");
    assert!(words.iter().any(|w| w["param_units"].as_array().is_some_and(|u| u.iter().any(|u| u == "text"))), "some word takes a text parameter");

    // Std words keep their written types and sit in the `call` position.
    let clamp = find_path("math.clamp(x: number, lo: number, hi: number)");
    assert_eq!(clamp["uses"], serde_json::json!(["std"]));
    assert_eq!(clamp["positions"], serde_json::json!(["call"]));
    assert_eq!(clamp["param_units"], serde_json::json!(["number", "number", "number"]), "{clamp}");
    assert!(clamp["traps"].as_array().is_some(), "std lines carry traps like every line: {clamp}");
}

#[test]
fn core_offers_multi_result_operations_hooks_constants_and_slots() {
    let words = core_words();

    // Kit operations with several results, as values with their outputs and failure.
    let multi: Vec<_> = words.iter().filter(|w| w.get("outputs").is_some()).collect();
    assert!(multi.len() >= 2, "the kit gives multi-result operations: {}", multi.len());
    for word in &multi {
        assert_eq!(word["uses"], serde_json::json!(["value"]), "{word}");
        assert!(word["outputs"].as_array().is_some_and(|o| o.len() >= 2), "{word}");
        assert!(word["can_fail"].is_boolean(), "{word}");
    }
    let boundaries = multi.iter().find(|w| w["native"] == "get_scene_boundaries").expect("scene boundaries is offered");
    assert_eq!(boundaries["subject"], "scene");

    // Engine hooks after `on game.`, with the channels the engine reads back.
    let hooks: Vec<_> = words.iter().filter(|w| w["uses"] == serde_json::json!(["event"])).collect();
    assert_eq!(hooks.len(), 55, "49 kit hooks and 6 engine-only hooks");
    let start = hooks.iter().find(|w| w["name"] == "start" && w["native"] == "game_start").expect("on game.start is offered");
    assert_eq!(start["subject"], "game");
    assert_eq!(start["positions"], serde_json::json!(["event"]));
    assert!(start["channels"].is_array(), "hook channels are listed (empty when the engine reads none back): {start}");
    assert!(hooks.iter().any(|w| w["channels"].as_array().is_some_and(|c| !c.is_empty())), "some hook has a read-back channel");

    // Kit constants as values (`ca.strength` -> `ca_strength`), one line per easy name.
    let strength = words.iter().find(|w| w["path"] == "ca.strength").expect("ca.strength is offered");
    assert_eq!(strength["subject"], "ca");
    assert_eq!(strength["name"], "strength");
    assert_eq!(strength["natives"], serde_json::json!(["ca_strength"]));
    assert_eq!(strength["positions"], serde_json::json!(["value"]));

    // The kit's own slots of an object, read and written on the object.
    let occupation = words.iter().find(|w| w["path"] == "troop.occupation").expect("troop.occupation is offered");
    assert_eq!(occupation["natives"], serde_json::json!(["slot_troop_occupation"]));
    assert_eq!(occupation["on_object"], true);
    assert_eq!(occupation["positions"], serde_json::json!(["value", "set"]));
}
