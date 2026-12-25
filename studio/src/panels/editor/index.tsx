// Editor panel (dockview) + reusable read-only CodeView.
//
// EditorPanel owns a Monaco instance per dockview panel; CodeView is the
// controlled, toolbar-less variant used by read-only previews (Decompile).
// Diagnostics from the store become Monaco markers for the open file.

import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import * as monaco from "monaco-editor/esm/vs/editor/editor.api";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Eye, FileCode, WrapText } from "lucide-react";
import { ask } from "@tauri-apps/plugin-dialog";
import { api, inTauri, severityOf } from "../../api";
import { detectScreenNames } from "../../lib/pascalDetect";
import { UW_FILE_SAVED_EVENT } from "../preview";
import { useStudio } from "../../store";
import {
  createUwModel,
  ensureMonaco,
  invalidateUwSymbols,
  notifyUwDocumentSaved,
  resolveUwDefinition,
  setUwIntelligenceWorkspace,
  trackUwVirtualModel,
  untrackUwModel,
  UW_LANG,
} from "../../monacoSetup";
import {
  retryUwLsp,
  subscribeUwLspNotice,
  useUwLspStatus,
  type UwLspStatus,
} from "./lspClient";
import {
  installWorkspaceSymbolShortcut,
  openWorkspaceSymbolPalette,
  registerWorkspaceSymbolOpenHandler,
} from "./symbolPalette";

/** Unique synthetic `.uw` path for each read-only CodeView model. The file is
 *  never written to disk; `uw lsp` only receives the buffer through didOpen so
 *  hover works on Decompile blocks/records. It lives directly under the
 *  workspace root (not inside the generated `uw/` project) so the server does
 *  not schedule full workspace checks for every content change. */
let codeViewModelSeq = 0;

function nextCodeViewPath(root: string): string {
  codeViewModelSeq += 1;
  return `${root.replace(/[\\/]+$/, "")}/.uw-studio-view-${codeViewModelSeq}.uw`;
}

/** Only `.uw` sources get the UW dialect; every other file (txt/md/csv/…)
 *  is plain text — the UW Monarch keywords must not paint plain prose
 *  (a README's "You" came out highlighted). */
function languageForPath(path: string | null | undefined): string {
  if (!path) return UW_LANG;
  return path.toLowerCase().endsWith(".uw") ? UW_LANG : "plaintext";
}

export interface EditorPanelParams {
  path?: string;
  content?: string;
  readOnly?: boolean;
  line?: number;
}

type StandaloneEditor = ReturnType<typeof monaco.editor.create>;
type TextModel = ReturnType<typeof monaco.editor.createModel>;

const FONT_FAMILY = "'Cascadia Code', Consolas, monospace";

// Editor view options (word-wrap + font size), persisted per the studio-wide
// localStorage pattern (see panels/play "uw-play-exe"): a guarded try/catch
// load/store pair that silently falls back to defaults when storage is
// unavailable (privacy mode / WebView restrictions).
const EDITOR_VIEW_KEY = "uw-editor-view";
const DEFAULT_FONT_SIZE = 13;
const MIN_FONT_SIZE = 9;
const MAX_FONT_SIZE = 24;

interface EditorViewOptions {
  wordWrap: boolean;
  fontSize: number;
}

function clampFontSize(n: number): number {
  if (!Number.isFinite(n)) return DEFAULT_FONT_SIZE;
  return Math.min(MAX_FONT_SIZE, Math.max(MIN_FONT_SIZE, Math.round(n)));
}

function loadEditorViewOptions(): EditorViewOptions {
  const fallback: EditorViewOptions = { wordWrap: false, fontSize: DEFAULT_FONT_SIZE };
  try {
    const raw = window.localStorage?.getItem(EDITOR_VIEW_KEY) ?? null;
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== "object") return fallback;
    const obj = parsed as Record<string, unknown>;
    return {
      wordWrap: obj.wordWrap === true,
      fontSize: clampFontSize(
        typeof obj.fontSize === "number" ? obj.fontSize : DEFAULT_FONT_SIZE,
      ),
    };
  } catch {
    return fallback;
  }
}

function storeEditorViewOptions(opts: EditorViewOptions): void {
  try {
    window.localStorage?.setItem(EDITOR_VIEW_KEY, JSON.stringify(opts));
  } catch {
    /* storage unavailable — options just won't survive a restart */
  }
}

function monacoThemeFor(t: string | undefined): string {
  if (t === "warband") return "uw-warband";
  if (t === "light") return "uw-light";
  return "uw-dark";
}

function documentThemeName(): string {
  return typeof document !== "undefined"
    ? monacoThemeFor(document.documentElement.dataset.theme)
    : "uw-dark";
}

function normalizePath(p: string): string {
  return p.replace(/\\/g, "/");
}

function splitPath(p: string): { name: string; dir: string } {
  const normalized = normalizePath(p);
  const idx = normalized.lastIndexOf("/");
  if (idx < 0) return { name: normalized, dir: "" };
  return {
    name: normalized.slice(idx + 1),
    dir: normalized.slice(0, idx + 1),
  };
}

// ---------------------------------------------------------------------------
// Shared button styling (inline styles can't do :hover, so swap on mouse events)
// ---------------------------------------------------------------------------

const secondaryBtnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 5,
  height: 24,
  padding: "0 9px",
  borderRadius: 2,
  border: "1px solid var(--border-strong)",
  background: "var(--btn-secondary)",
  boxShadow: "var(--btn-bevel)",
  color: "var(--text)",
  fontSize: "var(--fs-md)",
  fontWeight: 500,
  whiteSpace: "nowrap",
  flexShrink: 0,
};

function secondaryHover(e: MouseEvent<HTMLButtonElement>, disabled: boolean, on: boolean): void {
  if (disabled) return;
  e.currentTarget.style.background = on ? "var(--btn-secondary-hover)" : "var(--btn-secondary)";
}

const primaryBtnBase: CSSProperties = {
  ...secondaryBtnBase,
  background: "var(--accent)",
  color: "#fff",
};

function primaryHover(e: MouseEvent<HTMLButtonElement>, disabled: boolean, on: boolean): void {
  if (disabled) return;
  e.currentTarget.style.background = on ? "var(--accent-hover)" : "var(--accent)";
}

{}

// Language-server status banner: an explicit warning when `uw` cannot be
// started (missing/invalid path or an incompatible/old binary), when the
// server version differs from Studio, or when the server dies unexpectedly.
interface LspBannerInfo {
  message: string;
  tone: "warning" | "info";
  canRetry: boolean;
}

function lspBannerFor(status: UwLspStatus): LspBannerInfo | null {
  if (status.kind === "ready" && status.warning) {
    return {
      message: status.warning,
      tone: "warning",
      canRetry: true,
    };
  }
  if (status.kind === "unavailable") {
    if (status.reason === "browser") {
      return {
        message:
          "UW dili sunucusu yalnız masaüstü uygulamasında çalışır — tarayıcı önizlemesinde dil zekâsı kapalı.",
        tone: "info",
        canRetry: false,
      };
    }
    if (status.reason === "uw-not-found") {
      return {
        message:
          "UW dili sunucusu başlatılamadı: `uw` ikilisi bulunamadı. UW'yi Studio'nun yanına koyun, uw.path ayarını ya da UW_EXE ortam değişkenini tanımlayın (PATH son çare olarak denenir); tamamlama, hover, tanıma git, yeniden adlandırma ve simge arama şu an kapalı.",
        tone: "warning",
        canRetry: true,
      };
    }
    if (status.reason === "uw-path-invalid") {
      return {
        message: `UW dili sunucusu başlatılamadı: uw.path ayarındaki ikili kullanılamıyor — ${status.detail || "yol geçersiz"}. uw.path ayarını geçerli bir uw.exe dosyasına yönlendirin ya da ayarı kaldırıp UW_EXE ortam değişkenini/Studio yanındaki ikiliyi kullanın; dil özellikleri şu an kapalı.`,
        tone: "warning",
        canRetry: true,
      };
    }
    if (status.reason === "incompatible") {
      return {
        message: `UW dili sunucusu uyumsuz: ${status.detail || "sunucu LSP el sıkışmasını tamamlayamadı"}. Studio ile uyumlu güncel bir uw ikilisi kullanın (uw update); UW'yi Studio'nun yanına koyun ya da uw.path ayarını/UW_EXE'yi güncel ikiliye yönlendirin. Dil özellikleri şu an kapalı.`,
        tone: "warning",
        canRetry: true,
      };
    }
    return {
      message: `UW dili sunucusu başlatılamadı: ${status.detail || "bilinmeyen hata"}`,
      tone: "warning",
      canRetry: true,
    };
  }
  if (status.kind === "disconnected") {
    return {
      message: `UW dili sunucusu beklenmedik biçimde kapandı${status.detail ? `: ${status.detail}` : ""}.`,
      tone: "warning",
      canRetry: true,
    };
  }
  return null;
}

// ---------------------------------------------------------------------------
// CodeView — controlled Monaco preview (no toolbar, no minimap).
// ---------------------------------------------------------------------------

export function CodeView({
  content,
  language = "uw",
  readOnly = true,
  line,
}: {
  content: string;
  language?: string;
  readOnly?: boolean;
  line?: number;
}) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const editorRef = useRef<StandaloneEditor | null>(null);
  const modelRef = useRef<TextModel | null>(null);
  const lastLineRef = useRef<string | undefined>(undefined);
  const initialContentRef = useRef(content);
  const initialLanguageRef = useRef(language);
  const initialReadOnlyRef = useRef(readOnly);
  const store = useStudio();
  const workspace = store.workspace;
  const virtualPathRef = useRef<string | null>(
    workspace ? nextCodeViewPath(workspace) : null,
  );
  const virtualRootRef = useRef<string | null>(workspace);
  const modelWithUriRef = useRef(false);
  // Shared persisted view options ("uw-editor-view", same loader EditorPanel
  // uses): read once at mount so this preview honors the editor's word-wrap
  // and font size instead of hardcoding 13px/no-wrap.
  const [initialViewOpts] = useState<EditorViewOptions>(loadEditorViewOptions);
  const initialViewOptsRef = useRef(initialViewOpts);
  const lspStatus = useUwLspStatus();
  const codeBannerInfo = lspBannerFor(lspStatus);
  const codeBanner = codeBannerInfo && codeBannerInfo.tone === "warning" ? codeBannerInfo : null;

  // A decompile-only workspace may not have an EditorPanel mounted; start the
  // LSP session here too so CodeView hover reaches `uw lsp`.
  useEffect(() => {
    if (workspace) setUwIntelligenceWorkspace(workspace);
  }, [workspace]);

  // Create editor + model exactly once for this mount.
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    ensureMonaco();

    let model: TextModel;
    let editor: StandaloneEditor;
    try {
      let createdUri: monaco.Uri | null = null;
      const initialVirtualPath = virtualPathRef.current;
      if (initialVirtualPath) {
        try {
          const candidate = monaco.Uri.file(initialVirtualPath);
          if (!monaco.editor.getModel(candidate)) createdUri = candidate;
        } catch {
          createdUri = null;
        }
      }
      model = createdUri
        ? monaco.editor.createModel(initialContentRef.current, initialLanguageRef.current, createdUri)
        : monaco.editor.createModel(initialContentRef.current, initialLanguageRef.current);
      modelWithUriRef.current = createdUri !== null;
      if (createdUri && initialVirtualPath && initialLanguageRef.current === UW_LANG) {
        trackUwVirtualModel(model, initialVirtualPath);
      }
      editor = monaco.editor.create(host, {
      model,
      theme: documentThemeName(),
      readOnly: initialReadOnlyRef.current,
      domReadOnly: initialReadOnlyRef.current,
      fontFamily: FONT_FAMILY,
      fontSize: initialViewOptsRef.current.fontSize,
      wordWrap: initialViewOptsRef.current.wordWrap ? "on" : "off",
      lineHeight: 1.45,
      minimap: { enabled: false },
      padding: { top: 8 },
      scrollBeyondLastLine: false,
      automaticLayout: true,
      renderLineHighlight: initialReadOnlyRef.current ? "none" : "all",
      smoothScrolling: true,
      bracketPairColorization: { enabled: true },
      fixedOverflowWidgets: true,
      hover: { enabled: true, delay: 220, sticky: true, above: true },
      });
    } catch (e) {
      host.textContent = `Editör açılamadı: ${String(e)}`;
      host.style.color = "var(--muted)";
      host.style.fontSize = "12px";
      host.style.padding = "16px";
      return;
    }
    editorRef.current = editor;
    modelRef.current = model;

    const resize = () => editor.layout();
    window.addEventListener("resize", resize);
    return () => {
      window.removeEventListener("resize", resize);
      editorRef.current = null;
      modelRef.current = null;
      editor.dispose();
      model.dispose();
    };
    // Mount-once by design: later prop changes are applied by effects below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Workspace switch: move the virtual view URI under the new root so hover
  // keeps resolving the current project's Native docs.
  useEffect(() => {
    if (!workspace || workspace === virtualRootRef.current) return;
    virtualRootRef.current = workspace;
    if (!modelWithUriRef.current) return;
    const model = modelRef.current;
    if (!model) return;
    const nextPath = nextCodeViewPath(workspace);
    const prevPath = virtualPathRef.current;
    virtualPathRef.current = nextPath;
    if (model.getLanguageId() === UW_LANG) {
      if (prevPath) untrackUwModel(model);
      trackUwVirtualModel(model, nextPath);
    }
  }, [workspace]);

  // Controlled value: only touch the model when the prop really differs.
  useEffect(() => {
    const model = modelRef.current;
    if (!model) return;
    if (model.getValue() !== content) model.setValue(content);
  }, [content]);

  useEffect(() => {
    const model = modelRef.current;
    if (!model) return;
    if (model.getLanguageId() !== language) {
      monaco.editor.setModelLanguage(model, language);
    }
    if (language === UW_LANG) {
      if (virtualPathRef.current && modelWithUriRef.current) {
        trackUwVirtualModel(model, virtualPathRef.current);
      }
    } else if (modelWithUriRef.current) {
      untrackUwModel(model);
    }
  }, [language]);

  useEffect(() => {
    editorRef.current?.updateOptions({
      readOnly,
      domReadOnly: readOnly,
      renderLineHighlight: readOnly ? "none" : "all",
    });
  }, [readOnly]);

  // Follow shared view-option changes made in another window/tab (the
  // `storage` event does not fire for same-tab writes, so an EditorPanel
  // toggle in this tab applies here on next mount).
  useEffect(() => {
    const onStorage = (e: StorageEvent) => {
      if (e.key !== EDITOR_VIEW_KEY) return;
      const opts = loadEditorViewOptions();
      editorRef.current?.updateOptions({
        wordWrap: opts.wordWrap ? "on" : "off",
        fontSize: opts.fontSize,
      });
    };
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);

  // Follow the app theme (CodeView stays provider-independent).
  useEffect(() => {
    const apply = () => {
      editorRef.current?.updateOptions({ theme: documentThemeName() });
    };
    apply();
    const observer = new MutationObserver(apply);
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
    return () => observer.disconnect();
  }, []);

  // Reveal a requested line once per distinct (line, content) pair. The
  // latch is set inside the rAF so a cancelled frame (unmount / prop change
  // before layout) does not swallow the reveal, and layout() runs first so
  // a hidden-at-birth editor (0x0) can actually reveal.
  useEffect(() => {
    const editor = editorRef.current;
    if (!editor || line == null) return;
    const latch = `${line}:${content.length}:${content.slice(0, 80)}`;
    if (lastLineRef.current === latch) return;
    let raf = 0;
    raf = requestAnimationFrame(() => {
      if (lastLineRef.current === latch) return;
      lastLineRef.current = latch;
      editor.layout();
      editor.revealLineInCenter(line);
      editor.setPosition({ lineNumber: line, column: 1 });
      if (!readOnly) editor.focus();
    });
    return () => cancelAnimationFrame(raf);
  }, [line, readOnly, content]);

  return (
    <div
      style={{
        position: "absolute",
        inset: 0,
        minWidth: 0,
        minHeight: 0,
        display: "flex",
        flexDirection: "column",
      }}
    >
      {codeBanner ? (
        <div
          role="alert"
          style={{
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "6px 8px",
            background: "color-mix(in srgb, var(--warning) 12%, var(--surface))",
            borderBottom: "1px solid var(--border)",
            borderLeft: "3px solid var(--warning)",
            fontSize: "var(--fs-md)",
            color: "var(--text)",
            minWidth: 0,
          }}
        >
          <AlertTriangle size={13} color="var(--warning)" style={{ flexShrink: 0 }} />
          <span
            style={{ whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis", minWidth: 0 }}
            title={codeBanner.message}
          >
            {codeBanner.message}
          </span>
        </div>
      ) : null}
      <div style={{ position: "relative", flex: 1, minHeight: 0, minWidth: 0 }}>
        <div ref={hostRef} style={{ position: "absolute", inset: 0 }} />
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------
// EditorPanel — editable file editor with toolbar, dirty tracking and markers.
// ---------------------------------------------------------------------------

export default function EditorPanel(props: IDockviewPanelProps) {
  const params = (props.params ?? {}) as EditorPanelParams;
  const path = params.path;
  const contentParam = params.content;
  const readOnly = params.readOnly ?? false;
  const line = params.line;

  const store = useStudio();
  const {
    theme,
    diagnostics,
    workspace,
    openEditor,
    pushConsole,
    externalChangedPaths,
    registerFileBaseline,
    dismissExternalChange,
    reloadExternalFile,
    checkExternalChanges,
  } = store;
  const openEditorRef = useRef(openEditor);
  openEditorRef.current = openEditor;
  const workspaceRef = useRef(workspace);
  workspaceRef.current = workspace;

  useEffect(() => {
    setUwIntelligenceWorkspace(workspace);
  }, [workspace]);

  // Ctrl+T workspace symbol quick-pick: route a chosen symbol into the shell's
  // openEditor action. The shortcut is installed once even if several editor
  // panels mount.
  useEffect(() => {
    const unregister = registerWorkspaceSymbolOpenHandler((targetPath, targetLine) => {
      openEditorRef.current(targetPath, targetLine);
    });
    installWorkspaceSymbolShortcut();
    return unregister;
  }, []);

  const lspStatus = useUwLspStatus();
  const lspReady = lspStatus.kind === "ready";

  useEffect(
    () => subscribeUwLspNotice((notice) => pushConsole(notice.message)),
    [pushConsole],
  );

  const hostRef = useRef<HTMLDivElement | null>(null);
  const editorRef = useRef<StandaloneEditor | null>(null);
  const modelRef = useRef<TextModel | null>(null);
  const suppressDirtyRef = useRef(false);
  const lastLineRef = useRef<number | undefined>(undefined);
  const saveRef = useRef<(() => Promise<void>) | null>(null);
  const initialContentRef = useRef(contentParam ?? "");
  const initialReadOnlyRef = useRef(readOnly);
  const initialThemeRef = useRef(theme);
  const initialPathRef = useRef(path);
  // Persisted view options loaded once; the creation effect below reads the
  // initial snapshot, the view-options effect applies later changes live.
  const [viewOpts, setViewOpts] = useState<EditorViewOptions>(loadEditorViewOptions);
  const initialViewOptsRef = useRef(viewOpts);

  // Per-target models: switching params.path/contentParam must never pour a
  // new file over unsaved edits (that was silent data loss) or destroy the
  // undo history of the file being left. Each target gets its own Monaco
  // model (kept alive until unmount); returning to a dirty target restores
  // its edits instead of overwriting them with the disk content.
  const modelsRef = useRef(new Map<string, TextModel>());
  const dirtyByKeyRef = useRef(new Map<string, boolean>());
  const savedVersionByKeyRef = useRef(new Map<string, number>());
  const savedTextByKeyRef = useRef(new Map<string, string>());
  const currentKeyRef = useRef<string | null>(null);
  const dirtyRef = useRef(false);
  const [modelKey, setModelKey] = useState<string | null>(null);
  const [editorReady, setEditorReady] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [formatting, setFormatting] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [truncatedReadOnly, setTruncatedReadOnly] = useState(false);
  // External-change UI state: banner visibility is derived from the store
  // list; saveBlocked remembers that a save attempt was stopped by the
  // guard so the banner also offers the explicit overwrite choice.
  const [saveBlockedExternal, setSaveBlockedExternal] = useState(false);
  const [reloadingExternal, setReloadingExternal] = useState(false);
  // Mirror of the store list for the save guard: after awaiting
  // checkExternalChanges() the render-time value captured by handleSave is
  // stale, while this ref is updated on every render (and synchronously by
  // this panel's own dismiss/overwrite actions below).
  const externalChangedPathsRef = useRef(externalChangedPaths);
  externalChangedPathsRef.current = externalChangedPaths;
  // One-shot bypass set only by the explicit "Üzerine yaz" choice, consumed
  // at the very top of handleSave so an early return can never leak it into
  // a later ordinary save.
  const bypassExternalGuardRef = useRef(false);

  // Store-level dirty registry: this panel instance (stable owner id)
  // reports ALL its dirty targets (not just the visible one) so App's
  // window-close and tab-close guards can ask before anything is lost.
  // The setter is read through a ref so the mount-once effects below can
  // call the sync without re-subscribing.
  const dirtyOwnerId = useId();
  const setStoreDirtyPathsRef = useRef(store.setDirtyPaths);
  setStoreDirtyPathsRef.current = store.setDirtyPaths;
  // Same ref pattern for the mount-once cleanup: unregister must be callable
  // from the creation effect's teardown without re-subscribing it.
  const unregisterFileBaselinesRef = useRef(store.unregisterFileBaselines);
  unregisterFileBaselinesRef.current = store.unregisterFileBaselines;
  const syncDirtyToStore = useCallback(() => {
    const paths: string[] = [];
    for (const [k, v] of dirtyByKeyRef.current) {
      if (v) paths.push(k);
    }
    setStoreDirtyPathsRef.current(dirtyOwnerId, paths);
  }, [dirtyOwnerId]);

  const setDirtyBoth = useCallback(
    (v: boolean) => {
      dirtyRef.current = v;
      const key = currentKeyRef.current;
      if (key) dirtyByKeyRef.current.set(key, v);
      syncDirtyToStore();
      setDirty(v);
    },
    [syncDirtyToStore],
  );

  // "Kaldır": accept the last-seen disk content as the new baseline. The
  // editor content is untouched; a later save is then the user's explicit
  // choice, never a silent overwrite. The ref mirror is filtered
  // synchronously so a save in the same tick does not see the stale flag.
  const handleDismissExternal = useCallback(() => {
    if (!path) return;
    externalChangedPathsRef.current = externalChangedPathsRef.current.filter((p) => p !== path);
    dismissExternalChange(path);
    setSaveBlockedExternal(false);
  }, [path, dismissExternalChange]);

  // "Yeniden yükle": discard local edits only after an explicit confirm
  // (the dialog plugin's ask(), same pattern as App's tab/window guards —
  // window.confirm silently returns false in this shell), then pour the
  // fresh disk text into the model with dirty tracking suppressed. The
  // store's reloadExternalFile already refreshed every owner's baseline
  // and cleared the flag; a null result leaves the flag (and edits) alone.
  const handleReloadExternal = useCallback(async () => {
    if (!path || reloadingExternal || saving) return;
    const targetDirty = dirtyByKeyRef.current.get(path) ?? dirtyRef.current;
    if (targetDirty) {
      const name = splitPath(path).name;
      let ok = false;
      try {
        ok = await ask(
          `“${name}” dosyasında kaydedilmemiş değişiklikler var.\nDiskteki yeni içerik yüklenirse bu değişiklikler silinecek. Yine de yeniden yüklemek istiyor musun?`,
          { title: "UW Studio", kind: "warning" },
        );
      } catch (e) {
        pushConsole(`Yeniden yükleme onayı sorulamadı: ${String(e)}`);
        return;
      }
      if (!ok) return;
    }
    setReloadingExternal(true);
    try {
      // Ada göre model sürümünü yakala: beklerken yapılan düzenleme, disk
      // metni üstüne sessizce ezilmez (aşağıda sürüm uyuşmazsa iptal).
      const targetBefore = modelsRef.current.get(path) ?? modelRef.current;
      const versionBefore = targetBefore?.getVersionId();
      const text = await reloadExternalFile(path);
      if (text === null) return;
      const isActive = currentKeyRef.current === path;
      // Never pour binary bytes into the text editor (same guard as load).
      if (text.includes("\u0000")) {
        if (isActive) {
          setError("Bu dosya ikili (binary) görünüyor — metin editöründe açılamaz.");
        } else {
          pushConsole(`Yeniden yükleme atlandı (ikili içerik): ${path}`);
        }
        return;
      }
      // Large-file guard mirrors apply(): cap the preview, never register
      // or pour a truncated editable model over the full disk text.
      const MAX_CHARS = 2_000_000;
      const truncated = text.length > MAX_CHARS;
      const value = truncated ? text.slice(0, MAX_CHARS) : text;
      const target = modelsRef.current.get(path) ?? modelRef.current;
      if (!target) return;
      // Bekleme sırasında hedef düzenlendiyse disk metnini üstüne dökme:
      // kullanıcının taze düzenlemeleri onay ekranının kapsamı dışındadır.
      if (
        targetBefore &&
        versionBefore !== undefined &&
        target.getVersionId() !== versionBefore
      ) {
        const msg =
          "Yeniden yükleme iptal edildi: beklerken değişiklik yaptınız — düzenlemeleriniz korundu.";
        if (isActive) setNotice(msg);
        else pushConsole(msg);
        return;
      }
      suppressDirtyRef.current = true;
      try {
        target.setValue(value);
      } finally {
        suppressDirtyRef.current = false;
      }
      savedVersionByKeyRef.current.set(path, target.getAlternativeVersionId());
      savedTextByKeyRef.current.set(path, target.getValue());
      // Panel-geneli durumlar yalnız hedef hâlâ görünürdeyse güncellenir;
      // arka plandaki bir hedefin reload'u görünür dosyanın kilidini açamaz
      // (bayat tamamlama + kırpılmış salt-okur → üzerine yazma felaketi).
      if (isActive) {
        setTruncatedReadOnly(truncated);
        setNotice(
          truncated
            ? `Büyük dosya (${(text.length / 1_000_000).toFixed(1)} MB): yalnızca ilk 2 MB salt-okur gösteriliyor.`
            : null,
        );
        setError(null);
        setSaveBlockedExternal(false);
      }
      externalChangedPathsRef.current = externalChangedPathsRef.current.filter((p) => p !== path);
      if (currentKeyRef.current === path) {
        setDirtyBoth(false);
      } else {
        dirtyByKeyRef.current.set(path, false);
        syncDirtyToStore();
      }
    } finally {
      setReloadingExternal(false);
    }
  }, [path, reloadingExternal, saving, reloadExternalFile, setDirtyBoth, syncDirtyToStore, pushConsole]);

  const handleSave = useCallback(async () => {
    // Consume the one-shot overwrite bypass first, whatever happens next.
    const bypassExternalGuard = bypassExternalGuardRef.current;
    bypassExternalGuardRef.current = false;
    const model = modelRef.current;
    if (!model || !path || readOnly || saving || !dirty) return;
    // params.path değişti ama modeli henüz yüklenmediyse aktif model başka
    // hedefin modelidir: yanlış dosyaya yazma. Yüklenince tekrar deneyin.
    if (currentKeyRef.current !== null && currentKeyRef.current !== path) return;
    if (!inTauri) {
      pushConsole("Tarayıcı modunda dosya kaydedilemez — masaüstü uygulamasında açın.");
      return;
    }
    setSaving(true);
    try {
      // SAVE GUARD (data-loss fix): re-check the disk once before writing.
      // If the file changed externally since load/last save, stop and let
      // the user choose in the banner (reload / dismiss / overwrite). Never
      // write while flagged without that explicit choice. The ref mirror
      // is read after the await because the render-time list is stale.
      // Known limit: checkExternalChanges is a no-op while a poll round is
      // already in flight, so a change found only by that round can still
      // race a save started in the same instant.
      if (!bypassExternalGuard) {
        await checkExternalChanges();
        if (externalChangedPathsRef.current.includes(path)) {
          setSaveBlockedExternal(true);
          pushConsole(
            `Kaydetme durduruldu: “${splitPath(path).name}” dosyası dışarıdan değişti — önce dosyayı yeniden yükleyin, bildirimi kaldırın ya da üzerine yazmayı bilinçli seçin.`,
          );
          return;
        }
      }
      // Yakalanan modele bağlı kal: await sırasında panel başka hedefe
      // geçtiyse aktif model onundur; onun içeriği bu yola yazılamaz.
      const value = model.getValue();
      const submittedVersion = model.getAlternativeVersionId();
      await api.writeTextFile(path, value);
      // Always advance the saved baseline to what landed on disk, even if the
      // user edited the buffer again while the write was in flight.
      savedTextByKeyRef.current.set(path, value);
      if (model.getAlternativeVersionId() === submittedVersion) {
        savedVersionByKeyRef.current.set(path, submittedVersion);
      } else {
        savedVersionByKeyRef.current.delete(path);
      }
      registerFileBaseline(dirtyOwnerId, path, value);
      externalChangedPathsRef.current = externalChangedPathsRef.current.filter((p) => p !== path);
      setSaveBlockedExternal(false);
      // Recompute dirty against the freshly written disk content.
      const nowDirty = model.getValue() !== value;
      dirtyByKeyRef.current.set(path, nowDirty);
      syncDirtyToStore();
      if (modelRef.current === model) setDirtyBoth(nowDirty);
      if (path.toLowerCase().endsWith(".uw")) {
        notifyUwDocumentSaved(model);
        invalidateUwSymbols();
        window.dispatchEvent(new CustomEvent(UW_FILE_SAVED_EVENT, { detail: { path } }));
      }
      pushConsole(`Kaydedildi: ${path}`);
    } catch (e) {
      pushConsole(`Kaydetme başarısız: ${String(e)}`);
    } finally {
      setSaving(false);
    }
  }, [
    path,
    readOnly,
    saving,
    dirty,
    pushConsole,
    setDirtyBoth,
    checkExternalChanges,
    registerFileBaseline,
    dirtyOwnerId,
  ]);

  // "Üzerine yaz" (offered after a guard-stopped save): dismiss first, then
  // save through the normal path with the guard bypassed exactly once.
  const handleOverwriteExternal = useCallback(() => {
    if (!path) return;
    externalChangedPathsRef.current = externalChangedPathsRef.current.filter((p) => p !== path);
    dismissExternalChange(path);
    setSaveBlockedExternal(false);
    bypassExternalGuardRef.current = true;
    void handleSave();
  }, [path, dismissExternalChange, handleSave]);

  // Keep the (once-registered) Ctrl+S command pointing at the latest save.
  useEffect(() => {
    saveRef.current = handleSave;
  }, [handleSave]);

  const formatRef = useRef<(() => Promise<void>) | null>(null);
  const handleFormat = useCallback(async () => {
    const editor = editorRef.current;
    const model = modelRef.current;
    if (!inTauri || !editor || !model || !path || readOnly || formatting) return;
    if (!path.toLowerCase().endsWith(".uw")) return;
    setFormatting(true);
    try {
      const current = model.getValue();
      const formatted = await api.formatUwText(workspaceRef.current ?? null, path, current);
      if (formatted !== current && modelRef.current === model) {
        editor.executeEdits("uw-fmt", [
          {
            range: model.getFullModelRange(),
            text: formatted,
            forceMoveMarkers: true,
          },
        ]);
        pushConsole(`Biçimlendirildi: ${path}`);
      }
    } catch (e) {
      pushConsole(`✖ Biçimlendirme hatası: ${String(e)}`);
    } finally {
      setFormatting(false);
    }
  }, [path, readOnly, formatting, pushConsole]);

  useEffect(() => {
    formatRef.current = handleFormat;
  }, [handleFormat]);

  // Create the editor exactly once for this panel mount.
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    ensureMonaco();

    let editor: StandaloneEditor;
    try {
      // Explicit model creation guarantees Monaco will never auto-dispose the
      // initial model when switching targets via `editor.setModel(...)`.
      // File-backed `.uw` models get a real file:// URI so `uw lsp` can sync them.
      const initialModel = createUwModel(
        initialContentRef.current,
        languageForPath(path),
        initialPathRef.current,
      );
      editor = monaco.editor.create(host, {
      model: initialModel,
      theme: monacoThemeFor(initialThemeRef.current),
      readOnly: initialReadOnlyRef.current,
      domReadOnly: initialReadOnlyRef.current,
      fontFamily: FONT_FAMILY,
      fontSize: initialViewOptsRef.current.fontSize,
      wordWrap: initialViewOptsRef.current.wordWrap ? "on" : "off",
      lineHeight: 1.45,
      minimap: { enabled: true, scale: 1 },
      padding: { top: 8 },
      scrollBeyondLastLine: false,
      automaticLayout: true,
      renderLineHighlight: "all",
      smoothScrolling: true,
      bracketPairColorization: { enabled: true },
      fixedOverflowWidgets: true,
      hover: { enabled: true, delay: 220, sticky: true, above: true },
      quickSuggestions: { other: true, comments: false, strings: false },
      suggestOnTriggerCharacters: true,
      parameterHints: { enabled: true },
      folding: true,
      "semanticHighlighting.enabled": true,
      });
    } catch (e) {
      setError(`Editör açılamadı: ${String(e)}`);
      return;
    }
    editorRef.current = editor;
    modelRef.current = editor.getModel();
    // Register the editor-owned model under its target key so the load
    // effect can stash/restore it per file instead of recreating models.
    const initialKey =
      initialPathRef.current ??
      (contentParam !== undefined ? `inline:${contentParam}` : "untitled");
    if (modelRef.current) {
      modelsRef.current.set(initialKey, modelRef.current);
      savedVersionByKeyRef.current.set(initialKey, modelRef.current.getAlternativeVersionId());
      savedTextByKeyRef.current.set(initialKey, modelRef.current.getValue());
    }
    currentKeyRef.current = initialKey;

    // Re-layout when the panel becomes focused/sized (hidden-at-birth panels
    // measure 0x0 and can otherwise stay blank).
    let focusSub: { dispose(): void } | undefined;
    try {
      const panelApi = props.api as unknown as
        | { onDidFocusChange?: (cb: () => void) => { dispose(): void } }
        | undefined;
      focusSub = panelApi?.onDidFocusChange?.(() => editor.layout());
    } catch {
      /* best effort */
    }

    const contentSub = editor.onDidChangeModelContent(() => {
      if (suppressDirtyRef.current) return;
      const m = modelRef.current;
      const key = currentKeyRef.current;
      if (!m || !key) return;
      const savedVer = savedVersionByKeyRef.current.get(key);
      const savedTxt = savedTextByKeyRef.current.get(key);
      const isDirty =
        savedVer !== undefined && m.getAlternativeVersionId() === savedVer
          ? false
          : savedTxt !== undefined
            ? m.getValue() !== savedTxt
            : true;
      dirtyRef.current = isDirty;
      dirtyByKeyRef.current.set(key, isDirty);
      syncDirtyToStore();
      setDirty(isDirty);
    });
    // Window-close guard: warn before the window/browser closes with
    // unsaved edits in ANY target of this panel (not just the visible
    // one). This covers browser reload/navigation. The Tauri window X and
    // the tab X are guarded separately at the App/store level via the
    // dirty registry above (syncDirtyToStore) — this listener stays as the
    // browser-tab/reload safety net. Do not claim more than this does.
    const onBeforeUnload = (e: BeforeUnloadEvent) => {
      const anyDirty =
        dirtyRef.current || [...dirtyByKeyRef.current.values()].some(Boolean);
      if (!anyDirty) return;
      e.preventDefault();
      e.returnValue = "";
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    editor.addCommand(
      monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS,
      () => {
        void saveRef.current?.();
      },
    );
    const formatAction = editor.addAction({
      id: "uw.formatDocument",
      label: "Belgeyi Biçimlendir (UW)",
      keybindings: [monaco.KeyMod.Shift | monaco.KeyMod.Alt | monaco.KeyCode.KeyF],
      contextMenuGroupId: "1_modification",
      contextMenuOrder: 1.5,
      run: () => {
        void formatRef.current?.();
      },
    });

    const jumpToDefAt = async (pos: monaco.Position | null) => {
      const m = editor.getModel();
      if (!m || !pos) return;
      const target = await resolveUwDefinition(m, pos, workspaceRef.current);
      if (!target) return;
      const curPath = currentKeyRef.current?.replace(/\\/g, "/").toLowerCase();
      const targetNorm = target.file.replace(/\\/g, "/").toLowerCase();
      if (curPath && curPath === targetNorm) {
        editor.revealLineInCenter(target.line);
        editor.setPosition({ lineNumber: target.line, column: target.column });
        editor.focus();
      } else {
        openEditorRef.current(target.file, target.line);
      }
    };

    const gotoAction = editor.addAction({
      id: "uw.gotoDefinition",
      label: "Tanıma Git (UW)",
      keybindings: [monaco.KeyCode.F12],
      contextMenuGroupId: "navigation",
      contextMenuOrder: 1.5,
      run: (ed) => {
        void jumpToDefAt(ed.getPosition());
      },
    });

    const symbolAction = editor.addAction({
      id: "uw.workspaceSymbol",
      label: "Çalışma Alanında Simge Ara (UW)",
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyT],
      contextMenuGroupId: "navigation",
      contextMenuOrder: 1.6,
      run: () => {
        openWorkspaceSymbolPalette();
      },
    });

    const ctrlClickSub = editor.onMouseDown((ev) => {
      if ((ev.event.ctrlKey || ev.event.metaKey) && ev.target.position) {
        void jumpToDefAt(ev.target.position);
      }
    });

    setEditorReady(true);
    requestAnimationFrame(() => editor.layout());
    return () => {
      window.removeEventListener("beforeunload", onBeforeUnload);
      // Panel kapanıyor: kirli kayıt store'dan düşürülür (yoksa pencere
      // kapatma onayı hayalet dosyalar için sormaya devam ederdi).
      setStoreDirtyPathsRef.current(dirtyOwnerId, []);
      // Dış-değişiklik başlangıç izleri de düşürülür; izlenmeyen yolların
      // bayrakları store tarafında temizlenir.
      unregisterFileBaselinesRef.current(dirtyOwnerId);
      focusSub?.dispose();
      contentSub.dispose();
      gotoAction.dispose();
      symbolAction.dispose();
      formatAction.dispose();
      ctrlClickSub.dispose();
      const model = editor.getModel();
      editorRef.current = null;
      modelRef.current = null;
      currentKeyRef.current = null;
      editor.dispose();
      // Dispose every stashed per-target model exactly once (the editor's
      // own model may already be gone via editor.dispose(); Monaco tolerates
      // the repeat, and try/catch keeps cleanup total).
      const all = new Set<TextModel>(modelsRef.current.values());
      if (model) all.add(model);
      modelsRef.current.clear();
      dirtyByKeyRef.current.clear();
      savedVersionByKeyRef.current.clear();
      savedTextByKeyRef.current.clear();
      dirtyRef.current = false;
      for (const m of all) {
        try {
          m.dispose();
        } catch {
          /* already disposed */
        }
      }
    };
    // Mount-once by design; path/content/readOnly changes handled below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Load file content (or inline content) into the model.
  useEffect(() => {
    if (!editorReady) return;
    const model = modelRef.current;
    if (!model) return;
    let cancelled = false;

    const apply = (text: string) => {
      if (cancelled) return;
      // Binary guard: never pour raw bytes into the text editor.
      if (text.includes("\u0000")) {
        setError("Bu dosya ikili (binary) görünüyor — metin editöründe açılamaz.");
        setLoading(false);
        return;
      }
      // Large-file guard: Monaco tokenizes the whole text; cap the preview.
      const MAX_CHARS = 2_000_000;
      const truncated = text.length > MAX_CHARS;
      const value = truncated ? text.slice(0, MAX_CHARS) : text;
      const editor = editorRef.current;
      if (!editor) return;

      // Switch to this target's own model. A dirty target being left keeps
      // its edits (and undo history) in its model; a dirty target being
      // returned to is never overwritten with the fresh disk text.
      const key = path ?? (contentParam !== undefined ? `inline:${contentParam}` : "untitled");
      const prevKey = currentKeyRef.current;
      const prevModel = modelRef.current;
      if (prevKey && prevKey !== key) dirtyByKeyRef.current.set(prevKey, dirtyRef.current);

      let resultDirty: boolean;
      let next = modelsRef.current.get(key);
      if (!next) {
        next = createUwModel(value, languageForPath(path), path);
        modelsRef.current.set(key, next);
        savedVersionByKeyRef.current.set(key, next.getAlternativeVersionId());
        savedTextByKeyRef.current.set(key, next.getValue());
        resultDirty = false;
      } else if (next !== prevModel) {
        resultDirty = dirtyByKeyRef.current.get(key) ?? false;
        if (!resultDirty && next.getValue() !== value) {
          suppressDirtyRef.current = true;
          try {
            next.setValue(value);
          } finally {
            suppressDirtyRef.current = false;
          }
          savedVersionByKeyRef.current.set(key, next.getAlternativeVersionId());
          savedTextByKeyRef.current.set(key, next.getValue());
        }
      } else {
        // Same model (first load of this target, or the effect re-running
        // for the already-open target): only reload when clean.
        resultDirty = dirtyRef.current;
        if (!resultDirty && next.getValue() !== value) {
          suppressDirtyRef.current = true;
          try {
            next.setValue(value);
          } finally {
            suppressDirtyRef.current = false;
          }
          savedVersionByKeyRef.current.set(key, next.getAlternativeVersionId());
          savedTextByKeyRef.current.set(key, next.getValue());
        }
      }
      if (editor.getModel() !== next) editor.setModel(next);
      modelRef.current = next;
      currentKeyRef.current = key;
      dirtyByKeyRef.current.set(key, resultDirty);
      lastLineRef.current = undefined;
      setTruncatedReadOnly(truncated);
      setNotice(
        truncated
          ? `Büyük dosya (${(text.length / 1_000_000).toFixed(1)} MB): yalnızca ilk 2 MB salt-okur gösteriliyor.`
          : null,
      );
      setDirtyBoth(resultDirty);
      // Disk baseline for external-change detection: only successful loads
      // of a real file path register — never inline/untitled targets and
      // never truncated (read-only-capped) or binary-error ones, which
      // return above / take the truncated branch here.
      if (path && contentParam === undefined && !truncated) {
        registerFileBaseline(dirtyOwnerId, path, text);
      }
      setSaveBlockedExternal(false);
      setModelKey(key);
      setLoading(false);
      setError(null);
    };

    if (contentParam !== undefined) {
      apply(contentParam);
      return () => {
        cancelled = true;
      };
    }
    if (!path) {
      // Hedefsiz seçim de bir hedeftir: önceki dosyanın modeli aktif
      // kalırsa düzenlemeler yanlış dosyaya gider. Boş untitled modeline geç.
      apply("");
      return () => {
        cancelled = true;
      };
    }
    if (!inTauri) {
      setError("Dosya yalnızca masaüstü uygulamasında açılabilir — tarayıcı modunda içerik okunamaz.");
      setLoading(false);
      return;
    }

    setLoading(true);
    setError(null);
    api
      .readTextFile(path)
      .then(apply)
      .catch((e: unknown) => {
        if (cancelled) return;
        setError(`Dosya okunamadı: ${String(e)}`);
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [editorReady, path, contentParam, registerFileBaseline, dirtyOwnerId, setDirtyBoth]);

  // Theme.
  useEffect(() => {
    editorRef.current?.updateOptions({
      theme: monacoThemeFor(theme),
    });
  }, [theme, editorReady]);

  // View options: persist every change and apply it live to this panel's
  // editor instance (editorReady re-applies once the instance exists).
  useEffect(() => {
    storeEditorViewOptions(viewOpts);
    editorRef.current?.updateOptions({
      wordWrap: viewOpts.wordWrap ? "on" : "off",
      fontSize: viewOpts.fontSize,
    });
  }, [viewOpts, editorReady]);

  const toggleWordWrap = useCallback(() => {
    setViewOpts((o) => ({ ...o, wordWrap: !o.wordWrap }));
  }, []);

  // readOnly param changes (incl. the large-file truncation lock).
  const effectiveReadOnly = readOnly || truncatedReadOnly;
  useEffect(() => {
    editorRef.current?.updateOptions({
      readOnly: effectiveReadOnly,
      domReadOnly: effectiveReadOnly,
    });
  }, [effectiveReadOnly, editorReady]);

  // Diagnostics -> markers for this file. modelKey re-runs this after a
  // per-target model switch (path alone changes before the async load
  // swaps the model, which would otherwise leave markers on the old model).
  useEffect(() => {
    const model = modelRef.current;
    if (!editorReady || !model) return;
    // While the LSP session is ready, `uw lsp` publishes authoritative markers
    // under the "uw-lsp" owner; keep the store diagnostics only as the fallback
    // (no session / non-UW files) so the two sources never double-report.
    const isUwFile = !!path && path.toLowerCase().endsWith(".uw");
    if (!path || (isUwFile && lspReady)) {
      monaco.editor.setModelMarkers(model, "uw-check", []);
      return;
    }
    const wanted = normalizePath(path).toLowerCase();
    const mine = diagnostics.filter((d) => {
      const file = normalizePath(d.file).toLowerCase();
      return file === wanted || file.endsWith(wanted);
    });
    monaco.editor.setModelMarkers(
      model,
      "uw-check",
      mine.map((d) => {
        const startLine = Math.max(1, d.line || 1);
        const startColumn = Math.max(1, d.column || 1);
        const endLine = Math.max(startLine, d.endLine || startLine);
        const endColumn = Math.max(startColumn + 1, d.endColumn || startColumn + 1);
        return {
          severity: severityOf(d) === "error" ? 8 : severityOf(d) === "warning" ? 4 : 2,
          startLineNumber: startLine,
          startColumn,
          endLineNumber: endLine,
          endColumn,
          message: d.code ? `[${d.code}] ${d.message}` : d.message,
          source: "uw",
        };
      }),
    );
  }, [diagnostics, editorReady, path, modelKey, lspReady]);

  // Jump to requested line once per distinct value (after content loaded).
  // Latch inside the rAF (after layout) so a hidden-at-birth panel can
  // actually reveal, and a cancelled frame does not swallow the jump.
  // modelKey re-arms the jump after a per-target model switch.
  useEffect(() => {
    const editor = editorRef.current;
    if (!editorReady || !editor || line == null || loading) return;
    if (lastLineRef.current === line) return;
    let raf = 0;
    raf = requestAnimationFrame(() => {
      if (lastLineRef.current === line) return;
      lastLineRef.current = line;
      editor.layout();
      editor.revealLineInCenter(line);
      editor.setPosition({ lineNumber: line, column: 1 });
      editor.focus();
    });
    return () => cancelAnimationFrame(raf);
  }, [line, editorReady, loading, modelKey]);

  const { name: fileName, dir: dirPath } = path
    ? splitPath(path)
    : { name: "Başlıksız", dir: "" };
  // Non-blocking external-change banner for the visible file only.
  const externallyChanged = !!path && externalChangedPaths.includes(path);
  // A stopped-save choice must not outlive its flag (dismissed or reloaded
  // elsewhere): forget it as soon as this file is no longer flagged.
  useEffect(() => {
    if (!externallyChanged) setSaveBlockedExternal(false);
  }, [externallyChanged]);

  const lspBanner = lspBannerFor(lspStatus);

  const breadcrumb = useMemo(() => {
    if (!path) return [fileName];
    const normPath = path.replace(/\\/g, "/");
    const ws = store.workspace?.replace(/\\/g, "/").replace(/\/+$/, "");
    if (ws && normPath.toLowerCase().startsWith(`${ws.toLowerCase()}/`)) {
      return normPath.slice(ws.length + 1).split("/").filter(Boolean);
    }
    return dirPath ? [dirPath.replace(/[/\\]+$/, ""), fileName] : [fileName];
  }, [path, fileName, dirPath, store.workspace]);

  const detectedScreens = useMemo(() => {
    const model = modelRef.current;
    if (!model || !path?.toLowerCase().endsWith(".uw")) return [];
    return detectScreenNames(model.getValue());
  }, [path, modelKey, loading, dirty]);

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        background: "var(--bg)",
      }}
    >
      {/* VS Code-style flush breadcrumb bar */}
      <div
        style={{
          height: 24,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 6,
          padding: "0 10px",
          background: "var(--bg)",
          borderBottom: "1px solid var(--border)",
          fontSize: "var(--fs-md)",
          minWidth: 0,
        }}
      >
        <div
          title={path ?? fileName}
          style={{
            display: "flex",
            alignItems: "center",
            gap: 4,
            minWidth: 0,
            overflow: "hidden",
            whiteSpace: "nowrap",
          }}
        >
          {breadcrumb.map((seg, idx) => {
            const isLast = idx === breadcrumb.length - 1;
            return (
              <span
                key={`${seg}-${idx}`}
                style={{
                  display: "inline-flex",
                  alignItems: "center",
                  gap: 4,
                  color: isLast ? "var(--text)" : "var(--muted)",
                  fontWeight: isLast ? 500 : 400,
                  overflow: isLast ? "visible" : "hidden",
                  textOverflow: "ellipsis",
                }}
              >
                {idx > 0 && <span style={{ color: "var(--faint)" }}>›</span>}
                {isLast && <FileCode size={13} color="var(--muted)" style={{ flexShrink: 0 }} />}
                <span>{seg}</span>
              </span>
            );
          })}
        </div>
        {dirty ? (
          <span
            title="Kaydedilmemiş değişiklikler"
            style={{
              width: 7,
              height: 7,
              borderRadius: "50%",
              background: "var(--warning)",
              flexShrink: 0,
            }}
          />
        ) : null}
        {notice ? (
          <span
            style={{
              color: "var(--warning)",
              whiteSpace: "nowrap",
              overflow: "hidden",
              textOverflow: "ellipsis",
              minWidth: 0,
            }}
            title={notice}
          >
            {notice}
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        {path?.toLowerCase().endsWith(".uw") && !readOnly && inTauri ? (
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            disabled={formatting}
            title="uw fmt ile biçimlendir (Shift+Alt+F)"
            onClick={() => void handleFormat()}
            style={{
              height: 20,
              padding: "0 8px",
              fontSize: "var(--fs-xs)",
            }}
          >
            {formatting ? "Biçimlendiriliyor…" : "Biçimlendir"}
          </button>
        ) : null}
        {detectedScreens.length > 0 && inTauri ? (
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            title={`Yan sekmede canlı önizle: ${detectedScreens[0]}`}
            onClick={() =>
              store.openPanel("preview", {
                title: "Ekran Önizleme",
                params: { screen: detectedScreens[0] },
              })
            }
            style={{
              height: 20,
              padding: "0 8px",
              fontSize: "var(--fs-xs)",
            }}
          >
            <Eye size={12} /> Önizle: {detectedScreens[0]}
          </button>
        ) : null}
        <button
          type="button"
          aria-pressed={viewOpts.wordWrap}
          aria-label={viewOpts.wordWrap ? "Satır kaydırmayı kapat" : "Satır kaydırmayı aç"}
          title={viewOpts.wordWrap ? "Satır kaydırmayı kapat" : "Satır kaydırmayı aç"}
          style={{
            display: "grid",
            placeItems: "center",
            width: 26,
            height: 26,
            padding: 0,
            border: "1px solid transparent",
            borderRadius: 2,
            background: viewOpts.wordWrap ? "var(--list-selected)" : "transparent",
            color: viewOpts.wordWrap ? "var(--text-strong)" : "var(--muted)",
            cursor: "pointer",
            flexShrink: 0,
          }}
          onMouseEnter={(e) => {
            e.currentTarget.style.background = viewOpts.wordWrap ? "var(--list-selected)" : "var(--surface-hover)";
            e.currentTarget.style.color = "var(--text-strong)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = viewOpts.wordWrap ? "var(--list-selected)" : "transparent";
            e.currentTarget.style.color = viewOpts.wordWrap ? "var(--text-strong)" : "var(--muted)";
          }}
          onClick={toggleWordWrap}
        >
          <WrapText size={15} />
        </button>
      </div>

      {/* External-change banner: non-blocking strip under the toolbar.
          Editing continues; only saving is held until the user picks
          reload, dismiss, or (after a stopped save) explicit overwrite. */}
      {externallyChanged ? (
        <div
          role="alert"
          style={{
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "6px 8px",
            background: "color-mix(in srgb, var(--warning) 12%, var(--surface))",
            borderBottom: "1px solid var(--border)",
            borderLeft: "3px solid var(--warning)",
            fontSize: "var(--fs-md)",
            color: "var(--text)",
            minWidth: 0,
          }}
        >
          <AlertTriangle size={13} color="var(--warning)" style={{ flexShrink: 0 }} />
          <span style={{ whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis", minWidth: 0 }}>
            Bu dosya dışarıdan değişti
            {saveBlockedExternal ? " — kaydetme durduruldu" : ""}.
          </span>
          <span style={{ flex: 1 }} />
          <button
            type="button"
            disabled={reloadingExternal || saving}
            title="Diskteki yeni içeriği yükle"
            style={{
              ...primaryBtnBase,
              opacity: reloadingExternal || saving ? 0.55 : 1,
              cursor: reloadingExternal || saving ? "default" : "pointer",
            }}
            onMouseEnter={(e) => primaryHover(e, reloadingExternal || saving, true)}
            onMouseLeave={(e) => primaryHover(e, reloadingExternal || saving, false)}
            onClick={() => void handleReloadExternal()}
          >
            {reloadingExternal ? "Yükleniyor…" : "Yeniden yükle"}
          </button>
          <button
            type="button"
            disabled={reloadingExternal || saving}
            title="Değişiklik bildirimini kaldır"
            style={{
              ...secondaryBtnBase,
              opacity: reloadingExternal || saving ? 0.55 : 1,
              cursor: reloadingExternal || saving ? "default" : "pointer",
            }}
            onMouseEnter={(e) => secondaryHover(e, reloadingExternal || saving, true)}
            onMouseLeave={(e) => secondaryHover(e, reloadingExternal || saving, false)}
            onClick={handleDismissExternal}
          >
            Kaldır
          </button>
          {saveBlockedExternal ? (
            <>
              <button
                type="button"
                disabled={reloadingExternal || saving || !dirty}
                title="Dış değişiklikleri yok sayıp üzerine yaz"
                style={{
                  ...secondaryBtnBase,
                  opacity: reloadingExternal || saving || !dirty ? 0.55 : 1,
                  cursor: reloadingExternal || saving || !dirty ? "default" : "pointer",
                }}
                onMouseEnter={(e) => secondaryHover(e, reloadingExternal || saving || !dirty, true)}
                onMouseLeave={(e) => secondaryHover(e, reloadingExternal || saving || !dirty, false)}
                onClick={handleOverwriteExternal}
              >
                Üzerine yaz
              </button>
              <button
                type="button"
                disabled={reloadingExternal || saving}
                title="Kaydetmeden vazgeç"
                style={{
                  ...secondaryBtnBase,
                  opacity: reloadingExternal || saving ? 0.55 : 1,
                  cursor: reloadingExternal || saving ? "default" : "pointer",
                }}
                onMouseEnter={(e) => secondaryHover(e, reloadingExternal || saving, true)}
                onMouseLeave={(e) => secondaryHover(e, reloadingExternal || saving, false)}
                onClick={() => setSaveBlockedExternal(false)}
              >
                Vazgeç
              </button>
            </>
          ) : null}
        </div>
      ) : null}

      {lspBanner ? (
        <div
          role={lspBanner.tone === "warning" ? "alert" : "status"}
          style={{
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "6px 8px",
            background:
              lspBanner.tone === "warning"
                ? "color-mix(in srgb, var(--warning) 12%, var(--surface))"
                : "var(--surface)",
            borderBottom: "1px solid var(--border)",
            borderLeft: `3px solid ${lspBanner.tone === "warning" ? "var(--warning)" : "var(--muted)"}`,
            fontSize: "var(--fs-md)",
            color: "var(--text)",
            minWidth: 0,
          }}
        >
          {lspBanner.tone === "warning" ? (
            <AlertTriangle size={13} color="var(--warning)" style={{ flexShrink: 0 }} />
          ) : null}
          <span style={{ whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis", minWidth: 0 }} title={lspBanner.message}>
            {lspBanner.message}
          </span>
          <span style={{ flex: 1 }} />
          {lspBanner.canRetry ? (
            <button
              type="button"
              title="UW dili sunucusunu yeniden başlatmayı dene"
              style={{ ...secondaryBtnBase, cursor: "pointer" }}
              onMouseEnter={(e) => secondaryHover(e, false, true)}
              onMouseLeave={(e) => secondaryHover(e, false, false)}
              onClick={() => retryUwLsp()}
            >
              Yeniden dene
            </button>
          ) : null}
        </div>
      ) : null}

      {/* Editor surface */}
      <div style={{ position: "relative", flex: 1, minHeight: 0, minWidth: 0 }}>
        <div ref={hostRef} style={{ position: "absolute", inset: 0 }} />
        {loading ? (
          <div
            style={{
              position: "absolute",
              inset: 0,
              display: "flex",
              alignItems: "flex-start",
              justifyContent: "center",
              paddingTop: 24,
              pointerEvents: "none",
            }}
          >
            <span style={{ color: "var(--muted)", fontSize: "var(--fs-md)" }}>Yükleniyor…</span>
          </div>
        ) : error ? (
          <div
            style={{
              position: "absolute",
              inset: 0,
              display: "flex",
              alignItems: "flex-start",
              justifyContent: "center",
              padding: "24px 24px 0",
              pointerEvents: "none",
              textAlign: "center",
            }}
          >
            <span style={{ color: "var(--muted)", fontSize: "var(--fs-md)", maxWidth: 480 }}>{error}</span>
          </div>
        ) : null}
      </div>
    </div>
  );
}
