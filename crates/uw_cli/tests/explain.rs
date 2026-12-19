//! Runs the real `uw` binary against a small atlas fixture.

use std::process::Command;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_refs.json");
/// A made-up `languages/tr` folder: keys that exist in FIXTURE, texts that exist nowhere else.
const TR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tr");

fn uw(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("explain")
        .args(["--atlas", FIXTURE])
        .args(args)
        .output()
        .expect("uw runs");
    (
        out.status.success(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn explains_entry_by_code_reference() {
    let (ok, out, _) = uw(&["mnu_start"]);
    assert!(ok);
    assert!(out.starts_with("menu_start  ·  \"Hi\"
"), "{out}");
    assert!(out.contains("what:     menu (menus #0)"), "{out}");
    assert!(out.contains("written in code as \"mnu_start\""), "{out}");
    assert!(out.contains("defined:  module_game_menus.py:10"), "{out}");
    assert!(out.contains("used by:  3 places (3 mentions)"), "{out}");
    // Groups, biggest first: scripts (2) before dialogs (1).
    let scripts = out.find("scripts (2)").expect("scripts group");
    let dialogs = out.find("dialogs (1)").expect("dialogs group");
    assert!(scripts < dialogs, "{out}");
    assert!(out.contains("jump_to_menu"), "{out}");
}

#[test]
fn leads_to_lists_what_a_thing_mentions() {
    // The other direction: script_game_start jumps to a menu and calls a helper.
    let (ok, out, _) = uw(&["script_game_start"]);
    assert!(ok, "{out}");
    let leads = &out[out.find("leads to:").expect("leads to line")..];
    assert!(leads.starts_with("leads to: 3 places"), "{out}");
    assert!(leads.contains("menu_camp#1"), "{out}");
    assert!(leads.contains("module_game_menus.py:20"), "{out}");
    assert!(leads.contains("script_helper"), "{out}");
    // A menu that mentions nothing has no "leads to" part.
    let (ok, out, _) = uw(&["menu_camp"]);
    assert!(ok);
    assert!(!out.contains("leads to"), "{out}");
}

#[test]
fn kit_meaning_and_trap_for_a_name_not_in_the_atlas() {
    // `set_relation` is not in the fixture atlas; kit-meta/anlam still knows what it means
    // (islemler) and that tuzak-1 row 2 warns about it.
    let (ok, out, err) = uw(&["set_relation"]);
    assert!(ok, "{out}{err}");
    assert!(out.starts_with("set_relation\n"), "{out}");
    assert!(out.contains("kit:      (operation) "), "{out}");
    assert!(out.contains("trap:     tuzak-1 #2: "), "{out}");
    assert!(!out.contains("trap fix:"), "{out}");
    let (ok, out, _) = uw(&["--all", "set_relation"]);
    assert!(ok);
    assert!(out.contains("trap fix: "), "{out}");
}

#[test]
fn kit_meaning_follows_a_resolved_script() {
    // The fixture's script_game_start is keyed bare (`game_start`) in betikler/ and kancalar/.
    let (ok, out, _) = uw(&["script_game_start"]);
    assert!(ok, "{out}");
    assert!(out.contains("kit:      (script) "), "{out}");
    assert!(out.contains("kit:      (hook) "), "{out}");
}

#[test]
fn unknown_name_still_fails() {
    let (ok, _, err) = uw(&["zzqx_not_a_name"]);
    assert!(!ok);
    assert!(err.contains("is not in Native"), "{err}");
}

#[test]
fn shadowed_duplicate_is_flagged_unreachable() {
    let (ok, out, _) = uw(&["menu_camp"]);
    assert!(ok);
    assert!(out.contains("unreachable from code: \"mnu_camp\" means the first entry with this name (#1)"), "{out}");
    let (ok, out, _) = uw(&["menu_camp#1"]);
    assert!(ok);
    assert!(out.contains("written in code as \"mnu_camp\""), "{out}");
    assert!(out.contains("used by:  1 place (1 mentions)"), "{out}");
}

#[test]
fn explains_globals_hooks_and_ops() {
    let (ok, out, _) = uw(&["$g_x"]);
    assert!(ok && out.contains("what:     global variable"), "{out}");
    assert!(out.contains("used by:  2 places (3 mentions)"), "{out}");
    assert!(out.contains("assign, eq"), "{out}");
    let (ok, out, _) = uw(&["game_start"]);
    assert!(ok && out.contains("engine hook"), "{out}");
    assert!(out.contains("used by:  nothing in Native"), "{out}");
    let (ok, out, _) = uw(&["try_end"]);
    assert!(ok && out.contains("what:     operation (code 3)"), "{out}");
}

#[test]
fn in_game_name_and_partial_names_work() {
    // "B" is the in-game text of exactly one menu.
    let (ok, out, _) = uw(&["b"]);
    assert!(ok && out.starts_with("menu_camp  ·  \"B\""), "{out}");
    // A part of a name lists what matches, best first.
    let (ok, out, _) = uw(&["cam"]);
    assert!(ok, "{out}");
    assert!(out.starts_with("'cam' is not an exact name. Things that match (2):"), "{out}");
    assert!(out.contains("menu_camp#1"), "{out}");
}

#[test]
fn unknown_thing_fails_with_suggestion() {
    let (ok, _, err) = uw(&["mnu_strat"]);
    assert!(!ok);
    assert!(err.contains("'mnu_strat' is not in Native, and no name contains it; did you mean"), "{err}");
}

#[test]
fn shows_the_official_turkish_text_under_the_english_one() {
    let (ok, out, _) = uw(&["--tr", TR, "menu_start"]);
    assert!(ok, "{out}");
    // Right under `label  ·  "English in-game text"`.
    assert!(out.starts_with("menu_start  ·  \"Hi\"\n  tr:       \"Üveykent ülkesi\"\n"), "{out}");
    // Things without an English hint still get their Turkish text.
    let (ok, out, _) = uw(&["--tr", TR, "script_helper"]);
    assert!(ok, "{out}");
    assert!(out.contains("tr:       \"İstanbul'a git\""), "{out}");
    // Without --tr (and with the fixture folder nowhere near the default install) nothing changes.
    let (ok, plain, _) = uw(&["menu_start"]);
    assert!(ok, "{plain}");
    assert!(!plain.contains("Üveykent"), "{plain}");
    // A folder that is not there is an error only when asked for by name.
    let (ok, _, err) = uw(&["--tr", "no-such-tr-folder", "menu_start"]);
    assert!(!ok);
    assert!(err.contains("no-such-tr-folder"), "{err}");
}

#[test]
fn search_finds_things_by_their_turkish_text() {
    // A word read in the Turkish game: "Üveykent ülkesi" is menu_start's Turkish text.
    let (ok, out, _) = uw(&["--tr", TR, "üveykent"]);
    assert!(ok, "{out}");
    assert!(out.starts_with("'üveykent' is not an exact name. Things that match (1):"), "{out}");
    assert!(out.contains("menu_start"), "{out}");
    // A menu option has no row of its own: its `mno_<id>` text makes its menu findable.
    let (ok, out, _) = uw(&["--tr", TR, "erkek"]);
    assert!(ok, "{out}");
    assert!(out.contains("menu_camp"), "{out}");
    // Turkish `İ` and `I`: both sides go through `to_lowercase`.
    let (ok, out, _) = uw(&["--tr", TR, "İSTANBUL"]);
    assert!(ok, "{out}");
    assert!(out.contains("script_helper"), "{out}");
    // The same word finds nothing without the translation.
    let (ok, _, err) = uw(&["üveykent"]);
    assert!(!ok);
    assert!(err.contains("'üveykent' is not in Native"), "{err}");
}

#[test]
fn game_names_work_like_kit_ids_and_show_next_to_them() {
    // The derived game name ("Praven" -> praven) resolves like the kit id and is shown after it.
    let (ok, out, _) = uw(&["praven"]);
    assert!(ok, "{out}");
    assert!(out.starts_with("p_town_6 (praven)  ·  \"Praven\""), "{out}");
    let (ok, out, _) = uw(&["p_town_6"]);
    assert!(ok, "{out}");
    assert!(out.starts_with("p_town_6 (praven)  ·  \"Praven\""), "{out}");
    // A name the in-game text alone cannot give ("Kingdom of Swadia" -> swadia): only the install
    // of the derived names makes this lookup work.
    let (ok, out, _) = uw(&["swadia"]);
    assert!(ok, "{out}");
    assert!(out.starts_with("fac_kingdom_1 (swadia)  ·  \"Kingdom of Swadia\""), "{out}");
}

#[test]
fn json_gives_the_name_the_kind_the_native_id_and_the_plain_text() {
    let (ok, out, _) = uw(&["--json", "praven"]);
    assert!(ok, "{out}");
    let object: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");
    assert_eq!(object["name"], "p_town_6 (praven)");
    assert_eq!(object["kind"], "party (parties #0)");
    assert_eq!(object["native_id"], "p_town_6");
    // `text` is exactly what the plain form prints.
    let (ok, plain, _) = uw(&["praven"]);
    assert!(ok, "{plain}");
    assert_eq!(object["text"], plain);

    // A global has no Native id.
    let (ok, out, _) = uw(&["--json", "$g_x"]);
    assert!(ok, "{out}");
    let object: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");
    assert_eq!(object["name"], "$g_x");
    assert_eq!(object["kind"], "global variable");
    assert!(object["native_id"].is_null(), "{object}");

    // Not an exact name: what matches is the text, so no kind and no id (never an invented one).
    let (ok, out, _) = uw(&["--json", "cam"]);
    assert!(ok, "{out}");
    let object: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");
    assert_eq!(object["name"], "cam");
    assert_eq!(object["kind"], "");
    assert!(object["native_id"].is_null(), "{object}");
    assert!(object["text"].as_str().unwrap_or("").contains("Things that match"), "{object}");

    // A name nobody knows stays an error, like the plain form (nothing on stdout).
    let (ok, out, err) = uw(&["--json", "mnu_strat"]);
    assert!(!ok);
    assert!(out.trim().is_empty(), "{out}");
    assert!(err.contains("did you mean"), "{err}");
}

#[test]
fn json_reads_the_project_folder_next_to_the_thing() {
    // `uw explain --json <ad> <klasör>`: that folder's own names.uw is installed, so a renamed record
    // answers to the name only that file has.
    let dir = std::env::temp_dir().join(format!("uw-explain-json-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch folder");
    std::fs::write(dir.join("names.uw"), "benim_sehrim = p_town_6\n").expect("names.uw");
    let folder = dir.display().to_string();

    let (ok, out, err) = uw(&["--json", "benim_sehrim", &folder]);
    assert!(ok, "{out}{err}");
    let object: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");
    assert_eq!(object["name"], "p_town_6 (benim_sehrim)");
    assert_eq!(object["native_id"], "p_town_6");
    assert!(object["text"].as_str().unwrap_or("").contains("what:     party"), "{object}");

    // Without the folder the same name is unknown: only names.uw gives it.
    let (ok, _, err) = uw(&["--json", "benim_sehrim"]);
    assert!(!ok);
    assert!(err.contains("'benim_sehrim' is not in Native"), "{err}");

    std::fs::remove_dir_all(&dir).ok();
}

/// The real Native atlas, when this machine has one (docs/DEVELOPMENT.md > Atlas).
const REAL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/uw-staging/atlas.json");

fn uw_real(args: &[&str]) -> Option<String> {
    if !std::path::Path::new(REAL).exists() {
        eprintln!("skipped: no atlas at {REAL}");
        return None;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(["explain", "--atlas", REAL])
        .args(args)
        .output()
        .expect("uw runs");
    assert!(out.status.success());
    Some(String::from_utf8(out.stdout).unwrap())
}

#[test]
fn real_atlas_short_form_caps_and_all_lists_everything() {
    let Some(short) = uw_real(&["trp_player"]) else { return };
    assert!(short.contains("… 383 more"), "{short}");
    let all = uw_real(&["--all", "trp_player"]).unwrap();
    assert!(!all.contains(" more
"));
    assert!(all.lines().count() > short.lines().count());
    // Source check (module_dialogs.py): (eq, "$g_next_menu", "mnu_castle_taken").
    let menu = uw_real(&["mnu_castle_taken"]).unwrap();
    // The dlga_ line needs an atlas dump that carries dialog ids (from conversation.txt);
    // a dump made without one carries none — assert the line only when ids are present.
    if menu.contains("dlga_") {
        assert!(menu.contains("dlga_award_fief_to_vassal_2:close_window"), "{menu}");
    } else {
        eprintln!("skipped: this atlas dump carries no dialog ids");
    }
    // In-game name and word search on the real data.
    let praven = uw_real(&["Praven"]).unwrap();
    assert!(praven.starts_with("p_town_6 (praven)  ·  \"Praven\""), "{praven}");
    let merchant = uw_real(&["merchant_quest"]).unwrap();
    assert!(merchant.contains("Things that match"), "{merchant}");
}

#[test]
fn core_words_and_error_codes_explain_without_the_atlas() {
    // A core property: its Native operations and the kit's own notes on them. The fixture atlas
    // knows none of this, so every line comes from the core/kit catalogs.
    let (ok, out, err) = uw(&["agent.hit_points"]);
    assert!(ok, "{out}{err}");
    assert!(out.starts_with("agent.hit_points\n"), "{out}");
    assert!(out.contains("core property (kit vocabulary)"), "{out}");
    assert!(out.contains("store_agent_hit_points"), "{out}");
    assert!(out.contains("kit note (agent_set_hit_points): "), "{out}");
    // The note is the aciklama catalog's own `kisa` text for that operation, word for word.
    let aciklama: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/aciklama/ops.json"))
            .expect("aciklama catalog"),
    )
    .expect("aciklama parses");
    let kisa = aciklama["agent_set_hit_points"]["kisa"].as_str().expect("kisa");
    assert!(out.contains(kisa), "catalog text for agent_set_hit_points: {out}");

    // A hand-made property and a std function, by their source spellings.
    let (ok, out, _) = uw(&["key.held(alt)"]);
    assert!(ok && out.starts_with("key.held({key})\n"), "{out}");
    assert!(out.contains("core property (hand-made)"), "{out}");
    assert!(out.contains("uses:     condition"), "{out}");
    let (ok, out, _) = uw(&["math.clamp"]);
    assert!(ok && out.contains("fn clamp(x: number, lo: number, hi: number) -> number"), "{out}");

    // JSON: kind and (single-operation) native id come from core too.
    let (ok, out, _) = uw(&["--json", "player.agent"]);
    assert!(ok, "{out}");
    let object: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");
    assert_eq!(object["name"], "player.agent");
    assert_eq!(object["kind"], "core property");
    assert_eq!(object["native_id"], "get_player_agent_no");

    // A diagnostic code in either spelling: catalog facts plus meaning, fix and example.
    for spelling in ["E2", "E0302"] {
        let (ok, out, _) = uw(&[spelling]);
        assert!(ok && out.starts_with("E0302\n") && out.contains("error code (E2, E2_TYPE_MISUSE)"), "{spelling}: {out}");
        assert!(out.contains("meaning:") && out.contains("fix:") && out.contains("example:"), "{spelling}: {out}");
    }
    let (ok, out, _) = uw(&["E0103"]);
    assert!(ok && out.contains("not part of UW syntax"), "{out}");
    assert!(out.contains("Remove it or replace it with a UW operator"), "{out}");
    assert!(out.contains("example:  if gold == 100 { }"), "{out}");

    // An ambiguous bare core name is not guessed: several properties end in `hit_points`.
    let (ok, _, err) = uw(&["hit_points"]);
    assert!(!ok);
    assert!(err.contains("'hit_points' is not in Native"), "{err}");
}

#[test]
fn bare_name_without_prefix_is_the_exact_entry() {
    // `.uw` writes `override menu camp`; the tools accept the same bare name.
    let (ok, out, _) = uw(&["camp"]);
    assert!(ok);
    assert!(out.starts_with("menu_camp"), "{out}");
    assert!(!out.contains("is not an exact name"), "{out}");
}
