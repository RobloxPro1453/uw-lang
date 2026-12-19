// Screen panel backend bridge (U08): typed wrappers around the `screen_*` Tauri commands.
// Kept inside the panel folder so shared `api.ts` stays untouched; the backend module is
// `studio/src-tauri/src/screen.rs` (registered in `lib.rs`).

import { invoke } from "@tauri-apps/api/core";
import type {
  ScreenApplyResult,
  ScreenBackupEntry,
  ScreenMoveWriter,
  ScreenPositionRequest,
} from "./edit.ts";
import type { OverlayInput } from "./model.ts";

export interface ScreenInfo {
  name: string;
  screenName: string;
  presentation: string;
  file: string | null;
  fileSha256: string | null;
  line: number;
  overlays: OverlayInput[];
  warnings: string[];
}

export interface ScreenProject {
  root: string;
  screens: ScreenInfo[];
  warnings: string[];
}

export interface ScreenRestoreResult {
  file: string;
  path: string;
  restoredFrom: string;
  sha256: string;
  bytes: number;
  preRestoreId?: string | null;
}

export const screenApi = {
  project(root: string): Promise<ScreenProject> {
    return invoke("screen_project_screens", { root });
  },
  applyPosition(root: string, edit: ScreenPositionRequest): Promise<ScreenApplyResult> {
    return invoke("screen_apply_position", { root, edit });
  },
  backups(root: string, file?: string): Promise<ScreenBackupEntry[]> {
    return invoke("screen_backups", { root, file: file ?? null });
  },
  restoreBackup(root: string, id: string): Promise<ScreenRestoreResult> {
    return invoke("screen_restore_backup", { root, id });
  },
};

/** Writer passed to the S28 history command factory. */
export const screenMoveWriter: ScreenMoveWriter = {
  applyPosition(root, request) {
    return screenApi.applyPosition(root, request);
  },
};
