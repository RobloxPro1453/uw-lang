//! Payload shapes shared with the frontend (must match `studio/src/api.ts`).

use serde::Serialize;

// ---------------------------------------------------------------------------
// Payload shapes (must match `studio/src/api.ts`)
// ---------------------------------------------------------------------------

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
#[serde(rename_all = "camelCase")]
pub(crate) struct XrefHitOut {
    pub(crate) kind: String,
    pub(crate) op_name: String,
    pub(crate) block_label: String,
    pub(crate) table: String,
}

#[derive(Serialize)]
pub(crate) struct RecordRow {
    pub(crate) id: String,
    pub(crate) value: serde_json::Value,
}

#[derive(Serialize)]
pub(crate) struct FileEntry {
    pub(crate) path: String,
    pub(crate) rel: String,
    pub(crate) name: String,
    pub(crate) kind: &'static str,
    pub(crate) ext: String,
}

#[derive(Serialize)]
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) help: Option<String>,
}


#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CaptureResult {
    pub(crate) code: i32,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}
