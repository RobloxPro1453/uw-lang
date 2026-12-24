//! `uw compare`: what a mod changes in the game, or two mods against each other, in the text `uw new` writes.
//!
//! The records are compared by what they hold ([`uw_decomp::compare`]); only the ones that differ are written as
//! text, and what is shown comes from the two texts.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::Value as Json;
use uw_atlas::{Atlas, Entry};
use uw_core::pascal::{self, Things};
use uw_decomp::compare::{self, Table};
use uw_decomp::project::{self, cards, moments, talk};
use uw_decomp::records::Schema;

use crate::new::{put_on_card, Card};

/// One of the two that are compared.
struct Side {
    name: String,
    atlas: Atlas,
    /// the settings of its `module.ini`, as the `game` card
    game: String,
}

type Record = (String, usize);

// ---- reading the two -----------------------------------------------------------------------------------------

/// Is this a folder `uw new` wrote?
fn is_project(dir: &Path) -> bool {
    dir.join("uw.lock").is_file() && project::is_second_text(dir)
}

fn settings(ini: Option<PathBuf>) -> Result<String, String> {
    crate::extras::game_card(&ini.and_then(|path| std::fs::read(path).ok()).unwrap_or_default())
}

/// A project's records as they are now, and what they are read against.
fn records_of(dir: &Path) -> Result<(Atlas, BTreeMap<String, Vec<Json>>), String> {
    use crate::build_project::{load_records_with_owners_names_and_lords, project_atlas, LoadFailure};
    let (atlas, schemas) = project_atlas(dir, None)?;
    let (mut records, owners, _, lords, _) = load_records_with_owners_names_and_lords(dir, &atlas, &schemas).map_err(|failure| match failure {
        LoadFailure::Words(message) => message,
        LoadFailure::Records(lines) => format!("{} does not read yet:\n  {}", dir.display(), crate::mistakes::shown(&lines).join("\n  ")),
    })?;
    project::apply_owners(&atlas, &mut records, &owners).map_err(|e| e.join("\n  "))?;
    project::apply_lords(&atlas, &mut records, &owners, &lords).map_err(|e| e.join("\n  "))?;
    Ok((atlas, records))
}

fn name_of(dir: &Path) -> String {
    dir.file_name().map_or_else(|| dir.display().to_string(), |name| name.to_string_lossy().into_owned())
}

fn game_of(dir: &Path) -> Result<String, String> {
    std::fs::read_to_string(dir.join("game.uw")).or_else(|_| settings(crate::base::ini(dir)))
}

/// What the project stands on, and the project: both in the project's own names.
fn project_sides(dir: &Path) -> Result<[Side; 2], String> {
    let (mut atlas, records) = records_of(dir)?;
    let mut now = compare::with_records(&atlas, &records);
    [&mut atlas, &mut now].into_iter().for_each(compare::plain_operands);
    let stands_on = if crate::base::is_own(dir) { crate::base::module(dir).map_or_else(|| "its mod".to_owned(), |path| name_of(&path)) } else { "Native".to_owned() };
    let was = Side { name: format!("{stands_on}, which it was made from"), atlas, game: settings(crate::base::ini(dir))? };
    Ok([was, Side { name: name_of(dir), atlas: now, game: game_of(dir)? }])
}

/// A mod of the game, a folder with one, or a project.
fn side(said: &str) -> Result<Side, String> {
    let folder = PathBuf::from(said);
    if is_project(&folder) {
        // through the game's files, so it looks the same as a mod that is read from them
        let folder = crate::enter_home(&folder)?;
        let (atlas, records) = records_of(&folder)?;
        let kept = |file: &str| std::fs::read(folder.join(file)).ok();
        let kept = uw_decomp::txt::write::Kept::read(kept("variables.lock").as_deref(), kept("quick_strings.lock").as_deref());
        let written = uw_decomp::txt::write::module(&atlas, &records, &kept)?;
        let place = Scratch::new()?;
        for (file, bytes) in &written.files {
            std::fs::write(place.0.join(file), bytes).map_err(|e| format!("{}: {e}", place.0.join(file).display()))?;
        }
        return Ok(Side { name: name_of(&folder), atlas: open(&place.0)?, game: game_of(&folder)? });
    }
    let module = match crate::base::find(said) {
        Err(_) if folder.join("main.uw").is_file() => {
            let name = name_of(&crate::enter_home(&folder)?);
            crate::base::find(&name).map_err(|_| format!("{said} was not built yet: run `uw build` in it, then compare the mod the game has"))?
        }
        found => found?,
    };
    Ok(Side { name: name_of(&module), atlas: open(&module)?, game: settings(Some(module.join("module.ini")))? })
}

/// Does the two at once.
fn both<T: Send>(first: impl FnOnce() -> Result<T, String> + Send, second: impl FnOnce() -> Result<T, String> + Send) -> Result<[T; 2], String> {
    std::thread::scope(|scope| {
        let first = scope.spawn(first);
        let second = second();
        Ok([first.join().map_err(|_| "the first one could not be read".to_owned())??, second?])
    })
}

fn open(folder: &Path) -> Result<Atlas, String> {
    crate::base::opened(&uw_decomp::words::atlas(), folder)
}

/// A folder of our own that goes away again.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Scratch, String> {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("uw-compare-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(Scratch(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Both call the same record the same: a mod that gives a lord another name has not changed every text about him.
fn name_alike(old: &mut Atlas, new: &mut Atlas) {
    let pairs = uw_decomp::names::pairs(&uw_decomp::names::derive(old));
    let taken: HashSet<String> = pairs.iter().flat_map(|(name, reference)| [name.clone(), reference.clone()]).collect();
    let mut theirs: Vec<(String, String)> =
        pairs.iter().filter(|(name, reference)| new.entry_by_id(&full_id(new, reference)).is_some() && uw_decomp::names::taken_by_kit(new, name).is_none()).cloned().collect();
    let own = uw_decomp::names::pairs(&uw_decomp::names::derive(new));
    // a record both have goes by one name, and by none where the old one has none for it
    theirs.extend(own.into_iter().filter(|(name, reference)| !taken.contains(name) && old.entry_by_id(&full_id(old, reference)).is_none()));
    old.set_game_names(&pairs);
    new.set_game_names(&theirs);
    crate::readable::speak(old);
    crate::readable::speak(new);
}

/// `mt_x` is the entry `mst_x`.
fn full_id(atlas: &Atlas, reference: &str) -> String {
    let table = atlas.tables.values().find_map(|table| Some((reference.strip_prefix(table.ref_tag.as_deref()?)?.strip_prefix('_')?, table.id_prefix.as_deref()?)));
    table.map_or_else(|| reference.to_owned(), |(name, prefix)| format!("{prefix}{name}"))
}

// ---- comparing -----------------------------------------------------------------------------------------------

/// What is asked for.
#[derive(Default)]
struct Wants {
    full: bool,
    /// no list is cut short
    all: bool,
    only: Vec<String>,
}

/// One record that is not the same in both.
struct Change {
    what: What,
    /// `SwadianKnight`, `talk start: 'Hello.'`
    name: String,
    /// the most telling changes, in a line
    short: String,
    /// its lines, each with `+`, `-` or a space before it
    lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Changed,
    New,
    Gone,
}

struct Kind {
    /// `troops`
    name: String,
    changed: usize,
    added: usize,
    gone: usize,
    moved: usize,
    changes: Vec<Change>,
}

/// The kinds a player knows best come first.
const FIRST: &[&str] = &["troops", "items", "factions", "parties", "party_templates", "quests", "menus", "dialogs", "scenes", "mission_templates", "scripts", "simple_triggers", "triggers", "presentations"];

/// What a reader calls a table: `missions`, `talk`.
fn called(table: &str) -> String {
    match table {
        "scripts" => "procedures and functions".to_owned(),
        "mission_templates" => "missions".to_owned(),
        "dialogs" => "talk lines".to_owned(),
        "simple_triggers" => "map events".to_owned(),
        "triggers" => "map events with a delay".to_owned(),
        "postfx_params" => "screen effects".to_owned(),
        _ => table.replace('_', " "),
    }
}

/// The words `--only` knows a table by.
fn is_kind(schema: &Schema, said: &str) -> bool {
    let (said, kind) = (squeezed(said), project::kind_said(&schema.kind));
    let more: &[&str] = match schema.table.as_str() {
        "scripts" => &["procedures", "procedure", "functions", "function"],
        "dialogs" => &["talk", "talks"],
        "simple_triggers" | "triggers" => &["events", "mapevents"],
        "parties" => &["towns", "castles", "villages"],
        _ => &[],
    };
    more.contains(&said.as_str()) || [&schema.table, &schema.kind, kind, &called(&schema.table)].iter().any(|word| squeezed(word) == said || squeezed(word) + "s" == said)
}

/// Letters and digits only: `Swadian Knight`, `swadian_knight` and `SwadianKnight` are one name.
fn squeezed(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn part(entry: &Entry, at: usize) -> Option<&str> {
    uw_decomp::items(&entry.value)?.get(at)?.as_str()
}

/// The name a record goes by in the text: its game name, or the kit's.
fn plain_name(atlas: &Atlas, table: &str, entry: &Entry) -> String {
    let bare = entry.name.clone().or_else(|| part(entry, 0).map(str::to_owned)).unwrap_or_else(|| entry.index.to_string());
    let tag = atlas.tables[table].ref_tag.as_deref().unwrap_or("");
    atlas.game_name(&format!("{tag}_{}", bare.to_lowercase())).or_else(|| atlas.game_name(&format!("{tag}_{bare}"))).map_or(bare, str::to_owned)
}

/// Does a person who writes `said` mean this record? `Some(true)`: to the letter.
fn is_meant(atlas: &Atlas, table: &str, entry: &Entry, said: &str) -> Option<bool> {
    let shown = if table == "dialogs" { part(entry, 1) } else { part(entry, 1).filter(|_| entry.name.is_some()) };
    let mut names = [Some(plain_name(atlas, table, entry)), entry.name.clone(), shown.filter(|text| text.len() < 60).map(str::to_owned)].into_iter().flatten().map(|name| squeezed(&name));
    let whole = names.clone().any(|name| name == said);
    (whole || names.any(|name| name.contains(said))).then_some(whole)
}

/// Leaves only what `wants` names. The names nobody has are an error; `same` gets the ones that did not change.
fn narrow(schemas: &[Schema], sides: [&Side; 2], tables: &mut Vec<Table>, wants: &Wants, same: &mut Vec<String>) -> Result<(), String> {
    if wants.only.is_empty() {
        return Ok(());
    }
    let mut keep: [HashSet<Record>; 2] = Default::default();
    let mut kinds: HashSet<&str> = HashSet::new();
    for said in &wants.only {
        let of_kind: Vec<&str> = schemas.iter().filter(|schema| is_kind(schema, said)).map(|schema| schema.table.as_str()).collect();
        if !of_kind.is_empty() || squeezed(said) == "game" {
            kinds.extend(of_kind);
            continue;
        }
        let word = squeezed(said);
        let find = |side: &Side| -> Vec<(Record, bool)> {
            let rows = side.atlas.tables.iter().flat_map(|(table, rows)| rows.entries.iter().map(move |entry| (table, entry)));
            rows.filter_map(|(table, entry)| Some(((table.clone(), entry.index), is_meant(&side.atlas, table, entry, &word)?))).collect()
        };
        let found = sides.map(|side| if word.is_empty() { Vec::new() } else { find(side) });
        let exact = found.iter().flatten().any(|(_, whole)| *whole);
        let found = found.map(|found| found.into_iter().filter(|(_, whole)| *whole || !exact).map(|(record, _)| record).collect::<HashSet<_>>());
        if found.iter().all(HashSet::is_empty) {
            let kinds: Vec<String> = schemas.iter().map(|schema| schema.table.replace('_', " ")).collect();
            return Err(format!("neither of the two has a `{said}`; write a name (`knight`) or a kind: {}", kinds.join(", ")));
        }
        let differs = tables.iter().any(|table| {
            let has = |side: usize, at: usize| found[side].contains(&(table.name.clone(), at));
            table.changed.iter().any(|(old, new)| has(0, *old) || has(1, *new)) || table.added.iter().any(|at| has(1, *at)) || table.gone.iter().any(|at| has(0, *at))
        });
        if !differs {
            same.push(said.clone());
        }
        keep.iter_mut().zip(found).for_each(|(keep, found)| keep.extend(found));
    }
    for table in tables.iter_mut().filter(|table| !kinds.contains(table.name.as_str())) {
        let has = |side: usize, at: usize| keep[side].contains(&(table.name.clone(), at));
        table.changed.retain(|(old, new)| has(0, *old) || has(1, *new));
        table.added.retain(|at| has(1, *at));
        table.gone.retain(|at| has(0, *at));
        table.moved = 0;
    }
    Ok(())
}

/// What the cards of a module say beyond the records' own fields: a kingdom's king, the owner of a town.
fn cards_of(atlas: &Atlas, schemas: &[Schema]) -> HashMap<Record, Card> {
    let native = crate::readable::native(atlas);
    let mut cards = cards::of_native(atlas, schemas, &|statement, names| crate::readable::statement(native.as_ref()?, statement, names));
    let given = project::given_at_start(atlas);
    for entry in atlas.tables.get("parties").map_or(&[][..], |table| &table.entries) {
        for (word, to) in entry.id.as_ref().and_then(|id| given.get(id)).into_iter().flatten() {
            let (kind, bare) = if *word == "owner" { ("faction", to.strip_prefix("fac_")) } else { ("troop", to.strip_prefix("trp_")) };
            let Some(name) = atlas.game_name(to).or(bare) else { continue };
            cards.entry(("parties".to_owned(), entry.index)).or_default().1.push(((*word).to_owned(), format!("{kind}.{name}")));
        }
    }
    cards
}

/// Records whose own fields are the same, and whose cards say something else. What only one of the two says is
/// left out: the other mod may give it in a way the reader does not know.
fn compare_cards(tables: &mut [Table], old: &Atlas, new: &Atlas, cards: &mut [HashMap<Record, Card>; 2]) {
    let place = |atlas: &Atlas, table: &str| -> HashMap<String, usize> {
        atlas.tables.get(table).into_iter().flat_map(|table| &table.entries).filter_map(|entry| Some((entry.id.as_ref()?.to_lowercase(), entry.index))).collect()
    };
    for table in tables {
        if !cards.iter().any(|cards| cards.keys().any(|(of, _)| *of == table.name)) {
            continue;
        }
        let olds = place(old, &table.name);
        let known: HashSet<usize> = table.changed.iter().map(|(_, new)| *new).collect();
        for (id, at) in place(new, &table.name) {
            let Some(was) = olds.get(&id) else { continue };
            let [a, b] = [(&table.name, *was), (&table.name, at)].map(|(table, at)| (table.clone(), at));
            let words = |card: Option<&Card>| card.map(|card| card.1.iter().map(|(word, _)| word.clone()).collect::<HashSet<_>>()).unwrap_or_default();
            let (in_a, in_b) = (words(cards[0].get(&a)), words(cards[1].get(&b)));
            for (side, key, other) in [(0, &a, &in_b), (1, &b, &in_a)] {
                if let Some(card) = cards[side].get_mut(key) {
                    card.1.retain(|(word, _)| other.contains(word));
                }
            }
            // its own word (`kingdom`) says which group it is in; that is no change of the record
            let word = cards[0].get(&a).and_then(|card| card.0).or(cards[1].get(&b).and_then(|card| card.0));
            if word.is_some() {
                cards[0].entry(a.clone()).or_default().0 = word;
                cards[1].entry(b.clone()).or_default().0 = word;
            }
            let said = |card: Option<&Card>| card.map(|card| card.1.iter().cloned().collect::<BTreeMap<_, _>>()).unwrap_or_default();
            if !known.contains(&at) && said(cards[0].get(&a)) != said(cards[1].get(&b)) {
                table.changed.push((*was, at));
            }
        }
        table.changed.sort_by_key(|(_, new)| *new);
    }
}

/// The wanted records of a module as Pascal.
fn texts_of(atlas: &Atlas, schemas: &[Schema], wanted: &HashSet<Record>, cards: &HashMap<Record, Card>, things: &Things, twice: &HashMap<String, String>) -> Result<HashMap<Record, String>, String> {
    if wanted.is_empty() {
        return Ok(HashMap::new());
    }
    let wants = |table: &str, index: usize| wanted.contains(&(table.to_owned(), index));
    let (texts, _) = crate::readable::export_some(atlas, schemas, true, &wants)?;
    // no line of talk stands inside another one here: each is shown alone
    let mut no_talk = atlas.clone();
    no_talk.tables.clear();
    let every_state = talk::Plan::new(&no_talk);
    let written = texts.into_iter().map(|((table, index), mut text)| {
        let schema = schemas.iter().find(|schema| schema.table == table).expect("it was written by its schema");
        let record = (table, index);
        if let Some(card) = cards.get(&record) {
            put_on_card(&mut text, &schema.kind, card, things);
        }
        let folded = if record.0 == "dialogs" { talk::fold(&[text.trim_end().to_owned()], &every_state) } else { moments::fold(&text) };
        let plain = match folded {
            Some((text, _)) => text,
            None => match text.strip_prefix(schema.kind.as_str()) {
                Some(rest) => format!("{}{rest}", project::kind_said(&schema.kind)),
                None => text,
            },
        };
        let plain = words_replaced(&plain, twice);
        (record, pascal::write(&plain, things).unwrap_or(plain))
    });
    Ok(written.collect())
}

/// What code calls a name two records of a module have (`itm_practice_sword`), and what it calls it in a module
/// where only one has it. That is no change of the record that names it.
fn named_twice(sides: [&Atlas; 2]) -> HashMap<String, String> {
    let tables = sides.into_iter().flat_map(|atlas| atlas.tables.values());
    let twice = tables.flat_map(|table| table.entries.iter().filter(|entry| entry.dup.is_some()).map(|entry| (table.ref_tag.as_deref(), entry.name.as_deref())));
    twice.filter_map(|(tag, name)| Some((format!("{}_{}", tag?, name?), name?.to_owned()))).collect()
}

fn words_replaced(text: &str, words: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
        out.push_str(words.get(&rest[..end]).map_or(&rest[..end], String::as_str));
        rest = &rest[end..];
        let next = rest.find(is_word).unwrap_or(rest.len());
        out.push_str(&rest[..next]);
        rest = &rest[next..];
    }
    out
}

/// Every name of the two, so `Praven` is the town in both texts.
fn things_of(sides: [&Atlas; 2], schemas: &[Schema]) -> Things {
    let mut things = Things::default();
    for atlas in sides {
        for schema in schemas.iter().filter(|schema| !matches!(schema.table.as_str(), "dialogs" | "triggers" | "simple_triggers" | "scripts")) {
            for entry in atlas.tables.get(&schema.table).map_or(&[][..], |table| &table.entries) {
                things.add(&schema.kind, &plain_name(atlas, &schema.table, entry));
            }
        }
    }
    things
}

/// The two, kind by kind.
fn compare(schemas: &[Schema], old: &mut Side, new: &mut Side, wants: &Wants) -> Result<(Vec<Kind>, Vec<String>), String> {
    let mut tables = compare::tables(schemas, &old.atlas, &new.atlas);
    for table in &tables {
        for (was, at) in &table.changed {
            let (Some(a), Some(b)) = (old.atlas.tables.get_mut(&table.name), new.atlas.tables.get_mut(&table.name)) else { continue };
            compare::call_alike(&mut a.entries[*was], &mut b.entries[*at]);
        }
    }
    let mut cards = both(|| Ok(cards_of(&old.atlas, schemas)), || Ok(cards_of(&new.atlas, schemas)))?;
    compare_cards(&mut tables, &old.atlas, &new.atlas, &mut cards);
    let mut same = Vec::new();
    narrow(schemas, [old, new], &mut tables, wants, &mut same)?;

    let mut wanted: [HashSet<Record>; 2] = Default::default();
    for table in &tables {
        // an event has no name but its text
        let whole = wants.full || matches!(table.name.as_str(), "triggers" | "simple_triggers");
        wanted[0].extend(table.changed.iter().map(|(at, _)| *at).chain(table.gone.iter().copied().filter(|_| whole)).map(|at| (table.name.clone(), at)));
        wanted[1].extend(table.changed.iter().map(|(_, at)| *at).chain(table.added.iter().copied().filter(|_| whole)).map(|at| (table.name.clone(), at)));
    }
    let things = things_of([&old.atlas, &new.atlas], schemas);
    let twice = named_twice([&old.atlas, &new.atlas]);
    let [old_texts, new_texts] = both(|| texts_of(&old.atlas, schemas, &wanted[0], &cards[0], &things, &twice), || texts_of(&new.atlas, schemas, &wanted[1], &cards[1], &things, &twice))?;

    let place = |table: &str| FIRST.iter().position(|first| *first == table).unwrap_or(FIRST.len());
    tables.sort_by(|a, b| (place(&a.name), &a.name).cmp(&(place(&b.name), &b.name)));
    let mut kinds: Vec<Kind> = Vec::new();
    for table in &tables {
        let entry = |side: &Side, at: usize| side.atlas.tables[&table.name].entries[at].clone();
        let label = |side: &Side, at: usize, text: Option<&String>| name_in_list(&side.atlas, &table.name, &entry(side, at), text.map(String::as_str));
        let key = |at: usize| (table.name.clone(), at);
        let mut changes = Vec::new();
        for (was, at) in &table.changed {
            let (a, b) = (old_texts.get(&key(*was)).map_or("", String::as_str), new_texts.get(&key(*at)).map_or("", String::as_str));
            let (a, mut b) = (statements(a), statements(b));
            read_alike(&table.name, [&entry(old, *was).value, &entry(new, *at).value], &a, &mut b);
            let is_code = matches!(table.name.as_str(), "scripts" | "triggers" | "simple_triggers" | "dialogs");
            let short = if is_code { short_of_code(&a, &b) } else { short_of_card(&a, &b) };
            let short = if short == NOT_SAID { values_apart(schemas.iter().find(|schema| schema.table == table.name), &entry(old, *was).value, &entry(new, *at).value) } else { short };
            let name = label(new, *at, new_texts.get(&key(*at)));
            changes.push(Change { what: What::Changed, name, short, lines: if wants.full { difference(&a, &b) } else { Vec::new() } });
        }
        for (what, side, at, texts, sign) in
            table.added.iter().map(|at| (What::New, &*new, *at, &new_texts, '+')).chain(table.gone.iter().map(|at| (What::Gone, &*old, *at, &old_texts, '-')))
        {
            let text = texts.get(&key(at));
            let lines = text.filter(|_| wants.full).map(|text| statements(text).iter().flat_map(|one| one.lines.iter().map(|line| format!("{sign} {line}"))).collect());
            changes.push(Change { what, name: label(side, at, text), short: String::new(), lines: lines.unwrap_or_default() });
        }
        kinds.push(Kind { name: called(&table.name), changed: table.changed.len(), added: table.added.len(), gone: table.gone.len(), moved: table.moved, changes });
    }
    if wants.only.is_empty() || wants.only.iter().any(|said| squeezed(said) == "game") {
        let (a, b) = (statements(&old.game), statements(&new.game));
        let short = short_of_card(&a, &b);
        if !short.is_empty() {
            let lines = if wants.full { difference(&a, &b) } else { Vec::new() };
            kinds.push(Kind { name: "settings of the game".to_owned(), changed: 1, added: 0, gone: 0, moved: 0, changes: vec![Change { what: What::Changed, name: "game".to_owned(), short, lines }] });
        }
    }
    Ok((kinds, same))
}

fn name_in_list(atlas: &Atlas, table: &str, entry: &Entry, text: Option<&str>) -> String {
    match table {
        "dialogs" => format!("{}: {}", pascal::camel(part(entry, 1).unwrap_or("?"), false), quoted(part(entry, 3).unwrap_or(""))),
        "triggers" | "simple_triggers" => {
            let head = text.and_then(|text| text.lines().find(|line| !line.is_empty() && !line.starts_with("//"))).unwrap_or("event");
            head.trim_end_matches(" do").trim_end_matches(';').to_owned()
        }
        _ => pascal::camel(&plain_name(atlas, table, entry), true).trim_start_matches('&').to_owned(),
    }
}

// ---- two texts of one record -----------------------------------------------------------------------------------

/// A statement: broken over several lines or not, it is one.
#[derive(Debug, Clone, PartialEq)]
struct Statement {
    depth: usize,
    said: String,
    lines: Vec<String>,
}

/// The statements of a text, without its notes and empty lines.
fn statements(text: &str) -> Vec<Statement> {
    let mut out: Vec<Statement> = Vec::new();
    for line in text.lines().map(str::trim_end) {
        let said = line.trim_start();
        if said.is_empty() || said.starts_with("//") {
            continue;
        }
        let depth = line.len() - said.len();
        match out.last_mut() {
            // what goes on stands four further in; a block only two
            Some(last) if depth == last.depth + 4 => {
                last.said.push(' ');
                last.said.push_str(said);
                last.lines.push(line.to_owned());
            }
            _ => out.push(Statement { depth, said: said.to_owned(), lines: vec![line.to_owned()] }),
        }
    }
    out
}

/// Options and events that hold the same read the same: what the writer calls a register in one of them can hang
/// on what stands in the others.
fn read_alike(table: &str, [old, new]: [&Json; 2], a: &[Statement], b: &mut Vec<Statement>) {
    let opens = |one: &Statement| table == "menus" && one.said.starts_with("on open");
    let sections = |card: &[Statement], wanted: &dyn Fn(&Statement) -> bool| -> Vec<std::ops::Range<usize>> {
        let heads = (0..card.len()).filter(|at| card[*at].depth == 2 && !matches!(card[*at].said.as_str(), "begin" | "end;" | "end")).collect::<Vec<_>>();
        let ends = heads.iter().skip(1).copied().chain([card.len().saturating_sub(1)]);
        heads.iter().copied().zip(ends).filter(|(head, _)| wanted(&card[*head])).map(|(head, end)| head..end).collect()
    };
    let is_event = |one: &Statement| ["option ", "every ", "on "].iter().any(|word| one.said.starts_with(word)) && !opens(one);
    let mut same: Vec<(std::ops::Range<usize>, std::ops::Range<usize>)> = Vec::new();
    let (in_a, in_b) = (sections(a, &is_event), sections(b, &is_event));
    if let [Some(old), Some(new)] = [old, new].map(compare::events)
        && (old.len(), new.len()) == (in_a.len(), in_b.len())
    {
        same.extend(compare::same_ones(old, new).into_iter().map(|(old, new)| (in_a[old].clone(), in_b[new].clone())));
    }
    if table == "menus" && [old, new].map(|menu| uw_decomp::items(menu).and_then(|parts| parts.get(4))).windows(2).all(|two| two[0].zip(two[1]).is_some_and(|(a, b)| compare::is_same(a, b))) {
        same.extend(sections(a, &opens).into_iter().zip(sections(b, &opens)));
    }
    same.sort_by_key(|(_, new)| std::cmp::Reverse(new.start));
    for (old, new) in same {
        b.splice(new, a[old].iter().cloned());
    }
}

/// Which of `a` are in `b`, as pieces `(from a, from b, the same?)`.
fn pieces<'s>(a: &'s [Statement], b: &'s [Statement]) -> Vec<(&'s [Statement], &'s [Statement], bool)> {
    let texts = |all: &[Statement]| all.iter().map(|one| format!("{} {}", one.depth, one.said)).collect::<Vec<_>>();
    let (mut out, mut i, mut j) = (Vec::new(), 0, 0);
    for (at, there) in compare::same_lines(&texts(a), &texts(b)).into_iter().enumerate().chain([(a.len(), Some(b.len()))]) {
        let Some(there) = there else { continue };
        if (i, j) != (at, there) {
            out.push((&a[i..at], &b[j..there], false));
        }
        if at < a.len() {
            out.push((&a[at..=at], &b[there..=there], true));
            (i, j) = (at + 1, there + 1);
        }
    }
    out
}

/// Records up to this many lines are shown whole.
const SHORT: usize = 14;
const AROUND: usize = 2;

/// The changed lines with a few around them, each with `+`, `-` or a space before it.
fn difference(a: &[Statement], b: &[Statement]) -> Vec<String> {
    let mut all: Vec<(char, &str, usize)> = Vec::new();
    for (old, new, same) in pieces(a, b) {
        if same {
            all.extend(new[0].lines.iter().map(|line| (' ', line.as_str(), new[0].depth)));
        } else {
            all.extend(old.iter().flat_map(|one| one.lines.iter().map(|line| ('-', line.as_str(), one.depth))));
            all.extend(new.iter().flat_map(|one| one.lines.iter().map(|line| ('+', line.as_str(), one.depth))));
        }
    }
    let shown = |at: usize| all.len() <= SHORT || at == 0 || all[at.saturating_sub(AROUND)..(at + AROUND + 1).min(all.len())].iter().any(|(sign, ..)| *sign != ' ');
    let (mut out, mut last) = (Vec::new(), 0);
    for (at, (sign, line, depth)) in all.iter().enumerate().filter(|(at, _)| shown(*at)) {
        if at > last + 1 {
            // the option or event these lines are in
            let head = (*depth > 2).then(|| (last + 1..at).rev().find(|n| all[*n].2 == 2 && !matches!(all[*n].1.trim(), "begin" | "end;" | "end"))).flatten();
            if head != Some(last + 1) {
                out.push("  …".to_owned());
            }
            if let Some(head) = head {
                out.push(format!("  {}", all[head].1));
                if head + 1 < at {
                    out.push("  …".to_owned());
                }
            }
        }
        out.push(format!("{sign} {line}"));
        last = at;
    }
    if last + 1 < all.len() {
        out.push("  …".to_owned());
    }
    out
}

/// How many changes of one record stand in its line.
const TELLING: usize = 4;

const NOT_SAID: &str = "differs in something its text does not say";

/// What is not the same in two records that read the same (`{!}` before a text says only that nobody translates it).
fn values_apart(schema: Option<&Schema>, old: &Json, new: &Json) -> String {
    let name = |field: &uw_atlas::schema::Field| field.called.clone().unwrap_or_else(|| field.name.clone());
    let parts = [old, new].map(|record| uw_decomp::items(record).cloned().unwrap_or_default());
    let fields = schema.into_iter().flat_map(|schema| &schema.fields);
    let apart: Vec<String> = fields.zip(parts[0].iter().zip(&parts[1])).filter(|(_, (a, b))| !compare::is_same(a, b)).map(|(field, (a, b))| match (a.as_str(), b.as_str()) {
        (Some(a), Some(b)) => format!("{} {}", name(field), one_line(&format!("'{a}'"), &format!("'{b}'"))),
        _ if a.is_number() && b.is_number() => format!("{} {a} -> {b}", name(field)),
        _ => format!("{NOT_SAID} ({})", name(field)),
    }).collect();
    joined(apart)
}

fn joined(said: Vec<String>) -> String {
    if said.is_empty() {
        return NOT_SAID.to_owned();
    }
    let mut parts: Vec<String> = Vec::new();
    for part in &said {
        let times = said.iter().filter(|other| *other == part).count();
        let part = if times > 1 { format!("{part} ({times} times)") } else { part.clone() };
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    let more = parts.len().saturating_sub(TELLING);
    parts.truncate(TELLING);
    if more > 0 {
        parts.push(format!("and {more} more"));
    }
    parts.join(", ")
}

/// The changes of a card, field by field: `strength 7 -> 9, inventory: new GreatSword`.
fn short_of_card(a: &[Statement], b: &[Statement]) -> String {
    let [mut old, mut new] = [a, b].map(fields);
    // an event that is the same in both is, whatever number it has now
    old.retain(|field| match new.iter().position(|other| other == field) {
        Some(at) => {
            new.remove(at);
            false
        }
        None => true,
    });
    let mut parts = Vec::new();
    for (name, value) in new {
        match old.iter().position(|(was, _)| *was == name) {
            Some(at) => match (old.remove(at).1, value) {
                (Value::Is(a), Value::Is(b)) => value_change(&name, &a, &b, &mut parts),
                (Value::Holds(a), Value::Holds(b)) if a.len() == 1 && b.len() == 1 => parts.push(one_line(&a[0].said, &b[0].said)),
                (Value::Holds(a), Value::Holds(b)) => parts.push(format!("{name}: {}", counted(&a, &b))),
                _ => parts.push(format!("another {name}")),
            },
            None => match value {
                Value::Is(value) if value.len() <= 40 => parts.push(format!("new {name} {value}")),
                _ => parts.push(format!("new {name}")),
            },
        }
    }
    parts.extend(old.into_iter().map(|(name, value)| match value {
        Value::Is(value) if value.len() <= 40 => format!("no {name} (was {value})"),
        _ => format!("no {name}"),
    }));
    if parts.is_empty() && a.first().is_none_or(|head| head.said == "game;") {
        // the settings are only text: read the same, they are the same
        return String::new();
    }
    joined(parts)
}

#[derive(Debug, PartialEq)]
enum Value {
    /// `name := value;`
    Is(String),
    /// an option, an event: its statements
    Holds(Vec<Statement>),
}

/// What a card holds, by name.
fn fields(card: &[Statement]) -> Vec<(String, Value)> {
    let mut out: Vec<(String, Value)> = Vec::new();
    let field = |said: &str| said.split_once(" := ").filter(|(name, _)| !name.contains(' ')).map(|(name, value)| (name.to_owned(), value.trim_end_matches(';').to_owned()));
    if let Some((_, value)) = card.first().and_then(|head| head.said.split_once(" := ")) {
        // `string Yes := 'Yes.';`
        return vec![(String::new(), Value::Is(value.trim_end_matches(';').to_owned()))];
    }
    for one in card.iter().skip(1) {
        if one.depth == 2 && !matches!(one.said.as_str(), "begin" | "end;" | "end") {
            match field(&one.said) {
                Some((name, value)) => out.push((name, Value::Is(value))),
                None => {
                    // `option leave 'Leave.'`, `on agentHit(agent) when …`, `every 2 hours`, `spawn 3 [...]`
                    let said = one.said.trim_end_matches(" do").trim_end_matches(';').split(" when ").next().unwrap_or_default();
                    let words = if said.starts_with("every ") { 3 } else { 2 };
                    let name = said.split(' ').take(words).collect::<Vec<_>>().join(" ");
                    let name = if name.starts_with("on ") { name.split('(').next().unwrap_or_default().to_owned() } else { name };
                    out.push((name, Value::Holds(vec![one.clone()])));
                }
            }
        } else if let Some((_, Value::Holds(all))) = out.last_mut().filter(|_| one.depth > 0) {
            all.push(one.clone());
        }
    }
    out
}

/// Says how `name` went from one value to the other, part by part where it has parts.
fn value_change(name: &str, a: &str, b: &str, out: &mut Vec<String>) {
    if a == b {
        return;
    }
    let named = |text: &str| -> Option<Vec<(String, String)>> { inside(text, '(', ')')?.iter().map(|part| part.split_once(": ").filter(|(name, _)| name.chars().all(|c| c.is_alphanumeric() || c == '_')).map(|(name, value)| (name.to_owned(), value.to_owned()))).collect() };
    let before = if name.is_empty() { String::new() } else { format!("{name} ") };
    if let (Some(mut old), Some(new)) = (named(a), named(b)) {
        for (part, value) in new {
            match old.iter().position(|(was, _)| *was == part) {
                Some(at) => value_change(&part, &old.remove(at).1, &value, out),
                None => out.push(format!("new {part} {}", cut(&value, 40))),
            }
        }
        out.extend(old.into_iter().map(|(part, value)| format!("no {part} (was {})", cut(&value, 40))));
    } else if let (Some(old), Some(mut added)) = (inside(a, '[', ']').filter(|items| !all_numbers(items)), inside(b, '[', ']')) {
        let mut gone = Vec::new();
        for item in old {
            match added.iter().position(|new| *new == item) {
                Some(at) => drop(added.remove(at)),
                None => gone.push(item),
            }
        }
        let list = |items: &[String]| {
            let short: Vec<String> = items.iter().map(|item| cut(item, 40)).collect();
            self::list(&short.iter().map(String::as_str).collect::<Vec<_>>(), 5)
        };
        let label = if name.is_empty() { String::new() } else { format!("{name}: ") };
        out.push(match (added.is_empty(), gone.is_empty()) {
            (true, true) => format!("{label}another order"),
            (false, true) => format!("{label}new {}", list(&added)),
            (true, false) => format!("{label}no {}", list(&gone)),
            (false, false) => format!("{label}new {}, no {}", list(&added), list(&gone)),
        });
    } else if [a, b].iter().any(|value| value.len() > 24 && !value.contains([' ', '.']) && value.trim_matches('\'').starts_with("0x")) {
        // a face or a map of a scene: nobody reads those numbers
        out.push(format!("another {name}").trim_end().to_owned());
    } else {
        out.push(format!("{before}{}", one_line(a, b)));
    }
}

/// In a row of numbers the place says which is which.
fn all_numbers(items: &[String]) -> bool {
    !items.is_empty() && items.iter().all(|item| item.parse::<f64>().is_ok())
}

/// The parts between two brackets: `[a, (b, c)]` has two, `(x: 1; y: 2)` too.
fn inside(text: &str, open: char, close: char) -> Option<Vec<String>> {
    let text = text.strip_prefix(open)?.strip_suffix(close)?;
    let sign = if open == '(' { ';' } else { ',' };
    let (mut out, mut from, mut depth, mut quote) = (Vec::new(), 0, 0usize, None);
    for (at, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth = depth.checked_sub(1)?,
            (None, c) if c == sign && depth == 0 => {
                out.push(text[from..at].trim().to_owned());
                from = at + 1;
            }
            _ => {}
        }
    }
    let last = text[from..].trim();
    if !last.is_empty() {
        out.push(last.to_owned());
    }
    Some(out)
}

/// The changes of code: a statement that became another one is said, the rest is counted.
fn short_of_code(a: &[Statement], b: &[Statement]) -> String {
    let all = pieces(a, b);
    let changed: Vec<_> = all.iter().filter(|(_, _, same)| !same).collect();
    match changed[..] {
        [] => joined(Vec::new()),
        [(old, new, _)] if old.len() == 1 && new.len() == 1 => one_line(&old[0].said, &new[0].said),
        [(old, new, _)] if old.is_empty() && new.len() == 1 => format!("new line: {}", cut(&new[0].said, 90)),
        [(old, new, _)] if new.is_empty() && old.len() == 1 => format!("no line: {}", cut(&old[0].said, 90)),
        _ => counted(a, b),
    }
}

fn one_line(a: &str, b: &str) -> String {
    let (a, b) = apart(a, b, 60);
    format!("{a} -> {b}")
}

/// Two texts cut to `width`, from a little before the place where they part.
fn apart(a: &str, b: &str, width: usize) -> (String, String) {
    let same = a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count();
    if a.chars().count().max(b.chars().count()) <= width || same < 24 {
        return (cut(a, width), cut(b, width));
    }
    let head: Vec<char> = a.chars().take(same).collect();
    // two words before it
    let from = head.iter().enumerate().rev().filter(|(_, c)| **c == ' ').nth(2).map_or(same, |(at, _)| at + 1).max(same.saturating_sub(24));
    let rest = |text: &str| format!("…{}", cut(&text.chars().skip(from).collect::<String>(), width));
    (rest(a), rest(b))
}

/// `3 lines new, 1 gone`.
fn counted(a: &[Statement], b: &[Statement]) -> String {
    let (mut new, mut gone) = (0, 0);
    for (old, now, same) in pieces(a, b) {
        if !same {
            (gone, new) = (gone + old.len(), new + now.len());
        }
    }
    let lines = |n: usize| if n == 1 { "1 line".to_owned() } else { format!("{n} lines") };
    match (new, gone) {
        (0, gone) => format!("{} gone", lines(gone)),
        (new, 0) => format!("{} new", lines(new)),
        (new, gone) => format!("{} new, {gone} gone", lines(new)),
    }
}

fn cut(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    let short: String = text.chars().take(width - 1).collect();
    let quote = text.chars().next().filter(|c| matches!(c, '\'' | '"'));
    format!("{}…{}", short.trim_end(), quote.map(String::from).unwrap_or_default())
}

fn quoted(text: &str) -> String {
    format!("'{}'", cut(&text.replace('^', " "), 60))
}

// ---- the report ------------------------------------------------------------------------------------------------

/// Longer lists are cut there, unless one kind is asked for or it goes to a file.
const LISTED: usize = 25;
const NAMED: usize = 12;

fn summary(old: &str, new: &str, kinds: &[Kind], same: &[String]) -> Vec<String> {
    let mut out = vec![format!("{new} compared with {old}"), String::new()];
    let width = kinds.iter().map(|kind| kind.name.len()).max().unwrap_or(0);
    for kind in kinds {
        let counts = [(kind.changed, "changed"), (kind.added, "new"), (kind.gone, "gone"), (kind.moved, "in another place")];
        let counts: Vec<String> = counts.iter().filter(|(n, _)| *n > 0).map(|(n, word)| format!("{n} {word}")).collect();
        if !counts.is_empty() {
            out.push(format!("  {:width$}   {}", kind.name, counts.join(", ")));
        }
    }
    if out.len() == 2 {
        out.truncate(1);
        out.push(if same.is_empty() { "nothing is different".to_owned() } else { format!("{}: the same in both", same.join(", ")) });
    } else if !same.is_empty() {
        out.push(format!("  {}: the same in both", same.join(", ")));
    }
    out
}

fn details(kinds: &[Kind], wants: &Wants, md: bool) -> Vec<String> {
    let mut out = Vec::new();
    for kind in kinds.iter().filter(|kind| !kind.changes.is_empty()) {
        out.push(String::new());
        out.push(if md { format!("## {}", kind.name) } else { kind.name.clone() });
        out.push(String::new());
        let mut left = 0;
        let mut shown: Vec<(&Change, Vec<&str>)> = Vec::new();
        for change in kind.changes.iter().filter(|change| wants.full || change.what == What::Changed) {
            // a mod that puts one thing into forty missions says it once
            // (how many lines are new says too little for that)
            let telling = !wants.full && !change.short.starts_with(|c: char| c.is_ascii_digit());
            match shown.iter_mut().find(|(first, _)| telling && first.short == change.short) {
                Some((_, names)) => names.push(&change.name),
                None => shown.push((change, vec![&change.name])),
            }
        }
        for (n, (change, names)) in shown.into_iter().enumerate() {
            if !wants.all && n >= LISTED {
                left += names.len();
                continue;
            }
            let name = list(&names, if wants.all { names.len() } else { 4 });
            let word = match change.what {
                What::Changed => String::new(),
                What::New => " (new)".to_owned(),
                What::Gone => " (gone)".to_owned(),
            };
            let short = if change.short.is_empty() { String::new() } else { format!(": {}", change.short) };
            out.push(if md { format!("- **{name}**{word}{}", if short.is_empty() { short } else { format!(": `{}`", short[2..].replace('`', "'")) }) } else { format!("  {name}{word}{short}") });
            if !change.lines.is_empty() {
                out.extend(md.then(|| "\n```diff".to_owned()));
                out.extend(change.lines.iter().map(|line| if md { line.clone() } else { format!("      {line}") }));
                out.push(if md { "```\n".to_owned() } else { String::new() });
            }
        }
        if left > 0 {
            out.push(format!("  … {left} more: --only \"{}\" shows them all, --out <file.md> writes everything", kind.name));
        }
        for (what, word) in [(What::New, "new"), (What::Gone, "gone")] {
            let names: Vec<&str> = kind.changes.iter().filter(|change| change.what == what && !wants.full).map(|change| change.name.as_str()).collect();
            if !names.is_empty() {
                out.push(format!("{}{word}: {}", if md { "- " } else { "  " }, list(&names, if wants.all { names.len() } else { NAMED })));
            }
        }
    }
    out
}

/// `A, B, and 3 more`.
fn list(names: &[&str], most: usize) -> String {
    let shown = names[..names.len().min(most)].join(", ");
    if names.len() > most { format!("{shown}, and {} more", names.len() - most) } else { shown }
}

/// Only a report of ours is written over.
fn write_report(path: &Path, text: &str) -> Result<(), String> {
    if let Ok(old) = std::fs::read(path)
        && !(old.starts_with(b"# ") && String::from_utf8_lossy(&old).lines().next().is_some_and(|line| line.contains(" compared with ")))
    {
        return Err(format!("{} is there already and is no report of `uw compare`; choose another name", path.display()));
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn cmd(args: &[String]) -> ExitCode {
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => crate::fail(&message),
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let (mut wants, mut said, mut out) = (Wants::default(), Vec::new(), None);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--full" => wants.full = true,
            "--only" => {
                let only = it.next().ok_or("--only needs kinds or names: --only troops,items")?;
                wants.only.extend(only.split(',').map(|word| word.trim().to_owned()).filter(|word| !word.is_empty()));
            }
            "--out" => out = Some(PathBuf::from(it.next().ok_or("--out needs a file: --out changes.md")?)),
            other if other.starts_with('-') => return Err(format!("unknown argument `{other}`; there are --full, --only and --out")),
            other => said.push(other),
        }
    }
    let here = crate::enter_home(Path::new("."))?;
    let is_mod = |said: &str| is_project(Path::new(said)) || Path::new(said).join("main.uw").is_file() || crate::base::find(said).is_ok();
    let mods = said.iter().take(2).take_while(|said| is_mod(said)).count();
    wants.only.extend(said[mods..].iter().map(|word| (*word).to_owned()));
    let [mut old, mut new] = match said[..mods] {
        [] if is_project(&here) => project_sides(&here)?,
        [] => {
            return Err(match said.first() {
                Some(first) => crate::base::find(first).err().unwrap_or_default(),
                None => "which mod?\n  uw compare \"<mod>\"            what it changes in the game\n  uw compare \"<mod>\" \"<mod>\"    two mods, or two versions of one\n  uw compare                    in a project of `uw new`: what you changed so far".to_owned(),
            });
        }
        [one] if is_project(Path::new(one)) => project_sides(&crate::enter_home(Path::new(one))?)?,
        [one] => both(|| side("Native"), || side(one))?,
        [first, second, ..] => both(|| side(first), || side(second))?,
    };
    // a project's two sides have the project's names already
    if mods == 2 || said.first().is_some_and(|one| mods == 1 && !is_project(Path::new(one))) {
        name_alike(&mut old.atlas, &mut new.atlas);
    }
    let schemas = crate::embedded_meta::load_builtin_schemas()?;
    let by_name = !wants.only.is_empty() && !wants.only.iter().any(|word| squeezed(word) == "game" || schemas.iter().any(|schema| is_kind(schema, word)));
    // the one thing somebody asks for is shown whole
    wants.full |= by_name || out.is_some();
    wants.all = !wants.only.is_empty() || out.is_some();
    let (kinds, same) = compare(&schemas, &mut old, &mut new, &wants)?;
    let mut lines = summary(&old.name, &new.name, &kinds, &same);
    if let Some(path) = &out {
        let mut text = lines.clone();
        text[0].insert_str(0, "# ");
        if text.len() > 2 {
            text.insert(2, "```text".to_owned());
            text.push("```".to_owned());
        }
        text.extend(details(&kinds, &wants, true));
        write_report(path, &(text.join("\n") + "\n"))?;
        lines.extend([String::new(), format!("all of it is in {}", path.display())]);
    } else {
        lines.extend(details(&kinds, &wants, false));
        if !wants.full && kinds.iter().any(|kind| kind.changed > 0) {
            lines.extend([String::new(), "--full shows the changed lines, a name (`knight`) or --only troops,items just those".to_owned()]);
        }
    }
    use std::io::Write;
    // `| head` closes the pipe before the end; that is no error
    let _ = writeln!(std::io::stdout().lock(), "{}", lines.join("\n"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn short(a: &str, b: &str) -> String {
        short_of_card(&statements(a), &statements(b))
    }

    #[test]
    fn a_cards_line_says_each_value_that_changed() {
        let old = "// Guard\ntroop Guard;\nbegin\n  name := 'Guard';\n  inventory := [Sword, Boots, Boots,\n      Hat];\n  attributes := (strength: 7; agility: 5; level: 3);\n  upgrade := None;\nend;\n";
        let new = "troop Guard;\nbegin\n  name := 'Old Guard';\n  inventory := [Sword, Boots, Hat, Great,\n      Axe];\n  attributes := (strength: 9; agility: 5; charisma: 4);\nend;\n";
        assert_eq!(short(old, new), "name 'Guard' -> 'Old Guard', inventory: new Great, Axe, no Boots, strength 7 -> 9, new charisma 4, and 2 more");
        // how a list is broken into lines is no change
        let broken = old.replace("Boots, Boots,\n      Hat", "Boots,\n      Boots, Hat");
        assert!(difference(&statements(old), &statements(&broken)).iter().all(|line| line.starts_with(' ')));
    }

    #[test]
    fn a_new_option_and_a_changed_one_are_named() {
        let menu = |options: &str| format!("menu Camp;\nbegin\n  text := 'Camp';\n{options}end;\n");
        let go = "  option go 'Go' do\n  begin\n    a := 1;\n    b := 2;\n  end;\n";
        let rest = "  option rest 'Rest' do\n    rest();\n";
        let old = menu(&format!("{go}{rest}"));
        assert_eq!(short(&old, &menu(&format!("  option eat 'Eat' do\n    eat();\n{}{rest}", go.replace("b := 2", "b := 3")))), "new option eat, option go: 1 line new, 1 gone");
        assert_eq!(short(&old, &menu(rest)), "no option go");
    }

    #[test]
    fn the_difference_shows_the_changed_lines_and_the_option_they_are_in() {
        let long: String = (0..20).map(|n| format!("    line_{n}();\n")).collect();
        let old = format!("menu Camp;\nbegin\n  option go 'Go' do\n  begin\n{long}  end;\nend;\n");
        let new = old.replace("line_9();", "other();");
        let lines = difference(&statements(&old), &statements(&new));
        assert_eq!(
            lines,
            ["  menu Camp;", "  …", "    option go 'Go' do", "  …", "      line_7();", "      line_8();", "-     line_9();", "+     other();", "      line_10();", "      line_11();", "  …"]
        );
    }

    #[test]
    fn code_says_the_one_line_that_changed_or_counts() {
        let code = |lines: &str| statements(&format!("procedure Pay;\nbegin\n{lines}end;\n"));
        let old = code("  Player.gold += 5;\n  screen.close();\n");
        assert_eq!(short_of_code(&old, &code("  Player.gold += 9;\n  screen.close();\n")), "Player.gold += 5; -> Player.gold += 9;");
        assert_eq!(short_of_code(&old, &code("  Player.gold += 5;\n  screen.close();\n  Rest();\n")), "new line: Rest();");
        assert_eq!(short_of_code(&old, &code("  A();\n  B();\n")), "2 lines new, 2 gone");
    }

    #[test]
    fn long_texts_are_cut_where_they_part() {
        let same = "one two three four five six seven eight nine ten ".repeat(3);
        let (a, b) = apart(&format!("'{same}apple pie'"), &format!("'{same}plum pie'"), 60);
        assert_eq!((a.as_str(), b.as_str()), ("…nine ten apple pie'", "…nine ten plum pie'"));
        assert_eq!(cut("'a long text'", 8), "'a long…'");
    }

    #[test]
    fn a_kind_is_known_by_the_words_people_use() {
        let schemas = crate::embedded_meta::load_builtin_schemas().unwrap();
        let tables = |said: &str| schemas.iter().filter(|schema| is_kind(schema, said)).map(|schema| schema.table.as_str()).collect::<Vec<_>>();
        assert_eq!([tables("troops"), tables("Troop"), tables("missions"), tables("functions"), tables("talk")], [["troops"], ["troops"], ["mission_templates"], ["scripts"], ["dialogs"]]);
        assert!(tables("knight").is_empty());
    }

    #[test]
    fn only_a_report_of_ours_is_written_over() {
        let place = Scratch::new().unwrap();
        let file = place.0.join("notes.md");
        std::fs::write(&file, "my own notes").unwrap();
        assert!(write_report(&file, "# a compared with b\n").is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "my own notes");
        std::fs::remove_file(&file).unwrap();
        write_report(&file, "# a compared with b\n").unwrap();
        write_report(&file, "# a compared with c\n").unwrap();
    }

    #[test]
    fn a_name_two_records_have_reads_as_one_that_only_one_has() {
        let twice = HashMap::from([("itm_club".to_owned(), "club".to_owned())]);
        assert_eq!(words_replaced("inventory [itm_club, itm_club_2, axe]\n", &twice), "inventory [club, itm_club_2, axe]\n");
    }

    /// Native is Native; with a text put before all others and one menu's text changed, exactly those
    /// are said. Skipped without the game.
    #[test]
    fn the_games_native_with_two_changes() {
        if crate::base::find("Native").is_err() {
            return;
        }
        let schemas = crate::embedded_meta::load_builtin_schemas().unwrap();
        let native = || Side { name: "Native".to_owned(), atlas: open(&crate::base::find("Native").unwrap()).unwrap(), game: String::new() };
        let (mut old, mut new) = (native(), native());
        let (kinds, _) = compare(&schemas, &mut old, &mut new, &Wants::default()).unwrap();
        assert!(kinds.iter().all(|kind| (kind.changed, kind.added, kind.gone, kind.moved) == (0, 0, 0, 0)));

        let mut records: BTreeMap<String, Vec<Json>> = new.atlas.tables.iter().map(|(name, table)| (name.clone(), table.entries.iter().map(|entry| entry.value.clone()).collect())).collect();
        // a string is pointed at by name only, so putting one first moves nothing that counts by number
        let strings = records.get_mut("strings").unwrap();
        let mut first = strings[0].clone();
        first[0] = "uw_first".into();
        strings.insert(0, first);
        let menu = &mut records.get_mut("menus").unwrap()[3];
        let name = menu[0].as_str().or(menu["list"][0].as_str()).unwrap().to_owned();
        set_text(menu, 2, "A made-up text.");
        new.atlas = compare::with_records(&new.atlas, &records);
        name_alike(&mut old.atlas, &mut new.atlas);
        let (kinds, _) = compare(&schemas, &mut old, &mut new, &Wants { full: true, ..Wants::default() }).unwrap();
        let said: Vec<(&str, usize, usize, usize)> = kinds.iter().map(|kind| (kind.name.as_str(), kind.changed, kind.added, kind.gone)).filter(|(_, a, b, c)| a + b + c > 0).collect();
        assert_eq!(said, [("menus", 1, 0, 0), ("strings", 0, 1, 0)]);
        let change = kinds.iter().flat_map(|kind| &kind.changes).find(|change| change.what == What::Changed).unwrap();
        assert_eq!(squeezed(&change.name), squeezed(&name));
        assert!(change.lines.iter().filter(|line| line.starts_with('+')).count() == 1 && change.short.contains("'A made-up text.'"), "{} {:?}", change.short, change.lines);
    }

    fn set_text(record: &mut Json, at: usize, text: &str) {
        let parts = if record.is_array() { record } else { &mut record["list"] };
        parts[at] = text.into();
    }
}
