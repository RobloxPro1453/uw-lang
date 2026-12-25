// Workspace symbol quick-pick for UW Studio (Ctrl+T).
//
// Backed by the `uw lsp` `workspace/symbol` request. The overlay is mounted
// directly on `document.body` so it works from any EditorPanel without
// touching the shell palette (which lives outside this module's write scope).
// Lists never show more than 16 rows: 15 symbols plus a "Devamı" entry when
// more matches exist.

import {
  fileUriToPath,
  getUwLspStatus,
  isUwLspReady,
  lspRequestStrict,
  subscribeUwLspStatus,
  type CancellationLike,
  type LspRange,
} from "./lspClient";

export interface WorkspaceSymbolInfo {
  name: string;
  kind?: number;
  containerName?: string;
  location?: { uri?: string; range?: LspRange };
}

export type SymbolRow =
  | { type: "symbol"; symbol: WorkspaceSymbolInfo; symbolIndex: number }
  | { type: "more"; remaining: number };

export const SYMBOL_PAGE_SIZE = 15;

/** Builds one page of the symbol list: up to 15 symbols and, when more
 *  matches exist, a 16th "Devamı" row that jumps to the next page. */
export function paginateSymbols(
  symbols: readonly WorkspaceSymbolInfo[],
  requestedPage: number,
): { rows: SymbolRow[]; page: number; pageCount: number; total: number } {
  const total = symbols.length;
  const pageCount = Math.max(1, Math.ceil(total / SYMBOL_PAGE_SIZE));
  const page = Math.min(Math.max(0, Math.floor(requestedPage)), pageCount - 1);
  const start = page * SYMBOL_PAGE_SIZE;
  const end = Math.min(start + SYMBOL_PAGE_SIZE, total);
  const rows: SymbolRow[] = [];
  for (let index = start; index < end; index++) {
    rows.push({ type: "symbol", symbol: symbols[index]!, symbolIndex: index });
  }
  if (end < total) {
    rows.push({ type: "more", remaining: total - end });
  }
  return { rows, page, pageCount, total };
}

/** Turkish short labels for the LSP SymbolKind numbers `uw lsp` emits. */
export function symbolKindLabel(kind: number | undefined): string {
  switch (kind) {
    case 2:
      return "modül";
    case 5:
      return "sınıf";
    case 6:
      return "metot";
    case 7:
      return "özellik";
    case 8:
      return "alan";
    case 12:
      return "fn";
    case 13:
      return "değişken";
    case 14:
      return "sabit";
    case 23:
      return "kayıt";
    case 24:
      return "olay";
    case 25:
      return "işlem";
    default:
      return "simge";
  }
}

export type SymbolOpenHandler = (path: string, line: number, column: number) => void;

const openHandlers: SymbolOpenHandler[] = [];
let openHandler: SymbolOpenHandler | null = null;

/** Registers the function that opens a symbol's file in the editor. Multiple
 *  mounted EditorPanels may register; the newest live one wins and cleanup
 *  only removes the panel's own registration. */
export function registerWorkspaceSymbolOpenHandler(handler: SymbolOpenHandler): () => void {
  openHandlers.push(handler);
  openHandler = handler;
  return () => {
    const index = openHandlers.indexOf(handler);
    if (index >= 0) openHandlers.splice(index, 1);
    openHandler = openHandlers.length > 0 ? openHandlers[openHandlers.length - 1]! : null;
  };
}

interface CancelToken extends CancellationLike {
  listeners: Set<() => void>;
  cancel(): void;
}

function createCancelToken(): CancelToken {
  const listeners = new Set<() => void>();
  const token: CancelToken = {
    isCancellationRequested: false,
    listeners,
    onCancellationRequested(listener: () => void) {
      listeners.add(listener);
      return { dispose: () => listeners.delete(listener) };
    },
    cancel() {
      if (token.isCancellationRequested) return;
      token.isCancellationRequested = true;
      for (const listener of [...listeners]) listener();
      listeners.clear();
    },
  };
  return token;
}

interface PaletteState {
  seq: number;
  query: string;
  symbols: WorkspaceSymbolInfo[];
  page: number;
  selected: number;
  loading: boolean;
  error: string | null;
  searchedOnce: boolean;
  timer: number | null;
  token: CancelToken | null;
}

const SEARCH_DEBOUNCE_MS = 140;
const OVERLAY_CLASS = "uw-palette-overlay uw-symbol-overlay";
const INPUT_ID = "uw-symbol-palette-input";
const LIST_ID = "uw-symbol-list";

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  style: Record<string, string> = {},
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(style)) {
    if (key.startsWith("--")) node.style.setProperty(key, value);
    else (node.style as unknown as Record<string, string>)[key] = value;
  }
  if (text !== undefined) node.textContent = text;
  return node;
}

const ellipsisStyle: Record<string, string> = {
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
  minWidth: "0",
};

const footerStyle: Record<string, string> = {
  display: "flex",
  alignItems: "center",
  justifyContent: "space-between",
  gap: "10px",
  padding: "5px 12px",
  borderTop: "1px solid var(--border)",
  background: "var(--toolbar-bg)",
  fontSize: "10.5px",
  color: "var(--muted)",
};

let overlay: HTMLDivElement | null = null;
let listEl: HTMLDivElement | null = null;
let footerLeft: HTMLSpanElement | null = null;
let footerRight: HTMLSpanElement | null = null;
let inputEl: HTMLInputElement | null = null;
let state: PaletteState | null = null;
let previousFocus: HTMLElement | null = null;
let statusUnsubscribe: (() => void) | null = null;

function symbolId(index: number): string {
  return `uw-symbol-opt-${index}`;
}

function currentRows(): SymbolRow[] {
  if (!state) return [];
  return paginateSymbols(state.symbols, state.page).rows;
}

function renderList(): void {
  if (!state || !listEl || !footerLeft || !footerRight || !inputEl) return;
  const list = listEl;
  list.replaceChildren();
  const { rows, page, pageCount, total } = paginateSymbols(state.symbols, state.page);
  state.page = page;

  if (state.loading) {
    inputEl.setAttribute("aria-busy", "true");
    const status = el(
      "div",
      { padding: "18px 12px", color: "var(--muted)", textAlign: "center", fontSize: "12.5px" },
      "Simgeler yükleniyor…",
    );
    status.setAttribute("role", "status");
    list.appendChild(status);
    footerLeft.textContent = "Çalışma alanı taranıyor…";
    footerRight.textContent = "Esc kapat";
    inputEl.removeAttribute("aria-activedescendant");
    return;
  }
  inputEl.removeAttribute("aria-busy");

  if (state.error) {
    const message = el(
      "div",
      { padding: "18px 12px", color: "var(--warning)", textAlign: "center", fontSize: "12.5px" },
      state.error,
    );
    message.setAttribute("role", "alert");
    list.appendChild(message);
    footerLeft.textContent = "Simge araması yapılamadı";
    footerRight.textContent = "Yazınca yeniden denenir · Esc kapat";
    inputEl.removeAttribute("aria-activedescendant");
    return;
  }

  if (rows.length === 0) {
    const query = state.query.trim();
    const message = el(
      "div",
      { padding: "18px 12px", color: "var(--muted)", textAlign: "center", fontSize: "12.5px" },
      !state.searchedOnce
        ? "Simgeler yükleniyor…"
        : query
          ? `“${query}” ile eşleşen simge yok.`
          : "Projede simge bulunamadı.",
    );
    if (state.searchedOnce) message.setAttribute("role", "status");
    list.appendChild(message);
    footerLeft.textContent = state.searchedOnce ? (query ? "Eşleşme yok" : "Projede tanım bulunamadı") : "Çalışma alanı taranıyor…";
    footerRight.textContent = "Esc kapat";
    inputEl.removeAttribute("aria-activedescendant");
    return;
  }

  if (state.selected < 0) state.selected = 0;
  if (state.selected >= rows.length) state.selected = rows.length - 1;

  rows.forEach((row, index) => {
    const selected = index === state!.selected;
    const item = el("div", {
      display: "flex",
      alignItems: "center",
      justifyContent: "space-between",
      gap: "12px",
      padding: "6px 12px",
      borderRadius: "0",
      fontSize: "12.5px",
      color: selected ? "var(--text-strong)" : "var(--text)",
      background: selected ? "var(--surface-hover)" : "transparent",
      boxShadow: selected ? "inset 2px 0 0 var(--text-strong)" : "none",
      cursor: "pointer",
      userSelect: "none",
    });
    item.id = symbolId(index);
    item.setAttribute("role", "option");
    item.setAttribute("aria-selected", selected ? "true" : "false");
    item.dataset.index = String(index);

    if (row.type === "more") {
      const label = el(
        "span",
        { ...ellipsisStyle, color: "var(--text-strong)", fontWeight: "600" },
        `Devamı (${row.remaining} simge)`,
      );
      const hint = el("span", { ...ellipsisStyle, flexShrink: "0", color: "var(--muted)", fontSize: "11.5px" }, "Sonraki sayfa →");
      item.append(label, hint);
    } else {
      const symbol = row.symbol;
      const line = (symbol.location?.range?.start.line ?? 0) + 1;
      const left = el("span", {
        display: "flex",
        alignItems: "baseline",
        gap: "8px",
        minWidth: "0",
        overflow: "hidden",
      });
      left.appendChild(
        el("span", { ...ellipsisStyle, color: "var(--text-strong)", fontWeight: "600" }, symbol.name || "(adsız)"),
      );
      left.appendChild(
        el("span", { flexShrink: "0", color: "var(--accent)", fontSize: "10.5px" }, symbolKindLabel(symbol.kind)),
      );
      const container = (symbol.containerName ?? "").replace(/\\/g, "/");
      const right = el(
        "span",
        { ...ellipsisStyle, flexShrink: "0", maxWidth: "52%", color: "var(--muted)", fontSize: "11.5px" },
        container ? `${container}:${line}` : `satır ${line}`,
      );
      item.append(left, right);
    }

    item.addEventListener("mouseenter", () => {
      if (!state || state.selected === index) return;
      state.selected = index;
      renderList();
    });
    item.addEventListener("mousedown", (event) => {
      event.preventDefault();
      activateRow(index);
    });
    list.appendChild(item);
  });

  inputEl.setAttribute("aria-activedescendant", symbolId(state.selected));

  const pageInfo = pageCount > 1 ? ` · sayfa ${page + 1}/${pageCount}` : "";
  const capNote = total >= 500 ? " · ilk 500 simge (sınır)" : "";
  footerLeft.textContent = `${total} simge${pageInfo}${capNote}`;
  footerRight.textContent =
    pageCount > 1
      ? "↑↓ gez · Enter aç · PgUp/PgDn sayfa · Esc kapat"
      : "↑↓ gez · Enter aç · Esc kapat";
}

function render(): void {
  renderList();
}

async function runSearch(): Promise<void> {
  if (!state) return;
  if (state.token) {
    state.token.cancel();
    state.token = null;
  }
  const seq = ++state.seq;
  if (!isUwLspReady()) {
    const status = getUwLspStatus();
    state.loading = false;
    state.symbols = [];
    state.searchedOnce = true;
    state.error =
      status.kind === "starting"
        ? "UW dili sunucusu başlıyor… Hazır olunca arama yeniden yapılır."
        : "UW dili sunucusu hazır değil. UW'nin kurulu olduğundan ve dil sunucusunun başlatılabildiğinden emin olun.";
    render();
    return;
  }
  state.loading = true;
  state.error = null;
  render();
  const token = createCancelToken();
  state.token = token;
  const query = state.query.trim();
  try {
    const result = await lspRequestStrict<WorkspaceSymbolInfo[] | null>(
      "workspace/symbol",
      { query },
      token,
    );
    if (!state || seq !== state.seq || token.isCancellationRequested) return;
    if (result === null) {
      state.loading = false;
      state.symbols = [];
      state.searchedOnce = true;
      state.error = isUwLspReady()
        ? "Simge araması yanıtlanamadı."
        : "UW dili sunucusu yanıt vermeden kapandı.";
      render();
      return;
    }
    state.symbols = Array.isArray(result) ? result : [];
    state.loading = false;
    state.error = null;
    state.searchedOnce = true;
    state.page = 0;
    state.selected = 0;
    render();
  } catch (err) {
    if (!state || seq !== state.seq || token.isCancellationRequested) return;
    state.loading = false;
    state.symbols = [];
    state.error = `Simgeler alınamadı: ${err instanceof Error ? err.message : String(err)}`;
    render();
  } finally {
    if (state?.token === token) state.token = null;
  }
}

function scheduleSearch(immediate = false): void {
  if (!state) return;
  if (state.timer !== null) window.clearTimeout(state.timer);
  if (state.token) {
    state.token.cancel();
    state.token = null;
  }
  state.seq += 1; // invalidate any in-flight response
  if (immediate) {
    void runSearch();
    return;
  }
  state.loading = true;
  render();
  state.timer = window.setTimeout(() => {
    if (state) state.timer = null;
    void runSearch();
  }, SEARCH_DEBOUNCE_MS);
}

function moveSelection(delta: number): void {
  if (!state) return;
  const rows = currentRows();
  if (rows.length === 0) return;
  const next = (state.selected + delta + rows.length) % rows.length;
  if (next === state.selected) return;
  state.selected = next;
  renderList();
  const active = listEl?.querySelector<HTMLElement>(`#${symbolId(next)}`);
  active?.scrollIntoView({ block: "nearest" });
}

function changePage(delta: number): void {
  if (!state) return;
  const { page, pageCount } = paginateSymbols(state.symbols, state.page);
  const next = Math.min(Math.max(0, page + delta), pageCount - 1);
  if (next === page) return;
  state.page = next;
  state.selected = 0;
  renderList();
}

function activateRow(index: number): void {
  if (!state) return;
  const rows = currentRows();
  const row = rows[index];
  if (!row) return;
  if (row.type === "more") {
    changePage(1);
    return;
  }
  const uri = row.symbol.location?.uri;
  const path = uri ? fileUriToPath(uri) : null;
  if (!path) {
    state.error = "Seçilen simgenin dosya adresi çözümlenemedi.";
    render();
    return;
  }
  const line = Math.max(0, row.symbol.location?.range?.start.line ?? 0) + 1;
  const column = Math.max(0, row.symbol.location?.range?.start.character ?? 0) + 1;
  const handler = openHandler;
  closeWorkspaceSymbolPalette();
  if (handler) handler(path, line, column);
}

function closeWorkspaceSymbolPalette(): void {
  if (!overlay) return;
  if (state?.timer !== null && state?.timer !== undefined) window.clearTimeout(state.timer);
  if (state?.token) state.token.cancel();
  if (statusUnsubscribe) {
    statusUnsubscribe();
    statusUnsubscribe = null;
  }
  state = null;
  overlay.remove();
  overlay = null;
  listEl = null;
  footerLeft = null;
  footerRight = null;
  inputEl = null;
  const prev = previousFocus;
  previousFocus = null;
  if (prev && prev.isConnected) {
    try {
      prev.focus();
    } catch {
      /* best effort */
    }
  }
}

function handleOverlayKey(event: KeyboardEvent): void {
  if (!state) return;
  if (event.isComposing) return;
  switch (event.key) {
    case "Escape":
      event.preventDefault();
      event.stopPropagation();
      closeWorkspaceSymbolPalette();
      return;
    case "ArrowDown":
      event.preventDefault();
      moveSelection(1);
      return;
    case "ArrowUp":
      event.preventDefault();
      moveSelection(-1);
      return;
    case "PageDown":
      event.preventDefault();
      changePage(1);
      return;
    case "PageUp":
      event.preventDefault();
      changePage(-1);
      return;
    case "Enter":
      event.preventDefault();
      activateRow(state.selected);
      return;
    default:
      return;
  }
}

/** Opens (or focuses) the workspace symbol palette. */
export function openWorkspaceSymbolPalette(): void {
  if (typeof document === "undefined") return;
  if (overlay) {
    inputEl?.focus();
    inputEl?.select();
    return;
  }
  // Never stack on top of the shell command palette or a modal dialog.
  if (document.querySelector(".uw-palette-overlay, .uw-dialog-overlay")) return;

  previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  state = {
    seq: 0,
    query: "",
    symbols: [],
    page: 0,
    selected: 0,
    loading: true,
    error: null,
    searchedOnce: false,
    timer: null,
    token: null,
  };

  overlay = el("div", {});
  overlay.className = OVERLAY_CLASS;
  overlay.addEventListener("mousedown", (event) => {
    if (event.target === overlay) closeWorkspaceSymbolPalette();
  });

  const box = el("div", {});
  box.className = "uw-palette-box";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-modal", "true");
  box.setAttribute("aria-label", "Çalışma alanı simgeleri");
  box.addEventListener("mousedown", (event) => event.stopPropagation());

  const card = el("div", {
    background: "var(--surface-elevated)",
    border: "1px solid var(--border-strong)",
    borderRadius: "var(--radius-panel)",
    boxShadow: "var(--shadow-dialog)",
    overflow: "hidden",
  });

  const header = el("div", {
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    padding: "5px 12px",
    background: "var(--toolbar-bg)",
    borderBottom: "1px solid var(--border)",
    fontSize: "11px",
    fontWeight: "600",
    color: "var(--muted)",
  });
  header.appendChild(el("span", {}, "Çalışma Alanı Simgeleri"));
  header.appendChild(el("span", { fontWeight: "400", fontSize: "10.5px" }, "Ctrl+T · Esc"));

  inputEl = el("input", {
    background: "var(--input-bg)",
    border: "none",
    borderBottom: "1px solid var(--border)",
    outline: "none",
    padding: "9px 12px",
    width: "100%",
    boxSizing: "border-box",
    fontSize: "13px",
    color: "var(--text-strong)",
  });
  inputEl.id = INPUT_ID;
  inputEl.type = "text";
  inputEl.spellcheck = false;
  inputEl.autocomplete = "off";
  inputEl.placeholder = "Proje genelinde simge ara: fn, event, kayıt, değişken…";
  inputEl.setAttribute("role", "combobox");
  inputEl.setAttribute("aria-label", "Çalışma alanı simge arama");
  inputEl.setAttribute("aria-expanded", "true");
  inputEl.setAttribute("aria-controls", LIST_ID);
  inputEl.setAttribute("aria-autocomplete", "list");
  inputEl.addEventListener("input", () => {
    if (!state || !inputEl) return;
    state.query = inputEl.value;
    state.page = 0;
    state.selected = 0;
    state.symbols = [];
    state.error = null;
    state.searchedOnce = false;
    scheduleSearch(false);
  });

  listEl = el("div", {
    padding: "4px 0",
    maxHeight: "min(500px, 70vh)",
    overflowY: "auto",
  });
  listEl.id = LIST_ID;
  listEl.setAttribute("role", "listbox");
  listEl.setAttribute("aria-label", "Çalışma alanı simgeleri");

  const footer = el("div", footerStyle);
  footerLeft = el("span", { ...ellipsisStyle, flex: "1" });
  footerRight = el("span", { flexShrink: "0" });
  footer.append(footerLeft, footerRight);

  card.append(header, inputEl, listEl, footer);
  box.appendChild(card);
  overlay.appendChild(box);
  overlay.addEventListener("keydown", handleOverlayKey);
  document.body.appendChild(overlay);

  // If the server was still starting when Ctrl+T was pressed, rerun the
  // search as soon as it becomes ready; surface a disconnect immediately.
  statusUnsubscribe = subscribeUwLspStatus(() => {
    if (!state || !inputEl) return;
    const status = getUwLspStatus();
    if (status.kind === "ready") {
      if (!state.searchedOnce || state.error) scheduleSearch(true);
    } else if (status.kind === "unavailable" || status.kind === "disconnected") {
      if (state.token) {
        state.token.cancel();
        state.token = null;
      }
      state.seq += 1;
      state.loading = false;
      state.symbols = [];
      state.searchedOnce = true;
      state.error =
        "UW dili sunucusu hazır değil. UW'nin kurulu olduğundan ve dil sunucusunun başlatılabildiğinden emin olun.";
      render();
    }
  });

  inputEl.focus();
  render();
  scheduleSearch(true);
}

let shortcutInstalled = false;

/** Installs the global Ctrl+T (Cmd+T) shortcut once. It skips while another
 *  shell overlay or dialog is open and never steals chords with Alt/Shift. */
export function installWorkspaceSymbolShortcut(): void {
  if (shortcutInstalled || typeof window === "undefined") return;
  shortcutInstalled = true;
  window.addEventListener(
    "keydown",
    (event) => {
      if (event.repeat || event.isComposing) return;
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      if (event.code !== "KeyT" && event.key.toLowerCase() !== "t") return;
      if (document.querySelector(".uw-palette-overlay:not(.uw-symbol-overlay), .uw-dialog-overlay")) {
        return;
      }
      if (!openHandler && !overlay) return;
      if (overlay) {
        event.preventDefault();
        event.stopPropagation();
        inputEl?.focus();
        inputEl?.select();
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      openWorkspaceSymbolPalette();
    },
    true,
  );
}
