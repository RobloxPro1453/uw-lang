//! F9: every parameter name `kit_ops()` reports is a name the kit itself could write — one
//! identifier, never a fragment of the kit's explanatory comment (`party_id to attach to`,
//! `side (0:players side`, `1 = exchange_leader`). The committed `ops.json` lists are checked
//! against the kit's own meaning notes (`kit-meta/anlam/islemler`): a repaired name must be the
//! name the meaning file gives that parameter, so the repair cites kit evidence on both sides.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The clean-name shape: a letter or `_`, then letters, digits, `_`, `-` or `/`.
fn is_clean(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '/'))
}

/// The meaning file's parameter names of one operation, in kit order.
fn meaning_params() -> BTreeMap<String, Vec<String>> {
    let dir = Path::new(ROOT).join("kit-meta/anlam/islemler");
    let mut out = BTreeMap::new();
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("anlam folder")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("anlam file");
        let value: serde_json::Value = serde_json::from_str(&text).expect("anlam JSON");
        for (native, note) in value.as_object().expect("anlam object") {
            let mut params: Vec<(i64, String)> = note["params"]
                .as_array()
                .expect("params array")
                .iter()
                .map(|param| (param["no"].as_i64().expect("param no"), param["ad"].as_str().expect("param ad").to_owned()))
                .collect();
            params.sort();
            out.insert(native.clone(), params.into_iter().map(|(_, name)| name).collect());
        }
    }
    out
}

/// The committed `ops.json` parameter lists, before any repair.
fn committed_params() -> BTreeMap<String, Vec<String>> {
    let path = Path::new(ROOT).join("kit-meta/easy/ops.json");
    let text = std::fs::read_to_string(&path).expect("ops.json");
    let value: serde_json::Value = serde_json::from_str(&text).expect("ops.json is JSON");
    value["ops"]
        .as_array()
        .expect("ops array")
        .iter()
        .map(|op| {
            (
                op["native"].as_str().expect("native").to_owned(),
                op["params"]
                    .as_array()
                    .expect("params array")
                    .iter()
                    .filter_map(|param| param.as_str().map(str::to_owned))
                    .collect(),
            )
        })
        .collect()
}

#[test]
fn every_reported_param_name_is_a_clean_kit_name() {
    // `set_shader_param_float4x4` used to be the one unnameable exception (its kit
    // comment names parameters by matrix index, `[0][0]` …). Wave 44 gave it
    // positional labels (m00..m32) through PARAM_OVERRIDES in uw_easy, so the
    // generated word is callable; no exception remains.
    let unnameable: BTreeSet<&str> = [].into_iter().collect();

    let ops = uw_core::lower::kit::kit_ops();
    let mut dirty: BTreeSet<String> = BTreeSet::new();
    for op in &ops {
        if op.params.iter().any(|param| !is_clean(param)) {
            dirty.insert(op.native.clone());
        }
    }
    assert_eq!(
        dirty,
        unnameable.iter().map(|name| (*name).to_owned()).collect::<BTreeSet<_>>(),
        "every ops.json parameter name must be a clean kit name (damaged lists are repaired \
         from the kit comment in kit_ops(); anything unnameable must be listed above): {dirty:?}"
    );
}

#[test]
fn repaired_names_are_the_meaning_files_names() {
    let committed = committed_params();
    let meaning = meaning_params();
    let ops = uw_core::lower::kit::kit_ops();

    let mut repaired = BTreeSet::new();
    for op in &ops {
        let before = &committed[op.native.as_str()];
        if before.iter().any(|param| !is_clean(param)) {
            repaired.insert(op.native.clone());
            // `set_shader_param_float4x4`: the meaning names are matrix indexes (`[0][0]`), not
            // identifiers; the committed list carries the generator's positional labels
            // (m00..m32, wave 44) instead — no meaning-file repair applies.
            if op.native == "set_shader_param_float4x4" {
                continue;
            }
            let expected = &meaning[op.native.as_str()];
            assert_eq!(
                &op.params, expected,
                "{}: the repaired names must be the kit meaning file's names (committed: {before:?})",
                op.native
            );
        }
    }
    // The damage the generator did, measured on the committed file: prose fragments and
    // split descriptors in exactly these operations. If the generator is fixed upstream,
    // this set empties and the repair becomes a no-op — the test says so by failing here.
    // (`set_shader_param_float4x4` left this set in wave 44: its committed params are
    // the generator's clean positional labels now, so no repair is needed.)
    let expected_damaged: BTreeSet<&str> = [
        "troop_set_health",
        "party_attach_to_party",
        "party_collect_attachments_to_party",
        "party_quick_attach_to_current_battle",
        "agent_set_speed_limit",
        "change_screen_exchange_members",
    ]
    .into_iter()
    .collect();
    assert_eq!(
        repaired,
        expected_damaged.iter().map(|name| (*name).to_owned()).collect::<BTreeSet<_>>(),
        "the set of operations whose committed params needed repair"
    );
}
