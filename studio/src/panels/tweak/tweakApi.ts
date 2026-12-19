// Thin Tauri command wrappers for the Oyun Ayarları panel (S29b).
// Every write goes through `uw_tweak` on the Rust side (generator + safe writer).

import { invoke } from "@tauri-apps/api/core";
import type {
  ApplyResult,
  BackupEntry,
  GridValues,
  PreviewResult,
  RestoreResult,
  TweakLoadOk,
} from "./model";

export interface BackupListResult {
  ok: true;
  dir?: string;
  manifest?: string;
  backups: BackupEntry[];
}

export const tweakApi = {
  load(root: string): Promise<TweakLoadOk> {
    return invoke("tweak_load", { root });
  },
  preview(root: string, state: GridValues): Promise<PreviewResult> {
    return invoke("tweak_preview", { root, state });
  },
  apply(root: string, state: GridValues, expectedSha: string | null): Promise<ApplyResult> {
    return invoke("tweak_apply", { root, state, expectedSha });
  },
  backups(root: string): Promise<BackupListResult> {
    return invoke("tweak_backups", { root });
  },
  restoreBackup(root: string, file: string, expectedSha: string | null): Promise<RestoreResult> {
    return invoke("tweak_restore_backup", { root, file, expectedSha });
  },
};
