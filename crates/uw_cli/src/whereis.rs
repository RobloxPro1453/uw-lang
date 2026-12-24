//! `uw explain` inside a mod: where a thing is written there, how it begins, and which lines use it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Lines of the thing itself that are shown.
const HEAD: usize = 14;
/// Lines that use it, in the short form.
const USES: usize = 8;

/// A line of the mod.
struct Place {
    file: String,
    line: usize,
    text: String,
}

/// The mod `dir` is in, if it is written in UW.
fn root(dir: &Path) -> Option<&Path> {
    dir.ancestors().find(|folder| folder.join("uw.toml").is_file()).filter(|folder| uw_decomp::project::source::is_pascal(folder))
}

fn files(folder: &Path, into: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
        if path.is_dir() {
            if name != "target" && !name.starts_with('.') {
                files(&path, into);
            }
        } else if name.ends_with(".uw") && name != "names.uw" {
            into.push(path);
        }
    }
}

/// The line without what it only says: no note, and of a text only its `{…}`.
fn code(line: &str) -> String {
    let (mut out, mut quoted, mut held) = (String::new(), false, false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => (quoted, held) = (!quoted, false),
            '{' if quoted => held = true,
            '}' if quoted => held = false,
            '/' if !quoted && chars.peek() == Some(&'/') => break,
            _ if !quoted || held => {
                out.push(c);
                continue;
            }
            _ => {}
        }
        out.push(' ');
    }
    out
}

fn has_word(line: &str, word: &str) -> bool {
    code(line).split(|c: char| !c.is_alphanumeric() && c != '_').any(|part| part.eq_ignore_ascii_case(word))
}

/// `troop SwadianFootman;`, `function StartQuest(…)`, `menu Camp like Town;`: a line at the edge whose second word it is.
fn begins(line: &str, word: &str) -> bool {
    let mut words = line.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|part| !part.is_empty());
    line.starts_with(|c: char| c.is_ascii_alphabetic())
        && !["extend ", "override ", "remove "].iter().any(|word| line.starts_with(word))
        && !line.contains(":=")
        && words.next().is_some_and(|kind| !kind.eq_ignore_ascii_case(word))
        && words.next().is_some_and(|name| name.eq_ignore_ascii_case(word))
}

fn shown(place: &Place) -> String {
    let text: String = place.text.trim().chars().take(100).collect();
    format!("  {}:{}  {text}\n", place.file, place.line)
}

/// What the mod around `dir` has of `query`: the thing as written there, and its uses. `None` outside a mod, or
/// when no line has the word.
pub fn said(dir: &Path, query: &str, all: bool) -> Option<Found> {
    let query = query.trim().trim_end_matches("()");
    let word = query.rsplit('.').next()?;
    if word.is_empty() || !word.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let root = root(dir)?;
    let mut paths = Vec::new();
    files(root, &mut paths);
    let (mut written, mut uses) = (String::new(), Vec::new());
    for path in paths {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let file = path.strip_prefix(root).unwrap_or(&path).display().to_string().replace('\\', "/");
        let lines: Vec<&str> = text.lines().collect();
        for (n, line) in lines.iter().enumerate().filter(|(_, line)| has_word(line, word)) {
            if !begins(line, word) {
                uses.push(Place { file: file.clone(), line: n + 1, text: (*line).to_owned() });
                continue;
            }
            let _ = writeln!(written, "{file}:{}", n + 1);
            let note = lines[..n].iter().rev().take_while(|line| line.starts_with("//")).count();
            // its end stands at the edge, as its beginning does
            let end = lines[n..].iter().position(|line| *line == "end;").map_or(n + 1, |end| n + end + 1);
            let most = if all { usize::MAX } else { HEAD };
            for line in lines[n - note..end].iter().take(most) {
                let _ = writeln!(written, "  {line}");
            }
            if end - (n - note) > most {
                let _ = writeln!(written, "  … {} more lines", end - (n - note) - most);
            }
        }
    }
    if written.is_empty() && uses.is_empty() {
        return None;
    }
    let mut used = String::new();
    if !uses.is_empty() {
        let _ = writeln!(used, "used in {} line{} of your mod:", uses.len(), if uses.len() == 1 { "" } else { "s" });
        let most = if all { usize::MAX } else { USES };
        used.extend(uses.iter().take(most).map(shown));
        if uses.len() > most {
            let _ = writeln!(used, "  … {} more: --all", uses.len() - most);
        }
    }
    Some(Found { written, used })
}

/// Where the mod makes a `kind` called `name`, outside the folder `but`.
pub fn made(root: &Path, kind: &str, name: &str, but: &Path) -> Option<String> {
    let mut paths = Vec::new();
    files(root, &mut paths);
    paths.into_iter().filter(|path| !path.starts_with(but)).find_map(|path| {
        let text = std::fs::read_to_string(&path).ok()?;
        let line = text.lines().position(|line| line.starts_with(kind) && begins(line, name))?;
        Some(format!("{}:{}", path.strip_prefix(root).unwrap_or(&path).display(), line + 1).replace('\\', "/"))
    })
}

/// What a mod has of a name.
pub struct Found {
    /// The thing itself, empty when the mod does not write it.
    pub written: String,
    pub used: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_in_a_note_or_a_text_is_no_use_of_it() {
        assert!(has_word("  x := Praven;", "praven"));
        assert!(has_word("  message('in {Praven.name}');", "Praven"));
        assert!(!has_word("  message('in Praven');", "Praven"));
        assert!(!has_word("  x := 1; // Praven", "Praven"));
        assert!(!has_word("  x := NewPraven;", "Praven"));
    }

    #[test]
    fn only_the_line_that_makes_a_thing_begins_it() {
        assert!(begins("troop SwadianFootman;", "SwadianFootman"));
        assert!(begins("function StartQuest(questNo, giverTroop);", "startquest"));
        assert!(!begins("troop RedGuard like SwadianFootman;", "SwadianFootman"));
        assert!(!begins("extend menu Town;", "Town"));
        assert!(!begins("  upgrade_1 := SwadianFootman;", "SwadianFootman"));
    }

    #[test]
    fn a_mod_tells_where_a_thing_is_and_who_uses_it() {
        let dir = std::env::temp_dir().join(format!("uw-whereis-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("troops")).unwrap();
        std::fs::write(dir.join("uw.toml"), "native_text = 4\n").unwrap();
        std::fs::write(dir.join("troops/guard.uw"), "// Stands at the mill\ntroop MillGuard;\nbegin\n  level := 3;\nend;\n\ntroop Other;\nbegin\nend;\n").unwrap();
        std::fs::write(dir.join("mill.uw"), "extend procedure GameStart;\nbegin\n  Player.addMembers(MillGuard, 2);\nend;\n").unwrap();
        let found = said(&dir.join("troops"), "millGuard", false).unwrap();
        let nothing = said(&dir, "Nobody", false).is_none();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found.written, "troops/guard.uw:2\n  // Stands at the mill\n  troop MillGuard;\n  begin\n    level := 3;\n  end;\n");
        assert_eq!(found.used, "used in 1 line of your mod:\n  mill.uw:3  Player.addMembers(MillGuard, 2);\n");
        assert!(nothing);
    }
}
