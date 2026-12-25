//! Payload shapes shared with the frontend (must match `studio/src/api.ts`).

use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct ModBlockRef {
    pub(crate) id: String,
    pub(crate) label: String,
}

#[derive(Serialize)]
pub(crate) struct ModRecordRef {
    pub(crate) id: String,
}

#[derive(Serialize)]
pub(crate) struct ModTableInfo {
    pub(crate) blocks: Vec<ModBlockRef>,
    pub(crate) records: Vec<ModRecordRef>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModSummary {
    pub(crate) folder: String,
    pub(crate) uw_dir: String,
    pub(crate) tables: std::collections::BTreeMap<String, ModTableInfo>,
    pub(crate) variables: Vec<String>,
    pub(crate) report: Option<String>,
    pub(crate) block_count: usize,
    pub(crate) record_count: usize,
}

#[derive(Serialize)]
pub(crate) struct FileEntry {
    pub(crate) path: String,
    pub(crate) rel: String,
    pub(crate) name: String,
    pub(crate) kind: &'static str,
    pub(crate) ext: String,
}

/// `list_files` result: the entries plus whether the backend caps
/// (`MAX_LIST_ENTRIES = 100_000` entries / `MAX_LIST_DEPTH = 16`, see
/// `platform.rs`) cut the listing short.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListFilesOut {
    pub(crate) entries: Vec<FileEntry>,
    pub(crate) truncated: bool,
}

/// One watched file's identity (`watch_snapshot` row).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WatchEntryOut {
    pub(crate) path: String,
    pub(crate) mtime: u64,
    pub(crate) len: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WatchSnapshotOut {
    pub(crate) entries: Vec<WatchEntryOut>,
    pub(crate) truncated: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Diagnostic {
    pub(crate) file: String,
    pub(crate) line: u64,
    pub(crate) column: u64,
    pub(crate) end_line: u64,
    pub(crate) end_column: u64,
    pub(crate) severity: String,
    pub(crate) code: String,
    pub(crate) message: String,
    pub(crate) help: Option<String>,
}
