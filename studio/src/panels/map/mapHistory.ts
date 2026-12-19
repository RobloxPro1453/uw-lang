// Panel-scoped undo/redo history for Map Atelier frontend edits
// (party drafts + zones/routes). Limits follow the approved S14 rule:
// at most 128 steps and 128 MB; the oldest entries are dropped first.
// S28 will replace this with the shared command stack.

import type { MapZone } from "../../api";

export interface PartyDraft {
  x?: number;
  y?: number;
  direction?: number;
  name?: string;
  icon?: string;
  faction?: string;
  menu?: string;
}

export type DraftMap = Record<string, PartyDraft>;

export interface MapEditSnapshot {
  drafts: DraftMap;
  zones: MapZone[];
}

export interface HistoryEntry {
  id: number;
  label: string;
  kind: string;
  mergeKey?: string;
  at: number;
  bytes: number;
  before: MapEditSnapshot;
  after: MapEditSnapshot;
}

export const MAX_HISTORY_STEPS = 128;
export const MAX_HISTORY_BYTES = 128 * 1024 * 1024;

export function cloneSnapshot(s: MapEditSnapshot): MapEditSnapshot {
  return JSON.parse(JSON.stringify(s)) as MapEditSnapshot;
}

export function snapshotBytes(s: MapEditSnapshot): number {
  try {
    return JSON.stringify(s).length * 2;
  } catch {
    return 1024;
  }
}

export function sameSnapshot(a: MapEditSnapshot, b: MapEditSnapshot): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

export class MapHistory {
  private undoStack: HistoryEntry[] = [];
  private redoStack: HistoryEntry[] = [];
  private bytes = 0;
  private seq = 1;

  push(
    before: MapEditSnapshot,
    after: MapEditSnapshot,
    label: string,
    kind: string,
    mergeKey?: string,
    now: number = Date.now(),
  ): void {
    const b = cloneSnapshot(before);
    const a = cloneSnapshot(after);
    if (sameSnapshot(b, a)) return;
    // Coalesce rapid edits of the same field (e.g. typing in a zone label).
    const last = this.undoStack[this.undoStack.length - 1];
    if (mergeKey && last && last.mergeKey === mergeKey && now - last.at < 800) {
      this.bytes -= last.bytes;
      last.after = a;
      last.at = now;
      last.bytes = snapshotBytes(last.before) + snapshotBytes(last.after);
      this.bytes += last.bytes;
      this.redoStack = [];
      this.trim();
      return;
    }
    this.redoStack = [];
    const bytes = snapshotBytes(b) + snapshotBytes(a);
    this.undoStack.push({ id: this.seq++, label, kind, mergeKey, at: now, bytes, before: b, after: a });
    this.bytes += bytes;
    this.trim();
  }

  private trim(): void {
    while (this.undoStack.length > MAX_HISTORY_STEPS) {
      const dropped = this.undoStack.shift();
      if (dropped) this.bytes -= dropped.bytes;
    }
    while (this.undoStack.length > 1 && this.bytes > MAX_HISTORY_BYTES) {
      const dropped = this.undoStack.shift();
      if (dropped) this.bytes -= dropped.bytes;
    }
  }

  undo(): HistoryEntry | null {
    const entry = this.undoStack.pop();
    if (!entry) return null;
    this.bytes -= entry.bytes;
    this.redoStack.push(entry);
    return entry;
  }

  redo(): HistoryEntry | null {
    const entry = this.redoStack.pop();
    if (!entry) return null;
    this.undoStack.push(entry);
    this.bytes += entry.bytes;
    this.trim();
    return entry;
  }

  clear(): void {
    this.undoStack = [];
    this.redoStack = [];
    this.bytes = 0;
  }

  /** Drops only the redo branch (used when a terrain edit supersedes it). */
  clearRedoOnly(): void {
    this.redoStack = [];
  }

  canUndo(): boolean {
    return this.undoStack.length > 0;
  }

  canRedo(): boolean {
    return this.redoStack.length > 0;
  }

  peekUndoLabel(): string | null {
    return this.undoStack[this.undoStack.length - 1]?.label ?? null;
  }

  peekRedoLabel(): string | null {
    return this.redoStack[this.redoStack.length - 1]?.label ?? null;
  }

  stepCount(): number {
    return this.undoStack.length;
  }

  byteCount(): number {
    return this.bytes;
  }
}

/** Normalizes a degree angle into [0, 360). */
export function normalizeDegrees(deg: number): number {
  if (!Number.isFinite(deg)) return 0;
  let out = deg % 360;
  if (out < 0) out += 360;
  // Avoid -0 / 360.0000000001 style artifacts.
  const rounded = Math.round(out * 1000) / 1000;
  return rounded >= 360 ? 0 : rounded;
}

/** Rounds world coordinates to a snap step (0 = off). */
export function snapValue(v: number, step: number): number {
  if (!Number.isFinite(v)) return 0;
  if (!Number.isFinite(step) || step <= 0) return Math.round(v * 100) / 100;
  const snapped = Math.round(v / step) * step;
  return Math.round(snapped * 1000) / 1000;
}
