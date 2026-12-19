// Backend bridge for the S06 Record Workshop. Existing read calls go through
// `api.tableProjectRecords`; the new workshop engine commands are invoked
// directly from this module (they are registered in studio/src-tauri/src/lib.rs
// and typed locally so the shared api.ts contract stays append-only).

import { invoke } from "@tauri-apps/api/core";
import { api, type TableProjectRecordsResult, type TableRecord } from "../../api";
import type { WorkshopSchema } from "./workshopModel";

export interface WorkshopRecordsResult extends Omit<TableProjectRecordsResult, "schemas"> {
  schemas: WorkshopSchema[];
  fileHashes: Record<string, string>;
}

export async function loadWorkshopRecords(root: string): Promise<WorkshopRecordsResult> {
  const result = await api.tableProjectRecords(root);
  return result as unknown as WorkshopRecordsResult;
}

export function tableBaseRecord(root: string, table: string, id: string): Promise<TableRecord> {
  return invoke<TableRecord>("table_base_record", { root, table, id });
}

export function tableAtlasRecords(root: string, table: string): Promise<TableRecord[]> {
  return invoke<TableRecord[]>("table_atlas_records", { root, table });
}

export interface WorkshopChange {
  op: "edit" | "clear" | "create" | "delete" | "revert_override" | "restore";
  file: string;
  expectedHash?: string | null;
  mode?: "new" | "override" | null;
  kind?: string | null;
  id?: string | null;
  like?: string | null;
  fields?: Array<{ name: string; text: string }>;
  field?: string | null;
  content?: string | null;
}

export interface WorkshopSavedFile {
  file: string;
  changed: boolean;
  afterHash: string | null;
  beforeExists: boolean;
  beforeContent: string | null;
  backup: string | null;
}

export interface WorkshopApplyResult {
  files: WorkshopSavedFile[];
  warnings: string[];
}

export function tableApplyChanges(
  root: string,
  ops: WorkshopChange[],
  reason: string,
): Promise<WorkshopApplyResult> {
  return invoke<WorkshopApplyResult>("table_apply_changes", { root, ops, reason });
}

export interface WorkshopBackups {
  tool: string;
  keepPerFile: number;
  entries: Array<{ file: string; backup: string; at: number; bytes: number; reason: string }>;
}

export function tableBackups(root: string): Promise<WorkshopBackups> {
  return invoke<WorkshopBackups>("table_backups", { root });
}
