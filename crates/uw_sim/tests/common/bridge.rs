//! Real compiler -> `uw_sim` bridge for the simulator tests.
//!
//! The simulator crate cannot make `uw_core` a normal dependency (`uw_core`
//! already dev-depends on `uw_sim`), so this test helper turns `.uw` sources
//! into the real lowered operations through the compiler and loads them into
//! `uw_sim::Vm`. Tests start from UW source instead of transcribing ops by hand.
//!
//! The flow lock (`flows.lock`) is grown exactly as the build does: the
//! lowering gets the previous lock through `CoreData::flows_lock`, and the
//! helper records its fingerprints in the returned lock with
//! `FlowsLock::grow` (the same call `uw_cli`'s `plan_flows_lock` makes).

#![allow(dead_code)]

use std::fmt;
use std::sync::OnceLock;

use uw_atlas::Atlas;
use uw_core::flows_lock::FlowsLock;
use uw_core::lower::{lower, CoreData};
use uw_core::Lowered;
use uw_sim::{Arg, FlowSpec, Op, Vm};

/// A failed bridge load: the lowered program uses an operation the simulator
/// does not execute, named with the script it appears in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeError {
    UnsupportedOp { script: String, op: String },
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BridgeError::UnsupportedOp { script, op } => write!(
                f,
                "bridge cannot run script `{script}`: operation `{op}` is not simulated by uw_sim"
            ),
        }
    }
}

impl std::error::Error for BridgeError {}

/// The real kit-vocabulary atlas fixture the core golden tests use, read once.
fn atlas() -> &'static Atlas {
    static ATLAS: OnceLock<Atlas> = OnceLock::new();
    ATLAS.get_or_init(|| {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../uw_core/tests/fixtures/atlas_kit.json"
        );
        Atlas::from_path(path).unwrap_or_else(|error| panic!("{path}: {error}"))
    })
}

fn base_core_data() -> &'static CoreData {
    static DATA: OnceLock<CoreData> = OnceLock::new();
    DATA.get_or_init(|| {
        CoreData::builtin().expect("the committed core properties are valid")
    })
}

fn parse_sources(sources: &[(&str, &str)]) -> Vec<uw_core::ast::File> {
    sources
        .iter()
        .map(|(feature, text)| {
            uw_core::parse(feature, &format!("features/{feature}.uw"), text)
                .unwrap_or_else(|errors| panic!("{feature} does not parse: {errors:?}"))
        })
        .collect()
}

/// One compiled build: its lowered operations and the grown `flows.lock`.
#[derive(Debug, Clone)]
pub struct Build {
    pub lowered: Lowered,
    pub lock: FlowsLock,
}

impl Build {
    /// Loads the lowered scripts into a fresh `Vm`, running `game_start` appends
    /// so global initializers take effect. Refuses with the missing op named
    /// when any loaded op is outside `uw_sim::supported_ops()`.
    pub fn vm(&self) -> Result<Vm, BridgeError> {
        vm_from_lowered(&self.lowered)
    }

    /// The current build's `FlowSpec` list for `Vm::save_flows` / `Vm::load_flows`,
    /// read from the lowered flow metadata and the grown lock.
    pub fn specs(&self) -> Vec<FlowSpec> {
        flow_specs(&self.lowered, &self.lock)
    }
}

/// Compiles `sources` with the real core lowerer and grows `flows.lock` from
/// `previous` the way a build does.
pub fn compile(sources: &[(&str, &str)], previous: &FlowsLock) -> Build {
    let mut data = base_core_data().clone();
    data.flows_lock = previous.clone();
    let files = parse_sources(sources);
    let lowered = lower(&files, atlas(), &data)
        .unwrap_or_else(|errors| panic!("lowering failed: {errors:?}"));
    let mut lock = lowered.flows_lock.clone();
    let fingerprints: Vec<String> = lowered
        .flows
        .iter()
        .map(|flow| format!("{:016x}", flow.fingerprint))
        .collect();
    let current: Vec<(&str, &str, &str)> = lowered
        .flows
        .iter()
        .zip(&fingerprints)
        .map(|(flow, fp)| (flow.feature.as_str(), flow.name.as_str(), fp.as_str()))
        .collect();
    lock.grow(&current);
    Build { lowered, lock }
}

/// Compiles a fresh project (empty `flows.lock`).
pub fn compile_fresh(sources: &[(&str, &str)]) -> Build {
    compile(sources, &FlowsLock::new())
}

/// The `FlowSpec` list of a build for `Vm::save_flows` / `Vm::load_flows`.
pub fn flow_specs(lowered: &Lowered, lock: &FlowsLock) -> Vec<FlowSpec> {
    lowered
        .flows
        .iter()
        .filter_map(|meta| {
            let entry = lock.get(&meta.feature, &meta.name)?;
            if entry.retired {
                return None;
            }
            let module = lowered
                .modules
                .get(&meta.feature)
                .map(String::as_str)
                .unwrap_or(meta.feature.as_str());
            let prefix = format!("{module}_{}", meta.name);
            Some(FlowSpec::with_prefix(
                meta.feature.clone(),
                meta.name.clone(),
                meta.fid,
                entry.r#gen,
                entry.copies,
                prefix,
            ))
        })
        .collect()
}

/// Converts one compiler argument to the simulator argument.
pub fn to_sim_arg(arg: &uw_core::Arg) -> Arg {
    match arg {
        uw_core::Arg::Int(n) => Arg::Int(*n),
        uw_core::Arg::Local(s) => Arg::Local(s.clone()),
        uw_core::Arg::Global(s) => Arg::Global(s.clone()),
        uw_core::Arg::Reg(r) => Arg::Reg(*r),
        uw_core::Arg::Name(s) => Arg::Name(s.clone()),
        uw_core::Arg::ScriptIndex(s) => Arg::Name(s.clone()),
        uw_core::Arg::Text(s) => Arg::Text(s.clone()),
    }
}

/// Converts one compiler operation list to simulator operations.
pub fn to_sim_ops(ops: &[uw_core::Op]) -> Vec<Op> {
    ops.iter()
        .map(|op| Op {
            name: op.name.clone(),
            args: op.args.iter().map(to_sim_arg).collect(),
            neg: op.neg,
            this_or_next: op.this_or_next,
        })
        .collect()
}

fn unsupported_in(script: &str, ops: &[uw_core::Op]) -> Option<BridgeError> {
    let supported = uw_sim::supported_ops();
    ops.iter()
        .find(|op| !supported.contains(&op.name.as_str()))
        .map(|op| BridgeError::UnsupportedOp {
            script: script.to_owned(),
            op: op.name.clone(),
        })
}

fn check_supported(script: &str, ops: &[uw_core::Op]) -> Result<(), BridgeError> {
    match unsupported_in(script, ops) {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// Loads every script of a lowered build where the engine would keep it, a new
/// script under its bare name, a replaced Native script under its own name,
/// the two halves of a `native()` wrap as `__before_<name>`/`__after_<name>`,
/// and runs the `game_start` appends (global initializers). Before loading, every
/// operation is checked against `uw_sim::supported_ops()`; an unsupported one
/// fails with [`BridgeError::UnsupportedOp`] naming the script and operation.
pub fn vm_from_lowered(lowered: &Lowered) -> Result<Vm, BridgeError> {
    for (name, ops) in &lowered.scripts {
        check_supported(name, ops)?;
    }
    for (script_name, ops) in &lowered.script_appends {
        if script_name == "game_start" {
            check_supported("game_start", ops)?;
        } else {
            check_supported(&format!("__after_{script_name}"), ops)?;
        }
    }
    for (name, ops) in &lowered.script_prepends {
        check_supported(&format!("__before_{name}"), ops)?;
    }
    for (table, id, body) in &lowered.overrides {
        if table == "scripts" {
            check_supported(id, body.as_deref().unwrap_or(&[]))?;
        }
    }

    let mut vm = Vm::new();
    for (name, ops) in &lowered.scripts {
        vm.add_script(name.clone(), to_sim_ops(ops));
    }
    for (script_name, ops) in &lowered.script_appends {
        if script_name == "game_start" {
            let sim_ops = to_sim_ops(ops);
            vm.run_ops(&sim_ops).expect("game_start appends should run cleanly");
        }
    }
    for (table, id, body) in &lowered.overrides {
        if table == "scripts" {
            vm.add_script(id.clone(), to_sim_ops(body.as_deref().unwrap_or(&[])));
        }
    }
    for (name, ops) in &lowered.script_prepends {
        vm.add_script(format!("__before_{name}"), to_sim_ops(ops));
    }
    for (name, ops) in &lowered.script_appends {
        if name != "game_start" {
            vm.add_script(format!("__after_{name}"), to_sim_ops(ops));
        }
    }
    Ok(vm)
}

/// Compiles `sources` and returns both the build and its ready VM.
pub fn compile_fresh_vm(sources: &[(&str, &str)]) -> (Build, Vm) {
    let build = compile_fresh(sources);
    let vm = build.vm().expect("the lowered program runs in uw_sim");
    (build, vm)
}
