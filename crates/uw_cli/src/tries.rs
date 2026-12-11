//! `uw tries "<error text>"` — what to try, in order, for a pasted error (ROADMAP L5, v1).
//!
//! Contract (what the integrator puts in USAGE):
//! - Text form: one pasted error message (argv joined with spaces, exactly like
//!   `uw why`). The message is echoed, then for each matching kit trap — a trap
//!   whose kit name appears in the text as a whole word, plus the trap of the
//!   operation when the text carries an engine `OPCODE <n>` mention — two lines
//!   are printed in trap-table order: the trap summary, then its fix route
//!   (`try: …`, from the trap's `fix` field) when the trap note has one.
//!   Exit 0 when at least one trap matches, 1 when none does (the no-match
//!   line is printed either way, like `uw why`).
//! - Folder form: a single argument that is an existing directory delegates
//!   verbatim to `uw check` (whose diagnostics already carry these trap notes);
//!   `tries` adds no second checker, same as `uw why <folder>`.
//! - No arguments: usage line on stderr, exit 1.
//! - Read-only: this command never writes any file. In particular it never
//!   appends to `docs/CHECKUP.md`; recording an outcome is the separate
//!   `uw tried <name> pass|fail "<note>"` command (ROADMAP L-K3, `tried.rs`),
//!   the only command that writes CHECKUP.
//!
//! The summary lines reuse the `uw why` wording so the two commands read as a
//! pair: `why` explains, `tries` lists the fix routes to attempt, in order.

use std::process::ExitCode;

/// The kit operation an `OPCODE <n>` mention in `text` stands for, if any.
/// (Same extraction as the private helper in `why.rs`; duplicated here because
/// that helper is not exported.)
fn opcode_op(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    let at = lower.find("opcode")?;
    let digits: String = lower[at + "opcode".len()..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
    let code: u64 = digits.parse().ok()?;
    crate::anlam::op_name(code)
}

/// The printed lines for one pasted message: per matching trap, its summary
/// line followed by its `try:` fix line when the trap note carries a fix.
/// Empty when no trap matches (the caller prints the no-match line).
pub fn fix_lines(text: &str) -> Vec<String> {
    // Whole-word kit names in the text, split exactly as `Anlam::trap_notes`
    // splits them; matched in sorted-name order, like that lookup.
    let words: std::collections::BTreeSet<&str> = text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
        .filter(|w| !w.is_empty())
        .collect();
    let mut names: Vec<&str> = words.into_iter().collect();
    if let Some(op) = opcode_op(text) {
        if !names.contains(&op) {
            names.push(op);
        }
    }
    let mut out: Vec<String> = Vec::new();
    for name in names {
        for trap in crate::anlam::get().traps_of(name) {
            let summary = format!("  kit trap ({} #{}) about `{name}`: {}", trap.file, trap.number, trap.summary);
            if out.contains(&summary) {
                continue;
            }
            out.push(summary);
            if let Some(fix) = &trap.fix {
                out.push(format!("  try: {fix}"));
            }
        }
    }
    out
}

pub fn cmd(args: &[String]) -> ExitCode {
    let Some(first) = args.first() else {
        eprintln!("usage: uw tries \"<error text>\"   (or: uw tries <folder> = uw check)");
        return ExitCode::FAILURE;
    };
    if args.len() == 1 && std::path::Path::new(first).is_dir() {
        return crate::check::cmd(args);
    }
    let text = args.join(" ");
    println!("{text}");
    let lines = fix_lines(&text);
    if lines.is_empty() {
        println!("  no kit trap matches this message; nothing to try.");
        return ExitCode::FAILURE;
    }
    for line in &lines {
        println!("{line}");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_relation_text_yields_summary_then_fix() {
        let lines = fix_lines("error: `set_relation` is not allowed");
        let joined = lines.join("\n");
        assert!(joined.contains("kit trap (tuzak-1 #2)"), "{joined}");
        assert!(joined.contains("yasak"), "trap summary is printed: {joined}");
        assert!(joined.contains("try: `set_relation` derleme hatası olsun"), "trap fix line: {joined}");
        let summary_at = joined.find("yasak").unwrap();
        let fix_at = joined.find("derleme hatası olsun").unwrap();
        assert!(summary_at < fix_at, "summary comes before its fix route: {joined}");
    }

    #[test]
    fn opcode_mention_resolves_to_its_operation_trap() {
        let joined = fix_lines("SCRIPT ERROR ON OPCODE 1747").join("\n");
        assert!(joined.contains("about `agent_set_wielded_item`"), "{joined}");
    }

    #[test]
    fn unmatched_text_yields_no_lines_and_exit_1() {
        assert!(fix_lines("error: x gt y").is_empty(), "short words do not match");
        assert_eq!(cmd(&["error: x gt y".to_owned()]), ExitCode::FAILURE);
        assert_eq!(
            cmd(&["error: `set_relation` is not allowed".to_owned()]),
            ExitCode::SUCCESS,
            "a matching trap is a successful listing"
        );
    }
}
