//! `uw why "<error text>"` — the first-cut explainer (night Paket B3).
//!
//! Input contract (integrator decision): one pasted error message. The answer
//! is the kit trap notes whose names appear in the text as whole words, plus
//! the trap of the operation when the text carries an engine `OPCODE <n>`
//! (the game-log form). Exit 0 when at least one trap explains the message,
//! 1 when nothing matches (the text is echoed either way).
//!
//! `uw why <folder>` (an existing directory) delegates to `uw check`, whose
//! diagnostics already carry these same trap notes; factoring check's three
//! project kinds down to a first-error-only form is the recorded follow-up.

use std::process::ExitCode;

/// The kit operation an `OPCODE <n>` mention in `text` stands for, if any.
fn opcode_op(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    let at = lower.find("opcode")?;
    let digits: String = lower[at + "opcode".len()..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
    let code: u64 = digits.parse().ok()?;
    crate::anlam::op_name(code)
}

/// Trap-note lines for one pasted message (whole-word kit names + opcode op).
pub fn explain(text: &str) -> Vec<String> {
    let mut out = crate::anlam::get().trap_notes(text);
    if let Some(op) = opcode_op(text) {
        for note in crate::anlam::get().trap_notes(op) {
            if !out.contains(&note) {
                out.push(note);
            }
        }
    }
    out
}

pub fn cmd(args: &[String]) -> ExitCode {
    let Some(first) = args.first() else {
        eprintln!("usage: uw why \"<error text>\"   (or: uw why <folder> = uw check)");
        return ExitCode::FAILURE;
    };
    if args.len() == 1 && std::path::Path::new(first).is_dir() {
        return crate::check::cmd(args);
    }
    let text = args.join(" ");
    println!("{text}");
    let notes = explain(&text);
    if notes.is_empty() {
        println!("  no kit trap matches this message; try `uw explain <name>` for a name in it.");
        return ExitCode::FAILURE;
    }
    for note in &notes {
        println!("  = note: {note}");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_word_trap_is_found() {
        let notes = explain("error: `set_relation` is not allowed");
        assert!(notes.iter().any(|n| n.contains("kit trap (tuzak-1 #2)")), "{notes:?}");
        assert!(explain("error: x gt y").is_empty(), "short words do not match");
    }

    #[test]
    fn opcode_mention_resolves_to_its_operation_trap() {
        let notes = explain("SCRIPT ERROR ON OPCODE 1747");
        assert_eq!(opcode_op("SCRIPT ERROR ON OPCODE 1747"), Some("agent_set_wielded_item"));
        assert!(notes.iter().any(|n| n.contains("about `agent_set_wielded_item`")), "{notes:?}");
    }
}
