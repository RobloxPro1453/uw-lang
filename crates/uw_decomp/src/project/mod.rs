//! `uw new <dir> --from native`: writes every Native record as
//! UW record text into a project folder, and reads such a folder back to prove nothing was lost.
//! Export only: the folder is not compiled yet (that is P3b).

pub mod cards;
mod change;
pub mod core_layout;
pub mod layout;
pub mod load;
pub mod moments;
pub mod place;
pub mod pymodule;
pub mod removed;
pub mod extend;
pub mod extras;
pub mod source;
pub mod sal_b17_mixed;
pub mod talk;

pub use cards::{uncalled, unopened, unwatched};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde_json::json;
use serde_json::Value as Json;
use uw_atlas::{Atlas, Entry};

use crate::records::Schema;

/// Turkish plain-language descriptions (`kisa`), found like the atlas: this or a parent folder.
const DESCRIPTIONS_REL: &str = "kit-meta/aciklama";

/// At most this many failures are kept; enough to see what broke.
const FIRST_FAILURES: usize = 5;

/// Scripts whose `call_script` gives a center to a faction at game start.
const OWNER_SCRIPTS: [&str; 2] =
    ["script_give_center_to_faction_aux", "script_give_center_to_faction"];

/// The script that runs once when a new game starts.
const GAME_START: &str = "game_start";

/// The script that gives a center to a lord at game start (T-116).
const LORD_SCRIPT: &str = "script_give_center_to_lord";

/// The script that gives every center without a lord to a lord of its own faction; a new lord
/// call goes before it (T-116).
const ASSIGN_LORDS_SCRIPT: &str = "script_assign_lords_to_empty_centers";

/// What one export wrote.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExportSummary {
    pub files: usize,
    pub records: usize,
}

/// What one verify found when it read a project folder back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VerifySummary {
    /// Records the atlas has (and the files should hold).
    pub records: usize,
    /// Records that came back identical to the atlas.
    pub exact: usize,
    pub failed: usize,
    /// The first few failures, with the file and the record id.
    pub first_failures: Vec<String>,
}

/// Writes every entry of every schema's table under `out`, at `layout::path_for`. Records that share a
/// path go into one file, in atlas order, separated by a blank line. `render` turns one entry into its
/// record text (records::print today; the block-aware printer after T-043).
///
/// A non-empty `out` is refused: an export never overwrites someone's folder.
pub fn export(
    atlas: &Atlas,
    schemas: &[Schema],
    out: &Path,
    render: &mut dyn FnMut(&Schema, &Entry) -> String,
) -> Result<ExportSummary, String> {
    if out.exists() {
        let empty = std::fs::read_dir(out)
            .map_err(|e| format!("{}: {e}", out.display()))?
            // what the project stands on is put there first
            .all(|entry| entry.is_ok_and(|entry| matches!(entry.file_name().to_str(), Some(".base" | "variables.lock" | "quick_strings.lock"))));
        if !empty {
            return Err(format!("{} is not empty; refusing to overwrite it (choose a new folder)", out.display()));
        }
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let descriptions = descriptions();
    let owners = owners(atlas);
    let lords = lords(atlas);
    let files = group_by_path(atlas, schemas);
    let mut summary = ExportSummary::default();
    let talks = talk::Plan::new(atlas);
    let (mut kept, mut numbers) = (String::new(), String::new());
    for (relative, records) in &files {
        let table = &records[0].0.table;
        let mut bodies: Vec<String> = records.iter().map(|(schema, entry)| render(schema, entry).trim_end().to_owned()).collect();
        if table == "dialogs"
            && let Some((text, names)) = talk::fold(&bodies, &talks)
        {
            kept.push_str(&names);
            write_file(&out.join(relative), &text)?;
            summary.files += 1;
            summary.records += records.len();
            continue;
        }
        let mut text = if records.len() > 1 && !relative.starts_with("map_events") { format!("// {table}: {} records\n", records.len()) } else { String::new() };
        for ((schema, entry), body) in records.iter().zip(&mut bodies) {
            if !text.is_empty() && table != "strings" {
                text.push('\n');
            }
            if let Some(line) = comment(schema, entry, &descriptions) {
                text.push_str(&line);
                text.push('\n');
            }
            if schema.table == "parties" {
                let mut extra = String::new();
                if let Some(line) = owner_line(atlas, &owners, entry) {
                    extra.push_str(&format!("    {line}\n"));
                }
                if is_center(relative) {
                    extra.push_str(&format!("    {}\n", lord_line(atlas, &lords, entry)));
                }
                // Inside the record, before the fields: the modder changes the owner and the lord here.
                if !extra.is_empty()
                    && let Some(index) = body.find('\n') {
                        body.insert_str(index + 1, &extra);
                    }
            }
            match moments::fold(body) {
                Some((said, line)) => {
                    text.push_str(&said);
                    numbers.push_str(&line);
                }
                None => {
                    let kind = body.split(' ').next().unwrap_or("");
                    text.push_str(kind_said(kind));
                    text.push_str(&body[kind.len()..]);
                }
            }
            text.push('\n');
        }
        write_file(&out.join(relative), &text)?;
        summary.files += 1;
        summary.records += records.len();
    }
    if !kept.is_empty() {
        talk::write_kept(out, &kept)?;
    }
    if !numbers.is_empty() {
        moments::write_kept(out, &numbers)?;
    }
    write_metadata(atlas, schemas, out)?;
    Ok(summary)
}

/// Kinds of records with another word in a project than in the kit, as `(kit, project)`.
const KINDS: [(&str, &str); 2] = [("script", "fn"), ("mission_template", "mission")];

/// What a project calls a kind of record.
pub fn kind_said(kind: &str) -> &str {
    KINDS.iter().find(|(kit, _)| *kit == kind).map_or(kind, |(_, said)| said)
}

/// The kit's word for a kind a project names.
pub fn kind_meant(word: &str) -> &str {
    match cards::kind(word) {
        Some(card) => &card.is,
        None => KINDS.iter().find(|(_, said)| *said == word).map_or(word, |(kit, _)| kit),
    }
}

/// What to say of a piece of a file that begins with no kind of record.
fn not_a_record(record: &str, known: &HashMap<&str, &Schema>) -> String {
    let first = record.trim_start().lines().next().unwrap_or("");
    let word = first.split_whitespace().next().unwrap_or("");
    if first.split_whitespace().nth(1).is_some_and(|sign| matches!(sign, "=" | "+=" | "-=")) {
        return format!(
            "`{word}` gets its value inside a `fn`, an `every … hours` or an `on …`; a `global.` variable starts at 0, and a number that never changes is `const name = 5`"
        );
    }
    if matches!(word, "type" | "enum") {
        return format!("a file has no `{word}`; names for numbers are `const Rabbit = 0;`, and things of a kind of your own, with what each one has, are `card Prey(what, meat);`, then `Prey Deer; begin what := 'a deer'; meat := 3; end;`");
    }
    // what other languages say
    let meant = match word {
        "function" | "func" | "def" | "script" | "sub" => Some("fn"),
        "dialog" | "dialogue" | "conversation" => Some("talk"),
        "event" | "when" => Some("on"),
        "timer" => Some("every"),
        _ => None,
    };
    if let Some(meant) = meant {
        return format!("a file has no `{word}`; it is `{meant}` here");
    }
    let kinds = ["every", "on", "const"].into_iter().chain(cards::words().map(|word| word as &str)).chain(known.keys().map(|kind| kind_said(kind)));
    match uw_atlas::near::near(word, kinds).first() {
        Some(near) => format!("a file has no `{word}`; did you mean `{near}`?"),
        None => format!("a file has no `{word}`; it has `procedure`, `function`, `every`, `on`, `const`, `menu`, `talk`, `mission`, `troop`, `item`, `party`, …"),
    }
}

/// The folder a project keeps a table's records in, `path` being the kit's way to say it.
fn place(path: String) -> String {
    for (table, folder) in [("scripts/", "functions/"), ("mission_templates/", "missions/"), ("dialogs/", "talks/")] {
        if let Some(rest) = path.strip_prefix(table) {
            return format!("{folder}{rest}");
        }
    }
    if matches!(path.as_str(), "triggers.uw" | "simple_triggers.uw") { "map_events.uw".to_owned() } else { path }
}

fn write_file(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads every `layout::path_for` file of `root` back and compares its records with the atlas by id.
/// `parse` turns one record text into `(id, atlas value)` (records::parse today).
#[allow(clippy::type_complexity)] // public signature mirrors the records::parse callback
pub fn verify(
    atlas: &Atlas,
    schemas: &[Schema],
    root: &Path,
    parse: &mut dyn FnMut(&Schema, &str) -> Result<(String, Json), String>,
) -> Result<VerifySummary, String> {
    verify_with(atlas, schemas, root, parse, &mut |_, entry, value| *value == entry.value)
}

/// [`verify`] with the record comparison given: `same(schema, entry, parsed value)`. `uw new --check`
/// compares operation blocks as operations (`records::record_difference`).
#[allow(clippy::type_complexity)] // public signature mirrors the records::parse callback
pub fn verify_with(
    atlas: &Atlas,
    schemas: &[Schema],
    root: &Path,
    parse: &mut dyn FnMut(&Schema, &str) -> Result<(String, Json), String>,
    same: &mut dyn FnMut(&Schema, &Entry, &Json) -> bool,
) -> Result<VerifySummary, String> {
    let mut summary = VerifySummary::default();
    let fail = |summary: &mut VerifySummary, failure: String| {
        summary.failed += 1;
        if summary.first_failures.len() < FIRST_FAILURES {
            summary.first_failures.push(failure);
        }
    };
    let grouped = group_by_path(atlas, schemas);
    let expected: Vec<(&str, &Schema, &Entry)> =
        grouped.iter().flat_map(|(path, entries)| entries.iter().map(move |(schema, entry)| (path.as_str(), *schema, *entry))).collect();
    let mut found = vec![false; expected.len()];
    let mut places: HashMap<(&str, String), Vec<usize>> = HashMap::new();
    for (index, (_, schema, entry)) in expected.iter().enumerate() {
        places.entry((schema.kind.as_str(), record_id(schema, entry))).or_default().push(index);
    }
    summary.records = expected.len();

    // a record is looked for in every file: older projects have other folders than new ones
    let (mut files, mut errors) = (Vec::new(), Vec::new());
    load::collect_uw_files(root, &mut files, &mut errors);
    if let Some(error) = errors.first() {
        return Err(error.clone());
    }
    files.sort();
    let mut read = Vec::new();
    let sources = source::Sources::open(root, &files, Some(atlas));
    for file in &files {
        let pieces: Vec<talk::Piece> = split_records(sources.text(file).map_err(|error| sources.extended.placed(error))?).into_iter().map(|(start, text)| talk::Piece::new(start, text)).collect();
        read.push((file.strip_prefix(root).unwrap_or(file).display().to_string().replace('\\', "/"), pieces));
    }
    let nameless = read.iter_mut().flat_map(|(_, pieces)| pieces).filter(|piece| moments::is_moment(&piece.text));
    moments::Moments::open(root).number(&mut nameless.collect::<Vec<_>>());

    for (relative, pieces) in read {
        for talk::Piece { text: mut record, .. } in pieces {
            let word = record.split_whitespace().next().unwrap_or("").to_owned();
            let kind = kind_meant(&word);
            if kind != word {
                record = record.replacen(&word, kind, 1);
            }
            let Some(schema) = schemas.iter().find(|schema| schema.kind == kind) else {
                fail(&mut summary, format!("{relative}: there is no kind of record called `{word}`"));
                continue;
            };
            // A parties record carries the project-only `owner` and `lord` fields; they are not part
            // of the atlas value.
            if schema.table == "parties" {
                take_owner(&mut record);
                take_lord(&mut record);
            }
            // `name_<code>` lines are project-only too (T-113); they are not part of the atlas value.
            take_names(&mut record, schema);
            let (id, value) = match parse(schema, &record) {
                Ok(parsed) => parsed,
                Err(e) => {
                    fail(&mut summary, format!("{relative}: {e}"));
                    continue;
                }
            };
            let Some(known) = places.get(&(schema.kind.as_str(), id.clone())) else {
                fail(&mut summary, format!("{relative}: `{id}` is not in the atlas"));
                continue;
            };
            // The atlas may repeat an id (dialogs do), so every occurrence is matched once.
            let free: Vec<usize> = known.iter().copied().filter(|index| !found[*index]).collect();
            let Some(first) = free.first().copied() else {
                fail(&mut summary, format!("{relative}: `{id}` appears twice"));
                continue;
            };
            let exact = free.into_iter().find(|index| same(expected[*index].1, expected[*index].2, &value));
            found[exact.unwrap_or(first)] = true;
            match exact {
                Some(_) => summary.exact += 1,
                None => fail(&mut summary, format!("{relative}: `{id}`: the record no longer matches the atlas value")),
            }
        }
    }
    for ((relative, schema, entry), _) in expected.iter().zip(&found).filter(|(_, found)| !**found) {
        fail(&mut summary, format!("{relative}: `{}` is missing from the file", record_id(schema, entry)));
    }
    Ok(summary)
}

/// The records of one project file, split where the braces close (a record may hold nested blocks);
/// `//` comment lines and the blank lines between records are dropped. Each record carries its
/// 1-based first line in the file, so a parse error can point at the file instead of the record.
pub fn split_records(text: &str) -> Vec<(usize, String)> {
    let mut records = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut start = 0usize;
    for (index, line) in text.lines().enumerate() {
        if depth <= 0 && current.is_empty() && (line.trim().is_empty() || line.trim_start().starts_with("//")) {
            continue;
        }
        if current.is_empty() {
            start = index + 1;
        }
        current.push_str(line);
        current.push('\n');
        scan_braces(line, &mut depth, &mut in_string);
        if depth <= 0 {
            records.push((start, std::mem::take(&mut current)));
            depth = 0;
            in_string = false;
        }
    }
    // A file that ends inside a record still hands the text over, so `parse` can name the problem.
    if !current.is_empty() {
        records.push((start, current));
    }
    records
}

/// Counts the braces of a line, ignoring the ones inside a quoted string or a `//` comment.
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

/// The record alone, without what its card says beyond the kit's own fields, for an editor that checks it.
pub fn bare(piece: &talk::Piece, schema: &Schema) -> String {
    let mut record = piece.text.clone();
    if schema.table == "parties" {
        take_owner(&mut record);
        take_lord(&mut record);
    }
    place::take(&mut record);
    take_names(&mut record, schema);
    cards::take(&mut record, schema, piece.card);
    record
}

/// The words of a card that are no field of the kit's: the line of each (from 1), and code that can only be read when
/// there is such a word for the thing.
/// `-1` stands for the value: every field takes that, a thing's as `none`.
pub fn beyond(piece: &talk::Piece, schema: &Schema) -> Vec<(usize, String)> {
    let mut record = piece.text.clone();
    if schema.table == "parties" {
        take_owner(&mut record);
        take_lord(&mut record);
    }
    place::take(&mut record);
    take_names(&mut record, schema);
    let id = record.split_whitespace().nth(1).unwrap_or_default().trim_end_matches('{').to_owned();
    let given = cards::take(&mut record, schema, piece.card);
    given.iter().filter(|given| !cards::is_told(piece.card, &given.word)).map(|given| (given.line + 1, cards::code_of(&schema.table, &id, &given.word, "-1"))).collect()
}

/// Takes the project-only `owner` field out of a parties record, blanking its line so the record's
/// own line numbers still point at the file. `None` when the record has no owner line.
pub(crate) fn take_owner(record: &mut String) -> Option<(String, usize)> {
    take_line(record, "owner ")
}

/// Takes the line that begins with `head` out of a record, blanking it.
fn take_line(record: &mut String, head: &str) -> Option<(String, usize)> {
    if !record.contains(head) {
        return None;
    }
    let mut taken: Option<(String, usize)> = None;
    let mut kept = String::with_capacity(record.len());
    let mut depth = 0i32;
    let mut in_string = false;
    for (line_number, line) in record.split_inclusive('\n').enumerate() {
        let trimmed = line.trim_start();
        if taken.is_none() && depth == 1 && trimmed.starts_with(head) {
            let value = trimmed[head.len()..].split_whitespace().next().unwrap_or("").to_owned();
            taken = Some((value, line_number));
            kept.push('\n');
        } else {
            kept.push_str(line);
        }
        scan_braces(line, &mut depth, &mut in_string);
    }
    if taken.is_some() {
        *record = kept;
    }
    taken
}

/// Takes the project-only `lord` field out of a parties record, blanking its line so the record's
/// own line numbers still point at the file. `None` when the record has no lord line; the value is
/// the lord's game name or kit reference, or `auto` (the game assigns one).
pub(crate) fn take_lord(record: &mut String) -> Option<(String, usize)> {
    take_line(record, "lord ")
}

/// One project-only `lord` line (T-116): the lord who holds a center at game start.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LordLine {
    /// Full party id (`p_town_6`).
    pub party: String,
    /// Full troop id (`trp_kingdom_1_lord`); `None` for `lord auto`.
    pub troop: Option<String>,
    /// The project file the line sits in, for an error message.
    pub file: String,
    /// The 1-based line in that file.
    pub line: usize,
}

/// One project-only `name_<code> "…"` line (T-113): the record's text in one language.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LanguageName {
    /// The atlas table the record belongs to (`parties`).
    pub table: String,
    /// The full kit id (`p_town_6`), the translation key.
    pub id: String,
    /// The language folder code (`tr`, `de`, …).
    pub language: String,
    /// What the project wants the record called in that language.
    pub text: String,
}

/// Takes the project-only `name_<code> "…"` lines out of a record (T-113): the record's text in one
/// language, the code being letters only. A line whose value is not a quoted string, or whose word is
/// a schema field, is left in place so the schema parser reports it instead of it vanishing silently.
/// Each taken line is blanked, so the record's own line numbers still point at the file.
pub(crate) fn take_names(record: &mut String, schema: &Schema) -> Vec<(String, String)> {
    if !record.contains("name_") {
        return Vec::new();
    }
    let mut taken = Vec::new();
    let mut kept = String::with_capacity(record.len());
    let mut depth = 0i32;
    let mut in_string = false;
    for line in record.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if depth == 1
            && let Some((language, text)) = name_line(trimmed)
                && !schema.fields.iter().any(|field| field.name == format!("name_{language}")) {
                    taken.push((language, text));
                    kept.push('\n');
                    scan_braces(line, &mut depth, &mut in_string);
                    continue;
                }
        kept.push_str(line);
        scan_braces(line, &mut depth, &mut in_string);
    }
    if !taken.is_empty() {
        *record = kept;
    }
    taken
}

/// `name_<code> "<text>"` (a trailing `//` comment is allowed) as `(code, text)`.
fn name_line(trimmed: &str) -> Option<(String, String)> {
    let rest = trimmed.strip_prefix("name_")?;
    let end = rest.find(|c: char| !c.is_ascii_alphabetic())?;
    if end == 0 {
        return None;
    }
    let language = &rest[..end];
    let (text, after) = quoted(rest[end..].trim_start())?;
    let after = after.trim_start();
    if after.is_empty() || after.starts_with("//") {
        Some((language.to_owned(), text))
    } else {
        None
    }
}

/// One quoted string at the start of `text`, with what follows it; `\"`, `\\` and `\n` are read.
fn quoted(text: &str) -> Option<(String, &str)> {
    let mut chars = text.char_indices();
    match chars.next()? {
        (_, '"') => {}
        _ => return None,
    }
    let mut out = String::new();
    while let Some((index, c)) = chars.next() {
        match c {
            '"' => return Some((out, &text[index + 1..])),
            '\\' => match chars.next()?.1 {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                other => out.push(other),
            },
            _ => out.push(c),
        }
    }
    None
}

/// The relative path of every record, in atlas order: the exporter writes one file per path.
fn group_by_path<'a>(atlas: &'a Atlas, schemas: &'a [Schema]) -> BTreeMap<String, Vec<(&'a Schema, &'a Entry)>> {
    let mut files: BTreeMap<String, Vec<(&Schema, &Entry)>> = BTreeMap::new();
    for schema in schemas {
        let Some(table) = atlas.tables.get(&schema.table) else { continue };
        let mut talks = if schema.table == "dialogs" { layout::dialog_files(atlas) } else { HashMap::new() };
        for entry in &table.entries {
            let path = talks.remove(&entry.index).unwrap_or_else(|| layout::path_for(atlas, schema, entry));
            files.entry(place(path)).or_default().push((schema, entry));
        }
    }
    files
}

/// The id a record is printed with: the atlas id without the schema's prefix (records::print does
/// the same; the helper there is private). Tables without ids use the record's index.
fn record_id(schema: &Schema, entry: &Entry) -> String {
    match entry.id.as_deref().or(entry.name.as_deref()) {
        Some(id) if !id.is_empty() => id.strip_prefix(&schema.id_prefix).unwrap_or(id).to_owned(),
        _ => entry.index.to_string(),
    }
}

/// `// <display name> — <short Turkish description>`; `None` when neither is known.
fn comment(schema: &Schema, entry: &Entry, descriptions: &HashMap<String, String>) -> Option<String> {
    let clean = |text: &str| text.replace(['\n', '\r'], " ");
    // the line below says the id already
    let name = display_name(schema, entry).filter(|name| *name != record_id(schema, entry)).map(|name| clean(&name));
    let description = entry
        .id
        .as_deref()
        .and_then(|id| descriptions.get(id))
        .or_else(|| {
            let name = entry.name.as_deref()?;
            descriptions.get(&format!("{}{name}", schema.id_prefix))
        })
        .map(|text| clean(text));
    match (name, description) {
        (Some(name), Some(description)) => Some(format!("// {name} — {description}")),
        (Some(name), None) => Some(format!("// {name}")),
        (None, Some(description)) => Some(format!("// {description}")),
        (None, None) => None,
    }
}

/// party id -> faction id, from the `game_start` script and the scripts it calls directly (one
/// level). Empty when the atlas has no `call_script` op (a tiny test atlas).
fn owners(atlas: &Atlas) -> HashMap<String, String> {
    let mut owners = HashMap::new();
    let Some(code) = atlas.op("call_script").map(|op| op.code) else {
        return owners;
    };
    let mut called: Vec<String> = Vec::new();
    for entry in atlas.entries_named("scripts", GAME_START) {
        let Some(ops) = script_body(entry) else { continue };
        for (target, party, faction) in calls(&ops, code) {
            if OWNER_SCRIPTS.contains(&target) {
                owner_pair(party, faction, &mut owners);
            } else if target.starts_with("script_") && !called.iter().any(|seen| seen == target) {
                called.push(target.to_owned());
            }
        }
    }
    for id in called {
        let Some(("scripts", entry)) = atlas.entry_by_id(&id) else { continue };
        let Some(ops) = script_body(entry) else { continue };
        for (target, party, faction) in calls(&ops, code) {
            if OWNER_SCRIPTS.contains(&target) {
                owner_pair(party, faction, &mut owners);
            }
        }
    }
    owners
}

/// party id -> lord troop id, from the `game_start` script and the scripts it calls directly (one
/// level). The Native call is `call_script script_give_center_to_lord <party> <troop> 0`.
fn lords(atlas: &Atlas) -> HashMap<String, String> {
    let mut lords = HashMap::new();
    let Some(code) = atlas.op("call_script").map(|op| op.code) else {
        return lords;
    };
    let mut called: Vec<String> = Vec::new();
    for entry in atlas.entries_named("scripts", GAME_START) {
        let Some(ops) = script_body(entry) else { continue };
        for (target, party, troop) in calls(&ops, code) {
            if target == LORD_SCRIPT {
                lord_pair(party, troop, &mut lords);
            } else if target.starts_with("script_") && !called.iter().any(|seen| seen == target) {
                called.push(target.to_owned());
            }
        }
    }
    for id in called {
        let Some(("scripts", entry)) = atlas.entry_by_id(&id) else { continue };
        let Some(ops) = script_body(entry) else { continue };
        for (target, party, troop) in calls(&ops, code) {
            if target == LORD_SCRIPT {
                lord_pair(party, troop, &mut lords);
            }
        }
    }
    lords
}

/// The operation block of a scripts entry (`module_scripts.py:22`: name, body).
fn script_body(entry: &Entry) -> Option<Vec<crate::RawOp>> {
    crate::parse_ops(crate::items(&entry.value)?.get(1)?)
}

/// The `(called script, first operand, second operand)` of every `call_script` with three string
/// operands.
fn calls<'a>(ops: &'a [crate::RawOp], code: u64) -> impl Iterator<Item = (&'a str, &'a str, &'a str)> + 'a {
    ops.iter().filter(move |op| op.code == code).filter_map(|op| match op.args.as_slice() {
        [crate::RawArg::Str(target), crate::RawArg::Str(first), crate::RawArg::Str(second), ..] => {
            Some((target.as_str(), first.as_str(), second.as_str()))
        }
        _ => None,
    })
}

/// Adds `party -> faction` when the two operands are literal kit references.
fn owner_pair(party: &str, faction: &str, owners: &mut HashMap<String, String>) {
    if party.starts_with("p_") && faction.starts_with("fac_") {
        owners.insert(party.to_owned(), faction.to_owned());
    }
}

/// Adds `party -> lord` when the two operands are literal kit references.
fn lord_pair(party: &str, troop: &str, lords: &mut HashMap<String, String>) {
    if party.starts_with("p_") && troop.starts_with("trp_") {
        lords.insert(party.to_owned(), troop.to_owned());
    }
}

/// Who the game gives each town, castle and village to when it starts: party to `owner` and `lord`, by their
/// kit references.
pub fn given_at_start(atlas: &Atlas) -> BTreeMap<String, Vec<(&'static str, String)>> {
    let mut out: BTreeMap<String, Vec<(&'static str, String)>> = BTreeMap::new();
    for (word, given) in [("owner", owners(atlas)), ("lord", lords(atlas))] {
        given.into_iter().for_each(|(party, to)| out.entry(party).or_default().push((word, to)));
    }
    out
}

/// `owner <faction>  // who gets it at game start (game_start script); change it here`: the
/// project's game name for the faction (`swadia`) when it has one, the kit id (`fac_kingdom_1`)
/// otherwise.
fn owner_line(atlas: &Atlas, owners: &HashMap<String, String>, entry: &Entry) -> Option<String> {
    let faction = owners.get(entry.id.as_deref()?)?;
    let owner = atlas.game_name(faction).unwrap_or(faction);
    Some(format!("owner {owner}  // who gets it at game start (game_start script); change it here"))
}

/// `lord <game name>  // …` for a center: the lord the `game_start` script gives it to, or `auto`
/// (the game assigns one of the owner's lords).
fn lord_line(atlas: &Atlas, lords: &HashMap<String, String>, entry: &Entry) -> String {
    const COMMENT: &str = "  // who holds it at game start; auto = the game picks one";
    match entry.id.as_deref().and_then(|id| lords.get(id)) {
        Some(troop) => {
            let lord = atlas.game_name(troop).unwrap_or(troop);
            format!("lord {lord}{COMMENT}")
        }
        None => format!("lord auto{COMMENT}"),
    }
}

/// True for the party sub-folders that hold centers (`parties/towns/…`, `parties/castles/…`,
/// `parties/villages/…`).
fn is_center(relative: &str) -> bool {
    ["parties/towns/", "parties/castles/", "parties/villages/"]
        .iter()
        .any(|folder| relative.starts_with(folder))
}

/// One `owner` line the build applied to a `game_start` give-center call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerChange {
    /// Party reference (`p_town_1`).
    pub party: String,
    /// The faction the call gave the center to (`fac_kingdom_1`).
    pub from: String,
    /// The faction from the project's `owner` line (`fac_kingdom_4`).
    pub to: String,
}

/// Rewrites the `game_start` give-center calls from the project's `owner` lines (full party and
/// faction references). A center with an owner line but no call is an error: never a silent add.
pub fn apply_owners(
    atlas: &Atlas,
    records: &mut BTreeMap<String, Vec<Json>>,
    owners: &BTreeMap<String, String>,
) -> Result<Vec<OwnerChange>, Vec<String>> {
    if owners.is_empty() {
        return Ok(Vec::new());
    }
    let Some(code) = atlas.op("call_script").map(|op| op.code) else {
        return Err(owners.keys().map(|party| missing_owner_call(party)).collect());
    };
    // (record, statement, party, faction) of every call that gives a center to a faction, in
    // `game_start` and in the scripts it calls directly: the same scan the owner lines come from.
    let mut calls: Vec<(usize, usize, String, String)> = Vec::new();
    {
        let Some(scripts) = records.get("scripts") else {
            return Err(owners.keys().map(|party| missing_owner_call(party)).collect());
        };
        let starts: Vec<usize> = (0..scripts.len())
            .filter(|&index| {
                crate::items(&scripts[index]).and_then(|items| items.first()).and_then(Json::as_str)
                    == Some(GAME_START)
            })
            .collect();
        let mut called: Vec<usize> = Vec::new();
        for &index in &starts {
            for (statement, target, first, second) in script_calls(&scripts[index], code) {
                if OWNER_SCRIPTS.contains(&target.as_str()) {
                    calls.push((index, statement, first, second));
                } else if target.starts_with("script_")
                    && let Some(("scripts", entry)) = atlas.entry_by_id(&target)
                        && !called.contains(&entry.index) {
                            called.push(entry.index);
                        }
            }
        }
        for index in called {
            let Some(value) = scripts.get(index) else { continue };
            for (statement, target, first, second) in script_calls(value, code) {
                if OWNER_SCRIPTS.contains(&target.as_str()) {
                    calls.push((index, statement, first, second));
                }
            }
        }
    }

    let mut wanted: Vec<Option<String>> = vec![None; calls.len()];
    let mut new: Vec<(usize, usize, String, String)> = Vec::new();
    let mut errors = Vec::new();
    let mut changes = Vec::new();
    for (party, faction) in owners {
        let matches: Vec<usize> =
            calls.iter().enumerate().filter(|(_, call)| &call.2 == party).map(|(index, _)| index).collect();
        if matches.is_empty() {
            // a town or castle the project adds is given away behind Native's own
            let id = party.strip_prefix("p_").unwrap_or(party);
            let at = |name: &str| records.get("parties")?.iter().position(|value| crate::items(value).and_then(|items| items.first()).and_then(Json::as_str) == Some(name));
            let village = at("village_1").zip(at(id)).is_some_and(|(first, own)| own >= first);
            match calls.last() {
                Some(last) if atlas.entry_by_id(party).is_none() && !village => new.push((last.0, last.1 + 1 + new.len(), party.clone(), faction.clone())),
                _ if village => errors.push(format!("{party}: a village belongs to who holds the nearest town or castle; take its `owner` line out")),
                _ => errors.push(missing_owner_call(party)),
            }
            continue;
        }
        let from = calls[matches[0]].3.clone();
        if &from != faction {
            for &index in &matches {
                wanted[index] = Some(faction.clone());
            }
            changes.push(OwnerChange { party: party.clone(), from, to: faction.clone() });
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let scripts = records.get_mut("scripts").expect("present when calls were found");
    for (index, call) in calls.iter().enumerate() {
        let Some(to) = wanted[index].as_ref() else { continue };
        if let Some(Json::Array(parts)) =
            script_statements_mut(&mut scripts[call.0]).and_then(|statements| statements.get_mut(call.1))
            && parts.len() > 3 {
                parts[3] = Json::String(to.clone());
            }
    }
    for (script, at, party, faction) in new {
        if let Some(statements) = script_statements_mut(&mut scripts[script]) {
            statements.insert(at, serde_json::json!([code, OWNER_SCRIPTS[0], party, faction]));
        }
    }
    Ok(changes)
}

/// Rewrites the `game_start` `script_give_center_to_lord` calls from the project's `lord` lines and
/// each center's owner: a named lord rewrites (or, for a center without one, adds) the call, and
/// `auto` removes it so the game assigns one. A project that still names the old lord after the
/// owner changed to another faction is treated as `auto` and gets a Turkish notice; any other
/// chosen lord must belong to the owner's faction. Those notices are returned for the build to
/// print; a bad lord line is an error.
pub fn apply_lords(
    atlas: &Atlas,
    records: &mut BTreeMap<String, Vec<Json>>,
    center_owners: &BTreeMap<String, String>,
    wanted: &[LordLine],
) -> Result<Vec<String>, Vec<String>> {
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let Some(code) = atlas.op("call_script").map(|op| op.code) else {
        return Ok(Vec::new());
    };
    let original_lords = lords(atlas);
    let original_owners = owners(atlas);
    // (record, statement, party, troop) of every give-center-to-lord call, in `game_start` and in
    // the scripts it calls directly: the same scan the lord lines come from.
    let mut calls: Vec<(usize, usize, String, String)> = Vec::new();
    let game_start: Option<usize>;
    {
        let Some(scripts) = records.get("scripts") else {
            return Ok(Vec::new());
        };
        let starts: Vec<usize> = (0..scripts.len())
            .filter(|&index| {
                crate::items(&scripts[index]).and_then(|items| items.first()).and_then(Json::as_str)
                    == Some(GAME_START)
            })
            .collect();
        game_start = starts.first().copied();
        let mut called: Vec<usize> = Vec::new();
        for &index in &starts {
            for (statement, target, first, second) in script_calls(&scripts[index], code) {
                if target == LORD_SCRIPT {
                    calls.push((index, statement, first, second));
                } else if target.starts_with("script_")
                    && let Some(("scripts", entry)) = atlas.entry_by_id(&target)
                        && !called.contains(&entry.index) {
                            called.push(entry.index);
                        }
            }
        }
        for index in called {
            let Some(value) = scripts.get(index) else { continue };
            for (statement, target, first, second) in script_calls(value, code) {
                if target == LORD_SCRIPT {
                    calls.push((index, statement, first, second));
                }
            }
        }
    }

    let mut remove: Vec<(usize, usize)> = Vec::new();
    let mut add: Vec<(String, String)> = Vec::new();
    let mut notices = Vec::new();
    let mut errors = Vec::new();
    for line in wanted {
        let Some(want) = line.troop.as_deref() else {
            // `lord auto`: the game picks one, so the explicit call goes.
            remove.extend(calls.iter().filter(|call| call.2 == line.party).map(|call| (call.0, call.1)));
            continue;
        };
        let Some(owner) = center_owners.get(&line.party) else {
            // Without an owner line there is no faction to check the lord against.
            write_lord(&calls, records, line, want, &mut add);
            continue;
        };
        let Some(faction) = troop_faction(atlas, want) else {
            write_lord(&calls, records, line, want, &mut add);
            continue;
        };
        if &faction != owner {
            let still_old_lord = original_lords.get(&line.party).is_some_and(|old| old == want);
            if still_old_lord {
                // The project did not choose this lord. A changed owner makes it foreign: the game
                // assigns one instead; an unchanged owner keeps the call exactly as it was.
                if original_owners.get(&line.party) != Some(owner) {
                    remove.extend(calls.iter().filter(|call| call.2 == line.party).map(|call| (call.0, call.1)));
                    notices.push(foreign_lord_notice(atlas, line, want, owner));
                }
            } else {
                errors.push(foreign_lord_error(atlas, line, want, owner));
            }
            continue;
        }
        write_lord(&calls, records, line, want, &mut add);
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    remove.sort_unstable();
    remove.dedup();
    let scripts = records.get_mut("scripts").expect("present when calls were found");
    for &(index, statement) in remove.iter().rev() {
        if let Some(statements) = script_statements_mut(&mut scripts[index])
            && statement < statements.len() {
                statements.remove(statement);
            }
    }
    if !add.is_empty()
        && let Some(index) = game_start
            && let Some(statements) = scripts.get_mut(index).and_then(script_statements_mut) {
                let at = lord_insertion_point(statements, code);
                for (offset, (party, troop)) in add.into_iter().enumerate() {
                    statements.insert(at + offset, json!([code, LORD_SCRIPT, party, troop, 0]));
                }
            }
    Ok(notices)
}

/// Writes one chosen lord: rewrite every existing call for the center, or remember a new call.
fn write_lord(
    calls: &[(usize, usize, String, String)],
    records: &mut BTreeMap<String, Vec<Json>>,
    line: &LordLine,
    troop: &str,
    add: &mut Vec<(String, String)>,
) {
    let existing: Vec<(usize, usize)> =
        calls.iter().filter(|call| call.2 == line.party).map(|call| (call.0, call.1)).collect();
    if existing.is_empty() {
        add.push((line.party.clone(), troop.to_owned()));
    } else {
        for (script, statement) in existing {
            rewrite_troop(records, script, statement, troop);
        }
    }
}

/// Puts `troop` in the 4th operand (the lord) of one `call_script` statement.
fn rewrite_troop(records: &mut BTreeMap<String, Vec<Json>>, script: usize, statement: usize, troop: &str) {
    if let Some(Json::Array(parts)) = records
        .get_mut("scripts")
        .and_then(|scripts| scripts.get_mut(script))
        .and_then(script_statements_mut)
        .and_then(|statements| statements.get_mut(statement))
        && parts.len() > 3 {
            parts[3] = Json::String(troop.to_owned());
        }
}

/// Where a new `script_give_center_to_lord` call goes: before `script_assign_lords_to_empty_centers`,
/// else right after the last lord call, else at the end of the script.
fn lord_insertion_point(statements: &[Json], code: u64) -> usize {
    if let Some(index) = statements
        .iter()
        .position(|statement| call_target(statement, code) == Some(ASSIGN_LORDS_SCRIPT))
    {
        return index;
    }
    statements
        .iter()
        .rposition(|statement| call_target(statement, code) == Some(LORD_SCRIPT))
        .map_or(statements.len(), |index| index + 1)
}

/// The called script of a `call_script` statement, if the statement is one.
fn call_target(statement: &Json, code: u64) -> Option<&str> {
    let parts = crate::items(statement)?;
    if parts.first()?.as_u64()? != code {
        return None;
    }
    parts.get(1)?.as_str()
}

/// The faction reference of a troop (`module_troops.py:19`, the 7th value). The atlas stores the
/// faction table index; a string value is already a reference.
fn troop_faction(atlas: &Atlas, troop: &str) -> Option<String> {
    let (_, entry) = atlas.entry_by_id(troop)?;
    let value = crate::items(&entry.value)?.get(6)?;
    let index = match value {
        Json::String(text) => text.parse::<usize>().ok(),
        other => other.as_u64().map(|index| index as usize),
    };
    match index {
        Some(index) => {
            atlas.tables.get("factions")?.entries.iter().find(|entry| entry.index == index)?.id.clone()
        }
        None => value.as_str().map(str::to_owned),
    }
}

/// The name a player sees for a record (the 2nd tuple item), else its id.
fn record_display(atlas: &Atlas, id: &str) -> String {
    let Some((_, entry)) = atlas.entry_by_id(id) else { return id.to_owned() };
    let Some(values) = crate::items(&entry.value) else { return id.to_owned() };
    values.get(1).and_then(Json::as_str).unwrap_or(id).to_owned()
}

/// The faction name as the message shows it: the game name (`vaegirs`) capitalised, else the kit
/// reference.
fn faction_label(atlas: &Atlas, faction: &str) -> String {
    let name = atlas.game_name(faction).unwrap_or(faction);
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// `Vaegirs` -> `Vaegir`, for the "bir Vaegir lordu atayacak" half of the Turkish notice.
fn faction_person(label: &str) -> &str {
    label.strip_suffix('s').unwrap_or(label)
}

/// The Turkish notice for an owner change that leaves the old, now foreign lord in place.
fn foreign_lord_notice(atlas: &Atlas, line: &LordLine, troop: &str, owner: &str) -> String {
    let town = record_display(atlas, &line.party);
    let lord = record_display(atlas, troop);
    let lord_faction = troop_faction(atlas, troop).map(|faction| faction_label(atlas, &faction)).unwrap_or_default();
    let owner_label = faction_label(atlas, owner);
    format!(
        "{town}: lordu {lord} ({lord_faction}) yeni sahibe ({owner_label}) uymuyor; oyun bir {} lordu \
         atayacak. Kendin seçmek için: lord <ad>",
        faction_person(&owner_label)
    )
}

/// The Turkish error for a chosen lord who does not belong to the center's owner.
fn foreign_lord_error(atlas: &Atlas, line: &LordLine, troop: &str, owner: &str) -> String {
    let town = record_display(atlas, &line.party);
    let lord = record_display(atlas, troop);
    let lord_faction = troop_faction(atlas, troop).map(|faction| faction_label(atlas, &faction)).unwrap_or_default();
    let owner_label = faction_label(atlas, owner);
    format!(
        "{}: line {}: {town}: lordu {lord} ({lord_faction}) sahibine ({owner_label}) uymuyor; lord \
         satırını düzelt",
        line.file, line.line
    )
}

/// Every three-operand `call_script` in a script value: `(statement index, target, first, second)`.
fn script_calls(value: &Json, code: u64) -> Vec<(usize, String, String, String)> {
    let Some(statements) = crate::items(value).and_then(|items| items.get(1)).and_then(crate::items) else {
        return Vec::new();
    };
    statements
        .iter()
        .enumerate()
        .filter_map(|(index, statement)| {
            let parts = crate::items(statement)?;
            if parts.first()?.as_u64()? != code {
                return None;
            }
            Some((
                index,
                parts.get(1)?.as_str()?.to_owned(),
                parts.get(2)?.as_str()?.to_owned(),
                parts.get(3)?.as_str()?.to_owned(),
            ))
        })
        .collect()
}

/// The statement list of a script value, for rewriting.
fn script_statements_mut(value: &mut Json) -> Option<&mut Vec<Json>> {
    let items = match value {
        Json::Array(items) => items,
        Json::Object(map) => map.get_mut("list")?.as_array_mut()?,
        _ => return None,
    };
    match items.get_mut(1)? {
        Json::Array(statements) => Some(statements),
        Json::Object(map) => map.get_mut("list")?.as_array_mut(),
        _ => None,
    }
}

/// The Turkish error for an `owner` line whose center the `game_start` script never gives.
fn missing_owner_call(party: &str) -> String {
    format!(
        "{party}: `owner` satırı var ama game_start betiğinde bu merkezi veren bir çağrı yok \
         (sessizce eklenmez)"
    )
}

/// The record's own `name` field when it holds a string (the name a player sees), else the atlas
/// entry's name.
fn display_name(schema: &Schema, entry: &Entry) -> Option<String> {
    let index = schema.fields.iter().position(|field| field.name == "name");
    let from_value = index
        .and_then(|index| crate::items(&entry.value)?.get(index)?.as_str().map(str::to_owned));
    from_value.or_else(|| entry.name.clone().filter(|name| !name.is_empty()))
}

/// Turkish short descriptions: full atlas id -> `kisa` text, from every `kit-meta/aciklama/*.json`
/// (`ops.json` describes operations, not records). A missing folder gives an empty map.
fn descriptions() -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(dir) = std::env::current_dir()
        .ok()
        .and_then(|cwd| cwd.ancestors().map(|dir| dir.join(DESCRIPTIONS_REL)).find(|path| path.is_dir()))
    else {
        return map;
    };
    let Ok(entries) = std::fs::read_dir(&dir) else { return map };
    for file in entries.flatten() {
        let path = file.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        if path.file_stem().and_then(|stem| stem.to_str()) == Some("ops") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Ok(Json::Object(records)) = serde_json::from_str::<Json>(&text) else { continue };
        for (id, value) in records {
            if let Some(short) = value.get("kisa").and_then(Json::as_str)
                && !short.is_empty() {
                    map.insert(id, short.to_owned());
                }
        }
    }
    map
}

/// The `[languages.<code>]` rules a project may set in `uw.toml` (T-113).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LanguageRule {
    /// `town_suffix`: the suffix a town/castle/village name gets (T-094).
    pub town_suffix: Option<String>,
    /// Endings to remove from every translation of this language (`[" Şehri", " Kalesi"]`).
    pub strip_suffix: Vec<String>,
    /// Endings to add to every translation of this language.
    pub add_suffix: Vec<String>,
}

/// Every `[languages.<code>]` section of the project's `uw.toml`, keyed by the language folder name
/// (`tr`). A folder without `uw.toml` has no rules; a broken file, or a suffix rule that is not a list
/// of strings, is an error, so a typo cannot silently do nothing.
pub fn language_rules(dir: &Path) -> Result<BTreeMap<String, LanguageRule>, String> {
    let path = dir.join("uw.toml");
    if !path.is_file() {
        return Ok(BTreeMap::new());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let value: toml::Value = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut found = BTreeMap::new();
    for (language, section) in value.get("languages").and_then(toml::Value::as_table).into_iter().flatten() {
        let rule = LanguageRule {
            town_suffix: section.get("town_suffix").and_then(toml::Value::as_str).map(str::to_owned),
            strip_suffix: string_list(section, "strip_suffix", language, &path)?,
            add_suffix: string_list(section, "add_suffix", language, &path)?,
        };
        if rule != LanguageRule::default() {
            found.insert(language.clone(), rule);
        }
    }
    Ok(found)
}

/// One `[languages.<code>]` key that must be a list of strings.
fn string_list(section: &toml::Value, key: &str, language: &str, path: &Path) -> Result<Vec<String>, String> {
    let Some(value) = section.get(key) else { return Ok(Vec::new()) };
    let message = || format!("{}: [languages.{language}] {key} must be a list of strings", path.display());
    value
        .as_array()
        .ok_or_else(message)?
        .iter()
        .map(|item| item.as_str().map(str::to_owned).ok_or_else(message))
        .collect()
}

/// The per-language town suffix a project may set (T-094):
/// `[languages.<lang>] town_suffix = "..."` in `uw.toml`. A folder without `uw.toml` has no
/// setting; a broken file is an error, so a typo cannot silently do nothing.
pub fn town_suffixes(dir: &Path) -> Result<BTreeMap<String, String>, String> {
    Ok(language_rules(dir)?
        .into_iter()
        .filter_map(|(language, rule)| Some((language, rule.town_suffix?)))
        .collect())
}

/// `uw.lock` (the record order), `uw.toml` (the folder is an export, not a compiled project yet)
/// and the Turkish `README.md`.
fn write_metadata(atlas: &Atlas, schemas: &[Schema], out: &Path) -> Result<(), String> {
    let mut toml_text = String::from(
        "# All of Native as UW text. Change any line, then run `uw build` in this folder.\n\
         base = \"native-export\"\n\
         native_text = 3   # how the code in this folder is written; do not change\n",
    );
    if let Some(hash) = &atlas.kit_hash {
        toml_text.push_str(&format!("kit_hash = \"{hash}\"\n"));
    }
    std::fs::write(out.join("uw.toml"), toml_text).map_err(|e| format!("{}: {e}", out.join("uw.toml").display()))?;
    load::write_lock(atlas, schemas, out)?;
    std::fs::write(out.join("README.md"), README).map_err(|e| format!("{}: {e}", out.join("README.md").display()))?;
    Ok(())
}

/// Is the code of this project written in the second way (`uw_core::native`) or a later one, or in the first?
pub fn is_second_text(dir: &Path) -> bool {
    text_version(dir) >= 2
}

/// Does this project use UW's own names for the kit's variables and numbers (`talk_troop`, not `g_talk_troop`)?
pub fn has_own_names(dir: &Path) -> bool {
    text_version(dir) >= 3
}

fn text_version(dir: &Path) -> i64 {
    let text = std::fs::read_to_string(dir.join("uw.toml")).unwrap_or_default();
    let value = toml::from_str::<toml::Value>(&text).ok();
    value.and_then(|value| value.get("native_text")?.as_integer()).unwrap_or(1)
}

/// Short: what the folder is, how to build it, where things are.
const README: &str = "\
# Native, UW diliyle

Warband'ın **bütün Native modülü** burada, düz yazı. Bir satırı değiştir, kaydet, bu klasörde `uw build` yaz;
oyunun açılış penceresinden modu seç. `uw new --check .` neyi değiştirdiğini ve hataları söyler, kurmaz.

- `functions/`: oyunun kuralları (`give_center_to_lord` bir kaleyi bir lorda verir)
- `talks/`, `menus/`: konuşmalar ve haritadaki menüler; `map_events.uw`: haritada belli aralıkla olanlar
- `missions/`: savaş, kuşatma, şehir gezme; `troops/`, `parties/`, `factions/`, `items/`: oyundakiler (bir krallığın her şeyi tek kartta: `factions/swadia.uw`)
- `strings.uw`, `languages/`: yazılar ve çevirileri; `names.uw`: okunur adlar (`praven` = `p_town_6`)

Her şey herhangi bir `.uw` dosyasına yazılır; silmek için dosyadan sil:

    talk start with RamunTheSlaveTrader when Player.gold > 1000;
    begin
      say 'Hoş geldin, {playername}.';
      reply 'Bana bir at ver.' do
      begin
        Player.addItem(Hunter);
        say 'Al, senin olsun.';
      end;
      reply 'Hoşça kal.' do
        close;
    end;

    every 24 hours do
      Player.addGold(50);

    procedure Pay(who, days);
    begin
      who.removeGold(wage * days);
    end;

Oyunda olana kendi dosyandan eklersin (`extend menu`, `extend troop`, `extend procedure` …):

    extend menu Camp;
    begin
      option TellFortune 'Falına bak.' do
        message('Yolun açık.');
    end;

Var olana benzeyen yeni bir şey iki satırdır; yazmadığın her şey ötekinden gelir:

    troop RedGuard like SwadianFootman;
    begin name := 'Red Guard'; level := 25; end;

Birbirine benzeyen şeyler yapacaksan kendi kart türünü bir kez tarif et; `Self` yapılan karttır:

    card Guard(nick, wage := 10);
    begin
      troop Self;
      begin
        name := '{Self.nick}';
        level := 12;
        faction := Commoners;
      end;
      every 24 hours do
        Player.removeGold(Self.wage);
    end;

    guard RedJack;
    begin
      nick := 'Red Jack';
    end;

Kartların numarayla da sorulur: `Guard.count` kaç tane, `Guard[n].wage` n'inci ne diyor, `Guard[n]` kartın kendisi:

    for n := 1 to Guard.count do
      message('{Guard[n]}: {Guard[n].wage}');

Oyundaki şeylere kendi bilgini eklersin (kayıtla saklanır, 0'dan başlar), modun kendi listelerini `var` ile açarsın:

    record Town;
      warehouse: integer;
      keeper: Troop;
      stock: array[1..5] of integer;
    end;

    var prices: array[1..20] of integer;

Sonra her yerde `Praven.warehouse := 3;`, `Praven.stock[2] += 1;`, `if Praven.keeper = none then`. Numaraları
`fields.lock` tutar; onu silme, kayıtlı oyunlar ona bağlıdır.

Oyuna yeni bir şey tek kartla gelir; kartın gerisini (sahneler, dükkâncılar, yazılar, bayrak sırası) UW tamamlar:

    town MyTown;
    begin
      name := 'My Town';
      owner := Swadia;
      initialCoordinates := (-60, 20);
    end;

Böyle kartlar: `kingdom`, `king`, `lord`, `lady`, `companion`, `town`, `castle`, `village`. Neler yazılabildiği oyunun
kendi kartlarında durur (`factions/swadia.uw`, `troops/companions/borcha.uw`). Kendi resmin: klasöre koy, adını yaz:
`arms := 'my_arms.png';`. Ana menünün arkası ve oyunun ayarları `game.uw` içindedir.

`'Tırnak içi'` ekrandaki yazıdır; tırnaksız `Hunter` oyundaki şeyin kendisidir. `:=` değer verir, `=` karşılaştırır.
Kendi sabitin `const wage = 12;`, kayıtla saklanan değişkenin `global.heroGold`
(yazıda `'{global.heroGold}'`); `message('…')` ekranın soluna yazar. `uw play .` modu oyunu açmadan uçbirimde dener.
Hatalar yazarken görünsün diye: `uw install-editor zed` ya da `uw install-editor vscode`.
";

#[cfg(test)]
mod tests {
    use super::*;

    /// A `//` comment may hold a brace or a quote: it must not change where the records split, or a
    /// later record merges into this one (or the file never closes).
    #[test]
    fn a_comment_with_a_quote_or_a_brace_does_not_move_the_record_boundary() {
        let text = "\
// factions: 2 records\n\
\n\
faction first {\n\
  title \"a\" // a quote \" here and an opening brace {\n\
  flags 1\n\
}\n\
\n\
faction second {\n\
  title \"b\"\n\
  flags 2\n\
}\n";
        let records = split_records(text);
        assert_eq!(records.len(), 2, "{records:#?}");
        assert_eq!(records[0].0, 3, "the first record starts on line 3");
        assert!(records[0].1.contains("faction first"));
        assert!(!records[0].1.contains("faction second"), "{}", records[0].1);
        assert_eq!(records[1].0, 8, "the second record starts on line 8");
        assert!(records[1].1.contains("faction second"));
    }
}
