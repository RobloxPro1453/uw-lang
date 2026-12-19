// Shared undo/redo command stack for every Studio workshop (S28).
//
// Design goals
// ------------
// * One stack per opened workspace: every workshop (Kayit, Hikaye, Harita,
//   Varlik, Ceviri, Paket...) pushes the same `HistoryCommand` objects, so
//   Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z and the command palette always undo the
//   last meaningful step regardless of which panel produced it.
// * Command pattern: `do()` applies a step (also used for redo), `undo()`
//   reverts it. Commands are reversible units with a plain Turkish `label`
//   (shown in menus/buttons), a `workshop` id and optional metadata.
// * Grouping: `createValueCommand` supports coalescing (typing in one field
//   within `coalesceMs` collapses into one step); `transaction(label, body)`
//   groups several commands into one undo/redo step and rolls back already
//   applied children when the body throws.
// * Bounded history: at most `maxSteps` (default 128) and `maxBytes`
//   (default 128 MB of stored payload text), oldest steps drop first; the UI
//   can surface `trimmedCount`.
// * Dirty state / save relationship: `savedCursor` marks the stack position
//   of the last savepoint (`markSaved`). A persisted file step executed from a
//   clean point advances the savepoint automatically; a stack made only of
//   persisted file steps is always clean because every do/undo/redo writes
//   the same content the stack state describes. In-memory draft commands
//   leave the stack dirty until the owning panel saves and calls `markSaved`.
// * Concurrency / conflict: operations are serialised through an internal
//   promise queue. File steps (`createFileEditCommand`) re-read every target
//   before writing and reject with code `"conflict"` when the file no longer
//   matches the content the step expects, so undo/redo never overwrites an
//   external edit. Multi-file steps verify all targets before the first
//   write and roll back already written files when a later write fails.
// * Disk writes are delegated to `FileTextIO.writeText`, which in Studio is
//   `api.writeTextFile` -> Tauri `write_text_file` ->
//   `platform::write_file_atomically` (same-directory temp file, fsync,
//   rename; temp removed on failure). This module is pure (no React, no
//   Tauri import) so tests exercise it with an in-memory port.
//
// The module never invents file content: callers pass exact `before`/`after`
// texts. Undoing a saved step writes the previous text through the same
// atomic, conflict-checked path.
//
// Integration pattern (see panels/package/index.tsx):
//
//   // In-memory draft (coalesces while typing, 600 ms window):
//   await historyExecute(createValueCommand({
//     label: "Ad: trp_infantry", workshop: "tables",
//     before: oldValue, after: newValue, apply: (v) => setDraft(v),
//     coalesceKey: "tables:trp_infantry:name",
//   }));
//   // Persisted save step (atomic, conflict-checked; undo writes old text):
//   await historyExecute(createSingleFileEditCommand(studioFileIO, {
//     label: "module.ini sürümü: 1.0 → 1.1", workshop: "package",
//     path, before: oldText, after: newText,
//   }));
//   // Panels refresh on post-change events:
//   history.subscribe((e) => { if (e.type === "undo" || e.type === "redo") reload(); });
//
// File steps carry `meta.paths` (touched files); transaction groups merge the
// child paths into their own meta.

export type HistoryErrorCode =
  | "command"
  | "conflict"
  | "disposed"
  | "invalid"
  | "limit"
  | "read"
  | "transaction"
  | "write";

/** Error with a stable machine code and a plain Turkish user-facing message. */
export class HistoryError extends Error {
  readonly code: HistoryErrorCode;

  constructor(code: HistoryErrorCode, message: string) {
    super(message);
    this.name = "HistoryError";
    this.code = code;
  }
}

/** One reversible step on the shared stack. */
export interface HistoryCommand {
  /** Plain Turkish label shown in buttons, palette hints and history lists. */
  readonly label: string;
  /** Owning workshop id (for example "package", "tables", "map"). */
  readonly workshop: string;
  /**
   * True when `do`/`undo` persist to disk (file edit steps). Default false:
   * an in-memory draft command owned by a panel.
   */
  readonly persists?: boolean;
  /** Applies the step; also called when the step is redone. */
  do(): void | Promise<void>;
  /** Reverts the step. */
  undo(): void | Promise<void>;
  /** Optional key for coalescing adjacent edits (same key + time window). */
  readonly coalesceKey?: string;
  /** Merges `next` into this step when their coalesce keys match. */
  mergeWith?(next: HistoryCommand): HistoryCommand | null;
  /** Payload size used by the `maxBytes` history budget. */
  readonly weightBytes?: number;
  /** Optional metadata (touched paths, selection ids, refresh hints...). */
  readonly meta?: Readonly<Record<string, unknown>>;
  /** Best-effort hooks run after undo/redo succeeded (selection restore). */
  onAfterUndo?(): void | Promise<void>;
  onAfterRedo?(): void | Promise<void>;
}

export interface ExecuteOptions {
  /** Set false to bypass coalescing for this step. */
  allowCoalesce?: boolean;
}

export interface TransactionOptions {
  /** Owning workshop; defaults to the first child command's workshop. */
  workshop?: string;
  meta?: Readonly<Record<string, unknown>>;
}

export interface TransactionScope {
  /** Applies one command inside the active group (never queued separately). */
  execute(command: HistoryCommand, options?: ExecuteOptions): Promise<HistoryResult>;
}

export interface HistoryResult {
  ok: boolean;
  /** True when a step was actually executed/undone/redone. */
  performed?: boolean;
  label?: string;
  workshop?: string;
  error?: HistoryError;
}

export interface HistoryEntryInfo {
  id: number;
  label: string;
  workshop: string;
  persists: boolean;
  weightBytes: number;
  timestamp: number;
  /** 1 for a single command; child count for a transaction group. */
  stepCount: number;
  meta?: Readonly<Record<string, unknown>>;
}

export interface HistorySnapshot {
  canUndo: boolean;
  canRedo: boolean;
  undoLabel: string | null;
  redoLabel: string | null;
  undoWorkshop: string | null;
  redoWorkshop: string | null;
  /** True when there are changes since the last savepoint (see header). */
  dirty: boolean;
  /** Stack boundary of the last savepoint; -1 when it was trimmed away. */
  savedCursor: number;
  /** Stack boundary of the current state (0..steps). */
  cursor: number;
  steps: number;
  /** Applied steps, oldest first. */
  past: readonly HistoryEntryInfo[];
  /** Redoable steps, next step to redo first. */
  future: readonly HistoryEntryInfo[];
  totalWeightBytes: number;
  maxSteps: number;
  maxBytes: number;
  /** Total steps dropped so far because of step/byte limits. */
  trimmedCount: number;
  /** True while an operation runs or waits in the serialisation queue. */
  busy: boolean;
  transactionActive: boolean;
  workspaceKey: string;
}

export type HistoryEventType =
  | "execute"
  | "merge"
  | "undo"
  | "redo"
  | "transaction"
  | "savepoint"
  | "trim"
  | "reset"
  | "error"
  | "state";

/** Post-change notification: panels refresh files/lists on undo/redo. */
export interface HistoryEvent {
  type: HistoryEventType;
  state: HistorySnapshot;
  command?: HistoryCommand;
  label?: string;
  workshop?: string;
  meta?: Readonly<Record<string, unknown>>;
  error?: HistoryError;
  droppedCount?: number;
}

export type HistoryListener = (event: HistoryEvent) => void;
export type Unsubscribe = () => void;

export interface HistoryManagerOptions {
  /** Default 200 (KAYIT_ATOLYESI §5.6). */
  maxSteps?: number;
  /** Default 16 MB of stored payload text (KAYIT_ATOLYESI §5.6). */
  maxBytes?: number;
  /** Default 600 ms coalescing window (KAYIT_ATOLYESI §5.6). */
  coalesceMs?: number;
  /** Injectable clock for deterministic tests (defaults to Date.now). */
  now?: () => number;
  workspaceKey?: string;
}

// Studio-wide limit agreed for every workshop (onay/S02): 128 steps / 128 MB.
export const DEFAULT_HISTORY_MAX_STEPS = 128;
export const DEFAULT_HISTORY_MAX_BYTES = 128 * 1024 * 1024;
export const DEFAULT_HISTORY_COALESCE_MS = 600;

const textEncoder = typeof TextEncoder !== "undefined" ? new TextEncoder() : null;

/** Approximate payload size of a string in UTF-8 bytes. */
export function textByteLength(text: string): number {
  return textEncoder ? textEncoder.encode(text).length : text.length * 2;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

function baseName(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.length > 0 ? (parts[parts.length - 1] as string) : path;
}

function payloadBytes(value: unknown): number {
  if (typeof value === "string") return textByteLength(value);
  if (value === undefined) return 0;
  try {
    const json = JSON.stringify(value);
    return json ? textByteLength(json) : 0;
  } catch {
    return 0;
  }
}

function commandWeight(command: HistoryCommand): number {
  const w = command.weightBytes;
  if (typeof w !== "number" || !Number.isFinite(w) || w <= 0) return 0;
  return Math.floor(w);
}

// ---------------------------------------------------------------------------
// Value command (in-memory drafts, coalescing)
// ---------------------------------------------------------------------------

export interface ValueCommandOptions<T> {
  /** Plain Turkish label, for example "Ad: trp_infantry". */
  label: string;
  workshop: string;
  /** State before this edit. */
  before: T;
  /** State after this edit. */
  after: T;
  /** Applies a value (used for do with `after`, undo with `before`). */
  apply(value: T): void | Promise<void>;
  /** Adjacent edits with the same key within the coalescing window merge. */
  coalesceKey?: string;
  meta?: Readonly<Record<string, unknown>>;
  /** Equality helper (default Object.is). */
  equals?: (a: T, b: T) => boolean;
  weightBytes?: number;
}

/**
 * Reversible in-memory value edit. Two commands with the same coalesceKey
 * (for example the same record + field) merge into one step whose `before`
 * is the first value and whose `after` is the latest value; undo therefore
 * restores the value before the burst of typing.
 */
export class ValueHistoryCommand<T> implements HistoryCommand {
  readonly label: string;
  readonly workshop: string;
  readonly persists = false;
  readonly coalesceKey?: string;
  readonly meta?: Readonly<Record<string, unknown>>;
  readonly weightBytes: number;
  readonly before: T;
  readonly after: T;
  private readonly apply: (value: T) => void | Promise<void>;
  private readonly equals: (a: T, b: T) => boolean;

  constructor(
    label: string,
    workshop: string,
    before: T,
    after: T,
    apply: (value: T) => void | Promise<void>,
    coalesceKey?: string,
    equals?: (a: T, b: T) => boolean,
    meta?: Readonly<Record<string, unknown>>,
    weightBytes?: number,
  ) {
    this.label = label;
    this.workshop = workshop;
    this.before = before;
    this.after = after;
    this.apply = apply;
    this.coalesceKey = coalesceKey;
    this.equals = equals ?? Object.is;
    this.meta = meta;
    this.weightBytes = weightBytes ?? payloadBytes(before) + payloadBytes(after);
  }

  async do(): Promise<void> {
    await this.apply(this.after);
  }

  async undo(): Promise<void> {
    await this.apply(this.before);
  }

  mergeWith(next: HistoryCommand): HistoryCommand | null {
    if (!(next instanceof ValueHistoryCommand)) return null;
    if (!this.coalesceKey || next.coalesceKey !== this.coalesceKey) return null;
    if (next.workshop !== this.workshop) return null;
    return new ValueHistoryCommand<T>(
      next.label,
      this.workshop,
      this.before,
      next.after,
      next.apply,
      this.coalesceKey,
      this.equals,
      next.meta ?? this.meta,
      payloadBytes(this.before) + payloadBytes(next.after),
    );
  }
}

export function createValueCommand<T>(options: ValueCommandOptions<T>): ValueHistoryCommand<T> {
  return new ValueHistoryCommand<T>(
    options.label,
    options.workshop,
    options.before,
    options.after,
    options.apply,
    options.coalesceKey,
    options.equals,
    options.meta,
    options.weightBytes,
  );
}

// ---------------------------------------------------------------------------
// Transaction group command
// ---------------------------------------------------------------------------

class GroupHistoryCommand implements HistoryCommand {
  readonly label: string;
  readonly workshop: string;
  readonly children: readonly HistoryCommand[];
  readonly persists: boolean;
  readonly weightBytes: number;
  readonly meta?: Readonly<Record<string, unknown>>;

  constructor(
    label: string,
    workshop: string,
    children: readonly HistoryCommand[],
    meta?: Readonly<Record<string, unknown>>,
  ) {
    this.label = label;
    this.workshop = workshop;
    this.children = children;
    this.persists = children.length > 0 && children.every((child) => child.persists === true);
    this.weightBytes = children.reduce((sum, child) => sum + commandWeight(child), 0);
    const paths = new Set<string>();
    for (const child of children) {
      const childPaths = child.meta?.paths;
      if (Array.isArray(childPaths)) {
        for (const item of childPaths) {
          if (typeof item === "string") paths.add(item);
        }
      }
    }
    const mergedMeta: Record<string, unknown> = { ...(meta ?? {}) };
    if (paths.size > 0) {
      const ownPaths = Array.isArray(mergedMeta.paths)
        ? mergedMeta.paths.filter((item): item is string => typeof item === "string")
        : [];
      mergedMeta.paths = [...new Set([...ownPaths, ...paths])];
    }
    this.meta = Object.keys(mergedMeta).length > 0 ? mergedMeta : undefined;
  }

  async do(): Promise<void> {
    const applied: HistoryCommand[] = [];
    try {
      for (const child of this.children) {
        await child.do();
        applied.push(child);
      }
    } catch (error) {
      for (let i = applied.length - 1; i >= 0; i--) {
        try {
          await (applied[i] as HistoryCommand).undo();
        } catch {
          /* best effort compensation; the original error is reported */
        }
      }
      throw error;
    }
  }

  async undo(): Promise<void> {
    const reverted: HistoryCommand[] = [];
    try {
      for (let i = this.children.length - 1; i >= 0; i--) {
        const child = this.children[i] as HistoryCommand;
        await child.undo();
        reverted.push(child);
      }
    } catch (error) {
      // Restore the children already reverted (in forward order) so the
      // document keeps its pre-undo state and the cursor stays put.
      for (let i = reverted.length - 1; i >= 0; i--) {
        try {
          await (reverted[i] as HistoryCommand).do();
        } catch {
          /* best effort compensation; the original error is reported */
        }
      }
      throw error;
    }
  }
}

// ---------------------------------------------------------------------------
// Atomic, conflict-checked file steps
// ---------------------------------------------------------------------------

export interface FileTextIO {
  /** Reads the current UTF-8 text at `path`; rejects when missing/unreadable. */
  readText(path: string): Promise<string>;
  /**
   * Writes `content` to `path` atomically (temp file + rename). Studio wires
   * this to the backend `write_text_file` command.
   */
  writeText(path: string, content: string): Promise<void>;
}

export interface FileTextChange {
  path: string;
  /** Exact content the step expects on disk before writing `after`. */
  before: string;
  /** Exact content persisted by this step. */
  after: string;
}

export interface FileEditOptions {
  /** Plain Turkish label, for example "module.ini surumu: 1.0 -> 1.1". */
  label: string;
  workshop: string;
  files: readonly FileTextChange[];
  io: FileTextIO;
  meta?: Readonly<Record<string, unknown>>;
}

interface CheckedWrite {
  path: string;
  expect: string;
  write: string;
}

/**
 * Writes a batch of checked file changes:
 *  1. read and verify every target first (no write happens on a mismatch);
 *  2. write one by one; if a write fails, rewrite already written files with
 *     their previous (`expect`) content through the same atomic port.
 */
async function applyCheckedWrites(
  io: FileTextIO,
  writes: readonly CheckedWrite[],
  label: string,
  failureVerb: "uygulanamadı" | "geri alınamadı",
): Promise<void> {
  // Phase 1: conflict check on every target.
  for (const item of writes) {
    let current: string;
    try {
      current = await io.readText(item.path);
    } catch (error) {
      throw new HistoryError(
        "conflict",
        `${baseName(item.path)} okunamadı; “${label}” ${failureVerb}, dosyaya dokunulmadı. (${errorMessage(error)})`,
      );
    }
    if (current !== item.expect) {
      throw new HistoryError(
        "conflict",
        `${baseName(item.path)} diskte değişmiş; “${label}” ${failureVerb}, dosya korundu. Önce dosyayı yenileyin.`,
      );
    }
  }
  // Phase 2: atomic writes with compensation on failure.
  const written: CheckedWrite[] = [];
  for (const item of writes) {
    try {
      await io.writeText(item.path, item.write);
      written.push(item);
    } catch (error) {
      const rollbackErrors: string[] = [];
      for (let i = written.length - 1; i >= 0; i--) {
        const previous = written[i] as CheckedWrite;
        try {
          await io.writeText(previous.path, previous.expect);
        } catch (rollbackError) {
          rollbackErrors.push(`${baseName(previous.path)}: ${errorMessage(rollbackError)}`);
        }
      }
      const rollbackNote =
        rollbackErrors.length > 0
          ? ` Geri alma başarısız: ${rollbackErrors.join("; ")}`
          : written.length > 0
            ? " Önce yazılan dosyalar geri yüklendi."
            : "";
      throw new HistoryError(
        "write",
        `${baseName(item.path)} yazılamadı; “${label}” ${failureVerb}.${rollbackNote} (${errorMessage(error)})`,
      );
    }
  }
}

/**
 * Builds a persisted step that writes one or more files atomically. `do`
 * writes `after`, `undo` writes `before`, and both verify that the target
 * still holds the expected content so external edits are never overwritten.
 */
export function createFileEditCommand(options: FileEditOptions): HistoryCommand {
  if (options.files.length === 0) {
    throw new HistoryError("invalid", "Dosya düzenleme adımı en az bir dosya içermelidir.");
  }
  const files = options.files.map((file) => ({ path: file.path, before: file.before, after: file.after }));
  const weightBytes = files.reduce(
    (sum, file) => sum + textByteLength(file.before) + textByteLength(file.after),
    0,
  );
  const paths = files.map((file) => file.path);
  const meta: Record<string, unknown> = { ...(options.meta ?? {}), paths };
  const forward: CheckedWrite[] = files.map((file) => ({
    path: file.path,
    expect: file.before,
    write: file.after,
  }));
  const backward: CheckedWrite[] = files
    .slice()
    .reverse()
    .map((file) => ({ path: file.path, expect: file.after, write: file.before }));
  return {
    label: options.label,
    workshop: options.workshop,
    persists: true,
    weightBytes,
    meta,
    async do(): Promise<void> {
      await applyCheckedWrites(options.io, forward, options.label, "uygulanamadı");
    },
    async undo(): Promise<void> {
      await applyCheckedWrites(options.io, backward, options.label, "geri alınamadı");
    },
  };
}

/** Convenience wrapper for a single-file persisted step. */
export function createSingleFileEditCommand(
  io: FileTextIO,
  spec: {
    label: string;
    workshop: string;
    path: string;
    before: string;
    after: string;
    meta?: Readonly<Record<string, unknown>>;
  },
): HistoryCommand {
  return createFileEditCommand({
    label: spec.label,
    workshop: spec.workshop,
    io,
    meta: spec.meta,
    files: [{ path: spec.path, before: spec.before, after: spec.after }],
  });
}

// ---------------------------------------------------------------------------
// Keyboard context helper
// ---------------------------------------------------------------------------

/**
 * True when the event target is a text input, textarea, contenteditable or
 * Monaco editor, where the native undo/redo stack must win over the shared
 * command history (YERLESIM §7.3 context priority: text input > Monaco >
 * workshop > shell).
 */
export function isNativeUndoTarget(target: EventTarget | null): boolean {
  if (!target || typeof target !== "object") return false;
  const element = target as {
    tagName?: string;
    type?: string;
    isContentEditable?: boolean;
    closest?: (selector: string) => unknown;
  };
  if (typeof element.closest === "function") {
    try {
      if (element.closest(".monaco-editor")) return true;
      if (
        element.closest(
          '[contenteditable=""], [contenteditable="true"], [contenteditable="plaintext-only"]',
        )
      ) {
        return true;
      }
    } catch {
      /* exotic targets: fall through to tag checks */
    }
  }
  const tag = (element.tagName ?? "").toLowerCase();
  if (tag === "textarea") return true;
  if (tag === "input") {
    const type = (element.type ?? "text").toLowerCase();
    return ![
      "button",
      "checkbox",
      "color",
      "file",
      "hidden",
      "image",
      "radio",
      "range",
      "reset",
      "submit",
    ].includes(type);
  }
  return element.isContentEditable === true;
}

// ---------------------------------------------------------------------------
// History manager
// ---------------------------------------------------------------------------

interface InternalEntry {
  id: number;
  command: HistoryCommand;
  at: number;
  persists: boolean;
  weightBytes: number;
  meta?: Readonly<Record<string, unknown>>;
}

interface ActiveTx {
  label: string;
  workshop?: string;
  children: HistoryCommand[];
  weightBytes: number;
}

export class HistoryManager {
  private readonly maxSteps: number;
  private readonly maxBytes: number;
  private readonly coalesceMs: number;
  private readonly now: () => number;
  private readonly workspaceKey: string;

  private entries: InternalEntry[] = [];
  private cursor = 0;
  private savedCursor = 0;
  private trimmedCount = 0;
  private nextId = 1;
  private disposed = false;
  private activeTx: ActiveTx | null = null;
  private readonly listeners = new Set<HistoryListener>();

  // Serialisation queue: public operations never interleave their awaits.
  private queue: Promise<unknown> = Promise.resolve();
  private pending = 0;
  private active = false;

  constructor(options: HistoryManagerOptions = {}) {
    const steps = options.maxSteps ?? DEFAULT_HISTORY_MAX_STEPS;
    const bytes = options.maxBytes ?? DEFAULT_HISTORY_MAX_BYTES;
    const coalesce = options.coalesceMs ?? DEFAULT_HISTORY_COALESCE_MS;
    this.maxSteps = Number.isFinite(steps) ? Math.max(1, Math.floor(steps)) : DEFAULT_HISTORY_MAX_STEPS;
    this.maxBytes = Number.isFinite(bytes) ? Math.max(1, Math.floor(bytes)) : DEFAULT_HISTORY_MAX_BYTES;
    this.coalesceMs = Number.isFinite(coalesce) ? Math.max(0, Math.floor(coalesce)) : DEFAULT_HISTORY_COALESCE_MS;
    this.now = options.now ?? (() => Date.now());
    this.workspaceKey = options.workspaceKey ?? "";
  }

  subscribe(listener: HistoryListener): Unsubscribe {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  /** True while an operation runs or awaits its turn in the queue. */
  isBusy(): boolean {
    return this.active || this.pending > 0;
  }

  /** True when the stack differs from the last savepoint (see header). */
  isDirty(): boolean {
    if (this.disposed) return false;
    if (this.entries.length > 0 && this.entries.every((entry) => entry.persists)) {
      return false;
    }
    return this.savedCursor < 0 || this.cursor !== this.savedCursor;
  }

  getState(): HistorySnapshot {
    const past = this.entries.slice(0, this.cursor).map((entry) => this.entryInfo(entry));
    const future = this.entries.slice(this.cursor).map((entry) => this.entryInfo(entry));
    const undoEntry = this.cursor > 0 ? this.entries[this.cursor - 1] : undefined;
    const redoEntry = this.entries[this.cursor];
    const totalWeightBytes = this.entries.reduce((sum, entry) => sum + entry.weightBytes, 0);
    return {
      canUndo: !this.disposed && undoEntry !== undefined,
      canRedo: !this.disposed && redoEntry !== undefined,
      undoLabel: undoEntry?.command.label ?? null,
      redoLabel: redoEntry?.command.label ?? null,
      undoWorkshop: undoEntry?.command.workshop ?? null,
      redoWorkshop: redoEntry?.command.workshop ?? null,
      dirty: this.isDirty(),
      savedCursor: this.savedCursor,
      cursor: this.cursor,
      steps: this.entries.length,
      past,
      future,
      totalWeightBytes,
      maxSteps: this.maxSteps,
      maxBytes: this.maxBytes,
      trimmedCount: this.trimmedCount,
      busy: this.isBusy(),
      transactionActive: this.activeTx !== null,
      workspaceKey: this.workspaceKey,
    };
  }

  /**
   * Runs a command against the live stack. If the command throws, nothing is
   * pushed and the error is returned as a failed result (never thrown).
   * Calls made while a `transaction` body is running join that transaction.
   */
  async execute(command: HistoryCommand, options?: ExecuteOptions): Promise<HistoryResult> {
    if (this.disposed) return this.fail(this.disposedError());
    if (this.activeTx) return this.execInTransaction(command, options);
    return this.enqueue(async () => {
      if (this.disposed) return this.fail(this.disposedError());
      return this.performExecute(command, options);
    });
  }

  /** Reverts the last applied step. Empty stack is a successful no-op. */
  async undo(): Promise<HistoryResult> {
    if (this.disposed) return this.fail(this.disposedError());
    if (this.activeTx) {
      return this.fail(new HistoryError("transaction", "İşlem grubu sürerken geri alınamaz."));
    }
    return this.enqueue(async () => {
      if (this.disposed) return this.fail(this.disposedError());
      const entry = this.cursor > 0 ? this.entries[this.cursor - 1] : undefined;
      if (!entry) return { ok: true, performed: false };
      try {
        await entry.command.undo();
      } catch (error) {
        const wrapped = this.wrapCommandError(error, entry.command, "undo");
        this.emit("error", {
          command: entry.command,
          label: entry.command.label,
          workshop: entry.command.workshop,
          meta: entry.meta,
          error: wrapped,
        });
        return this.fail(wrapped);
      }
      this.cursor--;
      await this.runHook(entry.command.onAfterUndo);
      this.emit("undo", {
        command: entry.command,
        label: entry.command.label,
        workshop: entry.command.workshop,
        meta: entry.meta,
      });
      return {
        ok: true,
        performed: true,
        label: entry.command.label,
        workshop: entry.command.workshop,
      };
    });
  }

  /** Re-applies the next undone step. Empty redo stack is a no-op. */
  async redo(): Promise<HistoryResult> {
    if (this.disposed) return this.fail(this.disposedError());
    if (this.activeTx) {
      return this.fail(new HistoryError("transaction", "İşlem grubu sürerken yinelenemez."));
    }
    return this.enqueue(async () => {
      if (this.disposed) return this.fail(this.disposedError());
      const entry = this.entries[this.cursor];
      if (!entry) return { ok: true, performed: false };
      try {
        await entry.command.do();
      } catch (error) {
        const wrapped = this.wrapCommandError(error, entry.command, "redo");
        this.emit("error", {
          command: entry.command,
          label: entry.command.label,
          workshop: entry.command.workshop,
          meta: entry.meta,
          error: wrapped,
        });
        return this.fail(wrapped);
      }
      this.cursor++;
      if (entry.persists && this.savedCursor < 0 && this.entries.every((e) => e.persists)) {
        this.savedCursor = this.cursor;
      }
      await this.runHook(entry.command.onAfterRedo);
      this.emit("redo", {
        command: entry.command,
        label: entry.command.label,
        workshop: entry.command.workshop,
        meta: entry.meta,
      });
      return {
        ok: true,
        performed: true,
        label: entry.command.label,
        workshop: entry.command.workshop,
      };
    });
  }

  /**
   * Groups several commands into a single undo/redo step. Commands inside the
   * body are applied immediately; if the body throws (or a child command
   * fails), already applied children are undone in reverse order and no step
   * is pushed. An empty group is a successful no-op.
   */
  async transaction(
    label: string,
    body: (scope: TransactionScope) => Promise<void> | void,
    options: TransactionOptions = {},
  ): Promise<HistoryResult> {
    if (this.disposed) return this.fail(this.disposedError());
    return this.enqueue(async () => {
      if (this.disposed) return this.fail(this.disposedError());
      if (this.activeTx) {
        return this.fail(new HistoryError("transaction", "İç içe işlem grupları desteklenmiyor."));
      }
      const txLabel = label.trim() || "Toplu işlem";
      const tx: ActiveTx = {
        label: txLabel,
        workshop: options.workshop,
        children: [],
        weightBytes: 0,
      };
      this.activeTx = tx;
      const scope: TransactionScope = {
        execute: async (command, execOptions) => {
          if (this.activeTx !== tx) {
            return this.fail(new HistoryError("transaction", "İşlem grubu sona erdi."));
          }
          return this.execInTransaction(command, execOptions);
        },
      };
      let bodyError: unknown = null;
      try {
        await body(scope);
      } catch (error) {
        bodyError = error;
      }
      if (this.activeTx === tx) this.activeTx = null;
      const children = tx.children;
      if (bodyError !== null) {
        const rollbackError = await this.rollbackChildren(children);
        const message =
          `İşlem geri alındı: ${errorMessage(bodyError)}` +
          (rollbackError ? ` Geri alma sorunu: ${rollbackError}` : "");
        const error = bodyError instanceof HistoryError && children.length === 0
          ? bodyError
          : new HistoryError("transaction", message);
        this.emit("error", { label: txLabel, workshop: options.workshop, error });
        return this.fail(error);
      }
      if (children.length === 0) return { ok: true, performed: false };
      const group = new GroupHistoryCommand(
        txLabel,
        options.workshop ?? (children[0] as HistoryCommand).workshop,
        children.slice(),
        options.meta,
      );
      return this.pushApplied(group, "transaction");
    });
  }

  /** Marks the current stack position as the saved (clean) point. */
  markSaved(label?: string): void {
    if (this.disposed) return;
    this.savedCursor = this.cursor;
    this.emit("savepoint", { label });
  }

  /** Drops every step and resets the savepoint to the empty stack. */
  reset(label?: string): void {
    if (this.disposed) return;
    this.entries = [];
    this.cursor = 0;
    this.savedCursor = 0;
    this.trimmedCount = 0;
    this.emit("reset", { label });
  }

  /**
   * Makes the manager unusable (called when the workspace is switched) so a
   * stale panel closure can never write files after the folder changed.
   */
  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.entries = [];
    this.cursor = 0;
    this.savedCursor = 0;
    this.trimmedCount = 0;
    this.activeTx = null;
    this.listeners.clear();
  }

  // -- internals ------------------------------------------------------------

  private entryInfo(entry: InternalEntry): HistoryEntryInfo {
    const stepCount =
      entry.command instanceof GroupHistoryCommand ? entry.command.children.length : 1;
    return {
      id: entry.id,
      label: entry.command.label,
      workshop: entry.command.workshop,
      persists: entry.persists,
      weightBytes: entry.weightBytes,
      timestamp: entry.at,
      stepCount,
      meta: entry.meta,
    };
  }

  private makeEntry(
    command: HistoryCommand,
    at: number,
    id: number,
    persists: boolean,
  ): InternalEntry {
    return {
      id,
      command,
      at,
      persists,
      weightBytes: commandWeight(command),
      meta: command.meta,
    };
  }

  private totalWeight(): number {
    return this.entries.reduce((sum, entry) => sum + entry.weightBytes, 0);
  }

  private fail(error: HistoryError): HistoryResult {
    return { ok: false, performed: false, error };
  }

  private disposedError(): HistoryError {
    return new HistoryError("disposed", "Çalışma alanı değişti; bu geçmiş artık kullanılamaz.");
  }

  private wrapCommandError(
    error: unknown,
    command: HistoryCommand,
    phase: "do" | "undo" | "redo",
  ): HistoryError {
    if (error instanceof HistoryError) return error;
    const verb =
      phase === "undo" ? "geri alınamadı" : phase === "redo" ? "yeniden uygulanamadı" : "uygulanamadı";
    return new HistoryError("command", `“${command.label}” ${verb}: ${errorMessage(error)}`);
  }

  private async runHook(hook: (() => void | Promise<void>) | undefined): Promise<void> {
    if (!hook) return;
    try {
      await hook();
    } catch {
      /* selection/focus restoration is best effort */
    }
  }

  private emit(
    type: HistoryEventType,
    payload: Omit<HistoryEvent, "type" | "state"> = {},
  ): void {
    if (this.listeners.size === 0) return;
    const event: HistoryEvent = { type, state: this.getState(), ...payload };
    for (const listener of [...this.listeners]) {
      try {
        listener(event);
      } catch {
        /* a listener failure must never break the history operation */
      }
    }
  }

  private enqueue<T>(task: () => Promise<T>): Promise<T> {
    this.pending++;
    const run = this.queue.then(async () => {
      this.pending--;
      this.active = true;
      try {
        return await task();
      } finally {
        this.active = false;
        this.emit("state");
      }
    });
    this.queue = run.then(
      () => undefined,
      () => undefined,
    );
    return run;
  }

  private autoSavepointFor(entry: InternalEntry): void {
    if (!entry.persists) return;
    // Executing a persisted step from a clean point means disk mirrors the
    // stack state after the step. With a lost savepoint only a fully
    // persisted stack proves that disk still matches.
    if (this.savedCursor === this.cursor - 1) {
      this.savedCursor = this.cursor;
    } else if (this.savedCursor < 0 && this.entries.every((e) => e.persists)) {
      this.savedCursor = this.cursor;
    }
  }

  private enforceLimits(): number {
    let dropped = 0;
    while (
      this.entries.length > 1 &&
      (this.entries.length > this.maxSteps || this.totalWeight() > this.maxBytes)
    ) {
      const removed = this.entries.shift();
      if (!removed) break;
      dropped++;
      this.cursor--;
      if (this.savedCursor >= 0) {
        this.savedCursor--;
        if (this.savedCursor < 0) this.savedCursor = -1;
      }
    }
    if (dropped > 0) this.trimmedCount += dropped;
    return dropped;
  }

  private truncateFuture(): void {
    if (this.entries.length > this.cursor) {
      this.entries = this.entries.slice(0, this.cursor);
      if (this.savedCursor > this.cursor) this.savedCursor = -1;
    }
  }

  private limitError(command: HistoryCommand): HistoryError {
    const weight = commandWeight(command);
    return new HistoryError(
      "limit",
      `“${command.label}” adımı geçmiş sınırından büyük (${formatBytes(weight)} > ${formatBytes(this.maxBytes)}); işlem yapılmadı.`,
    );
  }

  private async performExecute(
    command: HistoryCommand,
    options?: ExecuteOptions,
  ): Promise<HistoryResult> {
    const weight = commandWeight(command);
    if (weight > this.maxBytes) {
      const error = this.limitError(command);
      this.emit("error", {
        command,
        label: command.label,
        workshop: command.workshop,
        meta: command.meta,
        error,
      });
      return this.fail(error);
    }
    try {
      await command.do();
    } catch (error) {
      const wrapped = this.wrapCommandError(error, command, "do");
      this.emit("error", {
        command,
        label: command.label,
        workshop: command.workshop,
        meta: command.meta,
        error: wrapped,
      });
      return this.fail(wrapped);
    }
    this.truncateFuture();
    const now = this.now();
    const previous = this.cursor > 0 ? this.entries[this.cursor - 1] : undefined;
    const canMerge =
      options?.allowCoalesce !== false &&
      previous !== undefined &&
      command.coalesceKey !== undefined &&
      command.coalesceKey !== "" &&
      previous.command.coalesceKey === command.coalesceKey &&
      this.savedCursor !== this.cursor &&
      now - previous.at <= this.coalesceMs &&
      typeof previous.command.mergeWith === "function";

    let entry: InternalEntry | null = null;
    let merged = false;
    if (canMerge && previous) {
      let candidate: HistoryCommand | null = null;
      try {
        candidate = previous.command.mergeWith
          ? previous.command.mergeWith(command)
          : null;
      } catch {
        candidate = null;
      }
      if (candidate && commandWeight(candidate) <= this.maxBytes) {
        const mergedEntry = this.makeEntry(
          candidate,
          now,
          previous.id,
          candidate.persists ?? previous.persists,
        );
        this.entries[this.cursor - 1] = mergedEntry;
        entry = mergedEntry;
        merged = true;
      }
    }
    let dropped = 0;
    if (!entry) {
      const persists = command.persists === true;
      entry = this.makeEntry(command, now, this.nextId++, persists);
      this.entries.push(entry);
      this.cursor++;
      this.autoSavepointFor(entry);
      dropped = this.enforceLimits();
    } else {
      dropped = this.enforceLimits();
    }
    this.emit(merged ? "merge" : "execute", {
      command: entry.command,
      label: entry.command.label,
      workshop: entry.command.workshop,
      meta: entry.meta,
      droppedCount: dropped,
    });
    if (dropped > 0) {
      this.emit("trim", {
        label: entry.command.label,
        workshop: entry.command.workshop,
        droppedCount: dropped,
      });
    }
    return {
      ok: true,
      performed: true,
      label: entry.command.label,
      workshop: entry.command.workshop,
    };
  }

  private async execInTransaction(
    command: HistoryCommand,
    _options?: ExecuteOptions,
  ): Promise<HistoryResult> {
    const tx = this.activeTx;
    if (!tx) return this.fail(new HistoryError("transaction", "Etkin işlem grubu yok."));
    const weight = commandWeight(command);
    if (tx.weightBytes + weight > this.maxBytes) {
      const error = this.limitError(command);
      this.emit("error", {
        command,
        label: command.label,
        workshop: command.workshop,
        meta: command.meta,
        error,
      });
      return this.fail(error);
    }
    try {
      await command.do();
    } catch (error) {
      const wrapped = this.wrapCommandError(error, command, "do");
      this.emit("error", {
        command,
        label: command.label,
        workshop: command.workshop,
        meta: command.meta,
        error: wrapped,
      });
      return this.fail(wrapped);
    }
    tx.children.push(command);
    tx.weightBytes += weight;
    return {
      ok: true,
      performed: true,
      label: command.label,
      workshop: command.workshop,
    };
  }

  private pushApplied(command: HistoryCommand, eventType: HistoryEventType): HistoryResult {
    this.truncateFuture();
    const entry = this.makeEntry(command, this.now(), this.nextId++, command.persists === true);
    this.entries.push(entry);
    this.cursor++;
    this.autoSavepointFor(entry);
    const dropped = this.enforceLimits();
    this.emit(eventType, {
      command,
      label: command.label,
      workshop: command.workshop,
      meta: entry.meta,
      droppedCount: dropped,
    });
    if (dropped > 0) {
      this.emit("trim", {
        label: command.label,
        workshop: command.workshop,
        droppedCount: dropped,
      });
    }
    return {
      ok: true,
      performed: true,
      label: command.label,
      workshop: command.workshop,
    };
  }

  private async rollbackChildren(children: readonly HistoryCommand[]): Promise<string | null> {
    const errors: string[] = [];
    for (let i = children.length - 1; i >= 0; i--) {
      const child = children[i] as HistoryCommand;
      try {
        await child.undo();
      } catch (error) {
        errors.push(`${child.label}: ${errorMessage(error)}`);
      }
    }
    return errors.length > 0 ? errors.join("; ") : null;
  }
}
