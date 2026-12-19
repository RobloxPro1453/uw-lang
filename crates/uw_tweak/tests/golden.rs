//! Golden net for the generated `.uw` templates: every folder under `tests/golden/`
//! holds `state.json` (grid edits), `input.uw` (the generator's exact output) and
//! `expected/module_scripts.py` (the wrapper `uw_emit` writes for the lowered
//! overrides, same `_uw.replace_body` / `_uw.add_entry` layout as the override wrapper
//! goldens in `crates/uw_cli/tests/golden`). No kit or Python is required: the
//! committed stripped kit atlas fixture is used for lowering.
//!
//! `UW_BLESS=1 cargo test -p uw_tweak --test golden` rewrites `input.uw` from
//! `state.json` and `expected/module_scripts.py` from the current emit output.

mod common;

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;

use uw_core::lower::{lower_locked, CoreData};
use uw_core::slots::SlotLock;
use uw_core::{Arg, Op};
use uw_tweak::{generate, Catalog, Templates};

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden");
const ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json");

fn bless() -> bool {
    std::env::var("UW_BLESS").as_deref() == Ok("1")
}

fn cases() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(GOLDEN)
        .expect("tests/golden exists")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    assert!(!dirs.is_empty(), "no golden cases under {GOLDEN}");
    dirs
}

fn norm(text: &str) -> String {
    text.replace("\r\n", "\n")
}

fn patch_op(
    atlas: &uw_atlas::Atlas,
    indexes: &HashMap<String, i64>,
    op: &Op,
) -> uw_check::Op {
    let mut name = op.name.clone();
    if op.this_or_next {
        name = format!("this_or_next|{name}");
    }
    if op.neg {
        name = format!("neg|{name}");
    }
    let args = op
        .args
        .iter()
        .map(|arg| match arg {
            Arg::Int(n) => uw_check::Value::Int(*n),
            Arg::Local(s) | Arg::Global(s) => uw_check::Value::Ref(s.clone()),
            Arg::Reg(n) => uw_check::Value::Const {
                name: format!("reg{n}"),
                module: "header_common".into(),
            },
            Arg::Name(n) => match atlas.constant(n) {
                Some(constant) => uw_check::Value::Const {
                    name: n.clone(),
                    module: constant.module.trim_end_matches(".py").to_owned(),
                },
                None => uw_check::Value::Ref(n.clone()),
            },
            Arg::Text(t) => uw_check::Value::Text(t.clone()),
            Arg::ScriptIndex(n) => uw_check::Value::Int(indexes.get(n).copied().unwrap_or(-1)),
        })
        .collect();
    uw_check::Op { name, args, origin: "uw".into() }
}

fn patch_ops(
    atlas: &uw_atlas::Atlas,
    indexes: &HashMap<String, i64>,
    list: &[Op],
) -> Vec<uw_check::Op> {
    list.iter().map(|op| patch_op(atlas, indexes, op)).collect()
}

/// Parses, lowers and emits `input.uw` through the same core pipeline as `uw build`,
/// covering the script overrides and new scripts the tweak templates generate.
fn emit_wrapper(input: &str) -> Result<String, String> {
    let mut atlas = uw_atlas::Atlas::from_path(ATLAS).expect("the kit atlas fixture loads");
    atlas.set_game_names(&uw_decomp::names::pairs(&uw_decomp::names::derive(&atlas)));
    let file = uw_core::parse("denge", "ayarlar/denge.uw", input)
        .map_err(|errors| errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n"))?;
    let data = CoreData::builtin().expect("embedded kit data");
    let lowered = lower_locked(&[file], &atlas, &data, &SlotLock::new())
        .map_err(|errors| errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n"))?;
    // Only script overrides + newly made scripts are expected from the templates.
    assert!(lowered.script_prepends.is_empty() && lowered.script_appends.is_empty());
    assert!(lowered.native_edits.is_empty());
    assert!(lowered.menus.is_empty() && lowered.dialog_lines.is_empty());
    let indexes = HashMap::new();
    let mut patches = Vec::new();
    for (table, script, body) in &lowered.overrides {
        assert_eq!(table, "scripts");
        let body = body.as_deref().unwrap_or_default();
        patches.push(uw_check::Patch {
            module: "module_scripts".into(),
            var: "scripts".into(),
            entry: script.clone(),
            path: vec![1],
            action: uw_check::Action::ReplaceBody,
            ops: patch_ops(&atlas, &indexes, body),
            origin: "uw core".into(),
        });
    }
    for (script, body) in &lowered.scripts {
        patches.push(uw_check::Patch {
            module: "module_scripts".into(),
            var: "scripts".into(),
            entry: script.clone(),
            path: vec![],
            action: uw_check::Action::NewScript,
            ops: patch_ops(&atlas, &indexes, body),
            origin: "uw core".into(),
        });
    }
    let checked = uw_check::Checked {
        name: "denge".into(),
        patches,
        empty_starts: Vec::new(),
    };
    let files = uw_emit::emit(&checked, false).files;
    let scripts = files
        .into_iter()
        .filter(|f| f.name != "uw_runtime.py")
        .map(|f| (f.name, norm(&f.text)))
        .collect::<BTreeMap<_, _>>();
    scripts
        .get("module_scripts.py")
        .cloned()
        .ok_or_else(|| "emit produced no module_scripts.py".to_owned())
}

#[test]
fn golden_inputs_match_the_generator() {
    let catalog = Catalog::builtin().unwrap();
    let templates = Templates::builtin().unwrap();
    let mut failures = Vec::new();
    for dir in cases() {
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let state_text = fs::read_to_string(dir.join("state.json")).expect("state.json");
        let state: BTreeMap<String, i64> =
            serde_json::from_str(&state_text).expect("state.json is a JSON id->int map");
        let generated = generate(&catalog, &templates, &state).unwrap();
        let input_path = dir.join("input.uw");
        if bless() {
            fs::write(&input_path, &generated.source).unwrap();
            continue;
        }
        match fs::read_to_string(&input_path) {
            Ok(expected) => {
                if norm(&expected) != generated.source {
                    failures.push(format!(
                        "{name}/input.uw differs from current generator output (run with UW_BLESS=1)"
                    ));
                }
            }
            Err(e) => failures.push(format!("{name}/input.uw: {e}")),
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn golden_uw_emits_expected_module_scripts() {
    let mut failures = Vec::new();
    for dir in cases() {
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let input_path = dir.join("input.uw");
        if bless() && !input_path.exists() {
            continue; // first bless pass writes input.uw; rerun to bless expected files
        }
        let input = norm(&fs::read_to_string(&input_path).unwrap_or_else(|e| panic!("{name}/input.uw: {e}")));
        let expected_path = dir.join("expected/module_scripts.py");
        match emit_wrapper(&input) {
            Ok(actual) => {
                if bless() {
                    fs::create_dir_all(expected_path.parent().unwrap()).unwrap();
                    fs::write(&expected_path, &actual).unwrap();
                    continue;
                }
                match fs::read_to_string(&expected_path) {
                    Ok(expected) => {
                        let expected_norm = norm(&expected);
                        if expected_norm != actual {
                            // Keep the diff short: first differing line.
                            let e: Vec<&str> = expected_norm.lines().collect();
                            let a: Vec<&str> = actual.lines().collect();
                            let first = (0..e.len().max(a.len()))
                                .find(|&i| e.get(i).copied() != a.get(i).copied())
                                .unwrap_or(0);
                            failures.push(format!(
                                "{name}/expected/module_scripts.py differs at line {}: expected {:?}, actual {:?} (run with UW_BLESS=1)",
                                first + 1,
                                e.get(first),
                                a.get(first)
                            ));
                        }
                    }
                    Err(e) => failures.push(format!("{name}/expected/module_scripts.py: {e}")),
                }
            }
            Err(errors) => failures.push(format!("{name}: parse/check/emit failed:\n{errors}")),
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
