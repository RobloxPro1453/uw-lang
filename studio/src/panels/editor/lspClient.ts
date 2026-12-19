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
import { inTauri } from "../../api";

export type UwLspUnavailableReason = "uw-not-found" | "spawn-failed" | "bridge" | "browser";

export type UwLspStatus =
  | { kind: "idle" }
  | { kind: "starting"; root: string | null }
  | { kind: "ready"; root: string | null; uwPath: string }
  | { kind: "unavailable"; reason: UwLspUnavailableReason; detail: string }
  | { kind: "disconnected"; detail: string };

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
  private readonly root: string | null;

  constructor(root: string | null) {
    this.root = root;
  }

  isReady(): boolean {
    return this.ready && this.sessionId !== null;
  }

  async start(): Promise<void> {
    const generation = ++this.generation;
    try {
      const onMessage = new Channel<string>();
      onMessage.onmessage = (message) => this.handleMessage(message);
      const onStatus = new Channel<string>();
      onStatus.onmessage = (status) => this.handleStatus(status);

      const info = await invoke<{ sessionId: number; uwPath: string }>("lsp_start", {
        root: this.root,
        onMessage,
        onStatus,
      });
      if (generation !== this.generation || this.stopping) {
        void invoke("lsp_stop", { sessionId: info.sessionId }).catch(() => {});
        return;
      }
      this.sessionId = info.sessionId;
      if (this.earlyDisconnected) {
        throw new Error(this.earlyStatus || "UW language server exited during startup");
      }

      const rootUri = this.root ? pathToFileUri(this.root) : null;
      const rootName = this.root
        ? this.root.split(/[\\/]/).filter(Boolean).pop() ?? this.root
        : null;
      const initResult = await this.sendRequest<{ capabilities?: unknown }>("initialize", {
        processId: null,
        clientInfo: { name: "uw-studio", version: "0.3.1" },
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
          },
          general: { positionEncodings: ["utf-16"] },
        },
      });
      if (generation !== this.generation || this.sessionId === null) return;
      if (initResult === null) throw new Error("initialize returned no result");
      this.ready = true;
      this.notifyImmediate("initialized", {});
      setStatus({ kind: "ready", root: this.root, uwPath: info.uwPath });
      callbacks.onReady?.();
    } catch (err) {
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
        } else if (detail.startsWith("SPAWN_FAILED|")) {
          setStatus({
            kind: "unavailable",
            reason: "spawn-failed",
            detail: detail.slice("SPAWN_FAILED|".length),
          });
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
      // Server -> client request: uw lsp does not use any today, but never
      // leave a request unanswered.
      if (method === "workspace/configuration") {
        const items =
          (message.params as { items?: unknown[] } | undefined)?.items ?? [];
        void this.sendRaw({
          jsonrpc: "2.0",
          id: message.id,
          result: items.map(() => null),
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

/** Sends one LSP notification; a no-op until the session is initialized. */
export function lspNotify(method: string, params: unknown): void {
  session?.notify(method, params);
}

