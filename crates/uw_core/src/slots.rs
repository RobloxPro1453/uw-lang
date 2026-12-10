//! `slots.lock`: the slot number every object field (`var agent.stamina`) got, kept between builds.
//!
//! A saved game stores slot values by number, so a field must keep its number for ever: the lock only grows. A new field gets the next number above both the kit's
//! own `slot_<kind>_*` constants and every number already in the lock; a field that is no longer
//! declared keeps its line (its number is never given to another field) and the build warns.
//!
//! The file is plain TOML, one table per kind, sorted, so it diffs cleanly:
//!
//! ```toml
//! [agent]
//! stamina = 34
//!
//! [modules]
//! "features/sistemler/stamina.uw" = "sistemler_stamina"
//! ```
//!
//! `[modules]` (C1.4) keeps the engine-name part each project file was first built with (`uw_<part>_<name>`):
//! saved games hold those names (globals, list slots, text records), so a file keeps its part for ever, and a
//! file moved to another folder takes its old part with it through `uw rename module`.
//!
//! ## Format 2 (M4 §4, ROADMAP B1.4)
//!
//! Format 1 is the file above: no `[schema]`, one table per kind (the appended-record tables
//! `[new_<table>]` among them) plus `[modules]`. Format 2 adds, in this order, `[schema]`
//! (`format = 2`, `save_schema`), `[base]` (the locked first free slot per kind, from the kit scan
//! at first build), the kind tables, `[scale]` (each field's locked [`Scale`], `"raw"`/`"milli"`),
//! `[store]` (UW's own columns on the hidden `uwstore_<n>` troops), the `[new_<table>]` tables and
//! `[modules]`:
//!
//! ```toml
//! [schema]
//! format = 2
//! save_schema = 0
//!
//! [base]
//! troop = 520
//!
//! [troop]
//! loyalty = 520
//!
//! [scale]
//! "troop.loyalty" = "raw"
//! ```
//!
//! The reader accepts both formats; a lock with no `[schema]` is format 1. The names `schema`,
//! `base`, `scale` and `store` are format-2 sections only in a format-2 file — in a format-1 file
//! they stay ordinary kind tables, so no old lock changes meaning.
//!
//! The writer emits format 2 only when the lock carries format-2 data (a `[base]`, `[scale]` or
//! `[store]` entry, a store size, a nonzero `save_schema`, or a lock read as format 2). A lock
//! without any of that writes the exact format-1 bytes it always did, so existing committed locks
//! and their golden hashes do not move. Upgrading is one-way: placements (kind fields,
//! `[new_<table>]` order, `[modules]`) keep their numbers, and a format-2 lock is never written
//! back as format 1.
//!
//! A locked scale (or base) that a later build wants to change is a save break: saved values were
//! written at the locked scale, so [`SlotLock::set_scale`] and [`SlotLock::set_base`] refuse the
//! change with a `KAYIT KIRAR` error instead of overwriting it (M4 §4).

use std::collections::BTreeMap;

use crate::ty::Scale;

/// The table of `slots.lock` that holds module names instead of slot numbers.
const MODULES: &str = "modules";
/// Format-2 section names (only special in a format-2 file; see the module docs).
const SCHEMA: &str = "schema";
const BASE: &str = "base";
const SCALE: &str = "scale";
const STORE: &str = "store";

/// Slots per store troop when `[store]` carries no `slots` line (M4 §4: 1024 until Deney 13 measures).
pub const DEFAULT_STORE_SLOTS: i64 = 1024;

/// One `[store]` column: UW's own data laid out on a hidden `uwstore_<store>` troop
/// (M4 §4 U9 (a)). `base..base+len` holds the values; `reserved` is the grown room a column may
/// grow into without moving any other column. A number column carries `scale`; an object column
/// carries the `kind` whose record id it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreColumn {
    pub store: i64,
    pub base: i64,
    pub len: i64,
    pub reserved: i64,
    pub scale: Option<Scale>,
    pub kind: Option<String>,
}

/// The `slots.lock` word for a scale (`"raw"`/`"milli"`, M4 §4).
fn scale_word(scale: Scale) -> &'static str {
    match scale {
        Scale::Raw => "raw",
        Scale::Milli => "milli",
    }
}

fn parse_scale_word(word: &str) -> Option<Scale> {
    match word {
        "raw" => Some(Scale::Raw),
        "milli" => Some(Scale::Milli),
        _ => None,
    }
}

/// A `[scale]`/`[store]` key: `"kind.field"` (the field part may itself hold dots, `Camp.place.x`).
fn dotted(kind: &str, name: &str) -> String {
    format!("{kind}.{name}")
}

fn check_dotted_key(section: &str, key: &str) -> Result<(), String> {
    match key.split_once('.') {
        Some((kind, name)) if !kind.is_empty() && !name.is_empty() => Ok(()),
        _ => Err(format!("slots.lock: `[{section}]` \"{key}\" must be a \"kind.field\" name")),
    }
}

/// A TOML key: bare when it can be, quoted otherwise (a hand-written lock may quote a name that
/// bare TOML would refuse or read as something else; the text must always read back).
fn key(k: &str) -> String {
    if !k.is_empty()
        && k.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        k.to_owned()
    } else {
        toml::Value::from(k).to_string()
    }
}

/// The slot numbers given out so far, per kind and field name.
#[derive(Debug, Clone)]
pub struct SlotLock {
    kinds: BTreeMap<String, BTreeMap<String, i64>>,
    /// Project file as shown (`features/a/b.uw`) → its engine-name part (`a_b`).
    modules: BTreeMap<String, String>,
    /// Read from a lock written before `[modules]` existed: its files were built with their file name as the
    /// engine-name part, and keep it.
    legacy: bool,
    /// Lock format: 1 (no `[schema]`, the original file) or 2 (M4 §4). New locks are format 1
    /// until format-2 data is locked into them; the upgrade is one-way.
    format: i64,
    /// `[schema] save_schema`: the highest `migrate to N` the lock knows (0 = none yet).
    save_schema: i64,
    /// `[base]`: the locked first free slot per kind.
    bases: BTreeMap<String, i64>,
    /// `[scale]`: `"kind.field"` → the scale its saved values were written at.
    scales: BTreeMap<String, Scale>,
    /// `[store] slots`: slots per store troop, when the section carries the line.
    store_slots: Option<i64>,
    /// `[store]`: `"kind.field"` → its column on a store troop.
    store_columns: BTreeMap<String, StoreColumn>,
}

/// Two locks are equal when they write the same text (`legacy` is how a lock was read, not what it holds;
/// the store size compares by the value the writer emits, [`DEFAULT_STORE_SLOTS`] when unwritten).
impl PartialEq for SlotLock {
    fn eq(&self, other: &SlotLock) -> bool {
        self.kinds == other.kinds
            && self.modules == other.modules
            && self.format == other.format
            && self.save_schema == other.save_schema
            && self.bases == other.bases
            && self.scales == other.scales
            && self.store_slots() == other.store_slots()
            && self.store_columns == other.store_columns
    }
}

impl Eq for SlotLock {}

impl Default for SlotLock {
    fn default() -> SlotLock {
        SlotLock {
            kinds: BTreeMap::new(),
            modules: BTreeMap::new(),
            legacy: false,
            format: 1,
            save_schema: 0,
            bases: BTreeMap::new(),
            scales: BTreeMap::new(),
            store_slots: None,
            store_columns: BTreeMap::new(),
        }
    }
}

impl SlotLock {
    /// An empty lock (a project that has never been built).
    pub fn new() -> SlotLock {
        SlotLock::default()
    }

    /// Reads `slots.lock` text, format 1 or 2. Every value must be a whole number and no two fields of one kind
    /// may share a number (that would mean two fields write the same saved value).
    pub fn parse(text: &str) -> Result<SlotLock, String> {
        let table: toml::Table = text.parse().map_err(|e| format!("slots.lock: {e}"))?;
        // Peek at [schema] first: it decides whether base/scale/store are format-2 sections or
        // (in a format-1 file) ordinary kind tables, so an old lock keeps its old meaning.
        let mut format: i64 = 1;
        let mut save_schema: i64 = 0;
        if let Some(schema) = table.get(SCHEMA) {
            let toml::Value::Table(schema) = schema else {
                return Err(format!("slots.lock: `[{SCHEMA}]` must be a table of `name = value` lines"));
            };
            for name in schema.keys() {
                if name != "format" && name != "save_schema" {
                    return Err(format!("slots.lock: `[{SCHEMA}]` has no `{name}` line"));
                }
            }
            let Some(given) = schema.get("format").and_then(toml::Value::as_integer) else {
                return Err(format!("slots.lock: `[{SCHEMA}]` must carry `format = 1` or `format = 2`"));
            };
            if given != 1 && given != 2 {
                return Err(format!("slots.lock: unsupported format {given} (expected 1 or 2)"));
            }
            format = given;
            if let Some(value) = schema.get("save_schema") {
                let Some(n) = value.as_integer() else {
                    return Err(format!("slots.lock: `[{SCHEMA}] save_schema` must be a whole number"));
                };
                if n < 0 {
                    return Err(format!("slots.lock: `[{SCHEMA}] save_schema` is {n}, but it starts at 0"));
                }
                save_schema = n;
            }
        }
        let v2 = format == 2;
        // In a format-1 file [base]/[scale]/[store] are ordinary kind tables, exactly as the
        // format-1 reader always read them; they become format-2 sections only under format = 2.
        let mut lock = SlotLock {
            legacy: !v2 && !table.contains_key(MODULES),
            format,
            save_schema,
            ..SlotLock::new()
        };
        for (kind, fields) in table {
            let toml::Value::Table(fields) = fields else {
                return Err(format!("slots.lock: `{kind}` must be a table of `field = slot` lines"));
            };
            if kind == SCHEMA {
                continue;
            }
            if kind == MODULES {
                for (path, part) in fields {
                    let Some(part) = part.as_str() else {
                        return Err(format!("slots.lock: `[modules]` \"{path}\" must be a name in quotes"));
                    };
                    lock.modules.insert(path, part.to_owned());
                }
                continue;
            }
            if v2 && kind == BASE {
                for (name, value) in fields {
                    let Some(base) = value.as_integer() else {
                        return Err(format!("slots.lock: `[base] {name}` must be a slot number"));
                    };
                    if base < 0 {
                        return Err(format!("slots.lock: `[base] {name}` has {base}, but slot numbers start at 0"));
                    }
                    lock.bases.insert(name, base);
                }
                continue;
            }
            if v2 && kind == SCALE {
                for (name, value) in fields {
                    check_dotted_key(SCALE, &name)?;
                    let Some(word) = value.as_str() else {
                        return Err(format!("slots.lock: `[scale]` \"{name}\" must be \"raw\" or \"milli\""));
                    };
                    let Some(scale) = parse_scale_word(word) else {
                        return Err(format!("slots.lock: `[scale]` \"{name}\" is \"{word}\", expected \"raw\" or \"milli\""));
                    };
                    lock.scales.insert(name, scale);
                }
                continue;
            }
            if v2 && kind == STORE {
                lock.parse_store(fields)?;
                continue;
            }
            let mut seen: BTreeMap<i64, String> = BTreeMap::new();
            for (name, value) in fields {
                let Some(slot) = value.as_integer() else {
                    return Err(format!("slots.lock: `{kind}.{name}` must be a slot number"));
                };
                if slot < 0 {
                    return Err(format!("slots.lock: `{kind}.{name}` has slot {slot}, but slot numbers start at 0"));
                }
                if let Some(other) = seen.insert(slot, name.clone()) {
                    return Err(format!("slots.lock: `{kind}.{other}` and `{kind}.{name}` both have slot {slot}"));
                }
                lock.kinds.entry(kind.clone()).or_default().insert(name, slot);
            }
        }
        lock.check_store_overlaps()?;
        Ok(lock)
    }

    /// Parses one `[store]` table (format 2): the `slots` size line plus one inline table per column.
    fn parse_store(&mut self, fields: toml::Table) -> Result<(), String> {
        for (name, value) in fields {
            if name == "slots" {
                let Some(slots) = value.as_integer() else {
                    return Err(format!("slots.lock: `[store] slots` must be a whole number"));
                };
                if slots <= 0 {
                    return Err(format!("slots.lock: `[store] slots` is {slots}, but a store troop holds at least 1 slot"));
                }
                self.store_slots = Some(slots);
                continue;
            }
            check_dotted_key(STORE, &name)?;
            let toml::Value::Table(column) = &value else {
                return Err(format!("slots.lock: `[store]` \"{name}\" must be an inline table like `{{ store = 0, base = 0, len = 5, reserved = 8, scale = \"milli\" }}`"));
            };
            let int = |field: &str| -> Result<i64, String> {
                let Some(n) = column.get(field).and_then(toml::Value::as_integer) else {
                    return Err(format!("slots.lock: `[store]` \"{name}\" must carry `{field} = <number>`"));
                };
                if n < 0 {
                    return Err(format!("slots.lock: `[store]` \"{name}\" has `{field} = {n}`, but numbers start at 0"));
                }
                Ok(n)
            };
            let mut scale = None;
            if let Some(word) = column.get("scale") {
                let Some(scale_) = word.as_str().and_then(parse_scale_word) else {
                    return Err(format!("slots.lock: `[store]` \"{name}\" scale must be \"raw\" or \"milli\""));
                };
                scale = Some(scale_);
            }
            let mut kind = None;
            if let Some(k) = column.get("kind") {
                let Some(k) = k.as_str() else {
                    return Err(format!("slots.lock: `[store]` \"{name}\" kind must be a name in quotes"));
                };
                kind = Some(k.to_owned());
            }
            for field in column.keys() {
                if !matches!(field.as_str(), "store" | "base" | "len" | "reserved" | "scale" | "kind") {
                    return Err(format!("slots.lock: `[store]` \"{name}\" has no `{field}` line"));
                }
            }
            let column = StoreColumn { store: int("store")?, base: int("base")?, len: int("len")?, reserved: int("reserved")?, scale, kind };
            validate_store_column(&name, &column)?;
            self.store_columns.insert(name, column);
        }
        Ok(())
    }

    /// Two store columns of one store troop may not claim the same slots (`base..base+len`).
    fn check_store_overlaps(&self) -> Result<(), String> {
        let columns: Vec<(&String, &StoreColumn)> = self.store_columns.iter().collect();
        for (i, (a_name, a)) in columns.iter().enumerate() {
            for (b_name, b) in &columns[i + 1..] {
                if a.store == b.store && a.base < b.base + b.len && b.base < a.base + a.len {
                    return Err(format!(
                        "slots.lock: `[store]` \"{a_name}\" and \"{b_name}\" overlap on store troop {} \
                         ({}..{} against {}..{})",
                        a.store,
                        a.base,
                        a.base + a.len,
                        b.base,
                        b.base + b.len
                    ));
                }
            }
        }
        Ok(())
    }

    /// The text to write back. Format 1 (no format-2 data) is the original file, byte for byte;
    /// format 2 writes the M4 §4 sections in order. See the module docs.
    pub fn to_text(&self) -> String {
        if self.is_v2() {
            self.to_text_v2()
        } else {
            self.to_text_v1()
        }
    }

    /// True when this lock writes (or was read as) format 2: it was read with `format = 2`, or it
    /// carries any format-2 data. The upgrade is one-way — a format-2 lock never writes format 1.
    fn is_v2(&self) -> bool {
        self.format == 2
            || self.save_schema != 0
            || !self.bases.is_empty()
            || !self.scales.is_empty()
            || self.store_slots.is_some()
            || !self.store_columns.is_empty()
    }

    /// The format-1 text: a header, then one sorted table per kind (and `[modules]` last).
    fn to_text_v1(&self) -> String {
        let mut out = String::from(HEADER);
        for (kind, fields) in &self.kinds {
            out.push_str(&format!("\n[{}]\n", key(kind)));
            for (name, slot) in fields {
                out.push_str(&format!("{} = {slot}\n", key(name)));
            }
        }
        self.push_modules(&mut out);
        out
    }

    /// The format-2 text (M4 §4): `[schema]`, `[base]`, the real kind tables, `[scale]`, `[store]`,
    /// the `[new_<table>]` tables, then `[modules]`. Empty format-2 sections are omitted.
    fn to_text_v2(&self) -> String {
        let mut out = String::from(HEADER);
        out.push_str(&format!("\n[{SCHEMA}]\nformat = 2\nsave_schema = {}\n", self.save_schema));
        if !self.bases.is_empty() {
            out.push_str(&format!("\n[{BASE}]\n"));
            for (kind, base) in &self.bases {
                out.push_str(&format!("{} = {base}\n", key(kind)));
            }
        }
        for (kind, fields) in &self.kinds {
            if kind.starts_with("new_") {
                continue;
            }
            out.push_str(&format!("\n[{}]\n", key(kind)));
            for (name, slot) in fields {
                out.push_str(&format!("{} = {slot}\n", key(name)));
            }
        }
        if !self.scales.is_empty() {
            out.push_str(&format!("\n[{SCALE}]\n"));
            for (name, scale) in &self.scales {
                out.push_str(&format!("{} = \"{}\"\n", toml::Value::from(name.as_str()), scale_word(*scale)));
            }
        }
        if self.store_slots.is_some() || !self.store_columns.is_empty() {
            out.push_str(&format!("\n[{STORE}]\nslots = {}\n", self.store_slots()));
            for (name, column) in &self.store_columns {
                let mut line = format!(
                    "{} = {{ store = {}, base = {}, len = {}, reserved = {}",
                    toml::Value::from(name.as_str()),
                    column.store,
                    column.base,
                    column.len,
                    column.reserved
                );
                if let Some(scale) = column.scale {
                    line.push_str(&format!(", scale = \"{}\"", scale_word(scale)));
                }
                if let Some(kind) = &column.kind {
                    line.push_str(&format!(", kind = {}", toml::Value::from(kind.as_str())));
                }
                line.push_str(" }\n");
                out.push_str(&line);
            }
        }
        for (kind, fields) in &self.kinds {
            if !kind.starts_with("new_") {
                continue;
            }
            out.push_str(&format!("\n[{}]\n", key(kind)));
            for (name, slot) in fields {
                out.push_str(&format!("{} = {slot}\n", key(name)));
            }
        }
        self.push_modules(&mut out);
        out
    }

    fn push_modules(&self, out: &mut String) {
        if !self.modules.is_empty() {
            out.push_str(&format!("\n[{MODULES}]\n"));
            for (path, part) in &self.modules {
                out.push_str(&format!("{} = {}\n", toml::Value::from(path.as_str()), toml::Value::from(part.as_str())));
            }
        }
    }

    /// The lock format: 1 (the original file, no `[schema]`) or 2 (M4 §4).
    pub fn lock_format(&self) -> i64 {
        if self.is_v2() {
            2
        } else {
            1
        }
    }

    /// Upgrades the lock to format 2 in place (one-way; every placement keeps its number).
    /// Locking any format-2 data through the setters below does this too.
    pub fn upgrade_to_v2(&mut self) {
        self.format = 2;
    }

    /// `[schema] save_schema`: the highest `migrate to N` the lock knows (0 = none yet).
    pub fn save_schema(&self) -> i64 {
        self.save_schema
    }

    /// Records the highest `migrate to N` (a format-2 line; locks it into format 2).
    pub fn set_save_schema(&mut self, n: i64) -> Result<(), String> {
        if n < 0 {
            return Err(format!("slots.lock: save_schema is {n}, but it starts at 0"));
        }
        self.save_schema = n;
        if n > 0 {
            self.upgrade_to_v2();
        }
        Ok(())
    }

    /// The locked `[base]` of a kind (its first free slot at first build), if locked.
    pub fn base(&self, kind: &str) -> Option<i64> {
        self.bases.get(kind).copied()
    }

    /// Every locked `(kind, base)`, sorted by kind.
    pub fn bases(&self) -> impl Iterator<Item = (&str, i64)> {
        self.bases.iter().map(|(kind, base)| (kind.as_str(), *base))
    }

    /// Locks a kind's `[base]`. A base already locked at another number cannot move — saved
    /// fields sit above it — so the change is refused as `KAYIT KIRAR`.
    pub fn set_base(&mut self, kind: &str, base: i64) -> Result<(), String> {
        if base < 0 {
            return Err(format!("slots.lock: `[base] {kind}` has {base}, but slot numbers start at 0"));
        }
        if let Some(locked) = self.bases.get(kind) {
            if *locked == base {
                return Ok(());
            }
            return Err(format!(
                "slots.lock: `{kind}` base was {locked} and is now {base} (KAYIT KIRAR): \
                 saved fields were numbered above {locked}; keep the base or give the fields new names"
            ));
        }
        self.bases.insert(kind.to_owned(), base);
        self.upgrade_to_v2();
        Ok(())
    }

    /// The locked `[scale]` of `kind.name`, if locked.
    pub fn scale(&self, kind: &str, name: &str) -> Option<Scale> {
        self.scales.get(&dotted(kind, name)).copied()
    }

    /// Every locked `("kind.field", scale)` pair, sorted by name.
    pub fn scales(&self) -> impl Iterator<Item = (&str, Scale)> {
        self.scales.iter().map(|(name, scale)| (name.as_str(), *scale))
    }

    /// Locks a field's scale. Changing a locked scale is refused as `KAYIT KIRAR` (M4 §4, E7):
    /// saved values were written at the locked scale and would be read back at the wrong one.
    /// Locking the same scale again is fine.
    pub fn set_scale(&mut self, kind: &str, name: &str, scale: Scale) -> Result<(), String> {
        let name_key = dotted(kind, name);
        if let Some(locked) = self.scales.get(&name_key) {
            if *locked == scale {
                return Ok(());
            }
            return Err(format!(
                "slots.lock: field '{name_key}' was \"{}\" in slots.lock and is now \"{}\" (KAYIT KIRAR): \
                 old saves hold its values at the locked scale; keep its scale or give the field a new name",
                scale_word(*locked),
                scale_word(scale)
            ));
        }
        self.scales.insert(name_key, scale);
        self.upgrade_to_v2();
        Ok(())
    }

    /// Slots per store troop: the `[store] slots` line, or [`DEFAULT_STORE_SLOTS`] when unwritten.
    pub fn store_slots(&self) -> i64 {
        self.store_slots.unwrap_or(DEFAULT_STORE_SLOTS)
    }

    /// Records the `[store] slots` size (a format-2 line; locks it into format 2).
    pub fn set_store_slots(&mut self, slots: i64) -> Result<(), String> {
        if slots <= 0 {
            return Err(format!("slots.lock: `[store] slots` is {slots}, but a store troop holds at least 1 slot"));
        }
        self.store_slots = Some(slots);
        self.upgrade_to_v2();
        Ok(())
    }

    /// The `[store]` column of a `"kind.field"` name, if locked.
    pub fn store_column(&self, name: &str) -> Option<&StoreColumn> {
        self.store_columns.get(name)
    }

    /// Every locked `("kind.field", column)` pair, sorted by name.
    pub fn store_columns(&self) -> impl Iterator<Item = (&str, &StoreColumn)> {
        self.store_columns.iter().map(|(name, column)| (name.as_str(), column))
    }

    /// Locks (or grows) one `[store]` column. The placement must not overlap another column of
    /// the same store troop; re-locking the same name with a wider `len` (inside its `reserved`)
    /// moves nobody.
    pub fn set_store_column(&mut self, name: &str, column: StoreColumn) -> Result<(), String> {
        check_dotted_key(STORE, name)?;
        validate_store_column(name, &column)?;
        for (other_name, other) in &self.store_columns {
            if other_name == name || other.store != column.store {
                continue;
            }
            if column.base < other.base + other.len && other.base < column.base + column.len {
                return Err(format!(
                    "slots.lock: `[store]` \"{name}\" overlaps \"{other_name}\" on store troop {}",
                    column.store
                ));
            }
        }
        self.store_columns.insert(name.to_owned(), column);
        self.upgrade_to_v2();
        Ok(())
    }

    /// The engine-name part `slots.lock` keeps for a project file (`features/a/b.uw`), if it was built before.
    pub fn module(&self, path: &str) -> Option<&str> {
        self.modules.get(path).map(String::as_str)
    }

    /// Every kept `(file, engine-name part)`, sorted by file.
    pub fn modules(&self) -> impl Iterator<Item = (&str, &str)> {
        self.modules.iter().map(|(path, part)| (path.as_str(), part.as_str()))
    }

    /// Keeps a file's engine-name part.
    pub fn set_module(&mut self, path: &str, part: &str) {
        self.modules.insert(path.to_owned(), part.to_owned());
    }

    /// Forgets a file's kept part (it moved: `uw rename module`), returning it.
    pub fn remove_module(&mut self, path: &str) -> Option<String> {
        self.modules.remove(path)
    }

    /// True for a lock written before `[modules]`: its files keep their file name as the engine-name part.
    pub fn is_legacy(&self) -> bool {
        self.legacy
    }

    /// The locked slot of `kind.name`, if it was ever given one.
    pub fn get(&self, kind: &str, name: &str) -> Option<i64> {
        self.kinds.get(kind).and_then(|fields| fields.get(name)).copied()
    }

    /// The highest locked slot of a kind, including reserved list end bounds (`[list_end_<kind>]`).
    pub fn highest(&self, kind: &str) -> Option<i64> {
        let fields_max = self.kinds.get(kind).and_then(|fields| fields.values().copied().max());
        let ends_max = self
            .kinds
            .get(&format!("list_end_{kind}"))
            .and_then(|fields| fields.values().copied().max());
        match (fields_max, ends_max) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        }
    }

    /// Records a newly given slot.
    pub(crate) fn insert(&mut self, kind: &str, name: &str, slot: i64) {
        self.kinds.entry(kind.to_owned()).or_default().insert(name.to_owned(), slot);
    }

    /// Removes one locked entry, returning its previous slot number if present (used by `--relock-native`).
    pub fn remove(&mut self, kind: &str, name: &str) -> Option<i64> {
        let fields = self.kinds.get_mut(kind)?;
        let removed = fields.remove(name);
        if fields.is_empty() {
            self.kinds.remove(kind);
        }
        removed
    }

    /// Every `(kind, name, slot)`, sorted by kind then name.
    pub fn fields(&self) -> impl Iterator<Item = (&str, &str, i64)> {
        self.kinds
            .iter()
            .flat_map(|(kind, fields)| fields.iter().map(move |(name, slot)| (kind.as_str(), name.as_str(), *slot)))
    }
}

/// The file header, shared by both formats ("header comment as today", M4 §4).
const HEADER: &str = "# GENERATED by uw: the slot number of every object field. Commit this file and never\n\
                      # renumber it: saved games store field values by these numbers. A field you delete keeps\n\
                      # its line so its number is not given to another field.\n";

/// A store column's own sanity: numbers from 0, `reserved` covers `len`.
fn validate_store_column(name: &str, column: &StoreColumn) -> Result<(), String> {
    if column.store < 0 || column.base < 0 || column.len < 0 || column.reserved < 0 {
        return Err(format!("slots.lock: `[store]` \"{name}\" has a negative number; numbers start at 0"));
    }
    if column.len == 0 {
        return Err(format!("slots.lock: `[store]` \"{name}\" has len 0; a column holds at least 1 slot"));
    }
    if column.reserved < column.len {
        return Err(format!(
            "slots.lock: `[store]` \"{name}\" reserves {} slots but is {} long; reserved must cover len",
            column.reserved, column.len
        ));
    }
    if column.kind.as_deref() == Some("") {
        return Err(format!("slots.lock: `[store]` \"{name}\" kind is empty"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trips_sorted() {
        let mut lock = SlotLock::new();
        lock.insert("troop", "rank", 40);
        lock.insert("agent", "stamina", 34);
        lock.insert("agent", "rage", 35);
        let text = lock.to_text();
        assert!(text.find("[agent]").unwrap() < text.find("[troop]").unwrap());
        assert!(text.find("rage = 35").unwrap() < text.find("stamina = 34").unwrap());
        assert_eq!(SlotLock::parse(&text).unwrap(), lock);
    }

    #[test]
    fn modules_round_trip_and_mark_old_locks() {
        let old = SlotLock::parse("[agent]\na = 3\n").unwrap();
        assert!(old.is_legacy(), "a lock without [modules] was written before it");
        let mut lock = old.clone();
        lock.set_module("features/a/b.uw", "a_b");
        let text = lock.to_text();
        assert!(text.contains("[modules]\n\"features/a/b.uw\" = \"a_b\"\n"), "{text}");
        let again = SlotLock::parse(&text).unwrap();
        assert!(!again.is_legacy());
        assert_eq!(again.module("features/a/b.uw"), Some("a_b"));
        assert_eq!(again.get("agent", "a"), Some(3));
        assert!(!SlotLock::new().is_legacy(), "a project never built uses the folder names");
        assert!(SlotLock::parse("[modules]\n\"x.uw\" = 3\n").is_err());
    }

    #[test]
    fn shared_number_and_bad_values_are_refused() {
        let err = SlotLock::parse("[agent]\na = 3\nb = 3\n").unwrap_err();
        assert!(err.contains("both have slot 3"), "{err}");
        assert!(SlotLock::parse("[agent]\na = \"x\"\n").is_err());
        assert!(SlotLock::parse("agent = 3\n").is_err());
    }

    #[test]
    fn a_lock_with_only_format1_data_never_gains_a_schema_section() {
        let mut lock = SlotLock::new();
        lock.insert("agent", "a", 3);
        lock.set_module("x.uw", "x");
        let text = lock.to_text();
        assert!(!text.contains("[schema]"), "no format-2 data, no format-2 bytes:\n{text}");
        assert_eq!(lock.lock_format(), 1);
    }

    #[test]
    fn locking_a_scale_upgrades_the_text_but_not_the_numbers() {
        let mut lock = SlotLock::parse("[agent]\nstamina = 29\n").unwrap();
        lock.set_scale("agent", "stamina", Scale::Raw).unwrap();
        let text = lock.to_text();
        assert!(text.contains("[schema]\nformat = 2\n"), "{text}");
        assert!(text.contains("[agent]\nstamina = 29\n"), "the placement is untouched:\n{text}");
        assert_eq!(SlotLock::parse(&text).unwrap(), lock);
    }
}
