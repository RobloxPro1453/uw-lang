// Screen position editing: drag math + S28 shared-history command (U08).
//
// A move always goes through the backend `screen_apply_position` command: it re-validates the
// expected SHA-256 (conflict guard), re-locates the source statement, rotates a backup under
// `.uw-studio/backups/ekran/`, parses the candidate and replaces the target atomically. This
// module adds the drag arithmetic (clamped to the screen, rounded to 4 decimals like the
// backend's formatter) and wraps one move into a `HistoryCommand` for the shared undo/redo stack
// (S28). Forward and backward writes each carry the expected hash of the current state, so an
// external edit between steps is reported as a conflict instead of being overwritten.

import { HistoryError, type HistoryCommand } from "../../history.ts";
import { dxFor, type UiCalibration } from "./calibration.ts";
import type { EditablePosition, OverlayLayout } from "./model.ts";

export interface ScreenBackupEntry {
  id: string;
  originalRel: string;
  kind: string;
  createdAt: string;
  sha256: string;
  bytes: number;
  reason: string;
}

export interface ScreenPositionRequest {
  file: string;
  expectedSha256: string;
  screen?: string | null;
  line: number;
  target: string;
  sourceKind: string;
  oldX: number;
  oldY: number;
  newX: number;
  newY: number;
}

export interface ScreenApplyResult {
  file: string;
  path: string;
  sha256: string;
  previousSha256: string;
  bytesBefore: number;
  bytesAfter: number;
  backup: ScreenBackupEntry;
  line: number;
  target: string;
  sourceKind: string;
  oldX: number;
  oldY: number;
  newX: number;
  newY: number;
  statement: string;
}

export interface ScreenMoveWriter {
  applyPosition(root: string, request: ScreenPositionRequest): Promise<ScreenApplyResult>;
}

function clamp(value: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, value));
}

/** Rounds to the 4-decimal precision the backend writes into `.uw` source. */
export function roundCoord(value: number): number {
  const rounded = Math.round(value * 10_000) / 10_000;
  return Object.is(rounded, -0) ? 0 : rounded;
}

/** Visible left/bottom corner of an editable overlay before any drag. */
export function sourceVisibleCorner(
  cal: UiCalibration,
  edit: EditablePosition,
  overlayKind: string,
): { left: number; bottom: number } {
  if (edit.sourceKind === "call") {
    return { left: edit.oldX, bottom: edit.oldY };
  }
  return { left: edit.oldX - dxFor(cal, overlayKind), bottom: edit.oldY };
}

/**
 * Source coordinates after dragging an editable overlay by `(deltaX, deltaY)` screen units.
 * The visible corner is clamped to the screen rectangle (`0..screen_w`, `0..screen_h`); the
 * returned values are the new source literals (written x for `.position`, visible corner for
 * `ui.*_at` calls), rounded like the backend formatter.
 */
export function moveSourceCoordinates(
  cal: UiCalibration,
  edit: EditablePosition,
  overlayKind: string,
  deltaX: number,
  deltaY: number,
): { x: number; y: number } {
  const start = sourceVisibleCorner(cal, edit, overlayKind);
  const targetLeft = clamp(start.left + deltaX, 0, cal.screen_w);
  const targetBottom = clamp(start.bottom + deltaY, 0, cal.screen_h);
  return {
    x: roundCoord(edit.oldX + (targetLeft - start.left)),
    y: roundCoord(edit.oldY + (targetBottom - start.bottom)),
  };
}

/** Source coordinates from explicit drag values in screen units (no delta, absolute visible corner). */
export function sourceCoordinatesAtVisible(
  cal: UiCalibration,
  edit: EditablePosition,
  overlayKind: string,
  visibleLeft: number,
  visibleBottom: number,
): { x: number; y: number } {
  const start = sourceVisibleCorner(cal, edit, overlayKind);
  const targetLeft = clamp(visibleLeft, 0, cal.screen_w);
  const targetBottom = clamp(visibleBottom, 0, cal.screen_h);
  return {
    x: roundCoord(edit.oldX + (targetLeft - start.left)),
    y: roundCoord(edit.oldY + (targetBottom - start.bottom)),
  };
}

export interface ScreenMoveOptions {
  writer: ScreenMoveWriter;
  root: string;
  file: string;
  screen?: string | null;
  edit: EditablePosition;
  shaBefore: string;
  newX: number;
  newY: number;
  label?: string;
  /** Called after each successful forward/undo write (reload screens, notify editor). */
  onApplied?: (result: ScreenApplyResult) => void | Promise<void>;
}

function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
}

function wrapBackendError(error: unknown): HistoryError {
  if (error instanceof HistoryError) return error;
  const message = errorMessage(error);
  if (message.includes("CONFLICT:")) {
    return new HistoryError(
      "conflict",
      "Dosya diskte değişmiş; taşıma iptal edildi. Önce Yenile'ye basın.",
    );
  }
  return new HistoryError("write", `Taşıma uygulanamadı: ${message}`);
}

/**
 * Builds the persisted history step for one screen move. `do` moves from the original source
 * coordinates to the requested ones; `undo` writes the original coordinates back; `do` again
 * redoes the move. Each direction checks the SHA-256 the previous direction produced.
 */
export function createScreenMoveCommand(options: ScreenMoveOptions): HistoryCommand {
  const { edit } = options;
  const target = { x: roundCoord(options.newX), y: roundCoord(options.newY) };
  let current = { x: edit.oldX, y: edit.oldY };
  let currentSha = options.shaBefore;
  const label =
    options.label ??
    `Ekran: ${edit.target} (${edit.line}. satır) → (${target.x}, ${target.y})`;
  const path = `${options.root.replace(/[\\/]+$/, "")}/${options.file}`;

  const write = async (
    from: { x: number; y: number },
    to: { x: number; y: number },
  ): Promise<ScreenApplyResult> => {
    let result: ScreenApplyResult;
    try {
      result = await options.writer.applyPosition(options.root, {
        file: options.file,
        expectedSha256: currentSha,
        screen: options.screen ?? null,
        line: edit.line,
        target: edit.target,
        sourceKind: edit.sourceKind,
        oldX: from.x,
        oldY: from.y,
        newX: to.x,
        newY: to.y,
      });
    } catch (error) {
      throw wrapBackendError(error);
    }
    currentSha = result.sha256;
    current = { x: to.x, y: to.y };
    if (options.onApplied) await options.onApplied(result);
    return result;
  };

  return {
    label,
    workshop: "screen",
    persists: true,
    weightBytes: Math.max(64, edit.statement.length * 2),
    meta: {
      file: options.file,
      screen: options.screen ?? null,
      line: edit.line,
      target: edit.target,
      paths: [path],
      before: { x: edit.oldX, y: edit.oldY },
      after: target,
    },
    async do(): Promise<void> {
      await write(current, target);
    },
    async undo(): Promise<void> {
      await write(current, { x: edit.oldX, y: edit.oldY });
    },
  };
}

/** Display helper: a compact coordinate string such as `0.250`, `0.5`. */
export function formatCoord(value: number): string {
  if (!Number.isFinite(value)) return "?";
  return String(roundCoord(value));
}

/** True when an overlay layout carries an editable source position. */
export function isEditableLayout(layout: OverlayLayout): layout is OverlayLayout & {
  source: OverlayLayout["source"] & { edit: EditablePosition };
} {
  return !!layout.source.edit;
}
