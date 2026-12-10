//! `uw sim <scenario.json>` — headless gate over the `uw_sim` Vm (night Paket B2).
//!
//! Scenario JSON (the whole input contract):
//! ```json
//! {
//!   "globals": {"$g_x": 5},
//!   "scripts": {"demo": [["assign", ":x", 7], ["store_add", ":x", ":x", 5]]},
//!   "run":   [["assign", ":y", 1]],
//!   "calls": [{"script": "demo", "params": [1, 2]}]
//! }
//! ```
//! `run` (optional) executes first as a top-level block, then `calls` in order.
//! An op is `[name, arg...]`; an arg is a JSON number (`Int`) or a string read
//! as: `:x` local, `$x` global, `reg0..127` register, `@...` quick-string text,
//! anything else a symbolic name. Op names may carry the kit prefixes
//! `neg|` / `this_or_next|`.
//!
//! Output is NDJSON on stdout (the `build --json` discipline): `start`, one
//! `message` per `display_message`, a closing `state`, then `done`. The
//! `state` line carries the original keys (`globals`, `trigger_result`,
//! `steps`) unchanged, plus (additively, W7-15 K5) the Vm fields JSON
//! scenarios otherwise could not see, mirroring `uw_sim::Vm` shapes:
//! `log_messages` (`[{text, color}]`, the `display_log_message` channel),
//! `visitors` (`{"<entry>": {troop, dna}}`), `camera` (the seven
//! `mission_cam_*` fields, the animate target position as
//! `{x_um, y_um, z_um, rot_z_deg}`), `current_presentation` and
//! `presentation_duration`, `current_menu` (both `null` until set),
//! `relations` (`[{faction_1, faction_2, value}]`, ordered pairs as
//! recorded), `troop_factions` (`{"<troop>": faction}`) and `troop_items`
//! (`{"<troop>": [[item, modifier], ...]}`). A scenario that fails to parse
//! or a `SimError` becomes one `error` line and `done` with
//! `status:"error"`, exit code 1.

use std::process::ExitCode;

use serde_json::{json, Value};
use uw_sim::{Arg, Op, Vm};

fn emit(value: &Value) {
    println!("{}", value);
}

fn fail_done(message: impl std::fmt::Display) -> ExitCode {
    emit(&json!({"event": "error", "message": message.to_string()}));
    emit(&json!({"event": "done", "status": "error"}));
    ExitCode::FAILURE
}

/// One JSON arg → Vm arg. Strings: `:x` local, `$x` global, `regN` register,
/// `@...` text, otherwise a symbolic name.
fn parse_arg(v: &Value) -> Result<Arg, String> {
    match v {
        Value::Number(n) => n
            .as_i64()
            .map(Arg::Int)
            .ok_or_else(|| format!("argument {n} is not an integer")),
        Value::String(s) => {
            // uw_sim keeps the sigil inside the arg (`Arg::Local(":x")`,
            // `Arg::Global("$g")`); globals are keyed with the `$`.
            if s.starts_with(':') {
                Ok(Arg::Local(s.clone()))
            } else if s.starts_with('$') {
                Ok(Arg::Global(s.clone()))
            } else if let Some(digits) = s.strip_prefix("reg") {
                digits
                    .parse::<u8>()
                    .map(Arg::Reg)
                    .map_err(|_| format!("register '{s}' is not reg0..127"))
            } else if s.starts_with('@') {
                Ok(Arg::Text(s.clone()))
            } else {
                Ok(Arg::Name(s.clone()))
            }
        }
        other => Err(format!("argument {other} is neither a number nor a string")),
    }
}

fn parse_op(v: &Value) -> Result<Op, String> {
    let items = v.as_array().ok_or_else(|| format!("op {v} is not an array"))?;
    let name = items
        .first()
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("op {v} has no name"))?;
    let (neg, this_or_next, bare) = (name.starts_with("neg|"), name.contains("this_or_next|"), name);
    let bare = bare.strip_prefix("neg|").unwrap_or(bare);
    let bare = bare.strip_prefix("this_or_next|").unwrap_or(bare);
    let mut args = Vec::with_capacity(items.len().saturating_sub(1));
    for a in &items[1..] {
        args.push(parse_arg(a)?);
    }
    Ok(Op { name: bare.to_owned(), args, neg, this_or_next })
}

fn parse_ops(v: &Value, what: &str) -> Result<Vec<Op>, String> {
    let items = v.as_array().ok_or_else(|| format!("{what} is not an array"))?;
    items.iter().map(parse_op).collect()
}

/// The closing `state` line: the original keys unchanged plus the Vm
/// fields `uw sim` used to hide (W7-15 K5), in the shapes documented at
/// the top of this module. Integer-keyed maps become JSON objects with
/// decimal string keys; tuple values become arrays/objects as documented.
fn state_value(vm: &Vm) -> Value {
    let mut visitors = serde_json::Map::new();
    for (entry, (troop, dna)) in &vm.visitors {
        visitors.insert(entry.to_string(), json!({"troop": troop, "dna": dna}));
    }
    let mut troop_factions = serde_json::Map::new();
    for (troop, faction) in &vm.troop_factions {
        troop_factions.insert(troop.to_string(), json!(faction));
    }
    let mut troop_items = serde_json::Map::new();
    for (troop, items) in &vm.troop_items {
        let pairs: Vec<Value> = items.iter().map(|(item, modifier)| json!([item, modifier])).collect();
        troop_items.insert(troop.to_string(), Value::Array(pairs));
    }
    let cam = &vm.mission_cam_target_position;
    json!({
        "event": "state",
        "globals": vm.globals,
        "trigger_result": vm.trigger_result,
        "steps": vm.steps,
        "log_messages": vm
            .log_messages
            .iter()
            .map(|(text, color)| json!({"text": text, "color": color}))
            .collect::<Vec<Value>>(),
        "visitors": visitors,
        "camera": {
            "mode": vm.mission_cam_mode,
            "mode_duration": vm.mission_cam_mode_duration,
            "mode_value": vm.mission_cam_mode_value,
            "target_position": {
                "x_um": cam.x_um,
                "y_um": cam.y_um,
                "z_um": cam.z_um,
                "rot_z_deg": cam.rot_z_deg,
            },
            "target_register": vm.mission_cam_target_register,
            "animate_duration": vm.mission_cam_animate_duration,
            "animate_value": vm.mission_cam_animate_value,
        },
        "current_presentation": vm.current_presentation,
        "presentation_duration": vm.presentation_duration,
        "current_menu": vm.current_menu,
        "relations": vm
            .relations
            .iter()
            .map(|((faction_1, faction_2), value)| {
                json!({"faction_1": faction_1, "faction_2": faction_2, "value": value})
            })
            .collect::<Vec<Value>>(),
        "troop_factions": troop_factions,
        "troop_items": troop_items,
    })
}

/// Emits `message` events for every `display_message` queued since `seen`.
fn drain_messages(vm: &Vm, seen: &mut usize) {
    while *seen < vm.messages.len() {
        let (text, color) = &vm.messages[*seen];
        emit(&json!({"event": "message", "text": text, "color": color}));
        *seen += 1;
    }
}

pub fn cmd(args: &[String]) -> ExitCode {
    let Some(file) = args.first() else {
        eprintln!("usage: uw sim <scenario.json>");
        return ExitCode::FAILURE;
    };
    emit(&json!({"event": "start", "file": file}));
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) => return fail_done(format!("{file}: {e}")),
    };
    let scenario: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => return fail_done(format!("{file}: invalid JSON: {e}")),
    };
    run_scenario(&scenario)
}

fn run_scenario(scenario: &Value) -> ExitCode {
    let mut vm = Vm::new();
    let mut seen = 0usize;
    let result = (|| -> Result<(), String> {
        if let Some(globals) = scenario.get("globals") {
            let globals = globals.as_object().ok_or("globals is not an object")?;
            for (name, value) in globals {
                let n = value.as_i64().ok_or_else(|| format!("global {name} is not an integer"))?;
                vm.set_global(name, n);
            }
        }
        if let Some(scripts) = scenario.get("scripts") {
            let scripts = scripts.as_object().ok_or("scripts is not an object")?;
            for (name, ops) in scripts {
                vm.add_script(name, parse_ops(ops, &format!("script {name}"))?);
            }
        }
        if let Some(run) = scenario.get("run") {
            let ops = parse_ops(run, "run")?;
            vm.run_ops(&ops).map_err(|e| e.to_string())?;
            drain_messages(&vm, &mut seen);
        }
        if let Some(calls) = scenario.get("calls") {
            let calls = calls.as_array().ok_or("calls is not an array")?;
            for call in calls {
                let script = call
                    .get("script")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("call {call} has no script name"))?;
                let mut params = Vec::new();
                if let Some(p) = call.get("params") {
                    let p = p.as_array().ok_or("call params is not an array")?;
                    for v in p {
                        params.push(v.as_i64().ok_or_else(|| format!("param {v} is not an integer"))?);
                    }
                }
                vm.call(script, &params).map_err(|e| e.to_string())?;
                drain_messages(&vm, &mut seen);
            }
        }
        Ok(())
    })();
    if let Err(message) = result {
        drain_messages(&vm, &mut seen);
        return fail_done(message);
    }
    drain_messages(&vm, &mut seen);
    emit(&state_value(&vm));
    emit(&json!({"event": "done", "status": "ok", "steps": vm.steps}));
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_read_by_prefix() {
        assert_eq!(parse_arg(&json!(7)).unwrap(), Arg::Int(7));
        assert_eq!(parse_arg(&json!(":x")).unwrap(), Arg::Local(":x".into()));
        assert_eq!(parse_arg(&json!("$g_old")).unwrap(), Arg::Global("$g_old".into()));
        assert_eq!(parse_arg(&json!("reg3")).unwrap(), Arg::Reg(3));
        assert_eq!(parse_arg(&json!("@hi {reg0}")).unwrap(), Arg::Text("@hi {reg0}".into()));
        assert_eq!(parse_arg(&json!("trp_player")).unwrap(), Arg::Name("trp_player".into()));
        assert!(parse_arg(&json!("reg999")).is_err());
        assert!(parse_arg(&json!(true)).is_err());
    }

    #[test]
    fn state_value_keeps_old_keys_and_adds_vm_fields() {
        let mut vm = Vm::new();
        vm.set_global("$g_x", 18);
        vm.trigger_result = 1;
        vm.steps = 7;
        vm.log_messages.push(("alliance formed".into(), 255));
        vm.visitors.insert(11, (42, "dna-text".into()));
        vm.mission_cam_mode = 1;
        vm.mission_cam_mode_duration = 10;
        vm.mission_cam_mode_value = 2;
        vm.mission_cam_target_position = uw_sim::Pos { x_um: 100_000, y_um: 2_400_000, z_um: 350_000, rot_z_deg: 90 };
        vm.mission_cam_target_register = 37;
        vm.mission_cam_animate_duration = 3000;
        vm.mission_cam_animate_value = 1;
        vm.current_presentation = Some(9);
        vm.presentation_duration = 250;
        vm.current_menu = Some(3);
        vm.set_relation(1, 2, 40);
        vm.set_troop_faction(10, 1);
        vm.troop_items.insert(10, vec![(20, 5), (21, 0)]);

        let state = state_value(&vm);
        // Pre-existing keys: same names, same shapes (additive-only change).
        assert_eq!(state["event"], "state");
        assert_eq!(state["globals"], json!({"$g_x": 18}));
        assert_eq!(state["trigger_result"], 1);
        assert_eq!(state["steps"], 7);
        // New keys, mirroring the Vm fields.
        assert_eq!(state["log_messages"], json!([{"text": "alliance formed", "color": 255}]));
        assert_eq!(state["visitors"], json!({"11": {"troop": 42, "dna": "dna-text"}}));
        assert_eq!(
            state["camera"],
            json!({
                "mode": 1,
                "mode_duration": 10,
                "mode_value": 2,
                "target_position": {"x_um": 100_000, "y_um": 2_400_000, "z_um": 350_000, "rot_z_deg": 90},
                "target_register": 37,
                "animate_duration": 3000,
                "animate_value": 1,
            })
        );
        assert_eq!(state["current_presentation"], 9);
        assert_eq!(state["presentation_duration"], 250);
        assert_eq!(state["current_menu"], 3);
        assert_eq!(state["relations"], json!([{"faction_1": 1, "faction_2": 2, "value": 40}]));
        assert_eq!(state["troop_factions"], json!({"10": 1}));
        assert_eq!(state["troop_items"], json!({"10": [[20, 5], [21, 0]]}));
    }

    #[test]
    fn state_value_reports_empty_vm_fields_instead_of_dropping_keys() {
        let state = state_value(&Vm::new());
        assert_eq!(state["globals"], json!({}));
        assert_eq!(state["trigger_result"], 0);
        assert_eq!(state["steps"], 0);
        assert_eq!(state["log_messages"], json!([]));
        assert_eq!(state["visitors"], json!({}));
        assert_eq!(state["camera"]["mode"], 0);
        assert_eq!(state["camera"]["target_register"], 0);
        assert_eq!(state["camera"]["target_position"], json!({"x_um": 0, "y_um": 0, "z_um": 0, "rot_z_deg": 0}));
        assert!(state["current_presentation"].is_null(), "unset presentation is null: {state}");
        assert_eq!(state["presentation_duration"], 0);
        assert!(state["current_menu"].is_null(), "unset menu is null: {state}");
        assert_eq!(state["relations"], json!([]));
        assert_eq!(state["troop_factions"], json!({}));
        assert_eq!(state["troop_items"], json!({}));
    }

    #[test]
    fn prefixed_op_names_unpack() {
        let op = parse_op(&json!(["neg|eq", "reg0", 0])).unwrap();
        assert_eq!((op.name.as_str(), op.neg, op.this_or_next), ("eq", true, false));
        let op = parse_op(&json!(["this_or_next|eq", "reg0", 0])).unwrap();
        assert_eq!((op.name.as_str(), op.neg, op.this_or_next), ("eq", false, true));
    }
}
