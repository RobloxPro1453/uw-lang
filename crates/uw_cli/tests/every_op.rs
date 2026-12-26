//! Nothing the engine can do is out of the language's reach: every operation has a word, and the word is that operation.

use uw_atlas::Atlas;
use uw_core::native::words::{Part, Role, Word, Words, LINES};
use uw_core::native::{read::read, Native};

/// What a value may be handed as.
const HANDED: [&str; 3] = ["n", "pos6", "\"a text\""];

/// `word` as a line of code, its values handed as `with` says, one digit for each.
fn line(word: &Word, mut with: usize) -> String {
    let mut value = || {
        let one = HANDED[with % HANDED.len()];
        with /= HANDED.len();
        one
    };
    let object = match (word.has_object(), word.subject.as_str()) {
        (true, "pos") => "pos5".to_owned(),
        (true, subject) => format!("{subject}(n)"),
        (false, subject) => subject.to_owned(),
    };
    let given: Vec<&str> = word.given().map(|_| value()).collect();
    let given = if given.is_empty() { String::new() } else { format!("({})", given.join(", ")) };
    // a numbered place of a thing stands in brackets
    if word.word == "slot" && word.has_object() {
        return if word.parts.contains(&Part::Dest) { format!("m = {object}[n]") } else { format!("{object}[n] = m") };
    }
    let said = format!("{object}.{}{given}", word.word);
    match word.role {
        Role::Get if word.parts.contains(&Part::Dest) => format!("m = {said}"),
        Role::Set => format!("{said} = {}", value()),
        Role::Test => format!("if {said} {{\n  m = 1\n}}"),
        _ if given.is_empty() => format!("{said}()"),
        _ => said,
    }
}

/// Does one of its words read back as the operation?
fn is_reached(native: &Native, words: &[&Word], code: u64, last: &mut String) -> bool {
    words.iter().any(|word| {
        let values = word.given().count() + usize::from(word.role == Role::Set);
        (0..HANDED.len().pow(values.min(5) as u32)).any(|with| {
            let line = line(word, with);
            // a position is read into a position
            let text = |line: &str| format!("n = 5\nm = 5\n{line}\n");
            match read(native, &text(&line), None).or_else(|error| read(native, &text(&line.replacen("m = ", "pos7 = ", 1)), None).map_err(|_| error)) {
                Ok(ops) => ops.iter().any(|op| op.code & 0xFFFF == code) || { *last = format!("{line}: another operation"); false },
                Err(error) => { *last = format!("{line}: {error:?}"); false }
            }
        })
    })
}

#[test]
fn every_operation_has_a_word() {
    let Some(path) = std::env::var_os("UW_ATLAS") else {
        eprintln!("UW_ATLAS is not set: nothing to look at");
        return;
    };
    let atlas = Atlas::from_path(std::path::Path::new(&path)).expect("the atlas");
    let native = Native::new(&atlas).expect("the operations of a block");
    let words = Words::new(&atlas);
    let mut without = Vec::new();
    for op in &atlas.ops {
        if LINES.iter().any(|(own, _)| *own == op.name) {
            continue;
        }
        let its: Vec<&Word> = words.all().filter(|word| word.op == op.name).collect();
        let mut last = "no word at all".to_owned();
        if !is_reached(&native, &its, op.code, &mut last) {
            without.push(format!("  {}  {last}", op.name));
        }
    }
    assert!(without.is_empty(), "{} of {} operations have no word that is them:\n{}", without.len(), atlas.ops.len(), without.join("\n"));
}

/// The operations the lines are made of are told as lines, and `uw words` finds a word by the kit's name.
#[test]
fn the_kits_name_finds_the_word() {
    let Some(_) = std::env::var_os("UW_ATLAS") else { return };
    let folder = std::env::temp_dir();
    for (op, said) in [("party_set_ai_behavior", "party.aiBehavior"), ("try_for_agents", "for one in agents do"), ("store_sin", "math.sin("), ("party_set_slot", "party[slotNo]"), ("neg", "if not ")] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_uw")).args(["words", op]).current_dir(&folder).output().expect("uw");
        let out = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(out.contains(said), "{op}: {out}");
    }
}
