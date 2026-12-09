//! Storage layer: reading a decompile output folder (`<mod>/uw/`) from disk.
//! No window code here; the UI calls [`load_folder`] and renders the result.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::engine::RawopsDoc;

/// Everything the browser needs from one decompile output folder.
pub struct LoadedMod {
    /// The `uw/` folder the texts were read from.
    pub uw_dir: PathBuf,
    pub doc: RawopsDoc,
    /// Block label -> UW text (from `<table>.uw`, split on its `// <label>` lines).
    pub block_texts: BTreeMap<String, String>,
    /// Record id -> UW text chunk (from `records/<table>.uw`).
    pub record_texts: BTreeMap<String, String>,
    /// `REPORT.txt` content when present.
    pub report: Option<String>,
}

/// The `rawops.json` of a candidate `uw` folder: the root spot first, then the `.decompile/`
/// subfolder (newer decompile runs keep their meta files there). `None` when neither exists.
fn rawops_path(dir: &Path) -> Option<PathBuf> {
    let root = dir.join("rawops.json");
    if root.is_file() {
        return Some(root);
    }
    let meta = dir.join(".decompile").join("rawops.json");
    meta.is_file().then_some(meta)
}

/// Loads `<folder>/uw` (the decompile output). `folder` may be the mod folder itself
/// (with an `uw` subfolder, the usual shape) or the `uw` folder directly. Both layouts work:
/// the old one (`rawops.json` + `REPORT.txt` at the `uw` root, everything decompiled before
/// the `.decompile/` subfolder existed) and the new one (meta files under `.decompile/`).
pub fn load_folder(folder: &Path) -> Result<LoadedMod, String> {
    let uw_dir = if rawops_path(folder).is_some() {
        folder.to_path_buf()
    } else {
        folder.join("uw")
    };
    let raw = rawops_path(&uw_dir).unwrap_or_else(|| uw_dir.join("rawops.json"));
    let text = std::fs::read_to_string(&raw)
        .map_err(|e| format!("{}: {e} (run `uw decompile <mod folder>` first)", raw.display()))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: invalid JSON: {e}", raw.display()))?;
    let doc = RawopsDoc::from_json(&value)?;

    let mut block_texts = BTreeMap::new();
    for path in uw_files_sorted(&uw_dir) {
        if let Ok(t) = std::fs::read_to_string(&path) {
            block_texts.extend(split_op_text(&t));
        }
    }
    let mut record_texts = BTreeMap::new();
    let records_dir = uw_dir.join("records");
    for path in uw_files_sorted(&records_dir) {
        if let Ok(t) = std::fs::read_to_string(&path) {
            let chunks = split_records_text(&t);
            // Header ids are bare (`troop player`), doc ids are prefixed (`trp_player`).
            // Records print in doc order, so zip by position and alias both keys — but
            // only when the counts agree: if the splitter merged or dropped a record,
            // positional aliasing would attach every later chunk to the wrong doc id
            // and the studio would show one record's text under another's name.
            let table = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
            let doc_recs = doc.records.get(table);
            let counts_agree = doc_recs.is_some_and(|recs| recs.len() == chunks.len());
            for (pos, (id, chunk)) in chunks.into_iter().enumerate() {
                if counts_agree {
                    if let Some(rec) = doc_recs.and_then(|recs| recs.get(pos)) {
                        record_texts.insert(rec.id.clone(), chunk.clone());
                    }
                }
                record_texts.insert(id, chunk);
            }
        }
    }
    // The report moved into `.decompile/` with the newer layout; the root spot is the
    // fallback for folders decompiled before that move.
    let report = std::fs::read_to_string(uw_dir.join(".decompile").join("REPORT.txt"))
        .or_else(|_| std::fs::read_to_string(uw_dir.join("REPORT.txt")))
        .ok();
    Ok(LoadedMod { uw_dir, doc, block_texts, record_texts, report })
}

/// The `*.uw` files directly inside `dir`, in path order. `read_dir` order is
/// filesystem-dependent, so without sorting, duplicate-key overwrites in
/// `load_folder` (and any first-wins read elsewhere) would be nondeterministic.
fn uw_files_sorted(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "uw"))
            .collect(),
        Err(_) => Vec::new(),
    };
    paths.sort();
    paths
}

/// Splits one `<table>.uw` body on its `// <label>` section lines.
/// Returns label -> text (label line itself excluded).
pub fn split_op_text(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut cur_label: Option<String> = None;
    let mut cur = String::new();
    let mut flush = |out: &mut BTreeMap<String, String>, label: &mut Option<String>, cur: &mut String| {
        if let Some(l) = label.take() {
            out.insert(l, std::mem::take(cur).trim_end().to_string());
        }
    };
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("//") {
            let label = rest.trim();
            // Section headers are `// <table>/<label...>` (real dump:
            // `scripts/game_start`, `dialogs/start[0]/condition`,
            // `mission_templates/x/trigger 0/condition`); a comment inside a block
            // is not, even when it mentions a path like `a/b` in prose.
            if is_section_label(label) {
                flush(&mut out, &mut cur_label, &mut cur);
                cur_label = Some(label.to_string());
                continue;
            }
        }
        if cur_label.is_some() {
            cur.push_str(line);
            cur.push('\n');
        }
    }
    flush(&mut out, &mut cur_label, &mut cur);
    out
}

/// A `// <table>/<label>` section header: an ident-shaped head token, a `/`, and a
/// non-empty rest. The rest may contain spaces (`mission_templates/x/trigger 0/condition`
/// in real dumps), but prose like `// see docs/notes` is rejected because its pre-slash
/// head (`see docs`) is not a bare identifier.
fn is_section_label(label: &str) -> bool {
    match label.split_once('/') {
        Some((head, rest)) => {
            !rest.trim().is_empty()
                && !head.is_empty()
                && head.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        None => false,
    }
}

/// Splits one `records/<table>.uw` body into per-record chunks keyed by the record id
/// found in its header line (`<kind> <id> {`). Records are separated by blank lines at
/// brace depth zero; a header starts a new chunk.
pub fn split_records_text(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut cur_id: Option<String> = None;
    let mut cur = String::new();
    let mut depth: i32 = 0;
    let mut in_string = false;
    for line in text.lines() {
        if depth == 0 && !in_string {
            if let Some(id) = record_header_id(line) {
                if let Some(prev) = cur_id.take() {
                    out.push((prev, std::mem::take(&mut cur).trim_end().to_string()));
                }
                cur_id = Some(id);
            }
        }
        if cur_id.is_some() {
            cur.push_str(line);
            cur.push('\n');
        }
        scan_braces(line, &mut depth, &mut in_string);
        if depth < 0 {
            depth = 0;
        }
    }
    if let Some(prev) = cur_id.take() {
        out.push((prev, cur.trim_end().to_string()));
    }
    out
}

/// Counts one line's braces into `depth`, ignoring braces inside a quoted string
/// or a `//` comment. Real record texts are full of markup braces — `{s10}`,
/// `{!}`, `{reg1}`, `{0,4,10,...}` (see `records/strings.uw`, `records/quests.uw`
/// in a decompile dump): balanced ones happened to cancel out under naive counting,
/// but a lone `{` or `}` in a string value would strand the depth away from zero
/// and swallow every following record header. Mirrors
/// `uw_decomp::project::scan_braces`, including the printer's escaping convention
/// (`quote` in the decompiler escapes `\` and `"`), so `\"` does not close a string.
/// Limitation: state persists across lines, so a genuinely unterminated string
/// (malformed dump) keeps swallowing braces until the next `"` — the splitter
/// still returns what it found instead of panicking.
fn scan_braces(line: &str, depth: &mut i32, in_string: &mut bool) {
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if *in_string {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => *in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => *in_string = true,
            // A comment runs to the end of the line; a brace or a quote inside it is text.
            '/' if chars.peek() == Some(&'/') => return,
            '{' => *depth += 1,
            '}' => *depth -= 1,
            _ => {}
        }
    }
}

/// `<kind> <id> {` at brace depth zero -> the id token; anything else is not a header.
/// Real headers are `<kind> <id> {` — the `{` is its own whitespace token, so strip
/// it first (this also accepts the glued `troop player{` form). The id is normally a
/// kit identifier, but the printer quotes ids that are not ident-shaped: real dumps
/// carry e.g. `string "updating_faction_notes_for_s14_temp_=_reg4" {` (17 of them in
/// Native's `records/strings.uw`), so a quoted id token is unquoted here instead of
/// being rejected (and its record silently merged into the previous chunk).
fn record_header_id(line: &str) -> Option<String> {
    let t = line.trim().strip_suffix('{')?.trim_end();
    // `<kind>` is one token; the id (and nothing else) follows it.
    let split_at = t.find(|c: char| c.is_whitespace())?;
    let rest = t[split_at..].trim_start();
    if let Some(quoted) = rest.strip_prefix('"') {
        let mut id = String::new();
        let mut chars = quoted.chars();
        loop {
            match chars.next()? {
                // The printer's `write_str` escapes `"`, `\` and newline (`\n`);
                // decode all three, or a newline in an id reads back as a plain `n`.
                '\\' => match chars.next()? {
                    'n' => id.push('\n'),
                    c => id.push(c),
                },
                '"' => break,
                c => id.push(c),
            }
        }
        let after: String = chars.collect();
        if after.trim().is_empty() && !id.is_empty() {
            Some(id)
        } else {
            None
        }
    } else if !rest.is_empty()
        && !rest.chars().any(char::is_whitespace)
        // Mirrors the printer's bare-id charset (`is_word` in uw_decomp::records):
        // `-`, `.` and `+` print unquoted, so they must split here too, or such a
        // record silently merges into the previous chunk.
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '+'))
    {
        Some(rest.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn op_sections_split_on_labels() {
        let text = "// scripts/a\nx = 1\n// a comment inside\n\ty = 2\n\n// scripts/b\nz = 3\n";
        let got = split_op_text(text);
        assert_eq!(got["scripts/a"], "x = 1\n// a comment inside\n\ty = 2");
        assert_eq!(got["scripts/b"], "z = 3");
    }

    #[test]
    fn records_split_on_headers() {
        let text = "troop player {\n  id player\n}\n\ntroop knight {\n  id knight\n  nested {\n    x\n  }\n}\n";
        let got = split_records_text(text);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].0, "player");
        assert_eq!(got[1].0, "knight");
        assert!(got[1].1.contains("nested"));
    }

    #[test]
    fn op_label_like_comments_do_not_split() {
        // Comments inside a block stay content: no slash, a slash in prose, and a
        // bare `//` line. Only `// <table>/<label>` headers open a new section.
        let text = "// scripts/a\nx = 1\n// just a note\n// see docs/notes for why\n//\ty = 2\n\n// scripts/b\nz = 3\n";
        let got = split_op_text(text);
        assert_eq!(got.len(), 2);
        assert!(got["scripts/a"].contains("// just a note"));
        assert!(got["scripts/a"].contains("// see docs/notes for why"));
        assert!(got["scripts/a"].contains("y = 2"));
        assert_eq!(got["scripts/b"], "z = 3");
    }

    #[test]
    fn op_header_without_space_after_slashes_still_splits() {
        let got = split_op_text("//scripts/a\nx = 1\n//scripts/b\ny = 2\n");
        assert_eq!(got["scripts/a"], "x = 1");
        assert_eq!(got["scripts/b"], "y = 2");
    }

    #[test]
    fn records_braces_inside_strings_do_not_count() {
        // Real dump texts carry markup braces: balanced `{s10}`/`{!}` codes and,
        // in mods, lone braces inside quoted values. Neither may move the depth —
        // a stranded depth would swallow the next record's header.
        let text = "\
string alpha {
  field_2 \"{!}{s10} of {s3}\"
  note \"a lone { brace in prose\"
}

string beta {
  field_2 \"a lone } brace in prose\"
  quote \"she said \\\"hi { there\\\"\"
  nested {x 1, y 2}
}

string gamma {
  field_2 \"plain\"
}
";
        let got = split_records_text(text);
        let ids: Vec<&str> = got.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["alpha", "beta", "gamma"]);
        assert!(got[0].1.contains("a lone { brace in prose"));
        assert!(got[1].1.contains("a lone } brace in prose"));
        assert!(got[2].1.contains("plain"));
    }

    #[test]
    fn records_quoted_id_headers_split_too() {
        // The printer quotes ids that are not ident-shaped; real dumps have 17 in
        // Native's records/strings.uw (`string "..._=_reg4" {`). They must split
        // like any other header, keyed by the unquoted id.
        let text = "string \"temp_=_reg4\" {\n  field_2 \"x\"\n}\n\nstring \"has space\" {\n  field_2 \"y\"\n}\n\nstring plain {\n  field_2 \"z\"\n}\n";
        let got = split_records_text(text);
        let ids: Vec<&str> = got.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["temp_=_reg4", "has space", "plain"]);
    }

    #[test]
    fn records_bare_ids_with_dash_dot_plus_split_too() {
        // The record printer prints ids containing `-`, `.`, `+` unquoted
        // (`is_word` in uw_decomp::records); the splitter used to reject those
        // headers, silently merging the record into the previous chunk.
        let text = "troop my-id.v2+beta {\n  id x\n}\n\ntroop next {\n  id y\n}\n";
        let got = split_records_text(text);
        let ids: Vec<&str> = got.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["my-id.v2+beta", "next"]);
        // A quoted id carrying the printer's `\n` escape decodes to a real newline.
        let text = "string \"a\\nb\" {\n  field_2 \"x\"\n}\n";
        let got = split_records_text(text);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, "a\nb");
    }

    #[test]
    fn records_header_glued_brace_and_surrounding_noise() {
        let text = "noise before any record\ntroop glued{\n  id glued\n}\n\n\n  troop spaced {\n  id spaced\n}\n";
        let got = split_records_text(text);
        let ids: Vec<&str> = got.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["glued", "spaced"]);
    }

    #[test]
    fn splits_never_panic_on_malformed_text() {
        assert!(split_op_text("").is_empty());
        assert!(split_op_text("no labels here\njust text\n").is_empty());
        assert!(split_records_text("").is_empty());
        assert!(split_records_text("no headers\n{ }\n").is_empty());
        // A record left open at EOF is still handed over, not dropped or panicked on.
        let open = split_records_text("troop dangling {\n  id dangling\n");
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].0, "dangling");
        // Stray closers, an unterminated string, a comment full of braces: no panic.
        let _ = split_records_text("}\n}\ntroop x {\n  s \"unterminated {\n  // } {{{\n");
        let _ = split_op_text("//\n// /\n// scripts/\n// /orphan\nx = 1\n");
    }

    fn fresh_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("uw_studio_storage_{}_{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().expect("temp file has a parent"))
            .expect("create temp parent");
        std::fs::write(path, text).expect("write temp file");
    }

    /// Minimal valid `uw-rawops/1`: 2 script blocks, 2 troop records.
    const RAWOPS: &str = r#"{
  "format": "uw-rawops/1",
  "folder": "synthetic/mod",
  "variables": ["$g_x"],
  "quick_strings": [],
  "ids": {"scripts": ["script_a", "script_b"]},
  "tables": {"scripts": {"blocks": [
    {"id": "script_a", "label": "scripts/a", "ops": [{"code": 2133, "name": "assign", "args": ["$g_x", 1]}]},
    {"id": "script_b", "label": "scripts/b", "ops": []}
  ]}},
  "records": {"troops": [
    {"id": "trp_a", "value": ["a"]},
    {"id": "trp_b", "value": ["b"]}
  ]}
}
"#;

    const SCRIPTS_UW: &str = "\
// scripts/a\n\
assign = 1\n\
\n\
 // scripts/b\n\
assign = 2\n";

    const TROOPS_UW: &str = "\
troop trp_a {\n\
  id trp_a\n\
  name \"{!}Alpha {s10}\"\n\
}\n\
\n\
troop trp_b {\n\
  id trp_b\n\
  name \"Beta\"\n\
}\n";

    #[test]
    fn load_folder_reads_synthetic_mod() {
        let root = fresh_dir("load_ok");
        let uw_dir = root.join("uw");
        write(&uw_dir.join("rawops.json"), RAWOPS);
        write(&uw_dir.join("scripts.uw"), SCRIPTS_UW);
        write(&uw_dir.join("records").join("troops.uw"), TROOPS_UW);
        write(&uw_dir.join("REPORT.txt"), "synthetic report\n");

        // The mod root (with an `uw` subfolder, the usual shape)...
        let loaded = load_folder(&root).expect("synthetic mod loads");
        assert_eq!(loaded.uw_dir, uw_dir);
        assert_eq!(loaded.doc.format, "uw-rawops/1");
        assert_eq!(loaded.doc.tables["scripts"].len(), 2);
        assert_eq!(loaded.doc.records["troops"].len(), 2);
        let block_keys: Vec<&str> = loaded.block_texts.keys().map(String::as_str).collect();
        assert_eq!(block_keys, ["scripts/a", "scripts/b"]);
        let record_keys: Vec<&str> = loaded.record_texts.keys().map(String::as_str).collect();
        assert_eq!(record_keys, ["trp_a", "trp_b"]);
        assert!(loaded.record_texts["trp_a"].contains("{s10}"));
        assert_eq!(loaded.report.as_deref(), Some("synthetic report\n"));

        // ...and the `uw` folder itself both work.
        let direct = load_folder(&uw_dir).expect("uw folder loads directly");
        assert_eq!(direct.block_texts.len(), 2);
        assert_eq!(direct.record_texts.len(), 2);

        // REPORT.txt is optional.
        std::fs::remove_file(uw_dir.join("REPORT.txt")).expect("remove report");
        let no_report = load_folder(&root).expect("loads without a report");
        assert_eq!(no_report.report, None);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn load_folder_reads_the_new_meta_subfolder_layout() {
        // Newer decompile runs keep REPORT.txt (and may keep rawops.json) under `.decompile/`;
        // the loader must find both there exactly like the old root spots.
        let root = fresh_dir("load_new_layout");
        let uw_dir = root.join("uw");
        write(&uw_dir.join(".decompile").join("rawops.json"), RAWOPS);
        write(&uw_dir.join("scripts.uw"), SCRIPTS_UW);
        write(&uw_dir.join("records").join("troops.uw"), TROOPS_UW);
        write(&uw_dir.join(".decompile").join("REPORT.txt"), "new layout report\n");

        let loaded = load_folder(&root).expect("new-layout mod loads");
        assert_eq!(loaded.uw_dir, uw_dir);
        assert_eq!(loaded.doc.tables["scripts"].len(), 2);
        assert_eq!(loaded.block_texts.len(), 2);
        assert_eq!(loaded.report.as_deref(), Some("new layout report\n"));

        // The `uw` folder itself also works as the given path.
        let direct = load_folder(&uw_dir).expect("uw folder loads directly");
        assert_eq!(direct.doc.records["troops"].len(), 2);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn op_file_header_comments_do_not_swallow_the_first_block() {
        // Generated `.uw` files start with a plain-words header block (comments only, no
        // slash after the leading marks): nothing before the first real label may become a
        // section, and the first block's text must arrive intact.
        let text = "\
 // scripts — oyunun scriptleri\n\
 // Kaynak dosya: scripts.txt\n\
 // 2 blok, 3 işlem\n\
 // Bu dosya otomatik üretildi; el ile de düzenleyebilirsin.\n\
 \n\
 // scripts/a\n\
 assign = 1\n\
 \n\
 // scripts/b\n\
 assign = 2\n";
        let got = split_op_text(text);
        assert_eq!(got.len(), 2);
        assert_eq!(got["scripts/a"], "assign = 1");
        assert_eq!(got["scripts/b"], "assign = 2");
    }

    #[test]
    fn load_folder_count_mismatch_does_not_alias_wrong_record_text() {
        // The records file holds only the second troop chunk (the first was
        // merged/dropped): positional aliasing used to attach it to `trp_a`.
        // With mismatched counts only the header's own key is stored.
        let root = fresh_dir("load_count_mismatch");
        let uw_dir = root.join("uw");
        write(&uw_dir.join("rawops.json"), RAWOPS);
        write(
            &uw_dir.join("records").join("troops.uw"),
            "troop trp_b {\n  id trp_b\n}\n",
        );
        let loaded = load_folder(&root).expect("loads despite mismatch");
        assert!(!loaded.record_texts.contains_key("trp_a"), "no wrong alias");
        assert!(loaded.record_texts["trp_b"].contains("id trp_b"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn load_folder_missing_rawops_points_at_decompile() {
        let root = fresh_dir("load_missing");
        let err = match load_folder(&root) {
            Ok(_) => panic!("no rawops.json anywhere must fail"),
            Err(e) => e,
        };
        assert!(err.contains("uw decompile"), "unexpected error: {err}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn load_folder_rejects_newer_rawops_format() {
        let root = fresh_dir("load_newer");
        let uw_dir = root.join("uw");
        write(&uw_dir.join("rawops.json"), "{\"format\": \"uw-rawops/9\"}\n");
        let err = match load_folder(&root) {
            Ok(_) => panic!("a newer format must be rejected, not misread"),
            Err(e) => e,
        };
        assert!(err.contains("uw-rawops/9"), "unexpected error: {err}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
