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
    /// names are unique within the table.
    pub fn from_toml_str(text: &str) -> Result<RecordSchema, SchemaError> {
        let schema: RecordSchema = toml::from_str(text).map_err(SchemaError::Toml)?;
        for (i, field) in schema.fields.iter().enumerate() {
            if schema.fields[..i].iter().any(|f| f.name == field.name) {
                return Err(SchemaError::DuplicateField { field: field.name.clone() });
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
        for path in paths {
            let schema = RecordSchema::from_path(&path)?;
            out.insert(schema.table.clone(), schema);
        }
        Ok(out)
    }

    /// The field named `name`, if the schema has one.
    pub fn field(&self, name: &str) -> Option<&FieldSchema> {
        self.fields.iter().find(|field| field.name == name)
    }
}

/// Everything that can go wrong while loading a record schema.
#[derive(Debug)]
pub enum SchemaError {
    Io { path: PathBuf, source: std::io::Error },
    Toml(toml::de::Error),
    TomlIn { path: PathBuf, source: toml::de::Error },
    DuplicateField { field: String },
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
        }
    }
}

impl std::error::Error for SchemaError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SchemaError::Io { source, .. } => Some(source),
            SchemaError::Toml(source) => Some(source),
            SchemaError::TomlIn { source, .. } => Some(source),
            SchemaError::DuplicateField { .. } => None,
        }
    }
}

impl From<toml::de::Error> for SchemaError {
    fn from(source: toml::de::Error) -> SchemaError {
        SchemaError::Toml(source)
    }
}
