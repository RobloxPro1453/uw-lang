//! UW Studio core library (headless): the model and loaders shared by the
//! desktop app (Tauri backend in `studio/src-tauri`) — no window code here.
//!
//! - `engine` — pure model of a decompiled mod (`rawops.json`): blocks,
//!   records, cross-references.
//! - `storage` — disk: loads a decompile folder (`<mod>/uw/`) into the model.
//! - `data` — the `uw-flow/1` document model plus `flow_from_rawops`
//!   (decompile blocks -> flow graph projection).
//! - `layout` / `text` — flow-graph layout (sugiyama-ish) and text helpers
//!   used by `data`.
//!
//! The former egui shell was archived to `docs/arsiv/uw_studio_egui_kabugu/`
//! when the app moved to Tauri (2026-12-09).

pub mod data;
pub mod engine;
pub mod layout;
pub mod storage;
pub mod text;
