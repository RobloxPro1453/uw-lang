//! `uw why "<error text>"`: trap explanation for a pasted message.

use std::process::Command;

fn why(text: &str) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("why")
        .arg(text)
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("uw runs");
    let mut shown = String::from_utf8(out.stdout).expect("utf-8 stdout");
    shown.push_str(&String::from_utf8(out.stderr).expect("utf-8 stderr"));
    (out.status.success(), shown)
}

#[test]
fn pasted_error_gets_its_kit_trap() {
    let (ok, shown) = why("error: `set_relation` is not allowed");
    assert!(ok, "a matching trap is a successful explanation:\n{shown}");
    assert!(shown.contains("kit trap (tuzak-1 #2)"), "{shown}");
}

#[test]
fn opcode_error_gets_the_operations_trap() {
    let (ok, shown) = why("SCRIPT ERROR ON OPCODE 1747");
    assert!(ok, "{shown}");
    assert!(shown.contains("about `agent_set_wielded_item`"), "{shown}");
}

#[test]
fn unmatched_message_says_so_and_fails() {
    let (ok, shown) = why("error: x gt y");
    assert!(!ok, "{shown}");
    assert!(shown.contains("no kit trap matches"), "{shown}");
}
