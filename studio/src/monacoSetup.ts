// Monaco bootstrap for UW Studio: worker wiring, the `uw` language (Monarch
// tokenizer built from the generated `uwTokens.json` vocabulary, themes
// mirroring index.css tokens), and the Monaco <-> `uw lsp` bridge.
//
// All intelligence (completion, hover, signature help, document symbols,
// definition, references, rename, code actions, semantic tokens and
// diagnostics) comes from the `uw lsp` language server through
// `panels/editor/lspClient.ts`; there are no hand-written providers here.

import * as monaco from "monaco-editor/esm/vs/editor/editor.api";
// Load Monaco's built-in editor UI contributions (Hover, Suggest, Parameter Hints,
// Find/Replace, Folding, Comment toggle, GoToSymbol, GoToError, Bracket Matching,
// Word Highlight, Snippets, and Codicons) without bundling unused TS/CSS/HTML workers.
import "monaco-editor/esm/vs/editor/editor.all.js";
import editorWorker from "monaco-editor/esm/vs/editor/editor.worker?worker";
import { api } from "./api";
import uwTokens from "./generated/uwTokens.json";
import {
  PASCAL_CONTROL_WORDS,
  PASCAL_DECLARATION_WORDS,
  PASCAL_UI_WORDS,
} from "./lib/pascalDetect";
import {
  emitUwLspNotice,
  fileUriToPath,
  isUwLspReady,
  lspNotify,
  lspRequest,
  pathKey,
  pathToFileUri,
  setUwLspCallbacks,
  setUwLspWorkspace,
  type CancellationLike,
  type LspCodeAction,
  type LspDiagnostic,
  type LspLocation,
  type LspMarkupContent,
  type LspPosition,
  type LspRange,
  type LspTextEdit,
  type LspWorkspaceEdit,
} from "./panels/editor/lspClient";

export {
  getUwLspStatus,
  retryUwLsp,
  subscribeUwLspNotice,
  subscribeUwLspStatus,
  useUwLspStatus,
  type UwLspNotice,
  type UwLspStatus,
} from "./panels/editor/lspClient";

export const UW_LANG = "uw";

let ensured = false;

// ---------------------------------------------------------------------------
// Generated vocabulary (studio/src/generated/uwTokens.json)
// ---------------------------------------------------------------------------

const TOKENS = uwTokens as {
  keywords: string[];
  types: string[];
  units: string[];
  kinds: string[];
  literals: string[];
  operators: string[];
  constants: string[];
  std_modules: string[];
  std: string[];
};

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function wordAlternation(words: Iterable<string>): string {
  return Array.from(new Set(words)).map(escapeRegExp).join("|");
}

function buildWordRegex(words: Iterable<string>): RegExp {
  return new RegExp(`\\b(${wordAlternation(words)})\\b`);
}

// Words that drive control flow / declarations and get the distinct
// `keyword.control` colour. Membership is still resolved against the generated
// keyword list so no vocabulary is invented here.
const CONTROL_WORD_CANDIDATES = new Set([
  "if",
  "else",
  "for",
  "while",
  "return",
  "break",
  "continue",
  "when",
  "on",
  "every",
  "wait",
  "until",
  "start",
  "emit",
  "attempt",
  "require",
  "and",
  "or",
  "not",
  "in",
]);

const CONTROL_WORDS = Array.from(
  new Set([
    ...TOKENS.keywords.filter((word) => CONTROL_WORD_CANDIDATES.has(word)),
    ...PASCAL_CONTROL_WORDS,
  ]),
);
const KEYWORD_WORDS = Array.from(
  new Set([
    ...TOKENS.keywords.filter((word) => !CONTROL_WORD_CANDIDATES.has(word)),
    ...PASCAL_DECLARATION_WORDS,
  ]),
).filter((word) => !CONTROL_WORDS.includes(word));
const UI_WIDGET_WORDS = Array.from(
  new Set(PASCAL_UI_WORDS),
).filter((word) => !CONTROL_WORDS.includes(word) && !KEYWORD_WORDS.includes(word));

// Dotted kit references and std functions/modules share generated family
// prefixes (`p_`, `fac_`, `agent`, `math`, ...). Matching the family prefix
// plus a dotted identifier keeps the Monarch regex small while still deriving
// every family from uwTokens.json.
const DOTTED_FAMILIES = Array.from(
  new Set(
    [...TOKENS.constants, ...TOKENS.std, ...TOKENS.std_modules]
      .map((name) => name.split(".")[0] ?? "")
      .filter(Boolean),
  ),
);
const DOTTED_CONSTANT_RE = new RegExp(
  `\\b(?:${wordAlternation(DOTTED_FAMILIES)})\\.[A-Za-z_][A-Za-z0-9_]*(?:\\.[A-Za-z_][A-Za-z0-9_]*)*`,
);

const RAW_REGISTER_RE = /\b(reg\d+|s\d+|pos\d+)\b/;

// ---------------------------------------------------------------------------
// Monaco <-> LSP wire types and conversions
// ---------------------------------------------------------------------------

interface LspCompletionItem {
  label: string;
  kind?: number;
  detail?: string;
  documentation?: string | LspMarkupContent;
  sortText?: string;
  filterText?: string;
  insertText?: string;
  textEdit?: LspTextEdit | { insert: LspRange; replace: LspRange; newText: string };
  preselect?: boolean;
  tags?: number[];
  deprecated?: boolean;
  commitCharacters?: string[];
  additionalTextEdits?: LspTextEdit[];
  command?: { title: string; command: string; arguments?: unknown[] };
}

interface LspCompletionResponse {
  isIncomplete?: boolean;
  items?: LspCompletionItem[];
}

interface LspHover {
  contents?:
    | string
    | LspMarkupContent
    | Array<string | LspMarkupContent | { language?: string; value?: string }>;
  range?: LspRange;
}

interface LspSignatureInformation {
  label: string;
  documentation?: string | LspMarkupContent;
  parameters?: Array<{ label: string | [number, number]; documentation?: string | LspMarkupContent }>;
  activeParameter?: number;
}

interface LspSignatureHelp {
  signatures: LspSignatureInformation[];
  activeSignature?: number;
  activeParameter?: number;
}

interface LspDocumentSymbol {
  name: string;
  detail?: string;
  kind: number;
  range: LspRange;
  selectionRange: LspRange;
  children?: LspDocumentSymbol[];
}

interface LspLocationLink {
  targetUri?: string;
  targetRange?: LspRange;
  targetSelectionRange?: LspRange;
}

type LspDefinitionResponse = LspLocation | LspLocation[] | LspLocationLink | LspLocationLink[] | null;

interface LspSemanticTokens {
  resultId?: string;
  data?: number[];
}

const COMPLETION_KINDS: Record<number, monaco.languages.CompletionItemKind> = {
  1: monaco.languages.CompletionItemKind.Text,
  2: monaco.languages.CompletionItemKind.Method,
  3: monaco.languages.CompletionItemKind.Function,
  4: monaco.languages.CompletionItemKind.Constructor,
  5: monaco.languages.CompletionItemKind.Field,
  6: monaco.languages.CompletionItemKind.Variable,
  7: monaco.languages.CompletionItemKind.Class,
  8: monaco.languages.CompletionItemKind.Interface,
  9: monaco.languages.CompletionItemKind.Module,
  10: monaco.languages.CompletionItemKind.Property,
  11: monaco.languages.CompletionItemKind.Unit,
  12: monaco.languages.CompletionItemKind.Value,
  13: monaco.languages.CompletionItemKind.Enum,
  14: monaco.languages.CompletionItemKind.Keyword,
  15: monaco.languages.CompletionItemKind.Snippet,
  16: monaco.languages.CompletionItemKind.Color,
  17: monaco.languages.CompletionItemKind.File,
  18: monaco.languages.CompletionItemKind.Reference,
  19: monaco.languages.CompletionItemKind.Folder,
  20: monaco.languages.CompletionItemKind.EnumMember,
  21: monaco.languages.CompletionItemKind.Constant,
  22: monaco.languages.CompletionItemKind.Struct,
  23: monaco.languages.CompletionItemKind.Event,
  24: monaco.languages.CompletionItemKind.Operator,
  25: monaco.languages.CompletionItemKind.TypeParameter,
};

function clamp(value: number, lo: number, hi: number): number {
  return Math.min(Math.max(value, lo), hi);
}

function toLspPosition(position: monaco.IPosition): LspPosition {
  return { line: Math.max(0, position.lineNumber - 1), character: Math.max(0, position.column - 1) };
}

function toLspRange(range: monaco.IRange): LspRange {
  return {
    start: { line: Math.max(0, range.startLineNumber - 1), character: Math.max(0, range.startColumn - 1) },
    end: { line: Math.max(0, range.endLineNumber - 1), character: Math.max(0, range.endColumn - 1) },
  };
}

function rangeForModel(model: monaco.editor.ITextModel, range: LspRange): monaco.Range {
  const startLine = clamp(range.start.line + 1, 1, model.getLineCount());
  const endLine = clamp(range.end.line + 1, startLine, model.getLineCount());
  const startColumn = clamp(range.start.character + 1, 1, model.getLineMaxColumn(startLine));
  const endColumn = clamp(range.end.character + 1, 1, model.getLineMaxColumn(endLine));
  return new monaco.Range(startLine, startColumn, endLine, Math.max(endColumn, startColumn));
}

function rawRange(range: LspRange): monaco.Range {
  const startLine = Math.max(1, range.start.line + 1);
  const startColumn = Math.max(1, range.start.character + 1);
  const endLine = Math.max(startLine, range.end.line + 1);
  const endColumn = Math.max(endLine === startLine ? startColumn : 1, range.end.character + 1);
  return new monaco.Range(startLine, startColumn, endLine, endColumn);
}

function markupValue(value: string | LspMarkupContent | undefined | null): string {
  if (value === null || value === undefined) return "";
  return typeof value === "string" ? value : value.value ?? "";
}

function markupDocumentation(
  value: string | LspMarkupContent | undefined | null,
): string | monaco.IMarkdownString | undefined {
  if (value === null || value === undefined) return undefined;
  const text = markupValue(value);
  return text ? { value: text } : undefined;
}

function lspSeverityToMarker(severity: number | undefined): monaco.MarkerSeverity {
  switch (severity) {
    case 1:
      return monaco.MarkerSeverity.Error;
    case 2:
      return monaco.MarkerSeverity.Warning;
    case 3:
      return monaco.MarkerSeverity.Info;
    case 4:
      return monaco.MarkerSeverity.Hint;
    default:
      return monaco.MarkerSeverity.Error;
  }
}

function markerSeverityToLsp(severity: monaco.MarkerSeverity): number {
  switch (severity) {
    case monaco.MarkerSeverity.Error:
      return 1;
    case monaco.MarkerSeverity.Warning:
      return 2;
    case monaco.MarkerSeverity.Info:
      return 3;
    case monaco.MarkerSeverity.Hint:
      return 4;
    default:
      return 1;
  }
}

function diagnosticToMarker(
  model: monaco.editor.ITextModel,
  diagnostic: LspDiagnostic,
): monaco.editor.IMarkerData {
  const range = rangeForModel(model, diagnostic.range);
  return {
    severity: lspSeverityToMarker(diagnostic.severity),
    startLineNumber: range.startLineNumber,
    startColumn: range.startColumn,
    endLineNumber: range.endLineNumber,
    endColumn: range.endColumn,
    message: diagnostic.message ?? "",
    code:
      diagnostic.code === null || diagnostic.code === undefined ? undefined : String(diagnostic.code),
    source: diagnostic.source ?? "uw",
  };
}

// ---------------------------------------------------------------------------
// Tracked file-backed `.uw` models (document sync with `uw lsp`)
// ---------------------------------------------------------------------------

interface TrackedDoc {
  model: monaco.editor.ITextModel;
  path: string;
  key: string;
  uri: string;
  version: number;
  open: boolean;
  /** Virtual documents (read-only Decompile blocks/records) participate in
   *  hover/completion but never paint server diagnostics or touch the disk. */
  virtual: boolean;
  disposables: monaco.IDisposable[];
}

const trackedDocs = new Map<monaco.editor.ITextModel, TrackedDoc>();
const trackedByKey = new Map<string, TrackedDoc>();

function docForModel(model: monaco.editor.ITextModel): TrackedDoc | null {
  if (!isUwLspReady()) return null;
  return trackedDocs.get(model) ?? null;
}

function openDoc(doc: TrackedDoc): void {
  if (doc.open) return;
  doc.open = true;
  doc.version = 1;
  lspNotify("textDocument/didOpen", {
    textDocument: {
      uri: doc.uri,
      languageId: UW_LANG,
      version: doc.version,
      text: doc.model.getValue(),
    },
  });
}

function detachDoc(doc: TrackedDoc, notifyClose: boolean): void {
  trackedDocs.delete(doc.model);
  if (trackedByKey.get(doc.key) === doc) trackedByKey.delete(doc.key);
  if (doc.open && notifyClose && isUwLspReady()) {
    lspNotify("textDocument/didClose", { textDocument: { uri: doc.uri } });
  }
  doc.open = false;
  for (const disposable of doc.disposables) {
    try {
      disposable.dispose();
    } catch {
      /* listener already gone */
    }
  }
  doc.disposables = [];
}

function trackUwModel(model: monaco.editor.ITextModel, path: string, virtual = false): void {
  if (trackedDocs.has(model)) return;
  const key = pathKey(path);
  const previous = trackedByKey.get(key);
  if (previous && previous.model !== model) {
    detachDoc(previous, true);
    monaco.editor.setModelMarkers(previous.model, "uw-lsp", []);
  } else if (previous) {
    return;
  }
  const doc: TrackedDoc = {
    model,
    path,
    key,
    uri: pathToFileUri(path),
    version: 0,
    open: false,
    virtual,
    disposables: [],
  };
  doc.disposables.push(
    model.onDidChangeContent(() => {
      if (!doc.open) return;
      doc.version += 1;
      lspNotify("textDocument/didChange", {
        textDocument: { uri: doc.uri, version: doc.version },
        contentChanges: [{ text: model.getValue() }],
      });
    }),
  );
  doc.disposables.push(
    model.onWillDispose(() => {
      detachDoc(doc, true);
    }),
  );
  trackedDocs.set(model, doc);
  trackedByKey.set(key, doc);
  if (isUwLspReady()) openDoc(doc);
}

/** Creates a Monaco model for the editor panel. File-backed `.uw` models get a
 *  real `file://` URI so `uw lsp` can resolve them across the project; inline
 *  or non-UW content keeps the previous URI-less behaviour. */
export function createUwModel(
  value: string,
  language: string,
  path: string | null | undefined,
): monaco.editor.ITextModel {
  if (language !== UW_LANG || !path) {
    return monaco.editor.createModel(value, language);
  }
  let uri: monaco.Uri;
  try {
    uri = monaco.Uri.file(path);
  } catch {
    return monaco.editor.createModel(value, language);
  }
  try {
    // A second live model for the same file would collide on the URI; that
    // panel falls back to an LSP-less plain model (Studio opens one editor
    // panel per path, so this is only a defensive edge case).
    if (monaco.editor.getModel(uri)) {
      return monaco.editor.createModel(value, language);
    }
    const model = monaco.editor.createModel(value, language, uri);
    trackUwModel(model, path);
    return model;
  } catch (error) {
    console.error("UW model could not be created with a file URI, using a plain model:", error);
    return monaco.editor.createModel(value, language);
  }
}

/** Attaches a model whose URI is already a `file://` URI to the language
 *  server as a virtual read-only view (Decompile blocks/records). The server
 *  sees the buffer through didOpen/didChange so hover cards (`uw view`, kit
 *  docs, `uw explain`) work, but its diagnostics are not painted. */
export function trackUwVirtualModel(model: monaco.editor.ITextModel, path: string): void {
  if (model.uri.scheme !== "file") return;
  trackUwModel(model, path, true);
}

/** Detaches a virtual view without disposing its model (used when CodeView
 *  switches to plaintext REPORT content). */
export function untrackUwModel(model: monaco.editor.ITextModel): void {
  const doc = trackedDocs.get(model);
  if (!doc) return;
  detachDoc(doc, true);
  monaco.editor.setModelMarkers(model, "uw-lsp", []);
}

/** Tells the language server that the file was saved (server runs its full
 *  check on didOpen/didSave; edited buffers are never written by the server). */
export function notifyUwDocumentSaved(model: monaco.editor.ITextModel): void {
  const doc = trackedDocs.get(model);
  if (!doc || doc.virtual || !doc.open || !isUwLspReady()) return;
  lspNotify("textDocument/didSave", { textDocument: { uri: doc.uri } });
}

// Session callbacks (registered once at module load; see bottom of file).
function handleLspDiagnostics(params: { uri: string; diagnostics: LspDiagnostic[] }): void {
  const path = fileUriToPath(params.uri);
  if (!path) return;
  const doc = trackedByKey.get(pathKey(path));
  if (!doc) return;
  if (doc.virtual) {
    monaco.editor.setModelMarkers(doc.model, "uw-lsp", []);
    return;
  }
  monaco.editor.setModelMarkers(
    doc.model,
    "uw-lsp",
    params.diagnostics.map((diagnostic) => diagnosticToMarker(doc.model, diagnostic)),
  );
}

const semanticTokensChanged = new monaco.Emitter<void>();

function handleLspReady(): void {
  for (const doc of trackedDocs.values()) openDoc(doc);
  semanticTokensChanged.fire();
}

function handleLspStopped(): void {
  for (const doc of trackedDocs.values()) {
    doc.open = false;
    doc.version = 0;
    monaco.editor.setModelMarkers(doc.model, "uw-lsp", []);
  }
  semanticTokensChanged.fire();
}

// ---------------------------------------------------------------------------
// Rename: apply edits for files that are not open in Monaco
// ---------------------------------------------------------------------------

function collectWorkspaceTextEdits(edit: LspWorkspaceEdit): Map<string, LspTextEdit[]> {
  const byUri = new Map<string, LspTextEdit[]>();
  if (edit.changes) {
    for (const [uri, edits] of Object.entries(edit.changes)) {
      if (Array.isArray(edits)) byUri.set(uri, edits);
    }
  }
  if (Array.isArray(edit.documentChanges)) {
    for (const change of edit.documentChanges) {
      const entry = change as { textDocument?: { uri?: string }; edits?: LspTextEdit[] };
      const uri = entry.textDocument?.uri;
      if (uri && Array.isArray(entry.edits)) byUri.set(uri, entry.edits);
    }
  }
  return byUri;
}

/** Applies LSP text edits to a plain string. Returns null when any range is
 *  out of bounds or edits overlap, so the caller can abort before touching
 *  disk instead of writing a corrupted file. */
export function applyLspTextEdits(text: string, edits: LspTextEdit[]): string | null {
  const lineStarts: number[] = [0];
  for (let i = 0; i < text.length; i++) {
    if (text[i] === "\n") lineStarts.push(i + 1);
  }
  const lineLengths = lineStarts.map((start, index) => {
    let end = index + 1 < lineStarts.length ? lineStarts[index + 1]! - 1 : text.length;
    if (end > start && text[end - 1] === "\r") end -= 1;
    return end - start;
  });
  const offsetOf = (position: LspPosition): number | null => {
    if (!Number.isInteger(position.line) || !Number.isInteger(position.character)) return null;
    if (position.line < 0 || position.line >= lineStarts.length) return null;
    if (position.character < 0 || position.character > lineLengths[position.line]!) return null;
    return lineStarts[position.line]! + position.character;
  };
  const replacements: Array<{ start: number; end: number; text: string }> = [];
  for (const edit of edits) {
    const start = offsetOf(edit.range.start);
    const end = offsetOf(edit.range.end);
    if (start === null || end === null || end < start) return null;
    replacements.push({ start, end, text: edit.newText });
  }
  replacements.sort((a, b) => b.start - a.start || b.end - a.end);
  let out = text;
  let lastStart = Number.POSITIVE_INFINITY;
  for (const replacement of replacements) {
    if (replacement.end > lastStart) return null;
    out = out.slice(0, replacement.start) + replacement.text + out.slice(replacement.end);
    lastStart = replacement.start;
  }
  return out;
}

async function applyRenameWorkspaceEdit(
  edit: LspWorkspaceEdit,
  token?: CancellationLike,
): Promise<monaco.languages.WorkspaceEdit | null> {
  const byUri = collectWorkspaceTextEdits(edit);
  const monacoEdits: monaco.languages.WorkspaceEdit["edits"] = [];
  const pendingDisk: Array<{ path: string; text: string }> = [];

  // Phase 1: resolve every file and pre-compute disk edits. No write happens
  // until all reads/ranges have succeeded, so an invalid range never leaves a
  // half-renamed project behind.
  for (const [uri, edits] of byUri) {
    if (token?.isCancellationRequested) return null;
    const path = fileUriToPath(uri);
    if (!path) {
      emitUwLspNotice("error", `Yeniden adlandırma iptal edildi: desteklenmeyen adres (${uri}).`);
      return null;
    }
    const doc = trackedByKey.get(pathKey(path));
    if (doc) {
      for (const change of edits) {
        monacoEdits.push({
          resource: doc.model.uri,
          // Multiple edits share one bulk operation; omitting the version lets
          // Monaco apply them as a single undo step without rejecting later
          // edits after the first one bumped the model version.
          versionId: undefined,
          textEdit: { range: rangeForModel(doc.model, change.range), text: change.newText },
        });
      }
      continue;
    }
    let text: string;
    try {
      text = await api.readTextFile(path);
    } catch (error) {
      emitUwLspNotice(
        "error",
        `Yeniden adlandırma iptal edildi: “${path}” okunamadı (${String(error)}).`,
      );
      return null;
    }
    const nextText = applyLspTextEdits(text, edits);
    if (nextText === null) {
      emitUwLspNotice(
        "error",
        `Yeniden adlandırma iptal edildi: “${path}” içindeki düzenleme aralığı geçersiz.`,
      );
      return null;
    }
    pendingDisk.push({ path, text: nextText });
  }

  // Phase 2: atomically write files that are not open in the editor (open
  // models are edited undoably by Monaco through the returned WorkspaceEdit).
  const failures: string[] = [];
  let written = 0;
  for (const item of pendingDisk) {
    try {
      await api.writeTextFile(item.path, item.text);
      written += 1;
    } catch (error) {
      failures.push(`${item.path}: ${String(error)}`);
    }
  }
  if (failures.length > 0) {
    emitUwLspNotice("error", `Yeniden adlandırma: disk yazımı başarısız — ${failures.join("; ")}`);
  } else if (written > 0) {
    emitUwLspNotice(
      "info",
      `Yeniden adlandırma: açık olmayan ${written} dosya diskte güncellendi.`,
    );
  }
  return { edits: monacoEdits };
}

function toMonacoWorkspaceEdit(edit: LspWorkspaceEdit): monaco.languages.WorkspaceEdit | undefined {
  const monacoEdits: monaco.languages.WorkspaceEdit["edits"] = [];
  for (const [uri, edits] of collectWorkspaceTextEdits(edit)) {
    const path = fileUriToPath(uri);
    if (!path) continue;
    const doc = trackedByKey.get(pathKey(path));
    if (!doc) continue;
    for (const change of edits) {
      monacoEdits.push({
        resource: doc.model.uri,
        versionId: undefined,
        textEdit: { range: rangeForModel(doc.model, change.range), text: change.newText },
      });
    }
  }
  return monacoEdits.length > 0 ? { edits: monacoEdits } : undefined;
}

// ---------------------------------------------------------------------------
// Monaco providers backed by `uw lsp`
// ---------------------------------------------------------------------------

let currentWorkspace: string | null = null;

function codeFence(text: string): string {
  const runs = text.match(/`+/g) ?? [];
  let longest = 0;
  for (const run of runs) longest = Math.max(longest, run.length);
  const fence = "`".repeat(Math.max(3, longest + 1));
  return `${fence}text\n${text}\n${fence}`;
}

/** Extracts the word under a Monaco position the same way `uw lsp`'s
 *  `word_at` does (letters/digits, `_`, `.`, `$`). Used only for the
 *  explain fallback when no LSP document is tracked for the model. */
function uwWordAtPosition(
  model: monaco.editor.ITextModel,
  position: monaco.IPosition,
): { word: string; startColumn: number; endColumn: number } | null {
  const line = model.getLineContent(position.lineNumber);
  const isWordChar = (ch: string | undefined): boolean =>
    ch !== undefined && /[A-Za-z0-9_.$]/.test(ch);
  let index = Math.min(Math.max(position.column - 1, 0), line.length);
  if (index >= line.length || !isWordChar(line[index])) {
    if (index > 0 && isWordChar(line[index - 1])) index -= 1;
    else return null;
  }
  let start = index;
  while (start > 0 && isWordChar(line[start - 1])) start -= 1;
  let end = index;
  while (end < line.length && isWordChar(line[end])) end += 1;
  const word = line.slice(start, end).replace(/^\.+|\.+$/g, "");
  if (!word) return null;
  return { word, startColumn: start + 1, endColumn: end + 1 };
}

async function explainFallbackHover(
  model: monaco.editor.ITextModel,
  position: monaco.IPosition,
): Promise<monaco.languages.Hover | null> {
  const located = uwWordAtPosition(model, position);
  if (!located) return null;
  let text: string | null = null;
  try {
    text = await api.explainWord(located.word, currentWorkspace);
  } catch {
    text = null;
  }
  const trimmed = text?.trim();
  if (!trimmed) return null;
  return {
    contents: [{ value: codeFence(trimmed) }],
    range: new monaco.Range(
      position.lineNumber,
      located.startColumn,
      position.lineNumber,
      located.endColumn,
    ),
  };
}

function completionItemToMonaco(
  model: monaco.editor.ITextModel,
  item: LspCompletionItem,
  position: monaco.Position,
): monaco.languages.CompletionItem {
  const word = model.getWordUntilPosition(position);
  let range: monaco.Range | monaco.languages.CompletionItemRanges = new monaco.Range(
    position.lineNumber,
    word.startColumn,
    position.lineNumber,
    position.column,
  );
  let insertText = item.insertText ?? item.label;
  const textEdit = item.textEdit;
  if (textEdit) {
    if ("range" in textEdit) {
      range = rangeForModel(model, textEdit.range);
      insertText = textEdit.newText;
    } else if ("replace" in textEdit && "insert" in textEdit) {
      range = {
        insert: rangeForModel(model, textEdit.insert),
        replace: rangeForModel(model, textEdit.replace),
      };
      insertText = textEdit.newText;
    }
  }
  const documentation = markupDocumentation(item.documentation);
  const tags: monaco.languages.CompletionItemTag[] = [];
  if (item.deprecated || (Array.isArray(item.tags) && item.tags.includes(1))) {
    tags.push(monaco.languages.CompletionItemTag.Deprecated);
  }
  return {
    label: item.label,
    kind: COMPLETION_KINDS[item.kind ?? 1] ?? monaco.languages.CompletionItemKind.Text,
    detail: item.detail,
    documentation,
    sortText: item.sortText,
    filterText: item.filterText,
    insertText,
    range,
    tags: tags.length > 0 ? tags : undefined,
    preselect: item.preselect === true ? true : undefined,
    commitCharacters: item.commitCharacters,
    additionalTextEdits: item.additionalTextEdits?.map((change) => ({
      range: rangeForModel(model, change.range),
      text: change.newText,
    })),
    command: item.command
      ? {
          id: item.command.command,
          title: item.command.title,
          arguments: item.command.arguments,
        }
      : undefined,
  };
}

function hoverContents(
  contents: LspHover["contents"],
): monaco.IMarkdownString[] {
  if (contents === null || contents === undefined) return [];
  const entries = Array.isArray(contents) ? contents : [contents];
  const blocks: monaco.IMarkdownString[] = [];
  for (const entry of entries) {
    if (typeof entry === "string") {
      blocks.push({ value: "```uw\n" + entry + "\n```" });
    } else if ("language" in entry && "value" in entry) {
      const language = (entry as { language?: string }).language ?? "uw";
      const value = (entry as { value?: string }).value ?? "";
      if (value) blocks.push({ value: "```" + language + "\n" + value + "\n```" });
    } else {
      const value = (entry as LspMarkupContent).value ?? "";
      if (value) blocks.push({ value });
    }
  }
  return blocks;
}

function toMonacoDocumentSymbol(model: monaco.editor.ITextModel, symbol: LspDocumentSymbol): monaco.languages.DocumentSymbol {
  const kind = clamp((symbol.kind ?? 1) - 1, 0, 25) as monaco.languages.SymbolKind;
  return {
    name: symbol.name,
    detail: symbol.detail ?? "",
    kind,
    tags: [],
    range: rangeForModel(model, symbol.range),
    selectionRange: rangeForModel(model, symbol.selectionRange),
    children: (symbol.children ?? []).map((child) => toMonacoDocumentSymbol(model, child)),
  };
}

function definitionLocation(result: LspDefinitionResponse): LspLocation | null {
  if (!result) return null;
  const first = Array.isArray(result) ? result[0] : result;
  if (!first) return null;
  if ("uri" in first && typeof first.uri === "string") return first;
  const link = first as LspLocationLink;
  if (link.targetUri) {
    return {
      uri: link.targetUri,
      range: link.targetSelectionRange ?? link.targetRange ?? { start: { line: 0, character: 0 }, end: { line: 0, character: 0 } },
    };
  }
  return null;
}

// Monaco 0.52 types code action kinds as plain strings; `uw lsp` already emits
// the standard LSP kind strings ("quickfix", "source.fixAll", ...).
function codeActionKindToMonaco(kind: string | undefined): string | undefined {
  return kind || undefined;
}

function registerUwLspProviders(): void {
  // Completion (triggered by "." as advertised by the server capability).
  monaco.languages.registerCompletionItemProvider(UW_LANG, {
    triggerCharacters: ["."],
    provideCompletionItems: async (model, position, _context, token) => {
      const doc = docForModel(model);
      if (!doc) return { suggestions: [] };
      const result = await lspRequest<LspCompletionResponse | LspCompletionItem[] | null>(
        "textDocument/completion",
        { textDocument: { uri: doc.uri }, position: toLspPosition(position) },
        token,
      );
      if (!result) return { suggestions: [] };
      const items = Array.isArray(result) ? result : result.items ?? [];
      return {
        suggestions: items.map((item) => completionItemToMonaco(model, item, position)),
        incomplete: !Array.isArray(result) && result.isIncomplete === true,
      };
    },
  });

  // Hover (`uw explain` cards, kit traps, keyword/std/record/local docs).
  // Read-only views without an LSP document (or while the server is down)
  // fall back to the one-shot `uw explain --json` command so Decompile hover
  // stays useful.
  monaco.languages.registerHoverProvider(UW_LANG, {
    provideHover: async (model, position, token) => {
      const doc = docForModel(model);
      if (!doc) return explainFallbackHover(model, position);
      const result = await lspRequest<LspHover | null>(
        "textDocument/hover",
        { textDocument: { uri: doc.uri }, position: toLspPosition(position) },
        token,
      );
      if (!result) return doc.virtual ? explainFallbackHover(model, position) : null;
      const contents = hoverContents(result.contents);
      if (contents.length === 0) {
        return doc.virtual ? explainFallbackHover(model, position) : null;
      }
      return {
        contents,
        range: result.range ? rangeForModel(model, result.range) : undefined,
      };
    },
  });

  // Signature help.
  monaco.languages.registerSignatureHelpProvider(UW_LANG, {
    signatureHelpTriggerCharacters: ["(", ","],
    signatureHelpRetriggerCharacters: [","],
    provideSignatureHelp: async (model, position, token, context) => {
      const doc = docForModel(model);
      if (!doc) return null;
      const result = await lspRequest<LspSignatureHelp | null>(
        "textDocument/signatureHelp",
        {
          textDocument: { uri: doc.uri },
          position: toLspPosition(position),
          context: {
            triggerKind: context.triggerKind === monaco.languages.SignatureHelpTriggerKind.TriggerCharacter ? 2 : 1,
            triggerCharacter: context.triggerCharacter,
            isRetrigger: context.isRetrigger,
          },
        },
        token,
      );
      if (!result || !Array.isArray(result.signatures) || result.signatures.length === 0) return null;
      const value: monaco.languages.SignatureHelp = {
        signatures: result.signatures.map((signature) => ({
          label: signature.label,
          documentation: markupDocumentation(signature.documentation),
          parameters: (signature.parameters ?? []).map((parameter) => ({
            label:
              Array.isArray(parameter.label)
                ? ([Math.max(0, parameter.label[0]), Math.max(0, parameter.label[1])] as [number, number])
                : parameter.label,
            documentation: markupDocumentation(parameter.documentation),
          })),
          activeParameter: signature.activeParameter,
        })),
        activeSignature: result.activeSignature ?? 0,
        activeParameter: result.activeParameter ?? 0,
      };
      return { value, dispose: () => {} };
    },
  });

  // Document symbols (Ctrl+Shift+O outline from the parser).
  monaco.languages.registerDocumentSymbolProvider(UW_LANG, {
    provideDocumentSymbols: async (model, token) => {
      const doc = docForModel(model);
      if (!doc) return [];
      const result = await lspRequest<LspDocumentSymbol[] | null>(
        "textDocument/documentSymbol",
        { textDocument: { uri: doc.uri } },
        token,
      );
      if (!Array.isArray(result)) return [];
      return result.map((symbol) => toMonacoDocumentSymbol(model, symbol));
    },
  });

  // References (peek / Go to References in the editor).
  monaco.languages.registerReferenceProvider(UW_LANG, {
    provideReferences: async (model, position, context, token) => {
      const doc = docForModel(model);
      if (!doc) return [];
      const result = await lspRequest<LspLocation[] | null>(
        "textDocument/references",
        {
          textDocument: { uri: doc.uri },
          position: toLspPosition(position),
          context: { includeDeclaration: context.includeDeclaration },
        },
        token,
      );
      if (!Array.isArray(result)) return [];
      const locations: monaco.languages.Location[] = [];
      for (const location of result) {
        const path = fileUriToPath(location.uri);
        if (!path) continue;
        const targetDoc = trackedByKey.get(pathKey(path));
        const targetModel = targetDoc?.model ?? monaco.editor.getModel(monaco.Uri.file(path));
        locations.push({
          uri: targetModel?.uri ?? monaco.Uri.file(path),
          range: targetModel ? rangeForModel(targetModel, location.range) : rawRange(location.range),
        });
      }
      return locations;
    },
  });

  // Rename (F2): same-file and other open files are edited undoably in Monaco;
  // files that are not open are read, validated and written atomically on disk.
  monaco.languages.registerRenameProvider(UW_LANG, {
    provideRenameEdits: async (model, position, newName, token) => {
      const doc = docForModel(model);
      if (!doc) return null;
      const result = await lspRequest<LspWorkspaceEdit | null>(
        "textDocument/rename",
        { textDocument: { uri: doc.uri }, position: toLspPosition(position), newName },
        token,
      );
      if (!result) return null;
      return applyRenameWorkspaceEdit(result, token);
    },
  });

  // Code actions (unused-import quick fix, missing-import source action).
  monaco.languages.registerCodeActionProvider(
    UW_LANG,
    {
      provideCodeActions: async (model, range, context, token) => {
        const doc = docForModel(model);
        if (!doc) return { actions: [], dispose: () => {} };
        const result = await lspRequest<LspCodeAction[] | null>(
          "textDocument/codeAction",
          {
            textDocument: { uri: doc.uri },
            range: toLspRange(range),
            context: {
              diagnostics: context.markers.map((marker) => ({
                range: toLspRange(marker),
                severity: markerSeverityToLsp(marker.severity),
                code: typeof marker.code === "object" && marker.code !== null ? marker.code.value : marker.code,
                source: marker.source,
                message: marker.message,
              })),
              triggerKind: context.trigger === monaco.languages.CodeActionTriggerType.Auto ? 2 : 1,
              only: context.only ? [context.only] : undefined,
            },
          },
          token,
        );
        if (!Array.isArray(result)) return { actions: [], dispose: () => {} };
        const actions: monaco.languages.CodeAction[] = [];
        for (const action of result) {
          if (!action || typeof action.title !== "string") continue;
          const edit = action.edit ? toMonacoWorkspaceEdit(action.edit) : undefined;
          const diagnostics = Array.isArray(action.diagnostics)
            ? action.diagnostics.map((diagnostic) => diagnosticToMarker(model, diagnostic))
            : undefined;
          const command = action.command
            ? {
                id: action.command.command,
                title: action.command.title,
                arguments: action.command.arguments,
              }
            : undefined;
          if (!edit && !command) continue;
          actions.push({
            title: action.title,
            kind: codeActionKindToMonaco(action.kind),
            isPreferred: action.isPreferred === true || action.kind === "quickfix",
            edit,
            diagnostics,
            command,
          });
        }
        return { actions, dispose: () => {} };
      },
    },
    {
      providedCodeActionKinds: ["quickfix", "source.fixAll"],
    },
  );

  // Semantic tokens: the legend matches `uw lsp`'s
  // `textDocument/semanticTokens/full` provider (crates/uw_cli/src/lsp/semantic.rs).
  monaco.languages.registerDocumentSemanticTokensProvider(UW_LANG, {
    onDidChange: semanticTokensChanged.event,
    getLegend: () => ({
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
    }),
    releaseDocumentSemanticTokens: () => {},
    provideDocumentSemanticTokens: async (model, _lastResultId, token) => {
      const doc = docForModel(model);
      if (!doc) return { data: new Uint32Array(0) };
      const result = await lspRequest<LspSemanticTokens | null>(
        "textDocument/semanticTokens/full",
        { textDocument: { uri: doc.uri } },
        token,
      );
      if (token.isCancellationRequested) return null;
      const data = Array.isArray(result?.data) ? Uint32Array.from(result.data) : new Uint32Array(0);
      return { data };
    },
  });
}

/** Resolves `F12` / `Ctrl+Click` Go-to-Definition through `textDocument/definition`. */
export async function resolveUwDefinition(
  model: monaco.editor.ITextModel,
  position: monaco.Position,
  _workspace: string | null,
): Promise<{ file: string; line: number; column: number } | null> {
  const doc = docForModel(model);
  if (!doc) return null;
  const result = await lspRequest<LspDefinitionResponse>(
    "textDocument/definition",
    { textDocument: { uri: doc.uri }, position: toLspPosition(position) },
    undefined,
  );
  const location = definitionLocation(result);
  if (!location) return null;
  const file = fileUriToPath(location.uri);
  if (!file) return null;
  return {
    file,
    line: Math.max(0, location.range.start.line) + 1,
    column: Math.max(0, location.range.start.character) + 1,
  };
}

/** Kept for Explorer/Editor callers: starts or stops the `uw lsp` session for
 *  the active project folder. */
export function setUwIntelligenceWorkspace(root: string | null): void {
  currentWorkspace = root;
  setUwLspWorkspace(root);
}

/** Kept for Explorer/Editor callers after file-system mutations. `uw lsp`
 *  scans the project on demand, so there is no client-side symbol cache left
 *  to invalidate. */
export function invalidateUwSymbols(): void {
  /* intentionally empty: no hand-written symbol cache remains */
}

// ---------------------------------------------------------------------------
// Language registration (Monarch tokenizer + config) and themes
// ---------------------------------------------------------------------------

function registerUwLanguage(): void {
  const exists = monaco.languages.getLanguages().some((l) => l.id === UW_LANG);
  if (exists) return;

  monaco.languages.register({
    id: UW_LANG,
    aliases: ["UW", "Universal Warband"],
    extensions: [".uw"],
  });

  const controlRe = buildWordRegex(CONTROL_WORDS);
  const keywordRe = buildWordRegex(KEYWORD_WORDS);
  const uiWordRe = buildWordRegex(UI_WIDGET_WORDS);
  const typeRe = buildWordRegex([...TOKENS.types, ...TOKENS.kinds]);
  const unitRe = buildWordRegex(TOKENS.units);

  monaco.languages.setMonarchTokensProvider(UW_LANG, {
    defaultToken: "",
    tokenPostfix: "",
    tokenizer: {
      root: [
        // Comments first so comment markers inside strings/code win correctly.
        [/\/\/.*$/, "comment"],
        [/\/\*/, "comment", "@comment"],

        // Strings: UW strings may embed {s10}-style braces; escapes via \.
        [/"/, "string", "@string"],
        [/'/, "string", "@stringSingle"],

        // Numbers (hex, decimal, floats, exponents; underscores allowed).
        [/0x[0-9a-fA-F_]+/, "number"],
        [/\d[\d_]*(\.\d+)?([eE][+-]?\d+)?/, "number"],
        [/\.\d+/, "number"],

        // Raw-dialect shapes (decompile output): kit locals/globals, engine
        // registers and flag prefixes — before the generic rules below swallow
        // them as plain identifiers/operators.
        [/:[A-Za-z_][A-Za-z0-9_]*/, "variable.local"],
        [/\$[A-Za-z_][A-Za-z0-9_]*/, "variable.global"],
        [RAW_REGISTER_RE, "register"],
        [/\b(neg|this_or_next)\|/, "keyword.control"],

        // Dotted kit constants and std functions/modules from uwTokens.json.
        [DOTTED_CONSTANT_RE, "constant"],

        // Keywords and built-in UW types before the function-call rule so `if (` stays a keyword.
        [controlRe, "keyword.control"],
        [keywordRe, "keyword"],
        [uiWordRe, "property"],
        [typeRe, "type"],
        [unitRe, "number"],

        // Capitalized identifiers are types in UW code.
        [/[A-Z][A-Za-z0-9_]*/, "type"],

        // Function-call names: identifier directly followed by '('.
        [/[A-Za-z_][A-Za-z0-9_]*(?=\()/, "function"],

        // Remaining identifiers are plain.
        [/[A-Za-z_][A-Za-z0-9_]*/, "identifier"],

        // Operators and delimiters (incl. Pascal `:=` and `<>`).
        [/:=|<>|[=+\-*\/%<>!&|?:]+/, "operator"],
        [/[()[\]{}.,;]/, "delimiter"],
        [/\s+/, ""],
      ],
      comment: [
        [/[^\/*]+/, "comment"],
        [/\/\*/, "comment", "@push"],
        [/\*\//, "comment", "@pop"],
        [/[\/*]/, "comment"],
        [/\s+/, "comment"],
      ],
      string: [
        [/\{[^{}"]+\}/, "string.interpolation"],
        [/[^\\"{]+/, "string"],
        [/\{/, "string"],
        [/\\./, "string.escape"],
        [/"/, "string", "@pop"],
      ],
      stringSingle: [
        [/\{[^{}']+\}/, "string.interpolation"],
        [/[^\\'{]+/, "string"],
        [/\{/, "string"],
        [/\\./, "string.escape"],
        [/'/, "string", "@pop"],
      ],
    },
  });

  monaco.languages.setLanguageConfiguration(UW_LANG, {
    comments: {
      lineComment: "//",
      blockComment: ["/*", "*/"],
    },
    brackets: [
      ["{", "}"],
      ["[", "]"],
      ["(", ")"],
    ],
    autoClosingPairs: [
      { open: "{", close: "}" },
      { open: "[", close: "]" },
      { open: "(", close: ")" },
      { open: '"', close: '"' },
      { open: "'", close: "'" },
    ],
    surroundingPairs: [
      { open: "{", close: "}" },
      { open: "[", close: "]" },
      { open: "(", close: ")" },
      { open: '"', close: '"' },
      { open: "'", close: "'" },
    ],
  });

  registerUwLspProviders();
}

function defineThemes(): void {
  // Dark+ values from index.css (--syn-* dark tokens), hex without '#'.
  monaco.editor.defineTheme("uw-dark", {
    base: "vs-dark",
    inherit: true,
    rules: [
      { token: "keyword", foreground: "569CD6" },
      { token: "keyword.control", foreground: "C586C0" },
      { token: "type", foreground: "4EC9B0" },
      { token: "function", foreground: "DCDCAA" },
      { token: "identifier.function", foreground: "DCDCAA" },
      { token: "string", foreground: "CE9178" },
      { token: "string.escape", foreground: "CE9178" },
      { token: "string.interpolation", foreground: "9CDCFE" },
      { token: "number", foreground: "B5CEA8" },
      { token: "variable", foreground: "9CDCFE" },
      { token: "variable.local", foreground: "E8A33D" },
      { token: "variable.global", foreground: "4FC1FF" },
      { token: "variable.readonly", foreground: "4FC1FF" },
      { token: "parameter", foreground: "9CDCFE" },
      { token: "property", foreground: "9CDCFE" },
      { token: "enumMember", foreground: "4EC9B0" },
      { token: "event", foreground: "DCDCAA" },
      { token: "namespace", foreground: "4EC9B0" },
      { token: "method", foreground: "DCDCAA" },
      { token: "class", foreground: "4EC9B0" },
      { token: "struct", foreground: "4EC9B0" },
      { token: "register", foreground: "C586C0" },
      { token: "constant", foreground: "4EC9B0" },
      { token: "comment", foreground: "6A9955", fontStyle: "italic" },
      { token: "identifier", foreground: "CCCCCC" },
      { token: "operator", foreground: "CCCCCC" },
      { token: "delimiter", foreground: "CCCCCC" },
    ],
    colors: {
      "editor.background": "#1E1E1E",
      "editor.foreground": "#C6C6C6",
      "editor.lineHighlightBackground": "#242424",
      "editor.selectionBackground": "#2B4663",
      "editorCursor.foreground": "#EBEBEB",
      "editorLineNumber.foreground": "#5C5C5C",
      "editorLineNumber.activeForeground": "#C6C6C6",
      "editorIndentGuide.background1": "#2C2C2C",
      "editorIndentGuide.activeBackground1": "#404040",
      "editorWhitespace.foreground": "#2C2C2C",
      "editorWidget.background": "#242424",
      "editorWidget.border": "#3A3A3A",
      "editorHoverWidget.background": "#252526",
      "editorHoverWidget.border": "#454545",
      "editorHoverWidget.foreground": "#CCCCCC",
      "editorSuggestWidget.background": "#252526",
      "editorSuggestWidget.border": "#454545",
      "editorSuggestWidget.selectedBackground": "#094771",
    },
  });

  // Light values from index.css [data-theme="light"] (--syn-* light tokens).
  monaco.editor.defineTheme("uw-light", {
    base: "vs",
    inherit: true,
    rules: [
      { token: "keyword", foreground: "0000FF" },
      { token: "keyword.control", foreground: "AF00DB" },
      { token: "type", foreground: "267F99" },
      { token: "function", foreground: "795E26" },
      { token: "identifier.function", foreground: "795E26" },
      { token: "string", foreground: "A31515" },
      { token: "string.escape", foreground: "A31515" },
      { token: "string.interpolation", foreground: "001080" },
      { token: "number", foreground: "098658" },
      { token: "variable", foreground: "001080" },
      { token: "variable.local", foreground: "9A5B00" },
      { token: "variable.global", foreground: "0066CC" },
      { token: "variable.readonly", foreground: "0070C1" },
      { token: "parameter", foreground: "001080" },
      { token: "property", foreground: "001080" },
      { token: "enumMember", foreground: "267F99" },
      { token: "event", foreground: "795E26" },
      { token: "namespace", foreground: "267F99" },
      { token: "method", foreground: "795E26" },
      { token: "class", foreground: "267F99" },
      { token: "struct", foreground: "267F99" },
      { token: "register", foreground: "7B2CBF" },
      { token: "constant", foreground: "267F99" },
      { token: "comment", foreground: "008000", fontStyle: "italic" },
      { token: "identifier", foreground: "3B3B3B" },
      { token: "operator", foreground: "3B3B3B" },
      { token: "delimiter", foreground: "3B3B3B" },
    ],
    colors: {
      "editor.background": "#FFFFFF",
      "editor.foreground": "#3B3B3B",
      "editor.lineHighlightBackground": "#F2F2F2",
      "editor.selectionBackground": "#ADD6FF",
      "editorCursor.foreground": "#3B3B3B",
      "editorLineNumber.foreground": "#8A8A8A",
      "editorLineNumber.activeForeground": "#3B3B3B",
      "editorIndentGuide.background1": "#D6D6D6",
      "editorIndentGuide.activeBackground1": "#BDBDBD",
      "editorWhitespace.foreground": "#C8C8C8",
      "editorWidget.background": "#FFFFFF",
      "editorWidget.border": "#CECECE",
      "editorHoverWidget.background": "#F8F8F8",
      "editorHoverWidget.border": "#C8C8C8",
      "editorHoverWidget.foreground": "#333333",
      "editorSuggestWidget.background": "#FFFFFF",
      "editorSuggestWidget.border": "#C8C8C8",
      "editorSuggestWidget.selectedBackground": "#D6EBFF",
    },
  });

  // Warband Klasik: warm Calradian ledger parchment & iron-gall ink.
  monaco.editor.defineTheme("uw-warband", {
    base: "vs",
    inherit: true,
    rules: [
      { token: "keyword", foreground: "1E436E", fontStyle: "bold" },
      { token: "keyword.control", foreground: "7A261D", fontStyle: "bold" },
      { token: "type", foreground: "2B5E5E" },
      { token: "function", foreground: "6B4A1B" },
      { token: "identifier.function", foreground: "6B4A1B" },
      { token: "string", foreground: "8F261E" },
      { token: "string.escape", foreground: "8F261E" },
      { token: "string.interpolation", foreground: "1E436E" },
      { token: "number", foreground: "855110" },
      { token: "variable", foreground: "2B2014" },
      { token: "variable.local", foreground: "7A4B0E" },
      { token: "variable.global", foreground: "1E436E" },
      { token: "variable.readonly", foreground: "1E436E" },
      { token: "parameter", foreground: "7A4B0E" },
      { token: "property", foreground: "6B4A1B" },
      { token: "enumMember", foreground: "2B5E5E" },
      { token: "event", foreground: "6B4A1B" },
      { token: "namespace", foreground: "2B5E5E" },
      { token: "method", foreground: "6B4A1B" },
      { token: "class", foreground: "2B5E5E" },
      { token: "struct", foreground: "2B5E5E" },
      { token: "register", foreground: "6E2E5A" },
      { token: "constant", foreground: "2B5E5E" },
      { token: "comment", foreground: "456B41", fontStyle: "italic" },
      { token: "identifier", foreground: "2B2014" },
      { token: "operator", foreground: "4A3B28" },
      { token: "delimiter", foreground: "4A3B28" },
    ],
    colors: {
      "editor.background": "#F8F3E6",
      "editor.foreground": "#2B2014",
      "editor.lineHighlightBackground": "#EFE6D2",
      "editor.selectionBackground": "#D9C39A",
      "editorCursor.foreground": "#7A261D",
      "editorLineNumber.foreground": "#8C7A60",
      "editorLineNumber.activeForeground": "#342719",
      "editorIndentGuide.background1": "#DDD1B8",
      "editorIndentGuide.activeBackground1": "#B8A582",
      "editorWhitespace.foreground": "#CFC1A3",
      "editorWidget.background": "#EFE7D5",
      "editorWidget.border": "#8F7C5E",
      "editorHoverWidget.background": "#EFE7D5",
      "editorHoverWidget.border": "#8F7C5E",
      "editorHoverWidget.foreground": "#2B2014",
      "editorSuggestWidget.background": "#F4ECD9",
      "editorSuggestWidget.border": "#8F7C5E",
      "editorSuggestWidget.selectedBackground": "#D9C39A",
    },
  });
}

// Wire the LSP session callbacks once when this module is evaluated, so a
// session started by an early `setUwIntelligenceWorkspace` call still reaches
// diagnostics / ready / stopped handlers.
setUwLspCallbacks({
  onDiagnostics: handleLspDiagnostics,
  onReady: handleLspReady,
  onStopped: handleLspStopped,
});

/** Idempotent Monaco setup: worker, `uw` language and themes. Safe to call
 *  from every editor mount (including React StrictMode double mounts). */
export function ensureMonaco(): void {
  if (ensured) return;

  (self as unknown as { MonacoEnvironment: unknown }).MonacoEnvironment = {
    getWorker: () => new editorWorker(),
  };

  try {
    registerUwLanguage();
  } catch (e) {
    // Editor must still open (plain text) if Monarch registration ever fails.
    console.error("uw dili kaydedilemedi, düz metin modunda devam:", e);
  }
  try {
    defineThemes();
  } catch (e) {
    // A theme failure must not take the whole editor down with it (the
    // caller falls back to a Monaco built-in theme name), and `ensured`
    // must stay false so a later mount can retry instead of being stuck
    // with no themes registered for the app's lifetime.
    console.error("Monaco temaları tanımlanamadı, varsayılan temayla devam:", e);
    return;
  }
  ensured = true;
}
