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
//! The reader accepts both formats; a lock with no `[schema]` is format 1. The names `base`,
//! `scale` and `store` are format-2 sections only in a format-2 file — in a format-1 file they
//! stay ordinary kind tables, so no old lock changes meaning. `schema` and `modules` are the
//! exception: the reader always treats them as the format declaration / module table, in every
//! format, and `insert` refuses them as kind tables too.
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
//! change with a `KAYIT KIRAR` error instead of overwriting it (M4 §4). A `[base]` sitting above
//! an existing placement is refused the same way (by the reader too), the two scale sources
//! (`[scale]` and a `[store]` column's `scale`) may not disagree about one field, and locking
//! format-2 data into a format-1 lock whose kind tables borrow the section names is refused
//! rather than reinterpreted on the next read.

use std::collections::BTreeMap;

use crate::ty::Scale;
use crate::Error;

/// The table of `slots.lock` that holds module names instead of slot numbers.
const MODULES: &str = "modules";
/// Format-2 section names (only special in a format-2 file; see the module docs).
const SCHEMA: &str = "schema";
const BASE: &str = "base";
const SCALE: &str = "scale";
const STORE: &str = "store";

/// Slots per store troop when `[store]` carries no `slots` line (M4 §4: 1024 until Deney 13 measures).
pub const DEFAULT_STORE_SLOTS: i64 = 1024;

/// Largest number of any kind a lock file may carry (slot, base, store size, flow id,
/// generation). Warband's own slot and flow universe is small, and the ceiling keeps the
/// `base + len` overlap sums and the generation increments far from `i64` overflow — where a
/// release build (no overflow checks) would wrap and quietly bypass the overlap check, letting
/// two columns claim the same slots. Both lock readers enforce it.
pub(crate) const MAX_LOCK_VALUE: i64 = i32::MAX as i64;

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

/// The `slots.lock` word for a scale (`"raw"`/`"milli"`, M4 §4): delegates to the one mapping
/// on [`Scale::word`] so the two spellings can never drift apart.
fn scale_word(scale: Scale) -> &'static str {
    scale.word()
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
/// bare TOML would refuse or read as something else; the text must always read back). The one
/// shared copy for every lock writer in this crate (`flows_lock`, `native_lock` use it too).
pub(crate) fn key(k: &str) -> String {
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
            // `save_schema` is a format-2 line: under `format = 1` it would flip the
            // writer to format 2 (see `is_v2`) while `[base]`/`[scale]`/`[store]` were
            // read as ordinary kinds, silently reinterpreting them on the next read.
            if given == 1 && save_schema != 0 {
                return Err(format!(
                    "slots.lock: `[schema] format = 1` cannot carry `save_schema = {save_schema}`; \
                     save_schema is a format-2 line — write `format = 2` with it or drop it"
                ));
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
                    if base > MAX_LOCK_VALUE {
                        return Err(format!("slots.lock: `[base] {name}` has {base}, but slot numbers stop at {MAX_LOCK_VALUE}"));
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
                if slot > MAX_LOCK_VALUE {
                    return Err(format!("slots.lock: `{kind}.{name}` has slot {slot}, but slot numbers stop at {MAX_LOCK_VALUE}"));
                }
                if let Some(other) = seen.insert(slot, name.clone()) {
                    return Err(format!("slots.lock: `{kind}.{other}` and `{kind}.{name}` both have slot {slot}"));
                }
                lock.kinds.entry(kind.clone()).or_default().insert(name, slot);
            }
        }
        lock.check_bases()?;
        lock.check_scale_sources()?;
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
                if slots > MAX_LOCK_VALUE {
                    return Err(format!("slots.lock: `[store] slots` is {slots}, but a store troop holds at most {MAX_LOCK_VALUE} slots"));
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
                if n > MAX_LOCK_VALUE {
                    return Err(format!("slots.lock: `[store]` \"{name}\" has `{field} = {n}`, but numbers stop at {MAX_LOCK_VALUE}"));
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

    /// A placement below its kind's `[base]` contradicts the floor ("saved fields were
    /// numbered above the base"): a format-2 lock stating both must state them consistently.
    fn check_bases(&self) -> Result<(), String> {
        for (kind, base) in &self.bases {
            if let Some(fields) = self.kinds.get(kind) {
                for (name, slot) in fields {
                    if slot < base {
                        return Err(format!(
                            "slots.lock: `{kind}.{name}` has slot {slot}, but `[base] {kind}` is {base}: \
                             saved fields were numbered above the base; delete the field's line or fix the base"
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// `[scale]` and a `[store]` column's `scale` lock the same field's scale; a lock
    /// stating both must state the same one.
    fn check_scale_sources(&self) -> Result<(), String> {
        for (name, scale) in &self.scales {
            if let Some(column_scale) = self.store_columns.get(name).and_then(|c| c.scale) {
                if column_scale != *scale {
                    return Err(format!(
                        "slots.lock: `[scale]` \"{name}\" is \"{}\" but `[store]` \"{name}\" carries scale \"{}\": \
                         one field cannot have two locked scales",
                        scale_word(*scale),
                        scale_word(column_scale)
                    ));
                }
            }
        }
        Ok(())
    }

    /// Two store columns of one store troop may not claim the same slots (`base..base+len`).
    fn check_store_overlaps(&self) -> Result<(), String> {
        let columns: Vec<(&String, &StoreColumn)> = self.store_columns.iter().collect();
        for (i, (a_name, a)) in columns.iter().enumerate() {
            for (b_name, b) in &columns[i + 1..] {
                if a.store == b.store
                    && a.base < b.base.saturating_add(b.len)
                    && b.base < a.base.saturating_add(a.len)
                {
                    return Err(format!(
                        "slots.lock: `[store]` \"{a_name}\" and \"{b_name}\" overlap on store troop {} \
                         ({}..{} against {}..{})",
                        a.store,
                        a.base,
                        a.base.saturating_add(a.len),
                        b.base,
                        b.base.saturating_add(b.len)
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

    /// Refuses to lock format-2 data while a format-1 kind table still carries a
    /// format-2 section name (`[base]`, `[scale]`, `[store]`, `[schema]`): writing
    /// format 2 would reinterpret that table as the section on the next read,
    /// silently changing what its lines mean (a placement becoming a base).
    fn ensure_upgradable(&self) -> Result<(), String> {
        for reserved in [SCHEMA, BASE, SCALE, STORE] {
            if self.kinds.contains_key(reserved) {
                return Err(format!(
                    "slots.lock: cannot lock format-2 data while a format-1 `[{reserved}]` kind table exists: \
                     format 2 would reinterpret it as the `[{reserved}]` section; rename that kind or remove its lines"
                ));
            }
        }
        Ok(())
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
    /// Locking any format-2 data through the setters below does this too, and those setters
    /// refuse first when a format-1 kind table still borrows a format-2 section name (it
    /// would be reinterpreted); direct callers must not call this switch on such a lock.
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
        if n > 0 {
            self.ensure_upgradable()?;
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
        if base > MAX_LOCK_VALUE {
            return Err(format!("slots.lock: `[base] {kind}` has {base}, but slot numbers stop at {MAX_LOCK_VALUE}"));
        }
        self.ensure_upgradable()?;
        if let Some(locked) = self.bases.get(kind) {
            if *locked == base {
                return Ok(());
            }
            return Err(format!(
                "save break: `{kind}` base was {locked} and is now {base}: \
                 saved fields were numbered above {locked}; keep the base or give the fields new names"
            ));
        }
        // A new base above an already-locked placement contradicts the floor the
        // same way a moved base does: that field was numbered below it.
        let mut lowest: Option<(&String, i64)> = None;
        if let Some(fields) = self.kinds.get(kind) {
            for (name, slot) in fields {
                if *slot < base && lowest.is_none_or(|(_, s)| *slot < s) {
                    lowest = Some((name, *slot));
                }
            }
        }
        if let Some((name, slot)) = lowest {
            return Err(format!(
                "save break: `{kind}` base {base} sits above locked field `{kind}.{name}` = {slot}: \
                 saved fields were numbered above the base; keep the base at or below {slot} or give the field a new name"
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

    /// A slots.lock refusal as a coded [`Error`] (`E7` for scale changes, `""` otherwise).
    fn lock_error(code: &'static str, message: String) -> Error {
        Error { code, file: "slots.lock".to_owned(), line: 0, message, span: None }
    }

    /// Locks a field's scale. Changing a locked scale is refused as `KAYIT KIRAR` (M4 §4, E7):
    /// saved values were written at the locked scale and would be read back at the wrong one.
    /// Locking the same scale again is fine.
    pub fn set_scale(&mut self, kind: &str, name: &str, scale: Scale) -> Result<(), Error> {
        self.ensure_upgradable().map_err(|e| Self::lock_error("", e))?;
        let name_key = dotted(kind, name);
        if let Some(locked) = self.scales.get(&name_key) {
            if *locked == scale {
                return Ok(());
            }
            return Err(Self::lock_error(crate::error::E7_SAVE_BREAK, format!(
                "save break: field '{name_key}' was \"{}\" in slots.lock and is now \"{}\"\n\
                 keep its scale as \"{}\", or give the field a new name; old saves store its value at the locked scale",
                scale_word(*locked),
                scale_word(scale),
                scale_word(*locked)
            )));
        }
        // A `[store]` column's scale locks the same field from the other section.
        if let Some(column_scale) = self.store_columns.get(&name_key).and_then(|c| c.scale) {
            if column_scale != scale {
                return Err(Self::lock_error(crate::error::E7_SAVE_BREAK, format!(
                    "save break: field '{name_key}' was \"{}\" in slots.lock `[store]` and is now \"{}\"\n\
                     keep its scale as \"{}\", or give the field a new name; old saves store its value at the locked scale",
                    scale_word(column_scale),
                    scale_word(scale),
                    scale_word(column_scale)
                )));
            }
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
        self.ensure_upgradable()?;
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
    /// moves nobody. A locked scale (this column's own, or the field's `[scale]` entry) cannot
    /// be re-locked away either: that is `KAYIT KIRAR`, as in [`SlotLock::set_scale`].
    pub fn set_store_column(&mut self, name: &str, column: StoreColumn) -> Result<(), Error> {
        self.ensure_upgradable().map_err(|e| Self::lock_error("", e))?;
        check_dotted_key(STORE, name).map_err(|e| Self::lock_error("", e))?;
        validate_store_column(name, &column).map_err(|e| Self::lock_error("", e))?;
        let scale_conflict = |locked: Scale| -> Error {
            Self::lock_error(crate::error::E7_SAVE_BREAK, format!(
                "save break: `[store]` \"{name}\" was \"{}\" in slots.lock and is now {}\n\
                 keep its scale as \"{}\", or give the field a new name; old saves store its value at the locked scale",
                scale_word(locked),
                column.scale.map_or_else(|| "scaleless".to_owned(), |s| format!("\"{}\"", scale_word(s))),
                scale_word(locked)
            ))
        };
        if let Some(old_scale) = self.store_columns.get(name).and_then(|c| c.scale) {
            if column.scale != Some(old_scale) {
                return Err(scale_conflict(old_scale));
            }
        }
        if let Some(new_scale) = column.scale {
            if let Some(locked) = self.scales.get(name) {
                if *locked != new_scale {
                    return Err(scale_conflict(*locked));
                }
            }
        }
        for (other_name, other) in &self.store_columns {
            if other_name == name || other.store != column.store {
                continue;
            }
            if column.base < other.base.saturating_add(other.len)
                && other.base < column.base.saturating_add(column.len)
            {
                return Err(Self::lock_error("", format!(
                    "slots.lock: `[store]` \"{name}\" overlaps \"{other_name}\" on store troop {}",
                    column.store
                )));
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

    /// Keeps a file's engine-name part. The first part recorded for a path stands: a later
    /// build that would rename the file's engine name cannot quietly rewrite history, and an
    /// empty part records nothing.
    pub fn set_module(&mut self, path: &str, part: &str) {
        if part.is_empty() {
            return;
        }
        self.modules.entry(path.to_owned()).or_insert_with(|| part.to_owned());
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

    /// Records a newly given slot, or refuses the placement with `Err`
    /// (nothing is mutated on `Err`).
    ///
    /// The refusals are the internal invariant of W7-18 K2, now on a proper
    /// error channel instead of a panic (W9-29): every caller in `lower`
    /// already maxes its slot with the kind's `[base]` floor before calling
    /// (`slot_for_result` in `lower/mod.rs`, the declare pre-seed in
    /// `lower/declare.rs`), so a placement below the floor or into a reserved
    /// section name should never arrive — but if one does, it is refused here
    /// rather than written to `slots.lock`, where `check_bases` would reject
    /// the file on the next build and a reserved name would be silently
    /// reinterpreted as a section. Callers surface the `Err` as a lowering
    /// error (with a span where they have one); a silent clamp or skip would
    /// hide the bug and risk save integrity, so neither is done.
    ///
    /// The floor rule mirrors the reader's `check_bases` exactly: a locked
    /// `[base]` floors its exact kind table. `schema`/`modules` are section
    /// names in every format; `base`/`scale`/`store` are reserved only in a
    /// format-2 lock (in format 1 they stay ordinary kind tables, exactly as
    /// `parse` reads them).
    pub(crate) fn insert(&mut self, kind: &str, name: &str, slot: i64) -> Result<(), String> {
        // The same invariants `parse` enforces, on the write path too: a lock this writer
        // produced must always read back. Callers guard with `get().is_none()` today, but the
        // invariant lives here now, not in that discipline.
        if slot < 0 {
            return Err(format!("slots.lock: insert `{kind}.{name}` = {slot} refused: slot numbers start at 0"));
        }
        if slot > MAX_LOCK_VALUE {
            return Err(format!(
                "slots.lock: insert `{kind}.{name}` = {slot} refused: slot numbers stop at {MAX_LOCK_VALUE}"
            ));
        }
        if let Some(fields) = self.kinds.get(kind) {
            if let Some(existing) = fields.get(name) {
                if *existing != slot {
                    return Err(format!(
                        "save break: insert `{kind}.{name}` = {slot} refused: it is already locked at {existing}"
                    ));
                }
            }
            if let Some(other) = fields.iter().find(|(n, s)| **s == slot && n.as_str() != name) {
                return Err(format!(
                    "slots.lock: insert `{kind}.{name}` = {slot} refused: `{kind}.{}` already has that slot",
                    other.0
                ));
            }
        }
        if kind == SCHEMA
            || kind == MODULES
            || (self.is_v2() && (kind == BASE || kind == SCALE || kind == STORE))
        {
            return Err(format!(
                "save break: insert `{kind}.{name}` = {slot} refused: `[{kind}]` is a reserved \
                 section name, not a kind table"
            ));
        }
        if let Some(base) = self.bases.get(kind) {
            if slot < *base {
                return Err(format!(
                    "save break: insert `{kind}.{name}` = {slot} refused: below `[base] {kind}` \
                     = {base}; saved fields were numbered above the base"
                ));
            }
        }
        self.kinds.entry(kind.to_owned()).or_default().insert(name.to_owned(), slot);
        Ok(())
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
    if column.store > MAX_LOCK_VALUE
        || column.base > MAX_LOCK_VALUE
        || column.len > MAX_LOCK_VALUE
        || column.reserved > MAX_LOCK_VALUE
    {
        return Err(format!(
            "slots.lock: `[store]` \"{name}\" has a number above {MAX_LOCK_VALUE}; \
             Warband's slot universe is far smaller, and a larger value would overflow the overlap sums"
        ));
    }
    if column.len == 0 {
        return Err(format!("slots.lock: `[store]` \"{name}\" has len 0; a column holds at least 1 slot"));
    }
    if column.scale.is_some() && column.kind.is_some() {
        return Err(format!(
            "slots.lock: `[store]` \"{name}\" carries both `scale` and `kind`; a column holds numbers \
             (`scale`) or records (`kind`), not both"
        ));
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
        lock.insert("troop", "rank", 40).unwrap();
        lock.insert("agent", "stamina", 34).unwrap();
        lock.insert("agent", "rage", 35).unwrap();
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
        lock.insert("agent", "a", 3).unwrap();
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

    #[test]
    fn v1_reserved_section_names_stay_ordinary_kinds() {
        // (a) A format-1 lock (no `[schema]`) carrying `[base]`/`[scale]`/`[store]`
        // tables: those names are ordinary kind tables there — no floor, locked
        // scale or store column may be invented, and the bytes write back unchanged.
        let text = format!(
            "{HEADER}\n[base]\ntroop = 520\n\n[scale]\nx = 3\n\n[store]\ny = 4\n\n[troop]\nloyalty = 520\n"
        );
        let lock = SlotLock::parse(&text).unwrap();
        assert_eq!(lock.lock_format(), 1);
        assert_eq!(lock.base("troop"), None, "no floor is invented from a v1 [base] table");
        assert_eq!(lock.bases().count(), 0);
        assert_eq!(lock.scales().count(), 0);
        assert_eq!(lock.store_column("store.y"), None);
        assert_eq!(lock.get("base", "troop"), Some(520));
        assert_eq!(lock.get("scale", "x"), Some(3));
        assert_eq!(lock.get("store", "y"), Some(4));
        assert_eq!(lock.to_text(), text, "format-1 bytes are byte-identical");

        // An explicit `format = 1` head says the same thing (and writes no `[schema]` back).
        let headed = SlotLock::parse("[schema]\nformat = 1\nsave_schema = 0\n\n[base]\ntroop = 520\n").unwrap();
        assert_eq!(headed.lock_format(), 1);
        assert_eq!(headed.base("troop"), None);
        assert_eq!(headed.get("base", "troop"), Some(520));
        let again = SlotLock::parse(&headed.to_text()).unwrap();
        assert_eq!(again.get("base", "troop"), Some(520));
        assert_eq!(again.base("troop"), None);
    }

    #[test]
    fn format1_reserved_kind_cannot_be_upgraded_into_a_floor() {
        // Locking format-2 data into the lock above would rewrite its v1 `[base]`
        // kind table as the format-2 floor section, silently turning a placement
        // into a base (and losing the field). Refuse; the lock stays untouched.
        let text = format!("{HEADER}\n[base]\ntroop = 520\n\n[troop]\nloyalty = 520\n");
        let mut lock = SlotLock::parse(&text).unwrap();
        let err = lock.set_scale("troop", "loyalty", Scale::Raw).unwrap_err();
        assert!(err.message.contains("[base]"), "{err}");
        assert!(lock.set_base("agent", 10).is_err());
        assert!(lock.set_save_schema(1).is_err());
        assert!(lock.set_store_slots(1024).is_err());
        assert_eq!(lock.lock_format(), 1);
        assert_eq!(lock.scale("troop", "loyalty"), None);
        assert_eq!(lock.base("agent"), None);
        assert_eq!(lock.get("base", "troop"), Some(520));
        assert_eq!(lock.to_text(), text);
    }

    #[test]
    fn explicit_format1_with_save_schema_is_refused() {
        // `save_schema` is a format-2 line; under `format = 1` it would flip the
        // writer to format 2 while `[base]` was read as a kind, reinterpreting it.
        let err = SlotLock::parse("[schema]\nformat = 1\nsave_schema = 2\n\n[base]\ntroop = 520\n").unwrap_err();
        assert!(err.contains("save_schema"), "{err}");
        assert!(SlotLock::parse("[schema]\nformat = 1\nsave_schema = 2\n").is_err());
    }

    #[test]
    fn v2_base_sitting_above_a_placement_is_a_conflict() {
        // (b) A placement below its kind's locked base contradicts "saved fields
        // were numbered above the base": the reader refuses the lock.
        let err = SlotLock::parse("[schema]\nformat = 2\n\n[base]\ntroop = 520\n\n[troop]\nloyalty = 519\n").unwrap_err();
        assert!(err.contains("troop") && err.contains("519") && err.contains("520"), "{err}");
        // At the base itself is the first field; above it is every later field. Both fine.
        let at = SlotLock::parse("[schema]\nformat = 2\n\n[base]\ntroop = 520\n\n[troop]\nloyalty = 520\nrank = 521\n").unwrap();
        assert_eq!(at.base("troop"), Some(520));
        assert_eq!(at.get("troop", "rank"), Some(521));
        // A base below an explicit placement (520 < 530) is just a floor: no conflict,
        // and a base for a kind with no placements yet is fine too.
        let above = SlotLock::parse("[schema]\nformat = 2\n\n[base]\nagent = 999\ntroop = 520\n\n[troop]\nrank = 530\n").unwrap();
        assert_eq!(above.get("troop", "rank"), Some(530));
        assert_eq!(above.base("agent"), Some(999));
        // The setter keeps the same invariant in memory, before anything is written.
        let mut lock = SlotLock::parse("[troop]\nloyalty = 520\n").unwrap();
        let err = lock.set_base("troop", 521).unwrap_err();
        assert!(err.contains("520") && err.contains("521"), "{err}");
        assert_eq!(lock.base("troop"), None);
        assert_eq!(lock.lock_format(), 1);
        lock.set_base("troop", 520).unwrap();
        assert_eq!(lock.base("troop"), Some(520));
        // Locking a base below the lowest placement is allowed (a floor with a gap).
        let mut gapped = SlotLock::parse("[troop]\nrank = 530\n").unwrap();
        gapped.set_base("troop", 520).unwrap();
        assert_eq!(gapped.base("troop"), Some(520));
    }

    #[test]
    fn corrupt_schema_heads_are_refused() {
        // uw-rawops/1-style strictness: the format head is an exact allowlist;
        // lookalikes and misplaced/mistyped keys are refused loudly, never guessed.
        let cases: &[(&str, &str)] = &[
            ("[schema]\nformat = 3\n", "unsupported format 3"),
            ("[schema]\nformat = 0\n", "unsupported format 0"),
            ("[schema]\nformat = -1\n", "unsupported format -1"),
            ("[schema]\nformat = 99\n", "unsupported format 99"),
            ("[schema]\nformat = \"2\"\n", "format = 1"),
            ("[schema]\nformat = 2.0\n", "format = 1"),
            ("[schema]\nsave_schema = 1\n", "format = 1"),
            ("[schema]\n", "format = 1"),
            ("schema = 2\n", "schema"),
            ("format = 2\n", "format"),
            ("[schema]\nFormat = 2\n", "Format"),
            ("[schema]\nformat = 2\nbogus = 1\n", "bogus"),
            ("[schema]\nformat = 1\nbogus = 1\n", "bogus"),
            ("[schema]\nformat = 2\nformat = 2\n", "duplicate"),
            ("[schema]\nformat = 2\nsave_schema = -1\n", "save_schema"),
            ("[schema]\nformat = 2\nsave_schema = \"2\"\n", "save_schema"),
            ("[schema]\nformat = 2\nsave_schema = 1.5\n", "save_schema"),
        ];
        for (text, needle) in cases {
            let err = SlotLock::parse(text).unwrap_err();
            assert!(err.contains(needle), "{text:?} -> {err} (want {needle:?})");
        }
    }

    #[test]
    fn corrupt_format2_sections_are_refused() {
        let cases: &[(&str, &str)] = &[
            ("[schema]\nformat = 2\n\n[base]\ntroop = \"520\"\n", "[base] troop"),
            ("[schema]\nformat = 2\n\n[base]\ntroop = 1.5\n", "[base] troop"),
            ("[schema]\nformat = 2\n\n[scale]\n\"troop.loyalty\" = \"RAW\"\n", "RAW"),
            ("[schema]\nformat = 2\n\n[scale]\nloyalty = \"raw\"\n", "kind.field"),
            ("[schema]\nformat = 2\n\n[store]\nslots = 0\n", "slots"),
            (
                "[schema]\nformat = 2\n\n[store]\n\"a.b\" = { store = 0, base = 0, len = 5, reserved = 8, bogus = 1 }\n",
                "bogus",
            ),
            (
                "[schema]\nformat = 2\n\n[store]\n\"a.b\" = { store = 0, base = 0, reserved = 8 }\n",
                "len",
            ),
            (
                "[schema]\nformat = 2\n\n[store]\n\"a.b\" = { store = 0, base = -1, len = 5, reserved = 8 }\n",
                "base",
            ),
            // A column is a number column (`scale`) or an object column (`kind`), not both.
            (
                "[schema]\nformat = 2\n\n[store]\n\"a.b\" = { store = 0, base = 0, len = 5, reserved = 8, scale = \"raw\", kind = \"troop\" }\n",
                "both",
            ),
            // One field, two locked scales ([scale] vs [store]) contradict each other.
            (
                "[schema]\nformat = 2\n\n[scale]\n\"race.best\" = \"raw\"\n\n[store]\n\"race.best\" = { store = 0, base = 0, len = 5, reserved = 8, scale = \"milli\" }\n",
                "race.best",
            ),
        ];
        for (text, needle) in cases {
            let err = SlotLock::parse(text).unwrap_err();
            assert!(err.contains(needle), "{text:?} -> {err} (want {needle:?})");
        }
    }

    #[test]
    fn v1_to_v2_upgrade_preserves_every_placement_byte_value() {
        // (d) Every placement (kinds, list ends, new_troops order, modules) keeps
        // its exact number through the one-way upgrade, by setters and bare switch.
        let v1 = format!(
            "{HEADER}\n[agent]\n\"a.b\" = 7\nstamina = 29\n\n[list_end_troop]\nvisits = 530\n\n\
             [new_troops]\nuwstore = 1\nuwtext_x_title = 0\n\n[troop]\nloyalty = 520\nvisits = 525\n\n\
             [modules]\n\"features/x.uw\" = \"x\"\n"
        );
        let owned = |lock: &SlotLock| -> Vec<(String, String, i64)> {
            lock.fields().map(|(k, n, s)| (k.to_owned(), n.to_owned(), s)).collect()
        };
        let mut lock = SlotLock::parse(&v1).unwrap();
        assert_eq!(lock.to_text(), v1, "the fixture is canonical format-1 bytes");
        let before = owned(&lock);
        let modules_before: Vec<(String, String)> =
            lock.modules().map(|(p, part)| (p.to_owned(), part.to_owned())).collect();

        lock.set_base("troop", 520).unwrap();
        lock.set_scale("troop", "loyalty", Scale::Raw).unwrap();
        lock.set_save_schema(3).unwrap();
        let text = lock.to_text();
        assert_eq!(lock.lock_format(), 2);
        for line in [
            "\"a.b\" = 7\n",
            "stamina = 29\n",
            "visits = 530\n",
            "uwstore = 1\n",
            "uwtext_x_title = 0\n",
            "loyalty = 520\n",
            "visits = 525\n",
        ] {
            assert!(text.contains(line), "{line:?} lost or renumbered in upgrade:\n{text}");
        }
        let again = SlotLock::parse(&text).unwrap();
        assert_eq!(owned(&again), before, "every placement survives the upgrade");
        let modules_after: Vec<(String, String)> =
            again.modules().map(|(p, part)| (p.to_owned(), part.to_owned())).collect();
        assert_eq!(modules_after, modules_before);
        assert_eq!(again.base("troop"), Some(520));
        assert_eq!(again.scale("troop", "loyalty"), Some(Scale::Raw));
        assert_eq!(again.save_schema(), 3);

        let mut bare = SlotLock::parse(&v1).unwrap();
        bare.upgrade_to_v2();
        let bare_again = SlotLock::parse(&bare.to_text()).unwrap();
        assert_eq!(owned(&bare_again), before, "the bare switch renumbers nothing");
        assert_eq!(bare_again.lock_format(), 2);
    }

    #[test]
    fn scale_guard_fires_on_every_declared_change_path() {
        // (e) A declared scale that differs from the locked one is KAYIT KIRAR on
        // every path that could lock it, and a refused change rewrites nothing.
        let mut lock = SlotLock::parse("[troop]\nloyalty = 520\n").unwrap();
        lock.set_scale("troop", "loyalty", Scale::Raw).unwrap();
        let locked_text = lock.to_text();
        let err = lock.set_scale("troop", "loyalty", Scale::Milli).unwrap_err();
        assert!(err.message.contains("save break") && err.message.contains("troop.loyalty"), "{err}");
        assert_eq!(err.code, "E7", "scale changes carry the E7 save-break code");
        assert_eq!(lock.scale("troop", "loyalty"), Some(Scale::Raw));
        assert_eq!(lock.to_text(), locked_text, "a refused scale change rewrites nothing");
        lock.set_scale("troop", "loyalty", Scale::Raw).unwrap();

        // The other direction (milli locked first, raw declared) is guarded too.
        let mut other = SlotLock::new();
        other.set_scale("agent", "stamina", Scale::Milli).unwrap();
        assert!(other.set_scale("agent", "stamina", Scale::Raw).unwrap_err().message.contains("save break"));

        // Store-column path: a locked column scale cannot be re-locked away...
        let mut stored = SlotLock::parse(
            "[schema]\nformat = 2\n\n[store]\n\"race.best\" = { store = 0, base = 0, len = 5, reserved = 8, scale = \"milli\" }\n",
        )
        .unwrap();
        let column = |scale: Option<Scale>| StoreColumn { store: 0, base: 0, len: 5, reserved: 8, scale, kind: None };
        let err = stored.set_store_column("race.best", column(Some(Scale::Raw))).unwrap_err();
        assert!(err.message.contains("save break"), "{err}");
        assert_eq!(stored.store_column("race.best").unwrap().scale, Some(Scale::Milli));
        // ...but growing inside the reserved room at the same scale moves nobody:
        stored.set_store_column("race.best", StoreColumn { len: 8, ..column(Some(Scale::Milli)) }).unwrap();
        assert_eq!(stored.store_column("race.best").unwrap().len, 8);
        // ...and the two scale sources may not disagree about one field, either way round:
        let err = stored.set_scale("race", "best", Scale::Raw).unwrap_err();
        assert!(err.message.contains("save break"), "{err}");
        stored.set_scale("race", "best", Scale::Milli).unwrap();
        let err = stored.set_store_column("race.best", StoreColumn { len: 8, ..column(Some(Scale::Raw)) }).unwrap_err();
        assert!(err.message.contains("save break"), "{err}");
        assert_eq!(stored.scale("race", "best"), Some(Scale::Milli));
    }

    /// The message of a refused `insert` (see `insert`).
    fn insert_refused(lock: &mut SlotLock, kind: &str, name: &str, slot: i64) -> String {
        lock.insert(kind, name, slot).expect_err("insert must refuse this placement")
    }

    #[test]
    fn insert_below_base_floor_is_refused_and_mutates_nothing() {
        let mut lock = SlotLock::parse("[schema]\nformat = 2\n\n[base]\ntroop = 520\n\n[troop]\nloyalty = 520\n").unwrap();
        let before = lock.to_text();
        let message = insert_refused(&mut lock, "troop", "rank", 519);
        assert!(message.contains("troop.rank") && message.contains("519") && message.contains("520"), "{message}");
        assert_eq!(lock.get("troop", "rank"), None, "a refused placement is not recorded");
        assert_eq!(lock.to_text(), before, "a refused insert rewrites nothing");
    }

    #[test]
    fn insert_at_and_above_base_floor_is_unchanged() {
        let mut lock = SlotLock::parse("[schema]\nformat = 2\n\n[base]\ntroop = 520\n").unwrap();
        lock.insert("troop", "rank", 520).unwrap();
        lock.insert("troop", "visits", 521).unwrap();
        lock.insert("agent", "stamina", 3).unwrap();
        lock.insert("new_troops", "uwstore", 0).unwrap();
        assert_eq!(lock.get("troop", "rank"), Some(520));
        assert_eq!(lock.get("troop", "visits"), Some(521));
        assert_eq!(lock.get("agent", "stamina"), Some(3), "the floor is per-kind, exactly as in check_bases");
        assert_eq!(lock.get("new_troops", "uwstore"), Some(0));
        assert_eq!(SlotLock::parse(&lock.to_text()).unwrap(), lock);
    }

    #[test]
    fn insert_into_reserved_section_names_is_refused() {
        // Format 2: every section name a placement could be reinterpreted as.
        let mut v2 = SlotLock::parse("[schema]\nformat = 2\n\n[base]\ntroop = 520\n").unwrap();
        let before = v2.to_text();
        for kind in [SCHEMA, MODULES, BASE, SCALE, STORE] {
            let message = insert_refused(&mut v2, kind, "x", 1);
            assert!(message.contains(kind) && message.contains("reserved"), "{kind}: {message}");
            assert_eq!(v2.get(kind, "x"), None, "{kind} gained a placement");
        }
        assert_eq!(v2.to_text(), before, "refused inserts rewrite nothing");

        // Format 1: `schema`/`modules` are sections in every format, so they stay
        // refused; `base`/`scale`/`store` are ordinary kind tables there (the
        // `v1_reserved_section_names_stay_ordinary_kinds` semantics), so a field
        // of such a kind — pathological but legal in v1 — still inserts and
        // round-trips without inventing a floor.
        let mut v1 = SlotLock::new();
        for kind in [SCHEMA, MODULES] {
            assert!(insert_refused(&mut v1, kind, "x", 1).contains("reserved"), "{kind}");
            assert_eq!(v1.get(kind, "x"), None, "{kind} gained a placement");
        }
        v1.insert("base", "troop", 520).unwrap();
        v1.insert("scale", "x", 3).unwrap();
        v1.insert("agent", "a", 4).unwrap();
        assert_eq!(v1.get("base", "troop"), Some(520));
        let again = SlotLock::parse(&v1.to_text()).unwrap();
        assert_eq!(again.get("base", "troop"), Some(520));
        assert_eq!(again.get("scale", "x"), Some(3));
        assert_eq!(again.base("troop"), None, "no floor is invented from a v1 [base] table");
        assert_eq!(again.lock_format(), 1);
    }
}
