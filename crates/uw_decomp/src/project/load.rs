//! P3b: a `uw new` project folder read back into whole tables, in `uw.lock` order. Filled by T-056.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use uw_atlas::Atlas;

use crate::records::Schema;

/// The lock file in the project root (next to `uw.toml`).
pub(super) const LOCK_FILE: &str = "uw.lock";

/// `uw.lock`: the kit the project was made from, and every table's record ids in atlas order.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct Lock {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kit_hash: Option<String>,
    #[serde(default)]
    tables: BTreeMap<String, Vec<String>>,
}

/// Writes `uw.lock` into `out`: `kit_hash` and, per table, the record ids (`record_id`) in atlas
/// order. The order is the whole point: it is what the kit numbers records with.
pub(super) fn write_lock(atlas: &Atlas, schemas: &[Schema], out: &Path) -> Result<(), String> {
    let mut lock = Lock { kit_hash: atlas.kit_hash.clone(), tables: BTreeMap::new() };
    for schema in schemas {
        let Some(table) = atlas.tables.get(&schema.table) else { continue };
        let ids = table.entries.iter().map(|entry| super::record_id(schema, entry)).collect();
        lock.tables.insert(schema.table.clone(), ids);
    }
    let body = toml::to_string(&lock).map_err(|e| format!("{}: {e}", out.join(LOCK_FILE).display()))?;
    let path = out.join(LOCK_FILE);
    let text = format!(
        "# uw.lock: every table's record ids in atlas order (P3b).\n\
         # A record's position never moves; load reads the order from here, not from the files.\n\
         {body}"
    );
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// One record read from a project file, with where it came from (for order and error messages).
/// Shared with the mixed loader (`sal_b17_mixed`), which fills missing locked records from
/// the atlas instead of erroring (see [`order_records`]).
pub(super) struct Parsed {
    pub(super) table: String,
    pub(super) id: String,
    pub(super) value: Json,
    pub(super) file: PathBuf,
    /// The record as written, and its first line in the file.
    pub(super) text: String,
    pub(super) start: usize,
    /// The file's line of every line of `text`; empty when they follow each other.
    pub(super) lines: Vec<usize>,
    /// Global read position: file-path order, then text order inside the file.
    pub(super) seq: usize,
    /// Where it asks to stand, and the line of its text that says so; at the end of its table otherwise.
    pub(super) place: Option<(super::place::Place, usize)>,
}

impl Parsed {
    /// The file's line of line `n` (from 0) of the text.
    pub(super) fn line(&self, n: usize) -> usize {
        self.lines.get(n).copied().unwrap_or(self.start + n)
    }

    /// Where a line of talk says what comes after it.
    pub(super) fn last_line(&self) -> usize {
        self.lines.last().copied().unwrap_or(self.start)
    }
}

/// What happens to a locked id the project files do not carry.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MissingLocked {
    /// The full-export loader: a missing locked record is an error (deletion is not supported).
    Refuse,
    /// The mixed loader: fill the atlas (Native) value at that lock occurrence, in place.
    FillNative,
}

/// One table ordered by [`order_records`], with the tallies the mixed report needs.
pub(super) struct OrderedRecords {
    pub values: Vec<Json>,
    pub dumped: usize,
    pub filled: usize,
    pub appended_new: usize,
}

/// Orders one table's records: `uw.lock` order first (each locked occurrence picks the file
/// record whose value matches the atlas occurrence, else the first unused candidate), then
/// records the lock does not name, in read order. Duplicates are errors naming both files.
/// `expected` maps an id to its atlas values per occurrence (built by the caller).
pub(super) fn order_records(
    schema: &Schema,
    table_records: Vec<Parsed>,
    lock_ids: &[String],
    expected: &HashMap<String, Vec<&Json>>,
    policy: MissingLocked,
    errors: &mut Vec<String>,
) -> OrderedRecords {
    let mut used = vec![false; table_records.len()];
    let mut ordered: Vec<Json> = Vec::new();
    let mut dumped = 0usize;
    let mut filled = 0usize;
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut called: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, record) in table_records.iter().enumerate() {
        called.entry(&record.id).or_default().push(i);
    }
    for id in lock_ids {
        let occurrence = *seen.get(id).unwrap_or(&0);
        seen.insert(id.clone(), occurrence + 1);
        let wanted = expected.get(id).and_then(|values| values.get(occurrence));
        let candidates: Vec<usize> = called.get(id.as_str()).into_iter().flatten().copied().filter(|&i| !used[i]).collect();
        if candidates.is_empty() {
            match policy {
                MissingLocked::Refuse => errors.push(format!(
                    "{} {id}: kayıt silinmiş; silme henüz yok (P3b v1), kaydı geri koy",
                    schema.table
                )),
                MissingLocked::FillNative => match wanted {
                    Some(value) => {
                        ordered.push((*value).clone());
                        filled += 1;
                    }
                    None => errors.push(format!(
                        "{} {id}: kilit kaydı atlas'ta yok (kit_hash uyuyor ama sıra uymuyor); sessizce atlanmaz",
                        schema.table
                    )),
                },
            }
            continue;
        }
        let chosen = candidates
            .iter()
            .copied()
            .find(|&i| wanted.is_some_and(|value| *value == &table_records[i].value))
            .unwrap_or(candidates[0]);
        used[chosen] = true;
        ordered.push(table_records[chosen].value.clone());
        dumped += 1;
    }

    // Records the lock does not name are new; append them in file-path then text order. More
    // records with one id than the lock lists is a duplicate, not a new record.
    let mut remaining: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, _) in table_records.iter().enumerate() {
        if !used[i] {
            remaining.entry(table_records[i].id.clone()).or_default().push(i);
        }
    }
    let mut appended: Vec<usize> = Vec::new();
    for (id, indexes) in &remaining {
        let locked = lock_ids.iter().filter(|known| *known == id).count();
        if locked > 0 {
            let extra = indexes[0];
            let other = (0..table_records.len())
                .find(|&i| used[i] && table_records[i].id == *id)
                .unwrap_or(extra);
            errors.push(format!(
                "{} {id}: two records are called this: {} and {}",
                schema.table,
                table_records[extra].file.display(),
                table_records[other].file.display()
            ));
        } else if indexes.len() > 1 {
            errors.push(format!(
                "{} {id}: two records are called this: {} and {}",
                schema.table,
                table_records[indexes[0]].file.display(),
                table_records[indexes[1]].file.display()
            ));
        } else {
            appended.push(indexes[0]);
        }
    }
    appended.sort_by_key(|&i| table_records[i].seq);
    let appended_new = appended.len();
    for i in appended {
        ordered.push(table_records[i].value.clone());
    }
    OrderedRecords { values: ordered, dumped, filled, appended_new }
}

/// What `order.lock` says of the last build: the number each record of a table had.
fn last_order(dir: &Path) -> HashMap<String, HashMap<String, usize>> {
    let mut out: HashMap<String, HashMap<String, usize>> = HashMap::new();
    let mut table = String::new();
    for line in std::fs::read_to_string(dir.join("order.lock")).unwrap_or_default().lines() {
        if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
            table = name.to_owned();
        } else if let Some((name, at)) = line.strip_prefix('"').and_then(|line| line.split_once("\" = "))
            && let Ok(at) = at.trim().parse()
        {
            out.entry(table.clone()).or_default().insert(name.to_owned(), at);
        }
    }
    out
}

/// The talk lines in the order the game goes through them: it takes the first line of a state whose condition
/// holds, and nothing refers to a line by its number.
///
/// Native's lines keep Native's order, whatever file they stand in. In one file the order on the page counts:
/// a line that was added or moved comes right after the line of its state above it, or right before the one
/// below it. With neither in its file, what the other one says comes before all of Native's lines of that state
/// (after them it would never be heard), and an answer of the player's stands last in the list.
///
/// `player` is the kit's mark of a line the player says. A line that would be all anybody says any more is an error.
fn order_dialogs(native: &[uw_atlas::Entry], records: Vec<Parsed>, player: u64, errors: &mut Vec<String>) -> Vec<Json> {
    let who = |value: &Json| value.get("list").and_then(|list| list.get(0)).and_then(Json::as_u64).unwrap_or(0);
    let word = |value: &Json, at: usize| value.get("list").and_then(|list| list.get(at)).and_then(Json::as_str).unwrap_or("").to_owned();
    let ends = |value: &Json| (word(value, 1), word(value, 4));

    // which of Native's lines a line is: the very same, or a changed one between the same two states
    let mut same: HashMap<String, std::collections::VecDeque<usize>> = HashMap::new();
    for (at, entry) in native.iter().enumerate() {
        same.entry(entry.value.to_string()).or_default().push_back(at);
    }
    let mut own: Vec<Option<usize>> =
        records.iter().map(|record| same.get_mut(&record.value.to_string()).and_then(std::collections::VecDeque::pop_front)).collect();
    let taken: HashSet<usize> = own.iter().flatten().copied().collect();
    let mut free: HashMap<(String, String), std::collections::VecDeque<usize>> = HashMap::new();
    for (at, entry) in native.iter().enumerate().filter(|(at, _)| !taken.contains(at)) {
        free.entry(ends(&entry.value)).or_default().push_back(at);
    }
    for (own, record) in own.iter_mut().zip(&records).filter(|(own, _)| own.is_none()) {
        *own = free.get_mut(&ends(&record.value)).and_then(std::collections::VecDeque::pop_front);
    }

    // the lines of one state in one file, as they stand there
    let mut pages: BTreeMap<(PathBuf, String), Vec<usize>> = BTreeMap::new();
    for (n, record) in records.iter().enumerate() {
        pages.entry((record.file.clone(), word(&record.value, 1))).or_default().push(n);
    }
    // where each line goes: Native's place, then how far after (or before) it
    let mut places: Vec<(usize, i64)> = vec![(usize::MAX, 0); records.len()];
    for page in pages.values() {
        let anchors = rising(&page.iter().map(|n| own[*n]).collect::<Vec<_>>());
        let mut above: Option<(usize, i64)> = None;
        let mut waiting: Vec<usize> = Vec::new();
        for (n, anchor) in page.iter().zip(anchors) {
            if let (true, Some(at)) = (anchor, own[*n]) {
                for (back, early) in waiting.drain(..).rev().enumerate() {
                    places[early] = (at, -1 - back as i64);
                }
                above = Some((at, 0));
                places[*n] = (at, 0);
            } else if let Some((at, after)) = above {
                above = Some((at, after + 1));
                places[*n] = (at, after + 1);
            } else {
                waiting.push(*n);
            }
        }
        for (early, n) in waiting.into_iter().filter(|_| above.is_none()).enumerate() {
            let record = &records[n];
            if who(&record.value) & player != 0 {
                continue;
            }
            places[n] = (0, early as i64 - (1 << 32));
            let from = word(&record.value, 1);
            let anyone = who(&record.value) & 0xfff == 0xfff;
            let always = record.value.get("list").and_then(|list| list.get(2)).is_some_and(|cond| items(cond) == 0);
            if anyone && always && super::talk::FIXED.contains(&from.as_str()) && native.iter().any(|entry| word(&entry.value, 1) == from) {
                errors.push(format!(
                    "{}: line {}: everybody in the game would say this and nothing else; say who it is (`talk {from} with troop.<name>`) or when (`when …`)",
                    record.file.display(),
                    record.start
                ));
            }
        }
    }

    let mut by_state: HashMap<String, Vec<(usize, i64, usize, Json)>> = HashMap::new();
    let mut new_states: Vec<String> = Vec::new();
    let mut left: HashMap<String, usize> = HashMap::new();
    for entry in native {
        *left.entry(word(&entry.value, 1)).or_default() += 1;
    }
    for (n, record) in records.into_iter().enumerate() {
        let from = word(&record.value, 1);
        if !left.contains_key(&from) && !by_state.contains_key(&from) {
            new_states.push(from.clone());
        }
        by_state.entry(from).or_default().push((places[n].0, places[n].1, n, record.value));
    }
    let mut queues: HashMap<String, std::collections::VecDeque<Json>> = HashMap::new();
    for (state, mut lines) in by_state {
        lines.sort_by_key(|(at, by, n, _)| (*at, *by, *n));
        queues.insert(state, lines.into_iter().map(|(.., value)| value).collect());
    }
    let mut out = Vec::new();
    for entry in native {
        let from = word(&entry.value, 1);
        let left = left.get_mut(&from).expect("counted above");
        *left -= 1;
        let Some(lines) = queues.get_mut(&from) else { continue };
        let take = if *left == 0 { lines.len() } else { lines.len().min(1) };
        out.extend(lines.drain(..take));
    }
    for from in new_states {
        out.extend(queues.remove(&from).into_iter().flatten());
    }
    out
}

/// How many things a list of the atlas holds.
fn items(value: &Json) -> usize {
    value.as_array().or_else(|| value.get("list").and_then(Json::as_array)).map_or(0, Vec::len)
}

/// Which of `places` stand in rising order, as many as can: the others were moved.
fn rising(places: &[Option<usize>]) -> Vec<bool> {
    // best[n]: the longest run that ends at n, and the one before it
    let mut best: Vec<(usize, Option<usize>)> = vec![(0, None); places.len()];
    // ends[k]: where a run of k + 1 ends lowest
    let mut ends: Vec<usize> = Vec::new();
    for (n, place) in places.iter().enumerate() {
        let Some(place) = place else { continue };
        let k = ends.partition_point(|end| places[*end].is_some_and(|end| end < *place));
        best[n] = (k + 1, k.checked_sub(1).map(|k| ends[k]));
        if k == ends.len() { ends.push(n) } else { ends[k] = n }
    }
    let mut out = vec![false; places.len()];
    let mut at = ends.last().copied();
    while let Some(n) = at {
        out[n] = true;
        at = best[n].1;
    }
    out
}

/// Every table's record values, in the order the kit will number them: the `uw.lock` order first,
/// then records that are new in the project (appended, never inserted). `parse` reads one record's
/// text (records::parse_with_blocks). Errors are one line each, with `file:` and the record id.
#[allow(clippy::type_complexity)] // public loader signature keeps the explicit callback and map types
pub fn load(
    atlas: &Atlas,
    schemas: &[Schema],
    dir: &Path,
    parse: &mut dyn FnMut(&Schema, &str) -> Result<(String, Json), String>,
) -> Result<BTreeMap<String, Vec<Json>>, Vec<String>> {
    load_with_owners(atlas, schemas, dir, parse).map(|(records, _owners)| records)
}

/// [`load`], plus the project's `owner` lines: full party reference -> full faction reference
/// (`p_town_1` -> `fac_kingdom_4`), read from the parties records before schema parsing.
#[allow(clippy::type_complexity)] // public loader signature keeps the explicit callback and map types
pub fn load_with_owners(
    atlas: &Atlas,
    schemas: &[Schema],
    dir: &Path,
    parse: &mut dyn FnMut(&Schema, &str) -> Result<(String, Json), String>,
) -> Result<(BTreeMap<String, Vec<Json>>, BTreeMap<String, String>), Vec<String>> {
    load_with_owners_and_names(atlas, schemas, dir, parse).map(|(records, owners, _names)| (records, owners))
}

/// [`load_with_owners`], plus the project's `name_<code> "…"` lines (T-113): each record's own text
/// per language, read before schema parsing so the schema never sees them.
#[allow(clippy::type_complexity)] // public loader signature keeps the explicit callback and map types
pub fn load_with_owners_and_names(
    atlas: &Atlas,
    schemas: &[Schema],
    dir: &Path,
    parse: &mut dyn FnMut(&Schema, &str) -> Result<(String, Json), String>,
) -> Result<
    (BTreeMap<String, Vec<Json>>, BTreeMap<String, String>, Vec<super::LanguageName>),
    Vec<String>,
> {
    load_with_owners_names_and_lords(atlas, schemas, dir, parse)
        .map(|loaded| (loaded.records, loaded.owners, loaded.names))
}

/// A whole project folder, read.
pub struct Loaded {
    pub records: BTreeMap<String, Vec<Json>>,
    pub owners: BTreeMap<String, String>,
    pub names: Vec<super::LanguageName>,
    pub lords: Vec<super::LordLine>,
    /// Native records the project took out.
    pub removed: Vec<super::removed::Removed>,
    /// new scene -> the scene whose layout it has
    pub copies: BTreeMap<String, String>,
    /// Where every record is written.
    pub places: Vec<Place>,
    /// What is likely wrong, each with its file and line.
    pub warnings: Vec<String>,
}

/// Where a record is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub table: String,
    /// Its name, or a menu's and its choice's (`camp option rest`); a line of talk is known by [`talk_key`], a
    /// trigger by all it says.
    pub id: String,
    /// `menus/camp.uw: line 40`
    pub said: String,
}

/// A line of talk by what it says: it has no name of its own.
pub fn talk_key(line: &Json) -> String {
    let part = |at: usize| crate::items(line).and_then(|parts| parts.get(at)).and_then(Json::as_str).unwrap_or_default();
    format!("{}|{}|{}", part(1), part(4), part(3))
}

/// [`load_with_owners_and_names`], plus the project's `lord` lines (T-116): the lord each center
/// starts with (`lord <game name>` or `lord auto`), read before schema parsing.
pub fn load_with_owners_names_and_lords(
    atlas: &Atlas,
    schemas: &[Schema],
    dir: &Path,
    parse: &mut dyn FnMut(&Schema, &str) -> Result<(String, Json), String>,
) -> Result<Loaded, Vec<String>> {
    load_warning(atlas, schemas, dir, parse, &mut Vec::new)
}

/// [`load_with_owners_names_and_lords`], asking `warned` after each record what is likely wrong with it
/// (`line 4: …`, by the record's own lines).
pub fn load_warning(
    atlas: &Atlas,
    schemas: &[Schema],
    dir: &Path,
    parse: &mut dyn FnMut(&Schema, &str) -> Result<(String, Json), String>,
    warned: &mut dyn FnMut() -> Vec<String>,
) -> Result<Loaded, Vec<String>> {
    let lock_path = dir.join(LOCK_FILE);
    let text = std::fs::read_to_string(&lock_path).map_err(|e| vec![format!("{}: {e}", lock_path.display())])?;
    let lock: Lock = toml::from_str(&text).map_err(|e| vec![format!("{}: {e}", lock_path.display())])?;
    if lock.kit_hash != atlas.kit_hash {
        let found = lock.kit_hash.as_deref().unwrap_or("<yok>");
        let expected = atlas.kit_hash.as_deref().unwrap_or("<yok>");
        return Err(vec![format!(
            "{}: kit_hash {found}, atlas {expected}: kilit başka bir kite ait; sessiz yeniden sıralama yok",
            lock_path.display()
        )]);
    }

    let second_text = super::is_second_text(dir);
    let talks = super::talk::Talks::open(dir);
    let mut errors = Vec::new();
    let by_kind: HashMap<&str, &Schema> = schemas.iter().map(|schema| (schema.kind.as_str(), schema)).collect();
    let mut files = Vec::new();
    collect_uw_files(dir, &mut files, &mut errors);
    files.sort();
    let mut records: Vec<Parsed> = Vec::new();
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    let mut names: Vec<super::LanguageName> = Vec::new();
    let mut lords: Vec<super::LordLine> = Vec::new();
    let mut seq = 0usize;
    // who owns a place may be a record the project adds: (table, id, where it is said)
    let mut late: Vec<(&str, String, String)> = Vec::new();
    let mut copies = BTreeMap::new();
    let mut places = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut cards: Vec<super::cards::Card> = Vec::new();
    let mut unread: std::collections::HashSet<(String, String)> = Default::default();
    let mut read: Vec<(usize, &PathBuf, Vec<_>)> = Vec::new();
    let sources = super::source::Sources::open(dir, &files, Some(atlas));
    errors.extend(sources.also.iter().chain(&sources.twice).cloned());
    warnings.extend(sources.extended.clashes.iter().chain(&sources.notes).cloned());
    let mut texts: Vec<(&PathBuf, &str)> = Vec::new();
    for file in &files {
        match sources.text(file) {
            Ok(text) => texts.push((file, text)),
            Err(e) => errors.push(e),
        }
    }
    let order = if second_text { super::talk::Talks::order(super::talk::Talks::open(dir), &texts.iter().map(|(_, text)| *text).collect::<Vec<_>>()) } else { (0..texts.len()).collect() };
    for (at, (file, text)) in order.into_iter().map(|at| (at, texts[at])) {
        let pieces = if second_text {
            super::talk::pieces(text, &talks)
        } else {
            super::split_records(text).into_iter().map(|(start, text)| Ok(super::talk::Piece::new(start, text))).collect()
        };
        read.push((at, file, pieces));
    }
    read.sort_by_key(|(at, ..)| *at);
    let mut read: Vec<(&PathBuf, Vec<_>)> = read.into_iter().map(|(_, file, pieces)| (file, pieces)).collect();
    if second_text {
        let nameless = read.iter_mut().flat_map(|(_, pieces)| pieces).flatten().filter(|piece| super::moments::is_moment(&piece.text));
        super::moments::Moments::open(dir).number(&mut nameless.collect::<Vec<_>>());
    }
    uw_atlas::pace::mark("the files are cut into records");
    for (file, pieces) in read {
        for piece in pieces {
            let piece = match piece {
                Ok(piece) => piece,
                Err((line, message)) => {
                    errors.push(format!("{}: line {line}: {message}", file.display()));
                    continue;
                }
            };
            let (start, mut record) = (piece.start, piece.text.clone());
            if second_text && record.trim_start().starts_with("const ") {
                continue;
            }
            // The record word (`faction`, `troop`, …) names its table exactly; prefixes collide
            // (`party` / `party_template`), so this is a whole-word match.
            let kind = record.split_whitespace().next().unwrap_or("");
            let Some(schema) = by_kind.get(kind) else {
                let is_core_kw = matches!(
                    kind,
                    "var" | "const" | "import" | "fn" | "inline" | "class" | "on" | "while" | "every" | "after"
                        | "screen" | "extend" | "talk" | "reply" | "override" | "new" | "ui" | "event"
                );
                if second_text {
                    errors.push(format!("{}: line {start}: {}", file.display(), super::not_a_record(&record, &by_kind)));
                } else if is_core_kw {
                    errors.push(format!(
                        "{}: line {start}: `{kind}` kayıt türü tanınmıyor — bu klasör tam-Native kayıt dışa aktarımı (`uw.lock`); `{kind}` gibi çekirdek UW kodu için `uw create <mod_adı>` ile ayrı bir çekirdek mod (`main.uw` + `features/`) aç",
                        file.display()
                    ));
                } else {
                    errors.push(format!("{}: line {start}: `{kind}` kayıt türü tanınmıyor", file.display()));
                }
                continue;
            };
            let owner = if schema.table == "parties" { super::take_owner(&mut record) } else { None };
            let lord = if schema.table == "parties" { super::take_lord(&mut record) } else { None };
            let place = if second_text { super::place::take(&mut record) } else { None };
            let place = place.or_else(|| super::cards::place(piece.card).map(|place| (place, 0)));
            let record_names = super::take_names(&mut record, schema);
            // Native's own cards say all of it; what a modder takes out of one stays out
            if let Some(kind) = piece.card.filter(|_| !is_native(atlas, schema, card_id(&record))) {
                kind.fill(&mut record);
            }
            let given = if second_text { super::cards::take(&mut record, schema, piece.card) } else { Vec::new() };
            match parse(schema, &record) {
                Ok((id, value)) => {
                    warnings.extend(warned().iter().map(|said| sources.extended.said(format!("{}: {}", file.display(), piece.at_line(said)))));
                    if let Some((owner, offset)) = owner {
                        let party = format!("{}{id}", schema.id_prefix);
                        match faction_id(atlas, &owner) {
                            Some(faction) => {
                                owners.insert(party, faction);
                            }
                            None if second_text => {
                                owners.insert(party, format!("fac_{owner}"));
                                late.push(("factions", owner, format!("{}: line {}", file.display(), start + offset)));
                            }
                            None => errors.push(format!(
                                "{}: line {}: sahip `{owner}` tanınmıyor; oyun adı ya da kitle \
                                 kimliği yaz (ör. swadia, fac_kingdom_1)",
                                file.display(),
                                start + offset
                            )),
                        }
                    }
                    if let Some((lord, offset)) = lord {
                        let party = format!("{}{id}", schema.id_prefix);
                        let line = start + offset;
                        if lord == "auto" {
                            lords.push(super::LordLine {
                                party,
                                troop: None,
                                file: file.display().to_string(),
                                line,
                            });
                        } else {
                            match troop_id(atlas, &lord) {
                                Some(troop) => lords.push(super::LordLine {
                                    party,
                                    troop: Some(troop),
                                    file: file.display().to_string(),
                                    line,
                                }),
                                None if second_text => {
                                    late.push(("troops", lord.clone(), format!("{}: line {line}", file.display())));
                                    lords.push(super::LordLine { party, troop: Some(format!("trp_{lord}")), file: file.display().to_string(), line });
                                }
                                None => errors.push(format!(
                                    "{}: line {line}: lord `{lord}` tanınmıyor; oyun adı ya da kitle \
                                     kimliği yaz (ör. king_harlaus, trp_kingdom_1_lord)",
                                    file.display()
                                )),
                            }
                        }
                    }
                    if piece.card.is_some() || !given.is_empty() {
                        let (file, start, lines) = (file.display().to_string(), start, piece.map.clone());
                        cards.push(super::cards::Card {
                            tag: atlas.tables.get(&schema.table).and_then(|table| table.ref_tag.clone()).unwrap_or_default(),
                            table: schema.table.clone(),
                            id: id.clone(),
                            kind: piece.card,
                            given,
                            said: Box::new(move |n| format!("{file}: line {}", lines.get(n).copied().unwrap_or(start + n))),
                        });
                    }
                    let full_id = format!("{}{id}", schema.id_prefix);
                    for (language, text) in record_names {
                        names.push(super::LanguageName {
                            table: schema.table.clone(),
                            id: full_id.clone(),
                            language,
                            text,
                        });
                    }
                    let known = match schema.table.as_str() {
                        "dialogs" => talk_key(&value),
                        "simple_triggers" | "triggers" => value.to_string(),
                        _ => id.clone(),
                    };
                    let said = |n: usize| {
                        let line = piece.map.get(n).copied().unwrap_or(start + n);
                        sources.extended.placed(format!("{}: line {line}", file.display()))
                    };
                    if schema.table == "menus" {
                        let options = record.lines().enumerate().filter_map(|(n, line)| Some((n, line.trim().strip_prefix("option ")?.split_whitespace().next()?)));
                        places.extend(options.map(|(n, option)| Place { table: schema.table.clone(), id: format!("{id} option {option}"), said: said(n) }));
                    }
                    places.push(Place { table: schema.table.clone(), id: known, said: said(0) });
                    records.push(Parsed { table: schema.table.clone(), id, value, file: file.clone(), text: record, start, lines: piece.map, seq, place });
                    seq += 1;
                }
                Err(e) => {
                    unread.extend(super::removed::header_name(&record).map(|name| (schema.table.clone(), name)));
                    errors.push(format!("{}: {}", file.display(), piece.at_line(&e)));
                }
            }
        }
    }

    uw_atlas::pace::mark("each record is read");
    let mut by_table: BTreeMap<String, Vec<Parsed>> = BTreeMap::new();
    for parsed in records {
        by_table.entry(parsed.table.clone()).or_default().push(parsed);
    }

    for (table, id, at) in late {
        let added = by_table.get(table).is_some_and(|records| records.iter().any(|record| record.id == id));
        if !added && !unread.contains(&(table.to_owned(), id.clone())) {
            errors.push(format!("{at}: nothing in {table} is called `{id}`"));
        }
    }

    // The second text takes records out; the first one never could, and says so.
    let mut removed: Vec<super::removed::Removed> = Vec::new();
    if second_text {
        for schema in schemas.iter().filter(|schema| schema.table != "dialogs") {
            let present = by_table.get(&schema.table).map(Vec::as_slice).unwrap_or(&[]);
            removed.extend(super::removed::find(atlas, schema, present, &unread, &|kind, name| sources.extended.gone(kind, name), &mut errors));
        }
        super::removed::uses(atlas, schemas, &removed, &by_table, &mut errors);
        if !removed.is_empty() {
            let paths = super::removed::block_paths(atlas);
            for gone in &removed {
                let Some(schema) = schemas.iter().find(|schema| schema.table == gone.table) else { continue };
                let entry = &atlas.tables[&gone.table].entries[gone.index];
                let blocks = paths.get(&(gone.table.clone(), gone.index)).map(Vec::as_slice).unwrap_or(&[]);
                by_table.entry(gone.table.clone()).or_default().push(Parsed {
                    table: gone.table.clone(),
                    id: super::record_id(schema, entry),
                    value: super::removed::placeholder(atlas, schema, entry, blocks),
                    file: dir.to_path_buf(),
                    text: String::new(),
                    start: 0,
                    lines: Vec::new(),
                    seq,
                    place: None,
                });
                seq += 1;
            }
        }
        // a record that did not read has said so; its empty place is no second problem
        if !errors.is_empty() {
            return Err(errors);
        }
    }

    uw_atlas::pace::mark("what is gone is known");
    let mut result: BTreeMap<String, Vec<Json>> = BTreeMap::new();

    // talk comes last: a line may wait for somebody the project adds
    let (talk, others): (Vec<&Schema>, Vec<&Schema>) = schemas.iter().partition(|schema| schema.table == "dialogs");
    let kept = last_order(dir);
    for schema in others.into_iter().chain(talk) {
        let mut table_records = by_table.remove(&schema.table).unwrap_or_default();
        let lock_ids = lock.tables.get(&schema.table).cloned().unwrap_or_default();
        // The atlas value at each id occurrence: duplicate ids (duplicate names do repeat) need it
        // to pick the occurrence the lock means, since the id alone cannot tell them apart.
        let mut expected: HashMap<String, Vec<&Json>> = HashMap::new();
        if let Some(table) = atlas.tables.get(&schema.table) {
            for entry in &table.entries {
                expected.entry(super::record_id(schema, entry)).or_default().push(&entry.value);
            }
        }

        if second_text && schema.table == "dialogs" {
            let mut native = atlas.tables.get(&schema.table).map(|table| table.entries.clone()).unwrap_or_default();
            let own = result.iter().flat_map(|(table, values)| {
                let native: std::collections::HashSet<&str> = atlas.tables.get(table).into_iter().flat_map(|table| &table.entries).filter_map(|entry| entry.name.as_deref()).collect();
                values.iter().filter_map(super::place::name_of).filter(move |name| !native.contains(name)).map(|name| (table.clone(), name.to_owned())).collect::<Vec<_>>()
            });
            let own = own.collect();
            let mut cards = super::cards::Cards { atlas, cards: std::mem::take(&mut cards), own, errors: Vec::new(), copies: BTreeMap::new() };
            let mut read = |kind: &str, text: &str| match by_kind.get(kind) {
                Some(schema) => parse(schema, text).map(|(_, value)| value),
                None => Err(format!("there is no `{kind}`")),
            };
            cards.needs();
            cards.owners(&mut owners);
            if cards.errors.is_empty() {
                cards.partners(&mut result, &mut read);
                cards.start(&mut result, &|value| sources.things.with_kinds(value), &mut read);
            }
            errors.append(&mut cards.errors);
            copies = std::mem::take(&mut cards.copies);
            // every other table has its order now, so the project's own records have their numbers
            let mut places: HashMap<(String, String), usize> = HashMap::new();
            for (table, values) in &result {
                for (at, value) in values.iter().enumerate() {
                    if let Some(id) = crate::items(value).and_then(|parts| parts.first()).and_then(Json::as_str) {
                        places.entry((table.clone(), id.to_owned())).or_insert(at);
                    }
                }
            }
            // Native's own records may have moved: what says them by number follows, before the new ones get theirs
            let moves = super::place::Moves::of(atlas, &result);
            native.iter_mut().for_each(|line| moves.renumber("dialogs", &mut line.value));
            table_records.iter_mut().for_each(|line| moves.renumber("dialogs", &mut line.value));
            for (table, values) in &mut result {
                values.iter_mut().for_each(|value| moves.renumber(table, value));
            }
            let find = |table: &str, id: &str| places.get(&(table.to_owned(), id.to_owned())).copied();
            for line in &mut table_records {
                if let Err(message) = crate::records::form::place_own_refs(&mut line.value, &find) {
                    errors.push(format!("{}: {message}", line.file.display()));
                }
            }
            for value in result.values_mut().flatten() {
                errors.extend(crate::records::form::place_own_refs(value, &find).err());
            }
            let player = atlas.constant("plyr").and_then(|constant| constant.value.as_u64()).unwrap_or(0);
            result.insert(schema.table.clone(), order_dialogs(&native, table_records, player, &mut errors));
            continue;
        }
        // a new record comes behind those a saved game knows, wherever its file stands
        if let Some(known) = kept.get(&schema.table) {
            table_records.iter_mut().for_each(|record| record.seq = known.get(&record.id).copied().unwrap_or(known.len() + record.seq));
        }
        let native_one = |id: &String| lock_ids.contains(id);
        let (placed, table_records): (Vec<Parsed>, Vec<Parsed>) = table_records.into_iter().partition(|record| record.place.is_some() && !native_one(&record.id));
        for record in &table_records {
            // the card of one of Native's own (`kingdom Swadia`) stands where it always did
            if let Some((_, line)) = record.place.as_ref().filter(|(_, line)| *line > 0) {
                errors.push(format!("{}: line {}: a record of the game keeps its place; only a new one can say where it stands", record.file.display(), record.line(*line)));
            }
        }
        let twice = placed.iter().enumerate().find(|(n, record)| placed[..*n].iter().chain(&table_records).any(|other| other.id == record.id));
        if let Some((_, record)) = twice {
            errors.push(format!("{}: line {}: there are two called `{}`", record.file.display(), record.line(0), record.id));
        }
        let mut values = order_records(schema, table_records, &lock_ids, &expected, MissingLocked::Refuse, &mut errors).values;
        let placed = placed.into_iter().filter_map(|record| {
            let (place, line) = record.place.clone()?;
            Some((place, record.value.clone(), format!("{}: line {}", record.file.display(), record.line(line))))
        });
        super::place::put(atlas, &schema.table, &mut values, placed.collect(), &mut errors);
        result.insert(schema.table.clone(), values);
    }

    // the cards go in with the talk, the last table; a folder without it cannot take them
    for card in &cards {
        errors.extend(card.given.iter().map(|given| format!("{}: `{}` is not a field of this record", (card.said)(given.line), given.word)));
    }
    if errors.is_empty() {
        Ok(Loaded { records: result, owners, names, lords, removed, copies, places, warnings })
    } else {
        Err(errors)
    }
}

/// The faction reference behind an `owner` value: a game name (`swadia`), a kit id
/// (`fac_kingdom_4`) or a bare kit id (`kingdom_4`). `None` when the atlas has no such faction.
pub(super) fn faction_id(atlas: &Atlas, name: &str) -> Option<String> {
    reference_id(atlas, "factions", name)
}

/// The troop reference behind a `lord` value, resolved like [`faction_id`]: a game name
/// (`king_harlaus`), a kit id (`trp_kingdom_1_lord`) or a bare kit id (`kingdom_1_lord`).
pub(super) fn troop_id(atlas: &Atlas, name: &str) -> Option<String> {
    reference_id(atlas, "troops", name)
}

/// The id of `name` in `table`, trying it as it is, its game name and its prefixed kit id.
pub(super) fn reference_id(atlas: &Atlas, table: &str, name: &str) -> Option<String> {
    let mut candidates = vec![name.to_owned()];
    if let Some(reference) = atlas.reference_for(name) {
        candidates.push(reference.to_owned());
    }
    if let Some(prefix) = atlas.tables.get(table).and_then(|table| table.id_prefix.as_deref()) {
        candidates.push(format!("{prefix}{name}"));
    }
    candidates.into_iter().find_map(|candidate| match atlas.entry_by_id(&candidate) {
        Some((found, entry)) if found == table => entry.id.clone(),
        _ => None,
    })
}

/// Moves a record-relative `line N: message` to the file's own line (the record starts at `start`).
pub(super) fn at_line(start: usize, message: &str) -> String {
    let Some(rest) = message.strip_prefix("line ") else { return message.to_string() };
    let Some((line, tail)) = rest.split_once(':') else { return message.to_string() };
    let Ok(line) = line.parse::<usize>() else { return message.to_string() };
    format!("line {}:{tail}", start + line - 1)
}

/// Every `.uw` file under `dir`, so a user may move records between folders. `names.uw` and the
/// `fns/`, `lib/` words folders and `events/` items of an older project hold no records (T-084, T-123);
/// in a Pascal project no folder is special. Symlinked
/// directories are never descended into (a link cycle cannot recurse forever, and a target
/// outside the project is not a project source); unreadable folders and entries are reported
/// in `errors` instead of silently dropping files. Shared with the mixed loader.
pub(super) fn collect_uw_files(dir: &Path, files: &mut Vec<PathBuf>, errors: &mut Vec<String>) {
    fn walk(
        dir: &Path,
        files: &mut Vec<PathBuf>,
        errors: &mut Vec<String>,
        visited: &mut std::collections::BTreeSet<PathBuf>,
        pascal: bool,
    ) {
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) => {
                errors.push(format!("{}: {e}", dir.display()));
                return;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    errors.push(format!("{}: {e}", dir.display()));
                    continue;
                }
            };
            let Ok(file_type) = entry.file_type() else { continue };
            if file_type.is_symlink() {
                continue;
            }
            let path = entry.path();
            if file_type.is_dir() {
                // `fns/` and `lib/` hold words and `events/` holds items; dot folders (.uw-backup from
                // `uw rename`, .git) never hold records.
                let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
                if (pascal || !matches!(name, "fns" | "lib" | "events")) && !name.starts_with('.') {
                    if let Ok(canonical) = path.canonicalize()
                        && !visited.insert(canonical) {
                            continue;
                        }
                    walk(&path, files, errors, visited, pascal);
                }
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("uw")
                && path.file_name().and_then(|name| name.to_str()) != Some(crate::names::FILE)
            {
                files.push(path);
            }
        }
    }
    let mut visited = std::collections::BTreeSet::new();
    if let Ok(canonical) = dir.canonicalize() {
        visited.insert(canonical);
    }
    walk(dir, files, errors, &mut visited, super::source::is_pascal(dir));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talk_lines_keep_natives_order_and_new_ones_stand_where_they_were_put() {
        let line = |from: &str, to: &str, said: &str| serde_json::json!({"list": [4095, from, {"list": []}, said, to, {"list": []}]});
        let native: Vec<uw_atlas::Entry> = [("start", "lord", "1"), ("start", "guard", "2"), ("lord", "bye", "3"), ("start", "lord", "4"), ("start", "guard", "5")]
            .iter()
            .enumerate()
            .map(|(n, (from, to, said))| serde_json::from_value(serde_json::json!({"index": n, "id": null, "name": null, "value": line(from, to, said)})).expect("entry"))
            .collect();
        let order = |files: &[(&str, &[(&str, &str, &str)])]| {
            let mut records = Vec::new();
            for (file, lines) in files {
                for (from, to, said) in *lines {
                    records.push(Parsed {
                        table: "dialogs".into(),
                        id: String::new(),
                        value: line(from, to, said),
                        file: PathBuf::from(file),
                        text: String::new(),
                        start: 1,
                        lines: Vec::new(),
                        seq: records.len(),
                        place: None,
                    });
                }
            }
            order_dialogs(&native, records, 65536, &mut Vec::new()).iter().map(|value| value["list"][3].as_str().expect("text").to_owned()).collect::<Vec<_>>().join(" ")
        };
        let guard: &[_] = &[("start", "guard", "2"), ("start", "guard", "5")];
        // two files, Native's order
        assert_eq!(order(&[("guard", guard), ("lord", &[("start", "lord", "1"), ("lord", "bye", "3"), ("start", "lord", "4")])]), "1 2 3 4 5");
        // a changed line stays where it was
        assert_eq!(order(&[("guard", guard), ("lord", &[("start", "lord", "one"), ("lord", "bye", "3"), ("start", "lord", "4")])]), "one 2 3 4 5");
        // an added one follows the line above it, or comes before the one below it
        let added: &[_] = &[("start", "lord", "1"), ("start", "king", "new"), ("lord", "bye", "3"), ("start", "lord", "4")];
        assert_eq!(order(&[("guard", guard), ("lord", added)]), "1 new 3 2 4 5");
        let first: &[_] = &[("start", "king", "a"), ("start", "king", "b"), ("start", "lord", "1"), ("lord", "bye", "3"), ("start", "lord", "4")];
        assert_eq!(order(&[("guard", guard), ("lord", first)]), "a b 3 1 2 4 5");
        // one in a file of its own comes first, and a removed one leaves no hole
        assert_eq!(order(&[("guard", guard), ("lord", &[("start", "lord", "4"), ("lord", "bye", "3")]), ("mine", &[("start", "king", "new")])]), "new 2 3 4 5");
        // two lines that changed places in their file change places in the game
        let swapped: &[_] = &[("start", "guard", "5"), ("start", "guard", "2")];
        let swapped = order(&[("guard", swapped), ("lord", &[("start", "lord", "1"), ("lord", "bye", "3"), ("start", "lord", "4")])]);
        assert!(swapped.find('5') < swapped.find('2'), "{swapped}");
    }

    #[test]
    fn a_record_keeps_its_first_file_line_and_errors_shift_to_it() {
        let records = super::super::split_records("// header\n\nfaction a {}\nfaction b {\n  x\n}\n");
        assert_eq!(records[0].0, 3);
        assert_eq!(records[1].0, 4);
        assert_eq!(at_line(10, "line 3: expected `}`"), "line 12: expected `}`");
        assert_eq!(at_line(10, "line 3:4: error[E0001]: unknown name"), "line 12:4: error[E0001]: unknown name");
        assert_eq!(at_line(10, "read error"), "read error");
    }

    #[test]
    fn the_fns_folder_is_not_read_as_records() {
        let dir = std::env::temp_dir().join(format!("uw-load-fns-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("fns")).unwrap();
        std::fs::write(dir.join("fns").join("mine.uw"), "fn give_gold() {}\n").unwrap();
        std::fs::write(dir.join("record.uw"), "faction x {}\n").unwrap();
        std::fs::write(dir.join(crate::names::FILE), "x = y\n").unwrap();
        // `lib/` words and `events/` items (T-123) are not records either.
        for folder in ["lib", "events"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
            std::fs::write(dir.join(folder).join("mine.uw"), "every day {\n}\n").unwrap();
        }
        let mut files = Vec::new();
        let mut errors = Vec::new();
        collect_uw_files(&dir, &mut files, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(files, vec![dir.join("record.uw")]);
        // a project written in Pascal has no such folders
        std::fs::write(dir.join("uw.toml"), "native_text = 4\n").unwrap();
        files.clear();
        collect_uw_files(&dir, &mut files, &mut errors);
        assert_eq!(files.len(), 4, "{files:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Whether the game has this record, by its name in the kit or in the project.
fn is_native(atlas: &Atlas, schema: &Schema, id: &str) -> bool {
    atlas.reference_for(id).is_some_and(|reference| reference.starts_with(&schema.id_prefix)) || atlas.resolve_ref(&format!("{}{id}", schema.id_prefix)).is_some()
}

/// The name behind a card's first word.
fn card_id(record: &str) -> &str {
    let line = record.lines().find(|line| line.trim_end().ends_with('{')).unwrap_or_default();
    line.split_whitespace().nth(1).unwrap_or_default()
}
