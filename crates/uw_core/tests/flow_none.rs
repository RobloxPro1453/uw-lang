//! L02: `none.running` / `none.cancel()` on the literal `none` flow handle get flow-specific errors
//! with help (a `var h: flow` is the handle to read `h.running` / call `h.cancel()` on), instead of
//! misleading generic "unknown name/property" suggestions such as `agent.stop_running_away`.

mod common;
use common::{lower_err, lower_ok};

const FLOW: &str = "var n = 0\nfn f() {\n  wait 1 second\n  n = 1\n}\n";

#[test]
fn none_running_explains_that_none_names_no_run() {
    for body in [
        "fn g() {\n  let x = none.running\n  n = x\n}\n",
        "fn g() {\n  if none.running { n = 1 }\n}\n",
        "fn g() -> bool {\n  return none.running\n}\n",
    ] {
        let source = format!("{FLOW}{body}");
        let message = lower_err(&[("a", &source)]);
        for wanted in [
            "`none` is no flow handle",
            "names no run",
            "`none.running` has nothing to read",
            "help:",
            "`var h: flow`",
            "`h = start f()`",
            "`h.running`",
            "`f.count`",
            "did you mean",
        ] {
            assert!(message.contains(wanted), "missing {wanted:?} in: {message}");
        }
        assert!(!message.contains("unknown name"), "not the generic unknown-name error: {message}");
        assert!(!message.contains("stop_running_away"), "no misleading kit suggestion: {message}");
    }
}

#[test]
fn none_cancel_explains_that_none_names_no_run() {
    for body in [
        "fn g() {\n  none.cancel()\n}\n",
        "fn g() {\n  let x = none.cancel()\n  n = x\n}\n",
    ] {
        let source = format!("{FLOW}{body}");
        let message = lower_err(&[("a", &source)]);
        for wanted in [
            "`none` is no flow handle",
            "names no run",
            "`none.cancel()` has nothing to cancel",
            "help:",
            "`var h: flow`",
            "`h.cancel()`",
            "`f.cancel_all()`",
            "did you mean",
        ] {
            assert!(message.contains(wanted), "missing {wanted:?} in: {message}");
        }
        assert!(!message.contains("unknown property"), "not the generic unknown-property error: {message}");
        assert!(!message.contains("quest.cancel"), "no misleading kit suggestion: {message}");
    }
}

#[test]
fn real_flow_handles_and_none_comparisons_still_lower() {
    // A `var h: flow` starts as `none`; comparing with `none`, reading `h.running`, cancelling
    // through the handle, and the flow-level `f.count` / `f.cancel_all()` all still lower.
    let source = format!(
        "{FLOW}var h: flow\nfn g() {{\n  h = start f()\n  if h != none {{\n    if h.running {{\n      h.cancel()\n    }}\n  }}\n  if f.count > 0 {{\n    f.cancel_all()\n  }}\n}}\n"
    );
    lower_ok(&[("a", &source)]);
}
