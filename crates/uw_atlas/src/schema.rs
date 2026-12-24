//! Record schemas (`kit-meta/records/<table>.toml`) and their `default` column (C5.2).
//!
//! A schema file names one Native table's fields in record order. Additive to the atlas
//! loader in the crate root: this module only reads the schema TOMLs; it does not change
//! atlas parsing.
//!
//! The `default` column states the kit's empty value for a field, for record literals
//! that omit the field. It is present only where that value is derivable from the schema
//! file itself, mechanically:
//!
//! - the field carries a `zero` marker (the constant whose value is 0, e.g. `tf_male`):
//!   `default = 0`;
//! - the field carries `none = 0` (0 means "nothing": `no_menu`, `no_scene`): `default = 0`;
//!   the named-0 case is `parties.party_template`, where the kit itself states the default
//!   ("Use pt_none as the default value", `module_parties.py:15`; `pt_none = 0`,
//!   `ID_party_templates.py:1`);
//! - the field is a `flags:<prefix>` bitset with no `enums` groups, so its empty value
//!   (no bits set) is `default = 0`;
//! - the field is a `list:<type>`: `default = []` (the empty list).
//!
//! Every other field has no `default` ([`FieldSchema::default`] is `None`) and is treated
//! as required unless it is `optional` ([`FieldSchema::is_required`]). No value is stated
//! for a field unless one of the rules above reads it off the file.
//!
//! `default`/`none` values are exposed as [`serde_json::Value`] so callers do not need a
//! TOML type of their own.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// One field of a record schema (`[[fields]]` of a `kit-meta/records/<table>.toml`).
#[derive(Debug, Clone, Deserialize)]
pub struct FieldSchema {
    pub name: String,
    /// Field type as written (`raw`, `ref:<table>`, `flags:<prefix>`, `bits`, `list:<type>`).
    pub ty: String,
    /// Trailing fields may be absent from a record.
    #[serde(default)]
    pub optional: bool,
    /// Where the kit says this: `<file>:<line>`.
    #[serde(default)]
    pub source: String,
    /// `ref:`/`bits:` the value that means "nothing" (`no_menu = 0`), when the schema states one.
    #[serde(default)]
    pub none: Option<serde_json::Value>,
    /// `flags:` the constant whose value is 0 (`tf_male`), when the schema states one.
    #[serde(default)]
    pub zero: Option<String>,
    /// C5.2: the field's empty/default value, when derivable from the schema file (see the
    /// module docs). `None` when the file states none.
    #[serde(default)]
    pub default: Option<serde_json::Value>,
}

impl FieldSchema {
    /// True when a record literal must state this field: it is not `optional` and the
    /// schema gives it no `default` to fall back on.
    pub fn is_required(&self) -> bool {
        !self.optional && self.default.is_none()
    }
}

/// The field layout of one Native table (`kit-meta/records/<table>.toml`).
#[derive(Debug, Clone, Deserialize)]
pub struct RecordSchema {
    pub table: String,
    /// Record word (`faction`, `troop`, ...).
    pub kind: String,
    /// Prefix stripped from the atlas id (`fac_`).
    #[serde(default)]
    pub id_prefix: String,
    /// The kit keeps each record as a Python list, not a tuple (a table fact).
    #[serde(default)]
    pub list: bool,
    pub fields: Vec<FieldSchema>,
}

impl RecordSchema {
    /// Reads one schema file (`kit-meta/records/<table>.toml`).
    pub fn from_path(path: impl AsRef<Path>) -> Result<RecordSchema, SchemaError> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|source| SchemaError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        RecordSchema::from_toml_str(&text).map_err(|err| match err {
            SchemaError::Toml(inner) => SchemaError::TomlIn { path: path.to_path_buf(), source: inner },
            other => other,
        })
    }

    /// Parses schema text and checks the invariants the schema files rely on: field
    /// names are unique within the table, every field's `ty` is a supported type
    /// (the same syntax [`parse_ty`] accepts for the record reader, except that
    /// `bits` needs no parts here — [`FieldSchema`] carries none, so the parts
    /// check stays with the `Schema` reader), and a stated `none` is a
    /// non-negative integer. A broken `ty` used to pass this path silently while
    /// the `Schema` path rejected it; both readers now refuse the same files.
    pub fn from_toml_str(text: &str) -> Result<RecordSchema, SchemaError> {
        let schema: RecordSchema =
            toml::from_str(text).map_err(|source| SchemaError::Toml(Box::new(source)))?;
        for (i, field) in schema.fields.iter().enumerate() {
            if schema.fields[..i].iter().any(|f| f.name == field.name) {
                return Err(SchemaError::DuplicateField { field: field.name.clone() });
            }
            validate_ty_syntax(&field.ty).map_err(|problem| SchemaError::InvalidField {
                field: field.name.clone(),
                problem: format!("type `{}`: {problem}", field.ty),
            })?;
            match &field.none {
                Some(none) if !none.as_i64().is_some_and(|value| value >= 0) => {
                    return Err(SchemaError::InvalidField {
                        field: field.name.clone(),
                        problem: format!("`none` must be a non-negative integer, got {none}"),
                    });
                }
                _ => {}
            }
        }
        Ok(schema)
    }

    /// Reads every `*.toml` schema in `dir`, keyed by the schema's `table` name.
    pub fn load_dir(dir: impl AsRef<Path>) -> Result<BTreeMap<String, RecordSchema>, SchemaError> {
        let dir = dir.as_ref();
        let mut paths: Vec<PathBuf> = Vec::new();
        let entries = std::fs::read_dir(dir).map_err(|source| SchemaError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        for entry in entries {
            let entry = entry.map_err(|source| SchemaError::Io {
                path: dir.to_path_buf(),
                source,
            })?;
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "toml") {
                paths.push(path);
            }
        }
        paths.sort();
        let mut out = BTreeMap::new();
        let mut seen: BTreeMap<String, PathBuf> = BTreeMap::new();
        for path in paths {
            let schema = RecordSchema::from_path(&path)?;
            // Two files naming one table used to be a silent last-one-wins (while a
            // duplicate *field* inside one file is an error): refuse, naming both.
            if let Some(first) = seen.get(&schema.table) {
                return Err(SchemaError::DuplicateTable {
                    table: schema.table.clone(),
                    first: first.clone(),
                    second: path,
                });
            }
            seen.insert(schema.table.clone(), path);
            out.insert(schema.table.clone(), schema);
        }
        Ok(out)
    }

    /// The field named `name`, if the schema has one.
    pub fn field(&self, name: &str) -> Option<&FieldSchema> {
        self.fields.iter().find(|field| field.name == name)
    }
}

/// Everything that can go wrong while loading a record schema. The TOML errors
/// are boxed: `toml::de::Error` alone made this enum 128+ bytes
/// (clippy `result_large_err`); boxing keeps every variant small.
#[derive(Debug)]
pub enum SchemaError {
    Io { path: PathBuf, source: std::io::Error },
    Toml(Box<toml::de::Error>),
    TomlIn { path: PathBuf, source: Box<toml::de::Error> },
    DuplicateField { field: String },
    /// Two files in one directory declare the same `table` (see `load_dir`).
    DuplicateTable { table: String, first: PathBuf, second: PathBuf },
    /// A field's `ty` syntax or `none` value is not one the schema files allow.
    InvalidField { field: String, problem: String },
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchemaError::Io { path, source } => write!(f, "cannot read schema {}: {source}", path.display()),
            SchemaError::Toml(source) => write!(f, "cannot parse schema: {source}"),
            SchemaError::TomlIn { path, source } => {
                write!(f, "cannot parse schema {}: {source}", path.display())
            }
            SchemaError::DuplicateField { field } => write!(f, "schema field `{field}` appears twice"),
            SchemaError::DuplicateTable { table, first, second } => write!(
                f,
                "schema table `{table}` is defined twice: {} and {}",
                first.display(),
                second.display()
            ),
            SchemaError::InvalidField { field, problem } => {
                write!(f, "schema field `{field}`: {problem}")
            }
        }
    }
}

impl std::error::Error for SchemaError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SchemaError::Io { source, .. } => Some(source),
            SchemaError::Toml(source) => Some(source.as_ref()),
            SchemaError::TomlIn { source, .. } => Some(source.as_ref()),
            SchemaError::DuplicateField { .. }
            | SchemaError::DuplicateTable { .. }
            | SchemaError::InvalidField { .. } => None,
        }
    }
}

impl From<toml::de::Error> for SchemaError {
    fn from(source: toml::de::Error) -> SchemaError {
        SchemaError::Toml(Box::new(source))
    }
}

/// Checks a `RecordSchema` field type string is one the schema files may use:
/// the syntax [`parse_ty_at`] accepts, minus its `bits`-needs-parts rule (a
/// [`FieldSchema`] carries no parts to check; the record reader's `Schema`
/// enforces that half). Depth-limited like `parse_ty` so a hostile
/// `list:list:…` text errors instead of recursing unboundedly.
fn validate_ty_syntax(text: &str) -> Result<(), String> {
    validate_ty_at(text, 0)
}

fn validate_ty_at(text: &str, depth: usize) -> Result<(), String> {
    if depth > MAX_TY_DEPTH {
        return Err(format!("type `{text}` is nested too deeply (over {MAX_TY_DEPTH} `list:` levels)"));
    }
    match text {
        "raw" | "text" | "bool" | "number_raw" | "number_milli" | "bits" => return Ok(()),
        _ => {}
    }
    if let Some(inner) = text.strip_prefix("tuple:") {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() < 2 || parts.iter().any(|part| part.is_empty()) {
            return Err(format!("type `{text}` is not a supported tuple (needs at least two element types)"));
        }
        for part in parts {
            validate_ty_at(part, depth + 1)?;
        }
        return Ok(());
    }
    if let Some(table) = text.strip_prefix("ref:") {
        if table.is_empty() {
            return Err("`ref:` needs a table name".into());
        }
        return Ok(());
    }
    if let Some(list) = text.strip_prefix("flags:") {
        let prefixes: Vec<&str> = list.split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
        if prefixes.is_empty() {
            return Err("`flags:` needs at least one constant prefix".into());
        }
        return Ok(());
    }
    if let Some(inner) = text.strip_prefix("list:") {
        return validate_ty_at(inner, depth + 1);
    }
    Err(format!(
        "type `{text}` is not supported (allowed: `raw`, `text`, `bool`, `number_raw`, `number_milli`, `ref:<table>`, `flags:<prefix>`, `bits`, `list:<type>`, `tuple:<t1>,<t2>,…`)"
    ))
}

// ---------------------------------------------------------------------------
// Record-text schema reader (SAL-A15; moved verbatim from `uw_decomp::records`).
//
// Separate section on purpose: the types above (`RecordSchema`/`FieldSchema`,
// SAL-A09 defaults logic) stay untouched. These reader types (`Schema`, `Field`,
// `FlagEnum`, `BitPart`, `Ty`, `parse_ty`) are the validating reader the record
// printer/parser in `uw_decomp::records` drives; that crate re-exports them so
// `uw_decomp::records::Schema` and friends keep working. Error type stays
// `String` and `from_toml` (not `from_toml_str`) stays the name, exactly as
// the reader behaved in `uw_decomp`.
// ---------------------------------------------------------------------------

/// One field of a record.
#[derive(Debug, Clone, Deserialize)]
pub struct Field {
    pub name: String,
    /// Field type: `raw`, `ref:<table>`, `flags:<prefix>[,<prefix>…]`, `bits` or `list:<type>`.
    pub ty: String,
    /// Trailing fields may be absent from a record.
    #[serde(default)]
    pub optional: bool,
    /// Where the kit says this: `<file>:<line>`.
    pub source: String,
    /// `ref:` the value that means "nothing" (`no_menu = 0`): it prints `none` and reads back as it.
    #[serde(default)]
    pub none: Option<toml::Value>,
    /// `flags:` enum groups: `value & mask` names one constant with `prefix`.
    #[serde(default)]
    pub enums: Vec<FlagEnum>,
    /// `flags:` the constant whose value is 0 (`tf_male`); printed instead of an empty list.
    #[serde(default)]
    pub zero: Option<String>,
    /// `flags:` how the constants begin that stand for several flags at once (`itc_scimitar`), said in a text with
    /// UW's own names.
    #[serde(default)]
    pub sets: Option<String>,
    /// `bits:` the packed parts, in printing order.
    #[serde(default)]
    pub parts: Vec<BitPart>,
    /// What the field holds when the text leaves it out, when the schema states it.
    #[serde(default)]
    pub default: Option<toml::Value>,
    /// `bits:` bits above the parts that the kit's headers always set and never read (`bignum`), as a
    /// decimal number: text without a `rest` means these.
    #[serde(default)]
    pub filler: Option<String>,
    /// What a record calls the field where the kit gives it no name: `files` for `field_3` of a sound. The other name is
    /// read as well.
    #[serde(default)]
    pub called: Option<String>,
    /// The names of the parts of a list in the field (`duration, resource, first, last` of an animation's step), in
    /// order. Whoever writes the list without names is read as well.
    #[serde(default)]
    pub pieces: Vec<String>,
    /// How many of them the game always reads.
    #[serde(default)]
    pub least: usize,
    /// What the last ones of `pieces` are when the text does not say them.
    #[serde(default)]
    pub usual: Vec<toml::Value>,
    /// The values behind the last field are more of the same (the steps of an animation): each has the field's name.
    #[serde(default)]
    pub again: bool,
    /// The type `uw new <mod>` shows the field with, where the language itself still takes it as written.
    #[serde(default)]
    pub project_ty: Option<String>,
}

/// One enum group of a `flags:` field.
#[derive(Debug, Clone, Deserialize)]
pub struct FlagEnum {
    /// Bit mask, as a TOML integer or a kit constant name.
    pub mask: toml::Value,
    /// The word that says one of them alone: `volume 9` for `flags [sf_vol_9]`.
    #[serde(default)]
    pub said: Option<String>,
    /// Constant-name prefix of the values in this group.
    pub prefix: String,
}

/// One part of a `bits:` field.
#[derive(Debug, Clone, Deserialize)]
pub struct BitPart {
    pub name: String,
    pub shift: u32,
    pub width: u32,
    /// Where the kit says this: `<file>:<line>`.
    pub source: String,
    /// Optional inner type for the extracted value (for example `ref:factions`).
    #[serde(default)]
    pub ty: Option<String>,
    /// What the numbers 0, 1, 2 … mean, in a text with UW's own names: `["cut", "pierce", "blunt"]`.
    #[serde(default)]
    pub names: Vec<String>,
    /// The part whose bits begin inside this one: with nothing below them, this part only repeats that one.
    #[serde(default)]
    pub repeats: Option<String>,
    /// The part in a unit people know: `kilos` for a weight held in quarters.
    #[serde(default)]
    pub unit: Option<Unit>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Unit {
    pub name: String,
    /// how many of the held number make one
    pub per: u32,
}

/// A field type, checked at schema load and used by the printer and the parser.
#[derive(Debug, Clone)]
pub enum Ty {
    Raw,
    /// A text value (`ty = "text"`): printed quoted, carried as-is.
    Text,
    /// A boolean (`ty = "bool"`): the atlas holds `0`/`1`, readable form is `true`/`false`.
    Bool,
    /// A plain integer (`ty = "number_raw"`): carried as-is, unlike [`Ty::Raw`] it is typed.
    NumberRaw,
    /// A fixed-point integer in thousandths (`ty = "number_milli"`): `1500` reads as `1.5`.
    NumberMilli,
    Ref(String),
    Flags(Vec<String>),
    Bits,
    List(Box<Ty>),
    /// A fixed-shape tuple (`ty = "tuple:<t1>,<t2>,…"`), elements in schema order.
    Tuple(Vec<Ty>),
}

/// Deepest `list:` nesting a field type may carry. `parse_ty` recurses once
/// per `list:` wrapper (and `decode_ty`/`encode_ty` once per `Ty::List` on
/// the way back), so a schema text like `list:list:list:…` × 10000 overflowed
/// a 2 MiB stack instead of erroring (W8-10). 256 mirrors
/// `MAX_VALUE_DEPTH` in `uw_decomp::records`; real schemas nest two or three.
const MAX_TY_DEPTH: usize = 256;

/// Reads a field type string; `field` supplies the parts (`bits`) and flags settings.
pub fn parse_ty(text: &str, field: &Field) -> Result<Ty, String> {
    parse_ty_at(text, field, 0)
}

fn parse_ty_at(text: &str, field: &Field, depth: usize) -> Result<Ty, String> {
    if depth > MAX_TY_DEPTH {
        return Err(format!("type `{text}` is nested too deeply (over {MAX_TY_DEPTH} `list:` levels)"));
    }
    if text == "raw" {
        return Ok(Ty::Raw);
    }
    if text == "text" {
        return Ok(Ty::Text);
    }
    if text == "bool" {
        return Ok(Ty::Bool);
    }
    if text == "number_raw" {
        return Ok(Ty::NumberRaw);
    }
    if text == "number_milli" {
        return Ok(Ty::NumberMilli);
    }
    if let Some(inner) = text.strip_prefix("tuple:") {
        // Elements are comma-separated; an element is a bare word (`text`, `number_milli`)
        // or a `word:…` form. A `flags:` element carrying several prefixes would itself
        // contain commas and is therefore not expressible inside a tuple (no schema does).
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() < 2 || parts.iter().any(|part| part.is_empty()) {
            return Err(format!("type `{text}` is not a supported tuple (needs at least two element types)"));
        }
        let mut elems = Vec::with_capacity(parts.len());
        for part in parts {
            elems.push(parse_ty_at(part, field, depth + 1)?);
        }
        return Ok(Ty::Tuple(elems));
    }
    if text == "bits" {
        if field.parts.is_empty() {
            return Err("`bits` needs [[fields.parts]] entries".into());
        }
        return Ok(Ty::Bits);
    }
    if let Some(table) = text.strip_prefix("ref:") {
        if table.is_empty() {
            return Err("`ref:` needs a table name".into());
        }
        return Ok(Ty::Ref(table.to_string()));
    }
    if let Some(list) = text.strip_prefix("flags:") {
        let prefixes: Vec<String> =
            list.split(',').map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect();
        if prefixes.is_empty() {
            return Err("`flags:` needs at least one constant prefix".into());
        }
        return Ok(Ty::Flags(prefixes));
    }
    if let Some(inner) = text.strip_prefix("list:") {
        return Ok(Ty::List(Box::new(parse_ty_at(inner, field, depth + 1)?)));
    }
    Err(format!(
        "type `{text}` is not supported (allowed: `raw`, `text`, `bool`, `number_raw`, `number_milli`, `ref:<table>`, `flags:<prefix>`, `bits`, `list:<type>`, `tuple:<t1>,<t2>,…`)"
    ))
}

/// The field layout of one atlas table (`kit-meta/records/<table>.toml`).
#[derive(Debug, Clone, Deserialize)]
pub struct Schema {
    pub table: String,
    /// Record word (`faction`, `troop`, …).
    pub kind: String,
    /// Prefix stripped from the atlas id (`fac_`).
    pub id_prefix: String,
    /// The kit keeps each record as a Python list (`{"list": …}` in the atlas), not a tuple.
    /// A table fact (troops, items, dialogs, animations), so the record text does not repeat it.
    #[serde(default)]
    pub list: bool,
    pub fields: Vec<Field>,
}

impl Schema {
    /// Reads one `kit-meta/records/<table>.toml`.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Schema, String> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Schema::from_toml(&text)
    }

    /// Parses and checks schema text: field order, unique names and the supported field types.
    pub fn from_toml(text: &str) -> Result<Schema, String> {
        let schema: Schema = toml::from_str(text).map_err(|e| format!("schema: {e}"))?;
        for (i, field) in schema.fields.iter().enumerate() {
            parse_ty(&field.ty, field).map_err(|e| format!("field `{}`: {e}", field.name))?;
            if let Some(none) = &field.none
                && !matches!(none, toml::Value::Integer(value) if *value >= 0)
            {
                return Err(format!("field `{}`: `none` must be a non-negative integer", field.name));
            }
            for (j, part) in field.parts.iter().enumerate() {
                if part.width == 0 {
                    return Err(format!("field `{}`: part `{}` has width 0", field.name, part.name));
                }
                if field.parts[..j].iter().any(|p| p.name == part.name) {
                    return Err(format!("field `{}`: part `{}` appears twice", field.name, part.name));
                }
                if let Some(ty) = &part.ty {
                    parse_ty(ty, field)
                        .map_err(|e| format!("field `{}`: part `{}`: {e}", field.name, part.name))?;
                }
            }
            for group in &field.enums {
                if group.prefix.is_empty() {
                    return Err(format!("field `{}`: enum prefix is empty", field.name));
                }
            }
            if schema.fields[..i].iter().any(|f| f.name == field.name) {
                return Err(format!("field `{}` appears twice", field.name));
            }
        }
        Ok(schema)
    }
}

