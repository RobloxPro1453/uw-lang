//! Sim panel backend: lower the open project with the core compiler and
//! run one of its scripts on the `uw_sim` Vm, reporting the observable
//! end state (messages, globals, menu/scene, steps).
//!
//! Honesty bounds: the Vm executes only its supported op classes
//! (`uw_sim::op_classes`); an unsupported op surfaces as the run's error,
//! never a silent pass. A sim run is NOT in-game proof — it is the same
//! headless gate `uw sim` applies to hand-written scenarios, here fed
//! with the project's own lowered scripts (1:1 arg conversion;
//! `ScriptIndex` becomes a symbolic `Name`, which the Vm resolves
//! against its script table the same way `call_script` does).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use uw_atlas::Atlas;
use uw_core::lower::CoreData;
use uw_sim::{Arg as SimArg, Op as SimOp, Vm};

use crate::dto::{SimProjectOut, SimRunOut, SimScriptOut};
use crate::table_records::{find_atlas, read_project_files};

const MAX_MESSAGES: usize = 200;
const MAX_GLOBALS: usize = 500;
const MAX_UNBOUND: usize = 100;

/// The lowerer's bare script key: `Vm::call` strips one `script_` prefix,
/// so registration keys are stored bare on both sides.
fn bare_script_name(name: &str) -> &str {
    name.strip_prefix("script_").unwrap_or(name)
}

fn core_arg_to_sim(arg: &uw_core::Arg) -> SimArg {
    match arg {
        uw_core::Arg::Int(v) => SimArg::Int(*v),
        uw_core::Arg::Local(s) => SimArg::Local(s.clone()),
        uw_core::Arg::Global(s) => SimArg::Global(s.clone()),
        uw_core::Arg::Reg(n) => SimArg::Reg(*n),
        uw_core::Arg::Name(s) => SimArg::Name(s.clone()),
        // Function values carry the script's name; the Vm resolves symbolic
        // script names in `call_script` exactly like a named reference.
        uw_core::Arg::ScriptIndex(s) => SimArg::Name(s.clone()),
        uw_core::Arg::Text(s) => SimArg::Text(s.clone()),
    }
}

fn core_ops_to_sim(ops: &[uw_core::Op]) -> Vec<SimOp> {
    ops.iter()
        .map(|op| {
            let args: Vec<SimArg> = op.args.iter().map(core_arg_to_sim).collect();
            if op.neg {
                SimOp::neg(op.name.clone(), args)
            } else if op.this_or_next {
                SimOp::or(op.name.clone(), args)
            } else {
                SimOp::new(op.name.clone(), args)
            }
        })
        .collect()
}

/// Parses and lowers the whole project (same file walk + budgets as the
/// Table Editor). Any parse/lower failure refuses the run with the first
/// diagnostic — a partially lowered project must not run half-blind.
fn lower_project(root: &Path) -> Result<(uw_core::Lowered, Vec<String>, bool), String> {
    if !root.is_dir() {
        return Err(format!("{} bir klasör değil", root.display()));
    }
    let atlas_path = find_atlas(root).ok_or_else(|| {
        "Atlas bulunamadı — sim çalıştırmak için derleyici atlası gerekli \
         (`uw setup` çalıştırın ya da UW_ATLAS işaretleyin)."
            .to_owned()
    })?;
    let atlas = Atlas::from_path(&atlas_path)
        .map_err(|e| format!("Atlas okunamadı ({}): {e}", atlas_path.display()))?;

    let mut warnings: Vec<String> = Vec::new();
    let mut truncated = false;
    let files = read_project_files(root, &mut warnings, &mut truncated);
    if truncated {
        warnings.push("Proje dosyası taraması üst sınıra ulaştı; sim kısmi olabilir.".to_owned());
    }
    let scan_truncated = truncated;
    let mut parsed = Vec::with_capacity(files.len());
    for (stem, shown, text) in &files {
        match uw_core::parse(stem, shown, text) {
            Ok(file) => parsed.push(file),
            Err(errors) => {
                let first = errors.first();
                let detail = first
                    .map(|e| format!("{}:{}: {}", shown, e.line, e.message))
                    .unwrap_or_else(|| shown.clone());
                return Err(format!("Proje ayrıştırılamadı, sim çalıştırılmadı: {detail}"));
            }
        }
    }
    let data = CoreData::builtin().map_err(|e| format!("Çekirdek veri yüklenemedi: {e}"))?;
    let lowered = uw_core::lower::lower(&parsed, &atlas, &data)
        .map_err(|errors| {
            let first = errors.first();
            let detail = first
                .map(|e| format!("{}:{}: {}", e.file, e.line, e.message))
                .unwrap_or_else(|| "bilinmeyen indirme hatası".to_owned());
            format!("Proje indirilemedi (lower), sim çalıştırılmadı: {detail}")
        })?;
    Ok((lowered, warnings, scan_truncated))
}

pub(crate) fn sim_project_inner(root: &Path) -> Result<SimProjectOut, String> {
    let (lowered, warnings, _truncated) = lower_project(root)?;
    let origins: BTreeMap<String, String> = lowered
        .script_origins
        .iter()
        .map(|o| {
            (
                o.script.clone(),
                format!("{}:{}", o.file, o.line),
            )
        })
        .collect();
    let mut scripts: Vec<SimScriptOut> = lowered
        .scripts
        .iter()
        .map(|(name, ops)| SimScriptOut {
            name: name.clone(),
            ops: ops.len(),
            origin: origins
                .get(name)
                .cloned()
                .or_else(|| origins.get(bare_script_name(name)).cloned()),
        })
        .collect();
    scripts.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(SimProjectOut { scripts, warnings })
}

pub(crate) fn sim_run_inner(
    root: &Path,
    script: &str,
    params: &[i64],
) -> Result<SimRunOut, String> {
    let (lowered, _warnings, truncated) = lower_project(root)?;
    // An incomplete scan must not report a successful run: scripts/files
    // past the cap may carry the very state being inspected.
    if truncated {
        return Err(
            "Proje taraması üst sınıra ulaştı (dosya/bayt); indirilen küme eksik olabilir — \
             koşu iptal edildi (projeyi daraltın ya da Yenile ile yeniden deneyin)."
                .to_owned(),
        );
    }
    let mut vm = Vm::new();
    for (name, ops) in &lowered.scripts {
        vm.scripts.insert(
            bare_script_name(name).to_owned(),
            Arc::new(core_ops_to_sim(ops)),
        );
    }
    let bare = bare_script_name(script);
    let (completed, error) = match vm.call(bare, params) {
        Ok(done) => (Some(done), None),
        Err(e) => (None, Some(format!("{e:?}"))),
    };
    let texts = |items: &[(String, i64)]| -> Vec<String> {
        items
            .iter()
            .take(MAX_MESSAGES)
            .map(|(text, _color)| text.clone())
            .collect()
    };
    let globals: Vec<(String, i64)> = vm
        .globals
        .iter()
        .take(MAX_GLOBALS)
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    Ok(SimRunOut {
        script: script.to_owned(),
        completed,
        error,
        steps: vm.steps,
        messages: texts(&vm.messages),
        log_messages: texts(&vm.log_messages),
        globals,
        current_menu: vm.current_menu,
        current_scene: vm.current_scene,
        trigger_result: vm.trigger_result,
        unbound_names: vm.unbound_names.iter().take(MAX_UNBOUND).cloned().collect(),
    })
}

#[tauri::command]
pub(crate) async fn sim_project(root: String) -> Result<SimProjectOut, String> {
    tauri::async_runtime::spawn_blocking(move || sim_project_inner(Path::new(&root)))
        .await
        .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

#[tauri::command]
pub(crate) async fn sim_run(
    root: String,
    script: String,
    params: Vec<i64>,
) -> Result<SimRunOut, String> {
    tauri::async_runtime::spawn_blocking(move || {
        sim_run_inner(Path::new(&root), &script, &params)
    })
    .await
    .map_err(|e| format!("iş yürütülürken hata: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::{sim_project_inner, sim_run_inner};
    use std::path::PathBuf;

    fn project(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "uw-sim-panel-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("features")).unwrap();
        std::fs::write(root.join("main.uw"), "fn main() {}\n").unwrap();
        std::fs::write(
            root.join("features").join("demo.uw"),
            "var gold = 0\n\nfn bump(amount: number) {\n  gold += amount\n  display.message(\"bumped\")\n}\n",
        )
        .unwrap();
        root
    }

    fn atlas_present() -> bool {
        let staging = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/uw-staging/atlas.json");
        staging.is_file()
            || std::env::var("UW_ATLAS")
                .map(|p| PathBuf::from(p).is_file())
                .unwrap_or(false)
            || std::env::var("LOCALAPPDATA")
                .map(|p| PathBuf::from(p).join("uw").join("atlas.json").is_file())
                .unwrap_or(false)
    }

    #[test]
    fn sim_lists_and_runs_a_project_script() {
        if !atlas_present() {
            return; // machine-local atlas; CI skips like the decompile smoke
        }
        let root = project("run");
        let listed = sim_project_inner(&root).expect("sim project lists");
        let script = listed
            .scripts
            .iter()
            .find(|s| s.name.contains("bump"))
            .expect("bump script lowered");
        assert!(script.ops > 0, "bump has ops: {}", script.ops);

        let run = sim_run_inner(&root, &script.name, &[7]).expect("sim run");
        assert_eq!(run.completed, Some(true), "error: {:?}", run.error);
        assert!(
            run.messages.iter().any(|m| m.contains("bumped")),
            "{:?}",
            run.messages
        );
        assert!(
            run.globals.iter().any(|(k, v)| k.contains("gold") && *v == 7),
            "{:?}",
            run.globals
        );
        assert!(run.steps > 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sim_run_unknown_script_errors_honestly() {
        if !atlas_present() {
            return;
        }
        let root = project("unknown");
        let run = sim_run_inner(&root, "no_such_script", &[]).expect("run envelope");
        assert_eq!(run.completed, None);
        let err = run.error.expect("error surfaced, not swallowed").to_lowercase();
        assert!(err.contains("no_such_script") || err.contains("unknown"), "{err}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
