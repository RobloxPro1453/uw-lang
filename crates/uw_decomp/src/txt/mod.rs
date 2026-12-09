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
}

impl TxtMod {
    /// Reads `variables.txt` and `quick_strings.txt` of `folder` (absent files give empty lists;
    /// a compiled mod ships both). Id lists are filled later by the per-table scans.
    pub fn load(folder: &Path) -> Result<Self, String> {
        Ok(Self {
            folder: folder.to_path_buf(),
            variables: read_lines(&folder.join("variables.txt")),
            quick_strings: read_quick_strings(&folder.join("quick_strings.txt")),
            dialog_states: read_lines(&folder.join("dialog_states.txt")),
            ids: BTreeMap::new(),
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
pub fn read_txt(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => e.into_bytes().iter().map(|b| *b as char).collect(),
    })
}

fn read_lines(path: &Path) -> Vec<String> {
    match read_txt(path) {
        Ok(text) => text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn read_quick_strings(path: &Path) -> Vec<String> {
    // First line is the count; then one `<qstr_name> <text>` line per entry, in index order
    // (the text is everything after the FIRST space; it may itself contain spaces). The count
    // is honoured when present so trailing blank lines cannot invent extra entries, and a line
    // without a space (empty text) still occupies its slot: dropping it would shift every
    // following index. A non-numeric first line is treated as the first entry (no count).
    let Ok(text) = read_txt(path) else {
        return Vec::new();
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
    use super::read_quick_strings;
    use std::path::PathBuf;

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
            read_quick_strings(&path),
            vec!["hello world again", "second one here"]
        );
    }

    #[test]
    fn quick_strings_empty_text_keeps_its_index() {
        // A line with no space (empty text) must not shift later indices.
        let path = write_temp("empty_text", "3\nqstr_a first\nqstr_b\nqstr_c third\n");
        assert_eq!(read_quick_strings(&path), vec!["first", "", "third"]);
    }

    #[test]
    fn quick_strings_count_line_limits_entries() {
        let path = write_temp("count", "1\nqstr_a first\nqstr_b extra ignored\n");
        assert_eq!(read_quick_strings(&path), vec!["first"]);
    }
}
