//! The kit's meaning and trap notes (`kit-meta/anlam/`), read once and looked up by name.
//!
//! The files are embedded into `uw.exe` (like `embedded_meta`), so a standalone release knows them
//! too. Each file is parsed on its own: a file that does not parse, or an entry without the expected
//! field, is skipped quietly; nothing here can stop `uw` from working.
//!
//! - `islemler/` (operations, field `kisa`), `kancalar/` (hooks, `ne_zaman`), `slotlar/` (`anlam`),
//!   `globaller/` (`anlam`), `betikler/` (scripts, `amac`); an optional `not` is kept as a note.
//! - `tuzaklar/*.md`: one table row per trap; a trap belongs to every kit name written in backticks in
//!   its first two text columns.

use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Meaning files: (kind shown to the modder, field holding the meaning, file text).
const MEANINGS: &[(&str, &str, &str)] = &[
    ("operation", "kisa", include_str!("../../../kit-meta/anlam/islemler/ops-01.json")),
    ("operation", "kisa", include_str!("../../../kit-meta/anlam/islemler/ops-02.json")),
    ("operation", "kisa", include_str!("../../../kit-meta/anlam/islemler/ops-03.json")),
    ("operation", "kisa", include_str!("../../../kit-meta/anlam/islemler/ops-04.json")),
    ("operation", "kisa", include_str!("../../../kit-meta/anlam/islemler/ops-05.json")),
    ("operation", "kisa", include_str!("../../../kit-meta/anlam/islemler/ops-06.json")),
    ("hook", "ne_zaman", include_str!("../../../kit-meta/anlam/kancalar/ti.json")),
    ("hook", "ne_zaman", include_str!("../../../kit-meta/anlam/kancalar/game.json")),
    ("slot", "anlam", include_str!("../../../kit-meta/anlam/slotlar/slots-01.json")),
    ("slot", "anlam", include_str!("../../../kit-meta/anlam/slotlar/slots-02.json")),
    ("slot", "anlam", include_str!("../../../kit-meta/anlam/slotlar/slots-03.json")),
    ("slot", "anlam", include_str!("../../../kit-meta/anlam/slotlar/slots-04.json")),
    ("global", "anlam", include_str!("../../../kit-meta/anlam/globaller/globals-01.json")),
    ("global", "anlam", include_str!("../../../kit-meta/anlam/globaller/globals-02.json")),
    ("global", "anlam", include_str!("../../../kit-meta/anlam/globaller/globals-03.json")),
    ("global", "anlam", include_str!("../../../kit-meta/anlam/globaller/globals-04.json")),
    ("script", "amac", include_str!("../../../kit-meta/anlam/betikler/scripts-01.json")),
    ("script", "amac", include_str!("../../../kit-meta/anlam/betikler/scripts-02.json")),
    ("script", "amac", include_str!("../../../kit-meta/anlam/betikler/scripts-03.json")),
    ("script", "amac", include_str!("../../../kit-meta/anlam/betikler/scripts-04.json")),
    ("script", "amac", include_str!("../../../kit-meta/anlam/betikler/scripts-05.json")),
];

/// Trap tables: (file name shown to the modder, file text).
const TRAPS: &[(&str, &str)] = &[
    ("tuzak-1", include_str!("../../../kit-meta/anlam/tuzaklar/tuzak-1.md")),
    ("tuzak-2", include_str!("../../../kit-meta/anlam/tuzaklar/tuzak-2.md")),
];

/// What the kit says one name means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meaning {
    pub kind: &'static str,
    pub text: String,
    pub note: Option<String>,
}

/// One trap row: where it is written, the trap in one line, and what UW should do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trap {
    pub file: String,
    pub number: String,
    pub summary: String,
    pub fix: Option<String>,
}

/// Every meaning and trap, keyed by the name as the kit writes it.
#[derive(Debug, Default)]
pub struct Anlam {
    meanings: BTreeMap<String, Vec<Meaning>>,
    traps: BTreeMap<String, Vec<Trap>>,
    /// Trap rows read, and how many of them are tied to at least one kit name.
    rows: (usize, usize),
}

/// The embedded files, parsed once.
pub fn get() -> &'static Anlam {
    static ANLAM: OnceLock<Anlam> = OnceLock::new();
    ANLAM.get_or_init(|| Anlam::parse(MEANINGS.iter().copied(), TRAPS.iter().copied()))
}

impl Anlam {
    /// Builds the index from file texts; a file or entry in the wrong form is skipped.
    pub fn parse<'a>(
        meanings: impl IntoIterator<Item = (&'static str, &'a str, &'a str)>,
        traps: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Self {
        let mut out = Anlam::default();
        for (kind, field, text) in meanings {
            let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(text) else {
                continue;
            };
            for (name, entry) in map {
                let Some(text) = entry.get(field).and_then(|v| v.as_str()).map(clean).filter(|t| !t.is_empty())
                else {
                    continue;
                };
                let note = entry.get("not").and_then(|v| v.as_str()).map(clean).filter(|t| !t.is_empty());
                out.meanings.entry(name).or_default().push(Meaning { kind, text, note });
            }
        }
        for (file, text) in traps {
            for line in text.lines() {
                let Some(trap) = trap_row(file, line) else { continue };
                let (summary_cell, native_cell) = trap.1;
                let mut names: Vec<String> = Vec::new();
                for word in backticked(summary_cell).chain(backticked(native_cell)) {
                    match word.strip_suffix('*') {
                        // `script_game_event_*`: every kit name the meaning files know under that prefix.
                        Some(prefix) => names.extend(out.names_with_prefix(prefix)),
                        None if out.is_kit_name(&word) => names.push(word),
                        None => {}
                    }
                }
                // Outside backticks only a whole operation or hook name counts (`set_relation`), never a
                // plain word of the sentence.
                names.extend(plain_words(summary_cell).filter(|w| out.is_op_or_hook(w)).map(str::to_owned));
                names.sort();
                names.dedup();
                out.rows.0 += 1;
                out.rows.1 += usize::from(!names.is_empty());
                for name in names {
                    out.traps.entry(name).or_default().push(trap.0.clone());
                }
            }
        }
        out
    }

    /// True when the trap tables can point at `name`: a name the meaning files know, or one in a
    /// form only kit names take (`script_…`, `ti_…`, `mnu_…`, `p_…`, `$…`). Keeps words like
    /// `mt` (a file abbreviation) out of the index, and short operations without `_` (`gt`, `eq`,
    /// `div`) too: as whole words they would tie a trap to almost every message.
    fn is_kit_name(&self, name: &str) -> bool {
        if !name.contains('_') {
            return false;
        }
        !self.meanings_of(name).is_empty()
            || ["script_", "ti_", "mnu_", "p_", "$"].iter().any(|p| name.starts_with(p) && name.len() > p.len())
    }

    /// True for a name the meaning files know as an operation or a hook and that has an `_` (so no
    /// short word such as `div` or `gt` is taken from plain text).
    fn is_op_or_hook(&self, name: &str) -> bool {
        name.contains('_') && self.meanings_of(name).iter().any(|m| m.kind == "operation" || m.kind == "hook")
    }

    /// Kit names known to the meaning files that start with `prefix` (a trap's `script_game_event_*`).
    /// A prefix shorter than 6 letters or without `_` gives nothing.
    fn names_with_prefix(&self, prefix: &str) -> Vec<String> {
        if prefix.len() < 6 || !prefix.contains('_') {
            return Vec::new();
        }
        let mut out = Vec::new();
        for spelled in Self::spellings(prefix) {
            for key in self.meanings.keys().filter(|k| k.starts_with(spelled.as_str())) {
                // Scripts are keyed bare: give them back in the form the trap wrote.
                let name = if prefix.starts_with("script_") && !key.starts_with("script_") {
                    format!("script_{key}")
                } else {
                    key.clone()
                };
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    /// The names `name` may be written under in the files: itself, without `script_` (scripts and
    /// `game_*` hooks are keyed bare), and as a global when written without `$`.
    fn spellings(name: &str) -> Vec<String> {
        let name = name.trim();
        let mut out = vec![name.to_owned()];
        if let Some(bare) = name.strip_prefix("script_") {
            out.push(bare.to_owned());
        }
        if let Some(bare) = name.strip_prefix('$') {
            out.push(bare.to_owned());
        } else {
            out.push(format!("${name}"));
        }
        out
    }

    /// What the kit says `name` means (empty when it says nothing).
    pub fn meanings_of(&self, name: &str) -> Vec<&Meaning> {
        let mut out: Vec<&Meaning> = Vec::new();
        for key in Self::spellings(name) {
            for meaning in self.meanings.get(&key).into_iter().flatten() {
                if !out.contains(&meaning) {
                    out.push(meaning);
                }
            }
        }
        out
    }

    /// The traps written about `name` (empty when none).
    pub fn traps_of(&self, name: &str) -> Vec<&Trap> {
        let mut out: Vec<&Trap> = Vec::new();
        for key in Self::spellings(name) {
            for trap in self.traps.get(&key).into_iter().flatten() {
                if !out.contains(&trap) {
                    out.push(trap);
                }
            }
        }
        out
    }

    /// (trap rows read, rows tied to at least one kit name).
    #[cfg(test)]
    pub fn trap_rows(&self) -> (usize, usize) {
        self.rows
    }

    /// The names the trap tables point at.
    #[cfg(test)]
    pub fn trap_names(&self) -> impl Iterator<Item = &str> {
        self.traps.keys().map(String::as_str)
    }

    /// The `uw explain` part for `names` (the query and the id it resolved to): meaning lines, then
    /// trap lines. Empty when the kit says nothing about any of them.
    pub fn section(&self, names: &[&str], all: bool) -> String {
        let mut meanings: Vec<&Meaning> = Vec::new();
        let mut traps: Vec<&Trap> = Vec::new();
        for name in names.iter().filter(|n| !n.trim().is_empty()) {
            for m in self.meanings_of(name) {
                if !meanings.contains(&m) {
                    meanings.push(m);
                }
            }
            for t in self.traps_of(name) {
                if !traps.contains(&t) {
                    traps.push(t);
                }
            }
        }
        let mut out = String::new();
        for m in &meanings {
            out.push_str(&format!("  kit:      ({}) {}\n", m.kind, m.text));
            if all {
                if let Some(note) = &m.note {
                    out.push_str(&format!("  kit note: {note}\n"));
                }
            }
        }
        for t in &traps {
            out.push_str(&format!("  trap:     {} #{}: {}\n", t.file, t.number, t.summary));
            if all {
                if let Some(fix) = &t.fix {
                    out.push_str(&format!("  trap fix: {fix}\n"));
                }
            }
        }
        out
    }

    /// `note:` lines for a compiler message: one per trap whose kit name appears in `text` as a
    /// whole word. Empty when none does.
    pub fn trap_notes(&self, text: &str) -> Vec<String> {
        let words: std::collections::BTreeSet<&str> = text
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
            .filter(|w| !w.is_empty())
            .collect();
        let mut out = Vec::new();
        for (name, traps) in &self.traps {
            if !words.contains(name.as_str()) {
                continue;
            }
            for t in traps {
                let line = format!("kit trap ({} #{}) about `{name}`: {}", t.file, t.number, t.summary);
                if !out.contains(&line) {
                    out.push(line);
                }
            }
        }
        out
    }
}

/// A rendered diagnostic with the kit's trap notes added below it (unchanged when none applies). A note
/// already in the text is not added again.
pub fn with_trap_notes(rendered: String) -> String {
    TrapNotes::default().attach(rendered)
}

/// The trap notes of one command run: every message UW prints goes through [`TrapNotes::attach`], and
/// a trap noted under an earlier message is not repeated under the next one.
#[derive(Debug, Default)]
pub struct TrapNotes {
    shown: std::collections::BTreeSet<String>,
}

impl TrapNotes {
    /// `rendered` with a `= note:` line for each kit trap whose name it contains (and `extra` names, such
    /// as the operation an engine opcode stands for), skipping notes shown before in this run.
    pub fn attach_with(&mut self, rendered: String, extra: &[&str]) -> String {
        let text = if extra.is_empty() { rendered.clone() } else { format!("{rendered} {}", extra.join(" ")) };
        let mut out = rendered;
        for note in get().trap_notes(&text) {
            if out.contains(&note) || !self.shown.insert(note.clone()) {
                continue;
            }
            out.push_str(&format!("\n  = note: {note}"));
        }
        out
    }

    /// [`TrapNotes::attach_with`] without extra names.
    pub fn attach(&mut self, rendered: String) -> String {
        self.attach_with(rendered, &[])
    }
}

/// The messages UW prints for one command, each with the run's trap notes ([`TrapNotes`]).
pub fn noted(rendered: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut notes = TrapNotes::default();
    rendered.into_iter().map(|r| notes.attach(r)).collect()
}

/// Prints [`noted`] messages to stderr, each followed by a blank line (`uw build`, `uw check`).
pub fn eprint_noted(rendered: impl IntoIterator<Item = String>) {
    for message in noted(rendered) {
        eprintln!("{message}\n");
    }
}

/// The kit operation an engine opcode stands for (`SCRIPT ERROR ON OPCODE 1652` is
/// `party_stack_get_troop_id`), read from the kit vocabulary `kit-meta/easy/ops.json`. The flag bits
/// above the operation number (`neg|`, `this_or_next|`) are ignored when the exact number is not known.
pub fn op_name(opcode: u64) -> Option<&'static str> {
    static OPS: OnceLock<BTreeMap<u64, String>> = OnceLock::new();
    let ops = OPS.get_or_init(|| {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(include_str!("../../../kit-meta/easy/ops.json")) else {
            return BTreeMap::new();
        };
        let mut map = BTreeMap::new();
        for op in value.get("ops").and_then(|v| v.as_array()).into_iter().flatten() {
            if let (Some(code), Some(native)) =
                (op.get("code").and_then(|v| v.as_u64()), op.get("native").and_then(|v| v.as_str()))
            {
                map.entry(code).or_insert_with(|| native.to_owned());
            }
        }
        map
    });
    ops.get(&opcode).or_else(|| ops.get(&(opcode & 0x0FFF_FFFF))).map(String::as_str)
}

/// One trap table row (`| 2 | summary | native | proof | fix | try |`): the trap and its two text
/// cells. Header, separator and prose lines give `None`.
fn trap_row<'a>(file: &str, line: &'a str) -> Option<(Trap, (&'a str, &'a str))> {
    let line = line.trim();
    if !line.starts_with('|') {
        return None;
    }
    let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
    if cells.len() < 3 || cells[0].is_empty() || !cells[0].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let summary = clean(cells[1]);
    if summary.is_empty() {
        return None;
    }
    let fix = cells.get(4).map(|c| clean(c)).filter(|c| !c.is_empty());
    Some((Trap { file: file.to_owned(), number: cells[0].to_owned(), summary, fix }, (cells[1], cells[2])))
}

/// The names written in the backticks of a markdown cell: every name-shaped word inside them
/// (`(call_script, "script_x")` gives `call_script` and `script_x`; `set_show_messages 0/1` gives
/// `set_show_messages`). A word ending in `*` keeps it (a prefix, see [`Anlam::names_with_prefix`]).
fn backticked(cell: &str) -> impl Iterator<Item = String> + '_ {
    cell.split('`').skip(1).step_by(2).flat_map(|inside| {
        inside
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$' || c == '*'))
            .filter_map(|word| {
                let star = word.find('*');
                // A `*` only at the end, after a name.
                if star.is_some_and(|i| i + 1 != word.len() || i == 0) {
                    return None;
                }
                let ok = word.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
                    && word.len() > 1;
                ok.then(|| word.to_owned())
            })
            .collect::<Vec<_>>()
    })
}

/// The name-shaped words of a cell's plain text (backticked parts included; the caller filters).
fn plain_words(cell: &str) -> impl Iterator<Item = &str> {
    cell.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| w.len() > 1)
}

/// One line of plain text: markdown line breaks and runs of spaces become one space.
fn clean(text: &str) -> String {
    text.replace("<br>", " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPS: &str = r#"{"set_relation": {"kisa": "Sets a relation.", "not": "careful"}, "broken": 3}"#;
    const GLOBALS: &str = r#"{"$g_x": {"anlam": "A global."}}"#;
    const SCRIPTS: &str = r#"{"game_start": {"amac": "Starts the game."}}"#;
    const TRAPS_MD: &str = "# t\n\n| # | tuzak | native | kanit | uw | dene |\n|---|---|---|---|---|---|\n\
        | 2 | `set_relation` is a trap | uses `mt` and `script_game_start`<br>twice | `x.py:1` | forbid it | yes |\n\
        prose with `set_relation`\n";

    fn sample() -> Anlam {
        Anlam::parse(
            [
                ("operation", "kisa", OPS),
                ("global", "anlam", GLOBALS),
                ("script", "amac", SCRIPTS),
                ("operation", "kisa", "{ not json"),
            ],
            [("tuzak-1", TRAPS_MD)],
        )
    }

    #[test]
    fn meanings_by_every_spelling() {
        let a = sample();
        assert_eq!(a.meanings_of("set_relation")[0].text, "Sets a relation.");
        assert_eq!(a.meanings_of("set_relation")[0].note.as_deref(), Some("careful"));
        assert_eq!(a.meanings_of("script_game_start")[0].kind, "script");
        assert_eq!(a.meanings_of("g_x")[0].text, "A global.");
        assert!(a.meanings_of("broken").is_empty(), "an entry in the wrong form is skipped");
        assert!(a.meanings_of("nothing").is_empty());
    }

    #[test]
    fn traps_attach_to_kit_names_only() {
        let a = sample();
        let names: Vec<&str> = a.trap_names().collect();
        assert_eq!(names, ["script_game_start", "set_relation"], "`mt` is not a kit name; prose rows are skipped");
        let trap = a.traps_of("set_relation")[0];
        assert_eq!((trap.file.as_str(), trap.number.as_str()), ("tuzak-1", "2"));
        assert_eq!(trap.fix.as_deref(), Some("forbid it"));
        assert_eq!(a.traps_of("game_start").len(), 0, "the trap names the script_ form");
    }

    #[test]
    fn section_and_notes() {
        let a = sample();
        let short = a.section(&["set_relation"], false);
        assert!(short.contains("kit:      (operation) Sets a relation."), "{short}");
        assert!(short.contains("trap:     tuzak-1 #2: `set_relation` is a trap"), "{short}");
        assert!(!short.contains("trap fix"), "{short}");
        assert!(a.section(&["set_relation"], true).contains("trap fix: forbid it"));
        assert_eq!(a.section(&["nothing"], true), "");
        assert_eq!(a.trap_notes("error: set_relation is not allowed").len(), 1);
        assert!(a.trap_notes("error: set_relations_x").is_empty(), "whole words only");
    }

    #[test]
    fn notes_once_per_run_and_never_twice() {
        let mut notes = TrapNotes::default();
        let first = notes.attach("error: `set_relation` is not allowed".into());
        assert_eq!(first.matches("= note: kit trap (tuzak-1 #2)").count(), 1, "{first}");
        assert_eq!(with_trap_notes(first.clone()), first, "a note already in the text is not added again");
        let second = notes.attach("error: set_relation again".into());
        assert!(!second.contains("= note"), "shown once per run: {second}");
        let by_code = TrapNotes::default().attach_with("SCRIPT ERROR ON OPCODE 1747".into(), &[op_name(1747).unwrap()]);
        assert!(by_code.contains("about `agent_set_wielded_item`"), "{by_code}");
        assert!(!TrapNotes::default().attach("error: x gt y".into()).contains("note"), "short words do not match");
    }

    #[test]
    fn opcodes_name_kit_operations() {
        assert_eq!(op_name(1), Some("call_script"));
        assert_eq!(op_name(1652), Some("party_stack_get_troop_id"));
        assert_eq!(op_name(0x4000_0000 | 1652), Some("party_stack_get_troop_id"), "flag bits are ignored");
        assert_eq!(op_name(999_999), None);
    }

    #[test]
    fn embedded_files_load() {
        let a = get();
        assert!(!a.meanings_of("call_script").is_empty(), "operations");
        assert!(!a.meanings_of("ti_on_party_encounter").is_empty(), "hooks");
        assert!(!a.traps_of("set_relation").is_empty(), "tuzak-1 row 2 names set_relation");
        let (rows, tied) = a.trap_rows();
        assert!(rows >= 51 && tied >= 17, "trap rows tied to a kit name: {tied}/{rows}");
        assert!(!a.trap_names().any(|n| !n.contains('_')), "no short name such as `gt` is a trap name");
        assert!(!a.traps_of("set_show_messages").is_empty(), "`set_show_messages 0/1` inside backticks");
        assert!(!a.traps_of("script_game_event_sell_item").is_empty(), "`script_game_event_*` is a prefix");
    }
}
