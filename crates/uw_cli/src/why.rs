//! `uw why "<error text>"` — the first-cut explainer (night Paket B3).
//!
//! Input contract (integrator decision): one pasted error message. The answer
//! is the kit trap notes whose names appear in the text as whole words, plus
//! the `docs/KNOWLEDGE.md` traps no kit table row ties to a name (below), plus
//! the trap of the operation when the text carries an engine `OPCODE <n>`
//! (the game-log form). Exit 0 when at least one trap explains the message,
//! 1 when nothing matches (the text is echoed either way).
//!
//! `uw why <folder>` (an existing directory) delegates to `uw check`, whose
//! diagnostics already carry these same trap notes; factoring check's three
//! project kinds down to a first-error-only form is the recorded follow-up.

use std::process::ExitCode;

/// One `docs/KNOWLEDGE.md` trap that no `kit-meta/anlam/tuzaklar/` row ties to a kit
/// name (so `anlam::trap_notes` cannot reach it), in the same field shape as
/// `anlam::Trap`: where it is written (`file`/`number`), the trap in one line
/// (`summary`), and what to do instead (`fix`). `trigger` is the kit name a pasted
/// message must contain as a whole word for the trap to explain it.
struct KnowledgeTrap {
    trigger: &'static str,
    file: &'static str,
    number: &'static str,
    summary: &'static str,
    fix: &'static str,
}

/// KNOWLEDGE traps not covered by the tuzak tables, each with its evidence line in
/// `docs/KNOWLEDGE.md` (the `number` below). Only traps whose trigger is a real kit
/// name a compiler/game error can carry are listed; the rest stay prose-only there.
const KNOWLEDGE_TRAPS: &[KnowledgeTrap] = &[
    KnowledgeTrap {
        trigger: "this_or_next",
        file: "KNOWLEDGE",
        number: "28",
        summary: "`this_or_next|A, B, C` means (A or B) and C: it ORs only with the next operation",
        fix: "do not put an always-true `store_*` between the flagged operation and the one it should OR with",
    },
    KnowledgeTrap {
        trigger: "str_equals",
        file: "KNOWLEDGE",
        number: "27",
        summary: "the 1.171 kit has no operation comparing two texts (`str_equals` does not exist)",
        fix: "compare a text only with `== \"\"` (`str_is_empty`)",
    },
    KnowledgeTrap {
        trigger: "ti_escape_pressed",
        file: "KNOWLEDGE",
        number: "64",
        summary: "in single-player a `ti_escape_pressed` trigger runs but does not stop the engine pause menu",
        fix: "do not rely on it to suppress the pause menu in single-player",
    },
    KnowledgeTrap {
        trigger: "ti_on_scene_prop_hit",
        file: "KNOWLEDGE",
        number: "65",
        summary: "`ti_on_scene_prop_hit` runs before damage is applied, so hit points still read the old value",
        fix: "read the damage from `trigger.param_2`",
    },
    KnowledgeTrap {
        trigger: "agent_set_no_dynamics",
        file: "KNOWLEDGE",
        number: "67",
        summary: "`agent_set_no_dynamics` 1 holds the agent in place (it walks but does not move) and 0 restores it; the kit header comment says the opposite",
        fix: "trust the played behaviour, not the header comment at `header_operations.py:835`",
    },
    KnowledgeTrap {
        trigger: "start_presentation",
        file: "KNOWLEDGE",
        number: "94",
        summary: "the engine shows one presentation at a time: a new `start_presentation` closes the open one",
        fix: "do not expect two presentations stacked; opening one replaces the other",
    },
    KnowledgeTrap {
        trigger: "background_mesh",
        file: "KNOWLEDGE",
        number: "96",
        summary: "in a 3D mission presentation the record `background_mesh` may leave an empty parchment screen after `presentation_set_duration, 0`; Native leaves it 0 there and draws with `create_mesh_overlay` in `ti_on_presentation_load`",
        fix: "in 3D missions draw the background as an overlay on presentation load instead of setting the record field",
    },
];

/// Notes for the KNOWLEDGE traps whose trigger appears in `text` as a whole word
/// (same tokenisation as `anlam::trap_notes`), in that function's line format.
fn knowledge_trap_notes(text: &str) -> Vec<String> {
    let words: std::collections::BTreeSet<&str> = text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
        .filter(|w| !w.is_empty())
        .collect();
    let mut out = Vec::new();
    for trap in KNOWLEDGE_TRAPS {
        if !words.contains(trap.trigger) {
            continue;
        }
        let line = format!(
            "kit trap ({} #{}) about `{}`: {} Fix: {}",
            trap.file, trap.number, trap.trigger, trap.summary, trap.fix
        );
        if !out.contains(&line) {
            out.push(line);
        }
    }
    out
}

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
    for note in knowledge_trap_notes(text) {
        if !out.contains(&note) {
            out.push(note);
        }
    }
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
    fn knowledge_trap_is_found_by_whole_word() {
        let notes = explain("error: `str_equals` is not allowed");
        assert!(notes.iter().any(|n| n.contains("kit trap (KNOWLEDGE #27) about `str_equals`")), "{notes:?}");
        assert!(notes.iter().any(|n| n.contains("str_is_empty")), "the fix is carried: {notes:?}");
        assert!(
            !explain("error: str_equals_x is not allowed").iter().any(|n| n.contains("KNOWLEDGE")),
            "whole words only, like the kit-table traps"
        );
    }

    #[test]
    fn every_knowledge_trap_triggers_on_its_kit_name() {
        // (pasted message, trigger, KNOWLEDGE line) — one per KNOWLEDGE_TRAPS row,
        // mirroring `whole_word_trap_is_found` for the tuzak-table traps.
        let cases = [
            ("this_or_next|A, B, C grouped wrongly", "this_or_next", "28"),
            ("unknown operation str_equals", "str_equals", "27"),
            ("ti_escape_pressed did not block the pause menu", "ti_escape_pressed", "64"),
            ("ti_on_scene_prop_hit damage not applied yet", "ti_on_scene_prop_hit", "65"),
            ("agent_set_no_dynamics 1 still walks", "agent_set_no_dynamics", "67"),
            ("start_presentation closed my screen", "start_presentation", "94"),
            ("background_mesh left an empty screen in the mission", "background_mesh", "96"),
        ];
        assert_eq!(cases.len(), KNOWLEDGE_TRAPS.len(), "table and cases stay in step");
        for (text, trigger, line) in cases {
            let notes = explain(text);
            assert!(
                notes.iter().any(|n| n.contains(&format!("kit trap (KNOWLEDGE #{line}) about `{trigger}`"))),
                "{text:?} should explain via KNOWLEDGE #{line}: {notes:?}"
            );
        }
    }

    #[test]
    fn opcode_mention_resolves_to_its_operation_trap() {
        let notes = explain("SCRIPT ERROR ON OPCODE 1747");
        assert_eq!(opcode_op("SCRIPT ERROR ON OPCODE 1747"), Some("agent_set_wielded_item"));
        assert!(notes.iter().any(|n| n.contains("about `agent_set_wielded_item`")), "{notes:?}");
    }
}
