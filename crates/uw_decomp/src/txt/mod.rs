//! Compiled `.txt` mod folder -> UW (the `uw decompile` import path).
//!
//! A compiled Warband module is a folder of `module_*.txt` outputs (scripts.txt, troops.txt, ...)
//! written by the kit's `process_*.py`. This module reads them back WITHOUT the kit's Python:
//! operation blocks become [`crate::RawOp`]s (the same shape the atlas path produces, so the
//! existing printers and round-trip checks apply unchanged), and record tables become the same
//! JSON values the atlas dump holds. Operand integers in `.txt` files are tagged
//! (`tag << 56 | index`, see `decode`); record ids are recovered from each table file's own
//! order (index = position), variables from `variables.txt`, `@` texts from `quick_strings.txt`.

pub mod decode;
pub mod menus;
pub mod ops;
pub mod presentations;
pub mod records_a;
pub mod records_b;
pub mod records_c;
pub mod scripts;
pub mod triggers;
pub mod write;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::RawOp;

/// One operation block room: a whole script body, one menu option consequence, one dialog line...
#[derive(Debug, Clone, PartialEq)]
pub struct TxtBlock {
    /// Atlas table name (`"scripts"`).
    pub table: String,
    /// Record id this block belongs to (`game_start`, a menu option key, ...).
    pub id: String,
    /// Human label for reports (`scripts/game_start`, `menus/camp/option town_1/consequence`).
    pub label: String,
    pub ops: Vec<RawOp>,
}

/// One parsed op table: every block of one `module_*.txt` file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParsedOps {
    pub table: String,
    pub blocks: Vec<TxtBlock>,
}

/// What one compiled folder knows about itself: the order lists that turn tagged operand
/// integers back into names. Filled by [`TxtMod::load`] (variables + quick strings) and by the
/// per-table id scans the CLI runs before parsing operation blocks.
#[derive(Debug, Clone, Default)]
pub struct TxtMod {
    pub folder: PathBuf,
    /// `variables.txt` lines in order (without `$`); index = tag 2 operand.
    pub variables: Vec<String>,
    /// `quick_strings.txt` texts in order (the part after `qstr_<name> `); index = tag 22 operand.
    pub quick_strings: Vec<String>,
    /// `dialog_states.txt` names in order (one per line, no header); a dialog line's input and
    /// output state tokens are indices into this list (`process_dialogs.py` `save_dialog_states`).
    pub dialog_states: Vec<String>,
    /// Table name -> ordered record ids from that table's own `.txt` file.
    pub ids: BTreeMap<String, Vec<String>>,
    /// Files that exist but could not be read (permission, a folder in place of a file, an
    /// oversized file): each is a `path: reason` line. An absent file is not an error — a
    /// compiled mod may omit `dialog_states.txt` — but an unreadable one must never silently
    /// degrade every operand that resolves through it to a placeholder.
    pub read_errors: Vec<String>,
}

impl TxtMod {
    /// Reads `variables.txt` and `quick_strings.txt` of `folder` (absent files give empty lists;
    /// a compiled mod ships both). Id lists are filled later by the per-table scans.
    pub fn load(folder: &Path) -> Result<Self, String> {
        let mut read_errors = Vec::new();
        let variables = read_lines(&folder.join("variables.txt"), &mut read_errors);
        let quick_strings = read_quick_strings(&folder.join("quick_strings.txt"), &mut read_errors);
        let dialog_states = read_lines(&folder.join("dialog_states.txt"), &mut read_errors);
        Ok(Self {
            folder: folder.to_path_buf(),
            variables,
            quick_strings,
            dialog_states,
            ids: BTreeMap::new(),
            read_errors,
        })
    }

    pub fn set_ids(&mut self, table: &str, ids: Vec<String>) {
        self.ids.insert(table.to_owned(), ids);
    }

    /// The dialog state name at `index` in `dialog_states.txt` order, when the folder has one.
    pub fn dialog_state(&self, index: i64) -> Option<&str> {
        usize::try_from(index).ok().and_then(|i| self.dialog_states.get(i)).map(String::as_str)
    }

    /// The record id at `index` in `table`'s own file order.
    pub fn id(&self, table: &str, index: usize) -> Option<&str> {
        self.ids
            .get(table)
            .and_then(|list| list.get(index))
            .map(String::as_str)
    }

    /// Resolves one tagged operand (`tag`, `index`) to a name, or the `prefix#index` placeholder
    /// when the folder has no such record (the report counts placeholders). Record ids are
    /// returned exactly as supplied via [`TxtMod::set_ids`], so callers store them in operand
    /// (atlas) form — e.g. `scripts` ids carry the `script_` prefix that `scripts.txt` headers
    /// omit.
    ///
    /// When each form appears: registers (tag 1) and locals (tag 17) store no names, so they
    /// always resolve (`reg<n>` / `:l<n>`). Every other known tag resolves iff `index` is in
    /// range of the folder list that backs it — `variables` (tag 2 -> `$name`), `quick_strings`
    /// (tag 22 -> `@text`), or `ids[table]` for the record tags in `decode::TAG_TABLES` — and
    /// placeholders (`$g#<n>`, `@#<n>`, `<prefix>#<n>`) exactly when it is not: the backing list
    /// is absent (file missing, an item shard unreadable, ids never scanned) or shorter than
    /// `index + 1` (file truncated or corrupt). The lookup is positional, so ambiguity never
    /// plays a part, and an out-of-range index keeps its number losslessly — the name exists
    /// nowhere in the folder, so it cannot be recovered here.
    ///
    /// Invariant: the kit writes every index it encodes from these very lists — globals and
    /// quick strings are appended to the saved lists as they are encoded, and record indices
    /// are positions in the same module lists the table files are written from — and the CLI
    /// scans every `TAG_TABLES` list into `ids` before parsing any operation block. A complete,
    /// self-consistent compiled folder therefore resolves every operand to a real name, and a
    /// placeholder always means missing or truncated folder data, never a resolver gap.
    pub fn resolve(&self, tag: u64, index: u64) -> String {
        match tag {
            1 => format!("reg{index}"),
            2 => match self.variables.get(index as usize) {
                Some(name) => format!("${name}"),
                None => format!("$g#{index}"),
            },
            17 => format!(":l{index}"),
            22 => match self.quick_strings.get(index as usize) {
                Some(text) => format!("@{text}"),
                None => format!("@#{index}"),
            },
            _ => match decode::TAG_TABLES.iter().find(|(t, _, _)| *t == tag) {
                Some((_, table, prefix)) => match self.id(table, index as usize) {
                    Some(id) => id.to_owned(),
                    None => format!("{prefix}#{index}"),
                },
                None => format!("tag{tag}#{index}"),
            },
        }
    }
}

/// Reads a text file that may not be valid UTF-8 (compiled folders ship Latin-1 bytes; the kit
/// reads them the same way). Falls back to a byte-for-byte Latin-1 mapping, which keeps the
/// bytes the engine itself would hold.
/// The largest `.txt` a compiled folder may carry into memory (256 MiB, the BRF reader's
/// limit): a dev files folder reads whole, so without a ceiling one corrupt or hostile file
/// turns a decompile into an OOM instead of an error line.
pub const MAX_TXT_BYTES: u64 = 256 << 20;

pub fn read_txt(path: &Path) -> std::io::Result<String> {
    let len = std::fs::metadata(path)?.len();
    if len > MAX_TXT_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("file is {len} bytes, over the {MAX_TXT_BYTES}-byte limit"),
        ));
    }
    let bytes = std::fs::read(path)?;
    Ok(match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => e.into_bytes().iter().map(|b| *b as char).collect(),
    })
}

/// Records a non-`NotFound` read failure in `read_errors` (absent files stay silent: they are
/// a normal shape for these three lists).
fn note_read_error(path: &Path, e: &std::io::Error, read_errors: &mut Vec<String>) {
    if e.kind() != std::io::ErrorKind::NotFound {
        read_errors.push(format!("{}: {e}", path.display()));
    }
}

fn read_lines(path: &Path, read_errors: &mut Vec<String>) -> Vec<String> {
    match read_txt(path) {
        Ok(text) => text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect(),
        Err(e) => {
            note_read_error(path, &e, read_errors);
            Vec::new()
        }
    }
}

fn read_quick_strings(path: &Path, read_errors: &mut Vec<String>) -> Vec<String> {
    // First line is the count; then one `<qstr_name> <text>` line per entry, in index order
    // (the text is everything after the FIRST space; it may itself contain spaces). The count
    // is honoured when present so trailing blank lines cannot invent extra entries, and a line
    // without a space (empty text) still occupies its slot: dropping it would shift every
    // following index. A non-numeric first line is treated as the first entry (no count).
    let text = match read_txt(path) {
        Ok(text) => text,
        Err(e) => {
            note_read_error(path, &e, read_errors);
            return Vec::new();
        }
    };
    let mut lines = text.lines();
    let Some(first) = lines.next() else {
        return Vec::new();
    };
    let data: Vec<&str> = match first.trim().parse::<usize>() {
        Ok(count) => lines.take(count).collect(),
        Err(_) => std::iter::once(first).chain(lines).collect(),
    };
    data.iter()
        .map(|line| {
            let line = line.trim();
            match line.split_once(' ') {
                // The kit writes spaces as underscores (`replace_spaces`); atlas `@` operands
                // hold real spaces. Restore them (a literal original underscore is lost either
                // way — the encoding is ambiguous, spaces are the overwhelmingly common case).
                Some((_, rest)) => rest.trim().replace('_', " "),
                None => String::new(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{TxtMod, read_quick_strings};
    use std::path::PathBuf;

    /// A folder whose three name lists are loaded: two variables, two quick strings
    /// (the second with empty text), two troops, one script.
    fn loaded() -> TxtMod {
        let mut m = TxtMod {
            variables: vec!["g_a".to_owned(), "g_b".to_owned()],
            quick_strings: vec!["hello".to_owned(), String::new()],
            ..Default::default()
        };
        m.set_ids("troops", vec!["trp_a".to_owned(), "trp_b".to_owned()]);
        m.set_ids("scripts", vec!["script_one".to_owned()]);
        m
    }

    #[test]
    fn resolve_names_every_in_range_index_including_the_last() {
        let m = loaded();
        assert_eq!(m.resolve(2, 0), "$g_a");
        assert_eq!(m.resolve(2, 1), "$g_b");
        assert_eq!(m.resolve(22, 0), "@hello");
        // An empty-text quick string still occupies its slot: `@` is the real name.
        assert_eq!(m.resolve(22, 1), "@");
        assert_eq!(m.resolve(5, 1), "trp_b");
        assert_eq!(m.resolve(13, 0), "script_one");
        // Registers and locals carry no stored names, so they never placeholder.
        assert_eq!(m.resolve(1, 999), "reg999");
        assert_eq!(m.resolve(17, 999), ":l999");
    }

    #[test]
    fn resolve_placeholders_only_beyond_the_folder_lists() {
        let m = loaded();
        // Index == list length is already out of range; the index is preserved verbatim.
        assert_eq!(m.resolve(2, 2), "$g#2");
        assert_eq!(m.resolve(2, 999), "$g#999");
        assert_eq!(m.resolve(22, 2), "@#2");
        assert_eq!(m.resolve(5, 2), "trp#2");
        assert_eq!(m.resolve(13, 1), "script#1");
        // A table whose ids were never loaded cannot name any index.
        assert_eq!(m.resolve(4, 0), "itm#0");
        // Unknown tags keep the generic form (production callers guard known tags).
        assert_eq!(m.resolve(26, 3), "tag26#3");
    }

    #[test]
    fn resolve_on_an_empty_folder_names_only_registers_and_locals() {
        // `TxtMod::load` tolerates absent variables/quick-strings/table files as empty
        // lists, so every operand that needs one of those lists placeholders at index 0.
        let m = TxtMod::default();
        assert_eq!(m.resolve(2, 0), "$g#0");
        assert_eq!(m.resolve(22, 0), "@#0");
        assert_eq!(m.resolve(5, 0), "trp#0");
        assert_eq!(m.resolve(1, 0), "reg0");
        assert_eq!(m.resolve(17, 0), ":l0");
    }

    fn write_temp(name: &str, content: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uw_decomp_qs_{}_{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("quick_strings.txt");
        std::fs::write(&path, content).expect("write quick_strings fixture");
        path
    }

    #[test]
    fn quick_strings_split_at_first_space_only() {
        let path = write_temp(
            "spaces",
            "2\nqstr_a hello world again\nqstr_b second one here\n",
        );
        assert_eq!(
            read_quick_strings(&path, &mut Vec::new()),
            vec!["hello world again", "second one here"]
        );
    }

    #[test]
    fn quick_strings_empty_text_keeps_its_index() {
        // A line with no space (empty text) must not shift later indices.
        let path = write_temp("empty_text", "3\nqstr_a first\nqstr_b\nqstr_c third\n");
        assert_eq!(read_quick_strings(&path, &mut Vec::new()), vec!["first", "", "third"]);
    }

    #[test]
    fn quick_strings_count_line_limits_entries() {
        let path = write_temp("count", "1\nqstr_a first\nqstr_b extra ignored\n");
        assert_eq!(read_quick_strings(&path, &mut Vec::new()), vec!["first"]);
    }
}
