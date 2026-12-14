//! A0.1 slot-base verification (`kit-meta/slot_bases.toml` + `py/slot_bases.py`):
//! party base > 500 + num_trade_goods (534), troop base > trp_heroes_end (463),
//! and `py/slot_bases.py` produces byte-identical TOML on repeated runs.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use uw_core::lower::CoreData;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

#[test]
fn slot_bases_toml_covers_native_ranges_including_troop_relations_and_trade_goods() {
    let data = CoreData::builtin().expect("load builtin CoreData");
    assert!(
        data.slot_bases.get("party").copied().unwrap_or(-1) >= 534,
        "party top must cover slot_town_trade_good_productions_begin (500) + num_trade_goods (34): {:?}",
        data.slot_bases
    );
    assert!(
        data.slot_bases.get("troop").copied().unwrap_or(-1) >= 463,
        "troop top must cover slot_troop_relations_begin (0) + trp_heroes_end (463): {:?}",
        data.slot_bases
    );
    assert!(
        data.slot_bases.get("faction").copied().unwrap_or(-1) >= 184,
        "faction top must cover slot_faction_sum_advice_about_factions_begin (150) + factions (34): {:?}",
        data.slot_bases
    );
    for space in ["agent", "faction", "item", "party", "party_template", "player", "quest", "scene", "scene_prop", "team", "troop"] {
        assert!(data.slot_bases.contains_key(space), "missing slot space `{space}` in slot_bases.toml");
    }
}

#[test]
fn slot_bases_toml_matches_fresh_generator_output_byte_for_byte() {
    let root = Path::new(ROOT);
    let atlas = root.join("target/uw-staging/atlas.json");
    if !atlas.is_file() {
        println!("note: skipping generator check (no {})", atlas.display());
        return;
    }
    let committed = fs::read_to_string(root.join("kit-meta/slot_bases.toml")).expect("read committed slot_bases.toml");
    let tmp1 = std::env::temp_dir().join(format!("uw-slot-bases-1-{}.toml", std::process::id()));
    let tmp2 = std::env::temp_dir().join(format!("uw-slot-bases-2-{}.toml", std::process::id()));
    let script = root.join("py/slot_bases.py");

    let run_py = |out: &Path| {
        let py = if cfg!(windows) { "python" } else { "python3" };
        let status = std::process::Command::new(py)
            .arg(&script)
            .arg(&atlas)
            .arg(out)
            .status()
            .expect("run py/slot_bases.py");
        assert!(status.success(), "py/slot_bases.py failed");
    };
    run_py(&tmp1);
    run_py(&tmp2);

    let out1 = fs::read_to_string(&tmp1).unwrap();
    let out2 = fs::read_to_string(&tmp2).unwrap();
    let _ = fs::remove_file(&tmp1);
    let _ = fs::remove_file(&tmp2);

    assert_eq!(out1, out2, "py/slot_bases.py is not deterministic");
    assert_eq!(
        committed.replace("\r\n", "\n"),
        out1.replace("\r\n", "\n"),
        "kit-meta/slot_bases.toml is stale; re-run `python py/slot_bases.py`"
    );

    let parsed: BTreeMap<String, i64> = CoreData::slot_bases_from_toml(&out1, "tmp").unwrap();
    assert!(parsed["troop"] >= 463);
    assert!(parsed["party"] >= 534);
}
