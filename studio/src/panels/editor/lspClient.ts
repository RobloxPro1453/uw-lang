// Transport-only LSP client for UW Studio.
//
// `uw lsp` runs as a child process owned by the Tauri backend
// (`lsp_bridge.rs`). JSON-RPC messages travel over Tauri IPC channels:
// `lsp_start` returns a session id plus two channels (server frames and
// lifecycle/stderr lines), and `lsp_send` writes one framed message to the
// child's stdin. No WebSocket, port or Node runtime is involved.
//
// Monaco document sync, providers, markers and semantic tokens live in
// `monacoSetup.ts`; this module only speaks JSON-RPC and exposes the session
// status plus LSP wire types/helpers.

import { Channel, invoke } from "@tauri-apps/api/core";
import { useSyncExternalStore } from "react";
import { api, inTauri } from "../../api";
import studioPkg from "../../../package.json";

export type UwLspUnavailableReason =
  | "uw-not-found"
  | "uw-path-invalid"
  | "incompatible"
  | "spawn-failed"
  | "bridge"
  | "browser";

export type UwLspStatus =
  | { kind: "idle" }
  | { kind: "starting"; root: string | null }
  | {
      kind: "ready";
      root: string | null;
      uwPath: string;
      uwSource?: string;
      warning?: string;
      version?: string;
    }
  | { kind: "unavailable"; reason: UwLspUnavailableReason; detail: string }
  | { kind: "disconnected"; detail: string };

/** Reads the optional `uw.path` binary override. The value is stored as a
 *  plain string in localStorage (optionally a JSON object with `uw.path` or
 *  `{ "uw": { "path": "..." } }`) so a power user or a future Settings field
 *  can point Studio at a specific `uw` executable without touching PATH. */
export function readUwPathSetting(): string | null {
  try {
    if (typeof window === "undefined" || !window.localStorage) return null;
    const raw = window.localStorage.getItem("uw.path") ?? window.localStorage.getItem("uw-path");
    if (raw === null || raw === undefined) return null;
    const trimmed = raw.trim();
    if (!trimmed) return null;
    if (trimmed.startsWith("{")) {
      const parsed = JSON.parse(trimmed) as Record<string, unknown>;
      const direct = parsed["uw.path"];
      if (typeof direct === "string" && direct.trim()) return direct.trim();
      const nested = parsed.uw;
      if (nested && typeof nested === "object") {
        const path = (nested as Record<string, unknown>).path;
        if (typeof path === "string" && path.trim()) return path.trim();
      }
      return null;
    }
    try {
      const parsed: unknown = JSON.parse(trimmed);
      if (typeof parsed === "string" && parsed.trim()) return parsed.trim();
    } catch {
      /* a plain path string, not JSON */
    }
    return trimmed;
  } catch {
    return null;
  }
}

export interface UwLspNotice {
  level: "info" | "warning" | "error";
  message: string;
}

export interface LspPosition {
  line: number;
  character: number;
}

export interface LspRange {
  start: LspPosition;
  end: LspPosition;
}

export interface LspTextEdit {
  range: LspRange;
  newText: string;
}

export interface LspLocation {
  uri: string;
  range: LspRange;
}

export interface LspDiagnostic {
  range: LspRange;
  severity?: number;
  code?: string | number | null;
  source?: string;
  message: string;
}

export interface LspMarkupContent {
  kind?: string;
  value: string;
}

export interface LspWorkspaceEdit {
  changes?: Record<string, LspTextEdit[]>;
  documentChanges?: Array<
    | { textDocument?: { uri?: string }; edits?: LspTextEdit[] }
    | { kind?: string }
  >;
}

export interface LspCodeAction {
  title: string;
  kind?: string;
  diagnostics?: LspDiagnostic[];
  edit?: LspWorkspaceEdit;
  command?: { title: string; command: string; arguments?: unknown[] };
  isPreferred?: boolean;
}

export interface CancellationLike {
  isCancellationRequested: boolean;
  onCancellationRequested(listener: () => void): { dispose(): void };
}

export interface UwLspCallbacks {
  onDiagnostics?: (params: { uri: string; diagnostics: LspDiagnostic[] }) => void;
  onReady?: () => void;
  onStopped?: () => void;
}

// ---------------------------------------------------------------------------
// URI / path helpers (mirror `path_to_uri` / `uri_to_path` in uw lsp)
// ---------------------------------------------------------------------------

const SAFE_URI_BYTES = new Set<number>();
for (const ch of "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.~/:") {
  SAFE_URI_BYTES.add(ch.charCodeAt(0));
}

/** Converts a local path to the `file://` URI shape `uw lsp` expects. */
export function pathToFileUri(path: string): string {
  const normalized = path.replace(/\\/g, "/");
  const stripped = normalized.startsWith("//?/") ? normalized.slice(4) : normalized;
  const prefix = stripped.startsWith("/") ? "file://" : "file:///";
  const bytes = new TextEncoder().encode(stripped);
  let out = prefix;
  for (const byte of bytes) {
    out += SAFE_URI_BYTES.has(byte)
      ? String.fromCharCode(byte)
      : `%${byte.toString(16).toUpperCase().padStart(2, "0")}`;
  }
  return out;
}

/** Converts a `file://` URI from the server back to a local path (forward
 *  slashes, Windows drive un-rooted). Returns null for non-file URIs. */
export function fileUriToPath(uri: string): string | null {
  if (!uri.startsWith("file://")) return null;
  let rest = uri.slice("file://".length);
  if (rest.startsWith("localhost/")) rest = rest.slice("localhost".length);
  let decoded: string;
  try {
    decoded = decodeURIComponent(rest);
  } catch {
    decoded = rest;
  }
  decoded = decoded.replace(/\\/g, "/");
  if (/^\/[A-Za-z]:/.test(decoded)) decoded = decoded.slice(1);
  if (/^\/\//.test(decoded)) decoded = decoded.replace(/^\/+/, "/");
  return decoded;
}

/** Case-folded comparison key on Windows drive/UNC paths, exact elsewhere. */
export function pathKey(path: string): string {
  const normalized = path.replace(/\\/g, "/");
  return /^[A-Za-z]:\//.test(normalized) || normalized.startsWith("//")
    ? normalized.toLowerCase()
    : normalized;
}

// ---------------------------------------------------------------------------
// Workspace file watching (`workspace/didChangeWatchedFiles`)
// ---------------------------------------------------------------------------

/** LSP FileChangeType: 1 created, 2 changed, 3 deleted. */
export type WatchedChangeType = 1 | 2 | 3;

export interface WatchedFileChange {
  path: string;
  type: WatchedChangeType;
}

interface WatchEntryState {
  path: string;
  signature: string;
}

function joinWorkspacePath(root: string, rel: string): string {
  const base = root.replace(/[\\/]+$/, "");
  const suffix = rel.replace(/\\/g, "/").replace(/^\/+/, "");
  return `${base}/${suffix}`;
}

function isMissingFsError(message: string): boolean {
  return /(?:os error 2\b|no such file|cannot find|does not exist|\bnot found\b)/i.test(message);
}

function textSignature(text: string): string {
  let hash = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    hash = Math.imul(hash ^ text.charCodeAt(i), 0x01000193);
  }
  return `${text.length}:${(hash >>> 0).toString(16)}`;
}

/** Computes LSP `workspace/didChangeWatchedFiles` changes between two
 *  snapshots. Exported for callers/tests that diff their own snapshots. */
export function diffWatchedSnapshots(
  previous: ReadonlyMap<string, WatchEntryState>,
  next: ReadonlyMap<string, WatchEntryState>,
): WatchedFileChange[] {
  const changes: WatchedFileChange[] = [];
  for (const [key, entry] of next) {
    const before = previous.get(key);
    if (!before) changes.push({ path: entry.path, type: 1 });
    else if (before.signature !== entry.signature) changes.push({ path: entry.path, type: 2 });
  }
  for (const [key, entry] of previous) {
    if (!next.has(key)) changes.push({ path: entry.path, type: 3 });
  }
  changes.sort((a, b) => a.path.localeCompare(b.path));
  return changes;
}

const WATCHED_CONFIG_NAMES = new Set(["uw.toml", "slots.lock"]);

async function discoverWatchedConfigPaths(root: string): Promise<string[]> {
  const paths = ["uw.toml", "slots.lock"].map((name) => joinWorkspacePath(root, name));
  const seen = new Set(paths.map(pathKey));
  try {
    const listing = await api.listFiles(root);
    for (const entry of listing.entries) {
      if (entry.kind !== "file") continue;
      if (!WATCHED_CONFIG_NAMES.has(entry.name.toLowerCase())) continue;
      const path = joinWorkspacePath(root, entry.rel);
      const key = pathKey(path);
      if (!seen.has(key)) {
        seen.add(key);
        paths.push(path);
      }
    }
  } catch {
    /* root-only fallback: the two root config files stay watched */
  }
  return paths;
}

async function snapshotWatchedWorkspace(
  root: string,
  configPaths: readonly string[],
  previous: ReadonlyMap<string, WatchEntryState> | null,
): Promise<Map<string, WatchEntryState> | null> {
  const map = new Map<string, WatchEntryState>();
  try {
    const snapshot = await api.watchSnapshot(root);
    for (const entry of snapshot.entries) {
      if (!/\.uw$/i.test(entry.path)) continue;
      const path = joinWorkspacePath(root, entry.path);
      map.set(pathKey(path), { path, signature: `m:${entry.mtime}:${entry.len}` });
    }
  } catch {
    // A transient stat failure must not look like every file was deleted.
    return null;
  }
  for (const path of configPaths) {
    const key = pathKey(path);
    try {
      const text = await api.readTextFile(path);
      map.set(key, { path, signature: `t:${textSignature(text)}` });
    } catch (err) {
      if (!isMissingFsError(String(err))) {
        const kept = previous?.get(key);
        if (kept) map.set(key, kept);
      }
    }
  }
  return map;
}

const WORKSPACE_WATCH_INTERVAL_MS = 1200;

/** Polls the workspace for `.uw`, `uw.toml` and `slots.lock` changes and
 *  reports created/changed/deleted files so `uw lsp` can refresh diagnostics
 *  for files that are not open in the editor. Polling uses the existing
 *  stateless `watch_snapshot` backend command plus small config reads; no
 *  new Tauri command, plugin or capability is required.
 *  The first snapshot is a silent baseline. */
function createWorkspaceWatcher(
  root: string,
  onChanges: (changes: WatchedFileChange[]) => void,
): { stop(): void } {
  let stopped = false;
  let timer: number | null = null;
  let inFlight = false;
  let configPaths: string[] = [];
  let previous: Map<string, WatchEntryState> | null = null;

  const tick = async (initial: boolean): Promise<void> => {
    if (stopped || inFlight) return;
    if (!initial && typeof document !== "undefined" && document.visibilityState === "hidden") return;
    inFlight = true;
    try {
      const next = await snapshotWatchedWorkspace(root, configPaths, previous);
      if (stopped || next === null) return;
      if (initial || previous === null) {
        previous = next;
        return;
      }
      const changes = diffWatchedSnapshots(previous, next);
      previous = next;
      if (changes.length > 0) onChanges(changes);
    } catch {
      /* retry on the next tick */
    } finally {
      inFlight = false;
    }
  };

  const onFocus = () => {
    void tick(false);
  };
  const onVisibility = () => {
    if (document.visibilityState === "visible") void tick(false);
  };

  void (async () => {
    configPaths = await discoverWatchedConfigPaths(root);
    if (stopped) return;
    await tick(true);
    if (stopped) return;
    timer = window.setInterval(() => {
      void tick(false);
    }, WORKSPACE_WATCH_INTERVAL_MS);
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVisibility);
  })();

  return {
    stop() {
      stopped = true;
      if (timer !== null) window.clearInterval(timer);
      if (typeof window !== "undefined") window.removeEventListener("focus", onFocus);
      if (typeof document !== "undefined") document.removeEventListener("visibilitychange", onVisibility);
    },
  };
}

// ---------------------------------------------------------------------------
// Status / notice stores (React-friendly)
// ---------------------------------------------------------------------------

let currentStatus: UwLspStatus = { kind: "idle" };
const statusListeners = new Set<() => void>();

function setStatus(next: UwLspStatus): void {
  currentStatus = next;
  for (const listener of statusListeners) listener();
}

export function getUwLspStatus(): UwLspStatus {
  return currentStatus;
}

export function subscribeUwLspStatus(listener: () => void): () => void {
  statusListeners.add(listener);
  return () => statusListeners.delete(listener);
}

/** React hook: re-renders the caller whenever the LSP session status changes. */
export function useUwLspStatus(): UwLspStatus {
  return useSyncExternalStore(subscribeUwLspStatus, getUwLspStatus, getUwLspStatus);
}

const noticeListeners = new Set<(notice: UwLspNotice) => void>();

export function subscribeUwLspNotice(listener: (notice: UwLspNotice) => void): () => void {
  noticeListeners.add(listener);
  return () => noticeListeners.delete(listener);
}

export function emitUwLspNotice(level: UwLspNotice["level"], message: string): void {
  const notice: UwLspNotice = { level, message };
  for (const listener of noticeListeners) listener(notice);
}

// ---------------------------------------------------------------------------
// JSON-RPC session over Tauri IPC channels
// ---------------------------------------------------------------------------

interface PendingRequest {
  resolve: (value: unknown) => void;
  reject: (reason: Error) => void;
}

function errorText(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

let callbacks: UwLspCallbacks = {};

/** Registered by `monacoSetup.ts`; kept as a setter so this module stays free
 *  of Monaco imports and the two modules never form an import cycle. */
export function setUwLspCallbacks(next: UwLspCallbacks): void {
  callbacks = next;
}

const SEMANTIC_LEGEND = {
  tokenTypes: [
    "keyword",
    "type",
    "function",
    "variable",
    "parameter",
    "property",
    "struct",
    "class",
    "enumMember",
    "event",
    "namespace",
    "method",
  ],
  tokenModifiers: ["declaration", "readonly", "defaultLibrary"],
};

const REQUIRED_SERVER_CAPABILITIES = [
  "hoverProvider",
  "completionProvider",
  "signatureHelpProvider",
  "definitionProvider",
  "referencesProvider",
  "documentSymbolProvider",
  "renameProvider",
  "workspaceSymbolProvider",
  "semanticTokensProvider",
  "codeActionProvider",
] as const;

const REQUIRED_CLIENT_VERSION = studioPkg.version;

interface LspInitializeResult {
  capabilities?: Record<string, unknown>;
  serverInfo?: { name?: string; version?: string };
}

class UwLspSession {
  private sessionId: number | null = null;
  private nextId = 1;
  private pending = new Map<number, PendingRequest>();
  private ready = false;
  private stopping = false;
  private generation = 0;
  private stderrLines: string[] = [];
  private earlyStatus: string | null = null;
  private earlyDisconnected = false;
  private stopWatch: { stop(): void } | null = null;
  private readonly root: string | null;

  constructor(root: string | null) {
    this.root = root;
  }

  isReady(): boolean {
    return this.ready && this.sessionId !== null;
  }

  private startWatching(): void {
    this.stopWatching();
    if (!this.root || !inTauri || typeof window === "undefined") return;
    this.stopWatch = createWorkspaceWatcher(this.root, (changes) => {
      if (!this.isReady() || changes.length === 0) return;
      lspNotify("workspace/didChangeWatchedFiles", {
        changes: changes.map((change) => ({
          uri: pathToFileUri(change.path),
          type: change.type,
        })),
      });
    });
  }

  private stopWatching(): void {
    if (this.stopWatch) {
      this.stopWatch.stop();
      this.stopWatch = null;
    }
  }

  async start(): Promise<void> {
    const generation = ++this.generation;
    let initializing = false;
    try {
      const onMessage = new Channel<string>();
      onMessage.onmessage = (message) => this.handleMessage(message);
      const onStatus = new Channel<string>();
      onStatus.onmessage = (status) => this.handleStatus(status);

      const info = await invoke<{ sessionId: number; uwPath: string; uwSource?: string }>("lsp_start", {
        root: this.root,
        uwPath: readUwPathSetting(),
        onMessage,
        onStatus,
      });
      if (generation !== this.generation || this.stopping) {
        void invoke("lsp_stop", { sessionId: info.sessionId }).catch(() => {});
        return;
      }
      this.sessionId = info.sessionId;
      initializing = true;
      if (this.earlyDisconnected) {
        throw new Error(this.earlyStatus || "UW language server exited during startup");
      }

      const rootUri = this.root ? pathToFileUri(this.root) : null;
      const rootName = this.root
        ? this.root.split(/[\\/]/).filter(Boolean).pop() ?? this.root
        : null;
      const initResult = await this.sendRequest<LspInitializeResult>("initialize", {
        processId: null,
        clientInfo: { name: "uw-studio", version: REQUIRED_CLIENT_VERSION },
        rootUri,
        rootPath: this.root,
        workspaceFolders:
          rootUri && rootName ? [{ uri: rootUri, name: rootName }] : null,
        capabilities: {
          textDocument: {
            synchronization: { dynamicRegistration: false, willSave: false, didSave: true },
            completion: {
              completionItem: {
                snippetSupport: false,
                documentationFormat: ["markdown", "plaintext"],
                deprecatedSupport: false,
                commitCharactersSupport: false,
                insertReplaceSupport: false,
              },
            },
            hover: { contentFormat: ["markdown", "plaintext"] },
            signatureHelp: {
              signatureInformation: {
                documentationFormat: ["markdown", "plaintext"],
                parameterInformation: { labelOffsetSupport: false },
              },
              activeParameterSupport: true,
              contextSupport: true,
            },
            definition: { linkSupport: false },
            references: {},
            documentSymbol: { hierarchicalDocumentSymbolSupport: true },
            rename: { prepareSupport: false },
            codeAction: {
              codeActionLiteralSupport: {
                codeActionKind: { valueSet: ["quickfix", "source", "source.fixAll"] },
              },
              isPreferredSupport: true,
            },
            semanticTokens: {
              requests: { full: true },
              tokenTypes: SEMANTIC_LEGEND.tokenTypes,
              tokenModifiers: SEMANTIC_LEGEND.tokenModifiers,
              formats: ["relative"],
              overlappingTokenSupport: false,
              multilineTokenSupport: false,
            },
            publishDiagnostics: { relatedInformation: false },
          },
          workspace: {
            workspaceFolders: true,
            symbol: {},
            didChangeWatchedFiles: { dynamicRegistration: true },
          },
          general: { positionEncodings: ["utf-16"] },
        },
      });
      if (generation !== this.generation || this.sessionId === null) return;
      if (initResult === null) throw new Error("initialize returned no result");
      const capabilities = initResult.capabilities ?? {};
      const missing = REQUIRED_SERVER_CAPABILITIES.filter((key) => !capabilities[key]);
      if (missing.length > 0) {
        throw new Error(`UW_INCOMPATIBLE|eksik yetenekler: ${missing.join(", ")}`);
      }
      const serverVersion =
        typeof initResult.serverInfo?.version === "string" && initResult.serverInfo.version.trim()
          ? initResult.serverInfo.version.trim()
          : null;
      let warning: string | undefined;
      if (serverVersion && serverVersion !== REQUIRED_CLIENT_VERSION) {
        warning =
          `UW dili sunucusu sürüm uyumsuzluğu: kullanılan uw ${serverVersion}, Studio ${REQUIRED_CLIENT_VERSION} bekliyor. ` +
          "Özellikler eksik ya da farklı çalışabilir; uw'yi güncelleyin (uw update) veya Studio'nun yanındaki/uw.path'teki güncel ikiliyi kullanın.";
        emitUwLspNotice("warning", warning);
      }
      this.ready = true;
      initializing = false;
      this.notifyImmediate("initialized", {});
      setStatus({
        kind: "ready",
        root: this.root,
        uwPath: info.uwPath,
        uwSource: info.uwSource,
        warning,
        version: serverVersion ?? undefined,
      });
      callbacks.onReady?.();
      this.startWatching();
    } catch (err) {
      this.stopWatching();
      this.ready = false;
      const detail = errorText(err);
      const sid = this.sessionId;
      this.sessionId = null;
      if (sid !== null) {
        void invoke("lsp_stop", { sessionId: sid }).catch(() => {});
      }
      this.failPending(new Error(detail));
      if (session === this && !this.stopping) {
        if (detail.startsWith("UW_NOT_FOUND|")) {
          setStatus({
            kind: "unavailable",
            reason: "uw-not-found",
            detail: detail.slice("UW_NOT_FOUND|".length),
          });
        } else if (detail.startsWith("UW_PATH_INVALID|")) {
          setStatus({
            kind: "unavailable",
            reason: "uw-path-invalid",
            detail: detail.slice("UW_PATH_INVALID|".length),
          });
        } else if (detail.startsWith("UW_INCOMPATIBLE|")) {
          setStatus({
            kind: "unavailable",
            reason: "incompatible",
            detail: detail.slice("UW_INCOMPATIBLE|".length),
          });
        } else if (detail.startsWith("SPAWN_FAILED|")) {
          setStatus({
            kind: "unavailable",
            reason: "spawn-failed",
            detail: detail.slice("SPAWN_FAILED|".length),
          });
        } else if (initializing) {
          // The binary started but never completed the LSP handshake: this is
          // almost always an older `uw` that predates `uw lsp` or the current
          // protocol, so surface it as an incompatibility rather than a
          // generic disconnect.
          setStatus({ kind: "unavailable", reason: "incompatible", detail });
        } else {
          setStatus({ kind: "disconnected", detail });
        }
      }
    }
  }

  stop(): void {
    if (this.stopping) return;
    this.stopping = true;
    this.generation++;
    this.ready = false;
    this.stopWatching();
    const sid = this.sessionId;
    this.sessionId = null;
    this.failPending(new Error("LSP session stopped"));
    callbacks.onStopped?.();
    if (sid !== null) {
      void invoke("lsp_stop", { sessionId: sid }).catch(() => {});
    }
  }

  private failPending(err: Error): void {
    const pending = [...this.pending.values()];
    this.pending.clear();
    for (const request of pending) request.reject(err);
  }

  private async sendRaw(message: Record<string, unknown>): Promise<void> {
    const sid = this.sessionId;
    if (sid === null) throw new Error("LSP session is not running");
    try {
      await invoke("lsp_send", { sessionId: sid, message: JSON.stringify(message) });
    } catch (err) {
      throw new Error(errorText(err));
    }
  }

  private sendRequest<T>(method: string, params: unknown): Promise<T | null> {
    if (this.sessionId === null) return Promise.resolve(null);
    const id = this.nextId++;
    return new Promise<T | null>((resolve, reject) => {
      this.pending.set(id, {
        resolve: (value) => resolve(value as T | null),
        reject,
      });
      this.sendRaw({ jsonrpc: "2.0", id, method, params }).catch((err) => {
        const pending = this.pending.get(id);
        if (pending) {
          this.pending.delete(id);
          pending.reject(err instanceof Error ? err : new Error(errorText(err)));
        }
      });
    });
  }

  private notifyImmediate(method: string, params: unknown): void {
    if (this.sessionId === null) return;
    void this.sendRaw({ jsonrpc: "2.0", method, params }).catch((err) => {
      this.handleWriteFailure(err);
    });
  }

  async request<T>(method: string, params: unknown, token?: CancellationLike): Promise<T | null> {
    if (!this.isReady()) return null;
    if (token?.isCancellationRequested) return null;
    const id = this.nextId++;
    return new Promise<T | null>((resolve, reject) => {
      let cancelSub: { dispose(): void } | undefined;
      const settle = (value: T | null) => {
        cancelSub?.dispose();
        resolve(value);
      };
      this.pending.set(id, {
        resolve: (value) => settle(value as T | null),
        reject: (err) => {
          cancelSub?.dispose();
          reject(err);
        },
      });
      if (token) {
        cancelSub = token.onCancellationRequested(() => {
          if (this.pending.delete(id)) {
            settle(null);
            void this.sendRaw({
              jsonrpc: "2.0",
              method: "$/cancelRequest",
              params: { id },
            }).catch(() => {});
          }
        });
      }
      this.sendRaw({ jsonrpc: "2.0", id, method, params }).catch((err) => {
        const pending = this.pending.get(id);
        if (pending) {
          this.pending.delete(id);
          pending.reject(err instanceof Error ? err : new Error(errorText(err)));
        }
      });
    });
  }

  notify(method: string, params: unknown): void {
    if (!this.isReady()) return;
    this.notifyImmediate(method, params);
  }

  private handleWriteFailure(err: unknown): void {
    if (this.stopping) return;
    this.markDisconnected(errorText(err));
  }

  private markDisconnected(detail: string): void {
    if (this.stopping) return;
    this.ready = false;
    this.stopWatching();
    const sid = this.sessionId;
    this.sessionId = null;
    this.failPending(new Error(detail || "LSP session ended"));
    callbacks.onStopped?.();
    if (sid !== null) {
      void invoke("lsp_stop", { sessionId: sid }).catch(() => {});
    }
    if (session === this) {
      setStatus({ kind: "disconnected", detail });
    }
  }

  private handleStatus(raw: string): void {
    let payload: { kind?: string; detail?: string };
    try {
      payload = JSON.parse(raw) as { kind?: string; detail?: string };
    } catch {
      return;
    }
    const kind = payload.kind;
    const detail = typeof payload.detail === "string" ? payload.detail : "";
    if (kind === "stderr") {
      const line = detail.trim();
      if (line) {
        this.stderrLines.push(line);
        if (this.stderrLines.length > 20) this.stderrLines.shift();
      }
      return;
    }
    if (kind === "eof" || kind === "error") {
      if (this.stopping) return;
      if (this.sessionId === null) {
        this.earlyDisconnected = true;
        this.earlyStatus =
          kind === "error"
            ? detail || "UW language server closed its output"
            : this.stderrLines[this.stderrLines.length - 1] ?? "UW language server exited";
        return;
      }
      const reason =
        kind === "error"
          ? detail || "UW language server output could not be read"
          : this.stderrLines[this.stderrLines.length - 1] ?? "";
      this.markDisconnected(reason);
    }
  }

  private handleMessage(raw: unknown): void {
    let message: Record<string, unknown>;
    try {
      const parsed: unknown = typeof raw === "string" ? JSON.parse(raw) : raw;
      if (!parsed || typeof parsed !== "object") return;
      message = parsed as Record<string, unknown>;
    } catch {
      return;
    }
    const hasId =
      Object.prototype.hasOwnProperty.call(message, "id") &&
      message.id !== null &&
      message.id !== undefined;
    const method = typeof message.method === "string" ? message.method : undefined;

    if (method && hasId) {
      // Server -> client requests. `uw lsp` asks the client to register the
      // watched-file capability after `initialized`; acknowledge capability
      // registration and progress creation so the server never waits on us.
      if (method === "workspace/configuration") {
        const items =
          (message.params as { items?: unknown[] } | undefined)?.items ?? [];
        void this.sendRaw({
          jsonrpc: "2.0",
          id: message.id,
          result: items.map(() => null),
        }).catch(() => {});
      } else if (
        method === "client/registerCapability" ||
        method === "client/unregisterCapability" ||
        method === "window/workDoneProgress/create"
      ) {
        void this.sendRaw({
          jsonrpc: "2.0",
          id: message.id,
          result: null,
        }).catch(() => {});
      } else if (method === "workspace/applyEdit") {
        void this.sendRaw({
          jsonrpc: "2.0",
          id: message.id,
          result: { applied: false, failureReason: "not supported by uw-studio" },
        }).catch(() => {});
      } else {
        void this.sendRaw({
          jsonrpc: "2.0",
          id: message.id,
          error: { code: -32601, message: `method not found: ${method}` },
        }).catch(() => {});
      }
      return;
    }

    if (method) {
      const params = (message.params ?? null) as Record<string, unknown> | null;
      if (method === "textDocument/publishDiagnostics" && params && typeof params.uri === "string") {
        callbacks.onDiagnostics?.({
          uri: params.uri,
          diagnostics: Array.isArray(params.diagnostics)
            ? (params.diagnostics as LspDiagnostic[])
            : [],
        });
      } else if (method === "window/showMessage") {
        const text = params && typeof params.message === "string" ? params.message : "";
        const type = params && typeof params.type === "number" ? params.type : 3;
        if (text) {
          emitUwLspNotice(type === 1 ? "error" : type === 2 ? "warning" : "info", text);
        }
      }
      return;
    }

    if (!hasId) return;
    const id = Number(message.id);
    const pending = this.pending.get(id);
    if (!pending) return;
    this.pending.delete(id);
    if (message.error) {
      const err = message.error as { message?: string; code?: number };
      pending.reject(new Error(err.message || `LSP error ${err.code ?? "unknown"}`));
    } else {
      pending.resolve(message.result ?? null);
    }
  }
}

let session: UwLspSession | null = null;
let desiredRoot: string | null = null;

function restartSession(): void {
  if (session) {
    const previous = session;
    session = null;
    previous.stop();
  }
  const root = desiredRoot;
  if (!root) {
    setStatus({ kind: "idle" });
    return;
  }
  if (!inTauri) {
    setStatus({ kind: "unavailable", reason: "browser", detail: "" });
    return;
  }
  const next = new UwLspSession(root);
  session = next;
  setStatus({ kind: "starting", root });
  void next.start();
}

/** Starts (or restarts, on a workspace change) the `uw lsp` session for the
 *  given project folder. A null folder stops the session. */
export function setUwLspWorkspace(root: string | null): void {
  const normalized = root ? root.replace(/[\\/]+$/, "") : null;
  if (normalized === desiredRoot) return;
  desiredRoot = normalized || null;
  restartSession();
}

/** Retries starting a session for the last requested workspace. */
export function retryUwLsp(): void {
  restartSession();
}

export function isUwLspReady(): boolean {
  return session?.isReady() ?? false;
}

/** Sends one LSP request; resolves to null when no session is ready, the
 *  request was cancelled, or the session stops before answering. */
export async function lspRequest<T>(
  method: string,
  params: unknown,
  token?: CancellationLike,
): Promise<T | null> {
  if (!session) return null;
  try {
    return await session.request<T>(method, params, token);
  } catch (err) {
    emitUwLspNotice("warning", `UW dili sunucusu isteği başarısız (${method}): ${errorText(err)}`);
    return null;
  }
}

/** Like `lspRequest` but rejects with the server/transport error instead of
 *  swallowing it, so UI surfaces can show a real error state. Resolves to
 *  null when no session is ready or the request was cancelled. */
export async function lspRequestStrict<T>(
  method: string,
  params: unknown,
  token?: CancellationLike,
): Promise<T | null> {
  if (!session) return null;
  return session.request<T>(method, params, token);
}

/** Sends one LSP notification; a no-op until the session is initialized. */
export function lspNotify(method: string, params: unknown): void {
  session?.notify(method, params);
}

