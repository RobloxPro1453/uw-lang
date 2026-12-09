// Editor panel (dockview) + reusable read-only CodeView.
//
// EditorPanel owns a Monaco instance per dockview panel; CodeView is the
// controlled, toolbar-less variant used by read-only previews (Decompile).
// Diagnostics from the store become Monaco markers for the open file.

import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import * as monaco from "monaco-editor/esm/vs/editor/editor.api";
import type { IDockviewPanelProps } from "dockview-react";
import { Check, FileCode, Play, Save } from "lucide-react";
import { api, inTauri } from "../api";
import { useStudio } from "../store";
import { ensureMonaco, UW_LANG } from "../monacoSetup";

export interface EditorPanelParams {
  path?: string;
  content?: string;
  readOnly?: boolean;
  line?: number;
}

type StandaloneEditor = ReturnType<typeof monaco.editor.create>;
type TextModel = ReturnType<typeof monaco.editor.createModel>;

const FONT_FAMILY = "'Cascadia Code', Consolas, monospace";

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
  gap: 5,
  height: 22,
  padding: "0 8px",
  borderRadius: 2,
  border: "1px solid transparent",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12,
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
  const lastLineRef = useRef<number | undefined>(undefined);
  const initialContentRef = useRef(content);
  const initialLanguageRef = useRef(language);
  const initialReadOnlyRef = useRef(readOnly);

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
      fontSize: 13,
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

  // Reveal a requested line once per distinct value.
  useEffect(() => {
    const editor = editorRef.current;
    if (!editor || line == null) return;
    if (lastLineRef.current === line) return;
    lastLineRef.current = line;
    editor.revealLineInCenter(line);
    editor.setPosition({ lineNumber: line, column: 1 });
    if (!readOnly) editor.focus();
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
  const { theme, diagnostics, pushConsole, runCheck } = store;

  const hostRef = useRef<HTMLDivElement | null>(null);
  const editorRef = useRef<StandaloneEditor | null>(null);
  const modelRef = useRef<TextModel | null>(null);
  const suppressDirtyRef = useRef(false);
  const lastLineRef = useRef<number | undefined>(undefined);
  const saveRef = useRef<(() => Promise<void>) | null>(null);
  const initialContentRef = useRef(contentParam ?? "");
  const initialReadOnlyRef = useRef(readOnly);
  const initialThemeRef = useRef(theme);

  const [editorReady, setEditorReady] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [truncatedReadOnly, setTruncatedReadOnly] = useState(false);

  const handleSave = useCallback(async () => {
    const model = modelRef.current;
    if (!model || !path || readOnly || saving || !dirty) return;
    if (!inTauri) {
      pushConsole("Tarayıcı modunda dosya kaydedilemez — masaüstü uygulamasında açın.");
      return;
    }
    const value = model.getValue();
    setSaving(true);
    try {
      await api.writeTextFile(path, value);
      // Only clear dirty when nothing changed while the write was in flight.
      if (modelRef.current?.getValue() === value) setDirty(false);
      pushConsole(`Kaydedildi: ${path}`);
    } catch (e) {
      pushConsole(`Kaydetme başarısız: ${String(e)}`);
    } finally {
      setSaving(false);
    }
  }, [path, readOnly, saving, dirty, pushConsole]);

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
      fontSize: 13,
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
      setDirty(true);
    });
    editor.addCommand(
      monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS,
      () => {
        void saveRef.current?.();
      },
    );

    setEditorReady(true);
    requestAnimationFrame(() => editor.layout());
    return () => {
      setEditorReady(false);
      focusSub?.dispose();
      contentSub.dispose();
      const model = editor.getModel();
      editorRef.current = null;
      modelRef.current = null;
      editor.dispose();
      model?.dispose();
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
      if (model.getValue() !== value) {
        suppressDirtyRef.current = true;
        try {
          model.setValue(value);
        } finally {
          suppressDirtyRef.current = false;
        }
      }
      setTruncatedReadOnly(truncated);
      setNotice(
        truncated
          ? `Büyük dosya (${(text.length / 1_000_000).toFixed(1)} MB): yalnızca ilk 2 MB salt-okur gösteriliyor.`
          : null,
      );
      setDirty(false);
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
  }, [editorReady, path, contentParam]);

  // Theme.
  useEffect(() => {
    editorRef.current?.updateOptions({
      theme: theme === "light" ? "uw-light" : "uw-dark",
    });
  }, [theme, editorReady]);

  // readOnly param changes (incl. the large-file truncation lock).
  const effectiveReadOnly = readOnly || truncatedReadOnly;
  useEffect(() => {
    editorRef.current?.updateOptions({
      readOnly: effectiveReadOnly,
      domReadOnly: effectiveReadOnly,
    });
  }, [effectiveReadOnly, editorReady]);

  // Diagnostics -> markers for this file.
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
  }, [diagnostics, editorReady, path]);

  // Jump to requested line once per distinct value (after content loaded).
  useEffect(() => {
    const editor = editorRef.current;
    if (!editorReady || !editor || line == null || loading) return;
    if (lastLineRef.current === line) return;
    lastLineRef.current = line;
    editor.revealLineInCenter(line);
    editor.setPosition({ lineNumber: line, column: 1 });
    editor.focus();
  }, [line, editorReady, loading]);

  const { name: fileName, dir: dirPath } = path
    ? splitPath(path)
    : { name: "Başlıksız", dir: "" };
  const saveDisabled = !path || readOnly || truncatedReadOnly || !dirty || saving;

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
