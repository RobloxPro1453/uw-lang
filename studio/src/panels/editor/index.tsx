// Editor panel (dockview) + reusable read-only CodeView.
//
// EditorPanel owns a Monaco instance per dockview panel; CodeView is the
// controlled, toolbar-less variant used by read-only previews (Decompile).
// Diagnostics from the store become Monaco markers for the open file.

import { useCallback, useEffect, useId, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import * as monaco from "monaco-editor/esm/vs/editor/editor.api";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Check, FileCode, Minus, Play, Plus, Save, WrapText } from "lucide-react";
import { api, inTauri } from "../../api";
import { useStudio } from "../../store";
import { ensureMonaco, UW_LANG } from "../../monacoSetup";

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

function documentThemeName(): string {
  return typeof document !== "undefined" &&
    document.documentElement.dataset.theme === "light"
    ? "uw-light"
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
  gap: 6,
  height: 28,
  padding: "0 11px",
  borderRadius: 8,
  border: "1px solid var(--border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12.5,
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

function wrapHover(e: MouseEvent<HTMLButtonElement>, active: boolean, on: boolean): void {
  e.currentTarget.style.background = on
    ? active
      ? "var(--accent-hover)"
      : "var(--btn-secondary-hover)"
    : active
      ? "var(--accent)"
      : "var(--btn-secondary)";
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
  // Shared persisted view options ("uw-editor-view", same loader EditorPanel
  // uses): read once at mount so this preview honors the editor's word-wrap
  // and font size instead of hardcoding 13px/no-wrap.
  const [initialViewOpts] = useState<EditorViewOptions>(loadEditorViewOptions);
  const initialViewOptsRef = useRef(initialViewOpts);

  // Create editor + model exactly once for this mount.
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    ensureMonaco();

    let model: TextModel;
    let editor: StandaloneEditor;
    try {
      model = monaco.editor.createModel(
        initialContentRef.current,
        initialLanguageRef.current,
      );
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
      ref={hostRef}
      style={{ position: "absolute", inset: 0, minWidth: 0, minHeight: 0 }}
    />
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
    pushConsole,
    runCheck,
    externalChangedPaths,
    registerFileBaseline,
    unregisterFileBaselines,
    dismissExternalChange,
    reloadExternalFile,
    checkExternalChanges,
  } = store;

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
  const currentKeyRef = useRef<string | null>(null);
  const dirtyRef = useRef(false);
  const [modelKey, setModelKey] = useState<string | null>(null);
  const [editorReady, setEditorReady] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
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
  // (window.confirm pattern as in App's tab/window guards), then pour the
  // fresh disk text into the model with dirty tracking suppressed. The
  // store's reloadExternalFile already refreshed every owner's baseline
  // and cleared the flag; a null result leaves the flag (and edits) alone.
  const handleReloadExternal = useCallback(async () => {
    if (!path || reloadingExternal || saving) return;
    const targetDirty = dirtyByKeyRef.current.get(path) ?? dirtyRef.current;
    if (targetDirty) {
      const name = splitPath(path).name;
      const ok = window.confirm(
        `“${name}” dosyasında kaydedilmemiş değişiklikler var.\nDiskteki yeni içerik yüklenirse bu değişiklikler silinecek. Yine de yeniden yüklemek istiyor musun?`,
      );
      if (!ok) return;
    }
    setReloadingExternal(true);
    try {
      const text = await reloadExternalFile(path);
      if (text === null) return;
      // Never pour binary bytes into the text editor (same guard as load).
      if (text.includes("\u0000")) {
        setError("Bu dosya ikili (binary) görünüyor — metin editöründe açılamaz.");
        return;
      }
      // Large-file guard mirrors apply(): cap the preview, never register
      // or pour a truncated editable model over the full disk text.
      const MAX_CHARS = 2_000_000;
      const truncated = text.length > MAX_CHARS;
      const value = truncated ? text.slice(0, MAX_CHARS) : text;
      const target = modelsRef.current.get(path) ?? modelRef.current;
      if (!target) return;
      suppressDirtyRef.current = true;
      try {
        target.setValue(value);
      } finally {
        suppressDirtyRef.current = false;
      }
      setTruncatedReadOnly(truncated);
      setNotice(
        truncated
          ? `Büyük dosya (${(text.length / 1_000_000).toFixed(1)} MB): yalnızca ilk 2 MB salt-okur gösteriliyor.`
          : null,
      );
      setError(null);
      setSaveBlockedExternal(false);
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
  }, [path, reloadingExternal, saving, reloadExternalFile, setDirtyBoth, syncDirtyToStore]);

  const handleSave = useCallback(async () => {
    // Consume the one-shot overwrite bypass first, whatever happens next.
    const bypassExternalGuard = bypassExternalGuardRef.current;
    bypassExternalGuardRef.current = false;
    const model = modelRef.current;
    if (!model || !path || readOnly || saving || !dirty) return;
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
      const value = modelRef.current?.getValue() ?? model.getValue();
      await api.writeTextFile(path, value);
      // The written text is the new disk baseline, registered immediately
      // so the next poll compares against what we just saved.
      registerFileBaseline(dirtyOwnerId, path, value);
      externalChangedPathsRef.current = externalChangedPathsRef.current.filter((p) => p !== path);
      setSaveBlockedExternal(false);
      // Only clear dirty when nothing changed while the write was in flight.
      if (modelRef.current?.getValue() === value) setDirtyBoth(false);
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

  // Create the editor exactly once for this panel mount.
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    ensureMonaco();

    let editor: StandaloneEditor;
    try {
      editor = monaco.editor.create(host, {
      value: initialContentRef.current,
      language: UW_LANG,
      theme: initialThemeRef.current === "light" ? "uw-light" : "uw-dark",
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
    if (modelRef.current) modelsRef.current.set(initialKey, modelRef.current);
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
      dirtyRef.current = true;
      const key = currentKeyRef.current;
      if (key) dirtyByKeyRef.current.set(key, true);
      syncDirtyToStore();
      setDirty(true);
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
        next = monaco.editor.createModel(value, UW_LANG);
        modelsRef.current.set(key, next);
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
      setLoading(false);
      setError(null);
      return;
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
      theme: theme === "light" ? "uw-light" : "uw-dark",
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
  const shrinkFont = useCallback(() => {
    setViewOpts((o) => ({ ...o, fontSize: clampFontSize(o.fontSize - 1) }));
  }, []);
  const growFont = useCallback(() => {
    setViewOpts((o) => ({ ...o, fontSize: clampFontSize(o.fontSize + 1) }));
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
    if (!path) {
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
          severity: d.severity === "error" ? 8 : 4,
          startLineNumber: startLine,
          startColumn,
          endLineNumber: endLine,
          endColumn,
          message: d.code ? `[${d.code}] ${d.message}` : d.message,
          source: "uw",
        };
      }),
    );
  }, [diagnostics, editorReady, path, modelKey]);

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
  const saveDisabled = !path || readOnly || truncatedReadOnly || !dirty || saving;
  // Non-blocking external-change banner for the visible file only.
  const externallyChanged = !!path && externalChangedPaths.includes(path);
  // A stopped-save choice must not outlive its flag (dismissed or reloaded
  // elsewhere): forget it as soon as this file is no longer flagged.
  useEffect(() => {
    if (!externallyChanged) setSaveBlockedExternal(false);
  }, [externallyChanged]);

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
      {/* Toolbar */}
      <div
        style={{
          height: 28,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "0 8px",
          background: "var(--chrome)",
          borderBottom: "1px solid var(--border)",
          fontSize: 12,
          minWidth: 0,
        }}
      >
        <FileCode size={14} color="var(--muted)" style={{ flexShrink: 0 }} />
        <span
          style={{
            color: "var(--text-strong)",
            fontWeight: 500,
            whiteSpace: "nowrap",
            flexShrink: 0,
          }}
          title={path ?? fileName}
        >
          {fileName}
        </span>
        {dirPath ? (
          <span
            title={path}
            style={{
              color: "var(--muted)",
              whiteSpace: "nowrap",
              overflow: "hidden",
              textOverflow: "ellipsis",
              minWidth: 0,
            }}
          >
            {dirPath}
          </span>
        ) : null}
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
        <button
          type="button"
          aria-pressed={viewOpts.wordWrap}
          title={viewOpts.wordWrap ? "Satır kaydırmayı kapat" : "Satır kaydırmayı aç"}
          style={{
            ...secondaryBtnBase,
            background: viewOpts.wordWrap ? "var(--accent)" : "var(--btn-secondary)",
            color: viewOpts.wordWrap ? "#fff" : "var(--text)",
          }}
          onMouseEnter={(e) => wrapHover(e, viewOpts.wordWrap, true)}
          onMouseLeave={(e) => wrapHover(e, viewOpts.wordWrap, false)}
          onClick={toggleWordWrap}
        >
          <WrapText size={13} />
          Satır kaydır
        </button>
        <span
          style={{
            display: "inline-flex",
            alignItems: "center",
            gap: 1,
            padding: 2,
            borderRadius: 8,
            border: "1px solid var(--border)",
            background: "var(--btn-secondary)",
            flexShrink: 0,
          }}
        >
          <button
            type="button"
            aria-label="Yazı boyutunu küçült"
            disabled={viewOpts.fontSize <= MIN_FONT_SIZE}
            title="Yazı boyutunu küçült"
            style={{
              ...secondaryBtnBase,
              height: 22,
              padding: "0 7px",
              border: "none",
              borderRadius: 6,
              background: "transparent",
              opacity: viewOpts.fontSize <= MIN_FONT_SIZE ? 0.55 : 1,
              cursor: viewOpts.fontSize <= MIN_FONT_SIZE ? "default" : "pointer",
            }}
            onMouseEnter={(e) => secondaryHover(e, viewOpts.fontSize <= MIN_FONT_SIZE, true)}
            onMouseLeave={(e) => secondaryHover(e, viewOpts.fontSize <= MIN_FONT_SIZE, false)}
            onClick={shrinkFont}
          >
            <Minus size={13} />
          </button>
          <span
            title={`Yazı boyutu: ${viewOpts.fontSize}`}
            style={{
              color: "var(--muted)",
              minWidth: 22,
              textAlign: "center",
              fontVariantNumeric: "tabular-nums",
              flexShrink: 0,
            }}
          >
            {viewOpts.fontSize}
          </span>
          <button
            type="button"
            aria-label="Yazı boyutunu büyült"
            disabled={viewOpts.fontSize >= MAX_FONT_SIZE}
            title="Yazı boyutunu büyült"
            style={{
              ...secondaryBtnBase,
              height: 22,
              padding: "0 7px",
              border: "none",
              borderRadius: 6,
              background: "transparent",
              opacity: viewOpts.fontSize >= MAX_FONT_SIZE ? 0.55 : 1,
              cursor: viewOpts.fontSize >= MAX_FONT_SIZE ? "default" : "pointer",
            }}
            onMouseEnter={(e) => secondaryHover(e, viewOpts.fontSize >= MAX_FONT_SIZE, true)}
            onMouseLeave={(e) => secondaryHover(e, viewOpts.fontSize >= MAX_FONT_SIZE, false)}
            onClick={growFont}
          >
            <Plus size={13} />
          </button>
        </span>
        <button
          type="button"
          disabled={saveDisabled}
          title={
            !path
              ? "Kaydedilecek dosya yok"
              : readOnly
                ? "Salt okunur"
                : dirty
                  ? "Kaydet (Ctrl+S)"
                  : "Kaydedildi"
          }
          style={{
            ...primaryBtnBase,
            opacity: saveDisabled ? 0.55 : 1,
            cursor: saveDisabled ? "default" : "pointer",
          }}
          onMouseEnter={(e) => primaryHover(e, saveDisabled, true)}
          onMouseLeave={(e) => primaryHover(e, saveDisabled, false)}
          onClick={() => void handleSave()}
        >
          {dirty ? <Save size={13} /> : <Check size={13} />}
          {saving ? "Kaydediliyor…" : dirty ? "Kaydet" : "Kaydedildi"}
        </button>
        <button
          type="button"
          title="Çalışma alanını kontrol et"
          style={secondaryBtnBase}
          onMouseEnter={(e) => secondaryHover(e, false, true)}
          onMouseLeave={(e) => secondaryHover(e, false, false)}
          onClick={() => void runCheck()}
        >
          <Play size={13} />
          Kontrol et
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
            fontSize: 12,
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
            <span style={{ color: "var(--muted)", fontSize: 12 }}>Yükleniyor…</span>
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
            <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 480 }}>{error}</span>
          </div>
        ) : null}
      </div>
    </div>
  );
}
