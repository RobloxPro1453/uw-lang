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
//! `message` per `display_message`, a closing `state` (globals, trigger
//! result, step count), then `done`. A scenario that fails to parse or a
//! `SimError` becomes one `error` line and `done` with `status:"error"`,
//! exit code 1.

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
    emit(&json!({
        "event": "state",
        "globals": vm.globals,
        "trigger_result": vm.trigger_result,
        "steps": vm.steps,
    }));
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
    fn prefixed_op_names_unpack() {
        let op = parse_op(&json!(["neg|eq", "reg0", 0])).unwrap();
        assert_eq!((op.name.as_str(), op.neg, op.this_or_next), ("eq", true, false));
        let op = parse_op(&json!(["this_or_next|eq", "reg0", 0])).unwrap();
        assert_eq!((op.name.as_str(), op.neg, op.this_or_next), ("eq", false, true));
    }
}
