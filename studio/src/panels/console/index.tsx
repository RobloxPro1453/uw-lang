// Console panel: streamed job output (store.consoleLines) with auto-scroll,
// prefix colorizing (✔ / ✖ / ▶) and copy/clear actions.

import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, MouseEvent, UIEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Copy, Loader2, Terminal, Trash2 } from "lucide-react";
import { useStudio } from "../../store";

const headerBtnBase: CSSProperties = {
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

function btnHover(e: MouseEvent<HTMLButtonElement>, disabled: boolean, on: boolean): void {
  if (disabled) return;
  e.currentTarget.style.background = on ? "var(--btn-secondary-hover)" : "var(--btn-secondary)";
}

function lineColor(line: string): string {
  if (line.startsWith("✔")) return "var(--success)";
  if (line.startsWith("✖")) return "var(--error)";
  if (line.startsWith("▶")) return "var(--link)";
  return "var(--text)";
}

/** Render at most this many trailing lines by default: store keeps 4000, and
 *  re-rendering all of them on every streamed line janks the panel. The full
 *  text is still what "Kopyala" copies; the hidden remainder is announced. */
const RENDER_CAP = 800;

const ConsoleLine = memo(function ConsoleLine({ text }: { text: string }) {
  return (
    <div
      style={{
        fontFamily: "'Cascadia Code', Consolas, monospace",
        fontSize: 12,
        lineHeight: 1.55,
        color: lineColor(text),
        whiteSpace: "pre-wrap",
        wordBreak: "break-word",
      }}
    >
      {text || " "}
    </div>
  );
});

/** Clipboard write with a fallback for WebViews where the async Clipboard
 *  API rejects (permission/focus): select a temporary textarea and copy via
 *  execCommand. Throws only when both paths fail. */
async function copyText(text: string): Promise<void> {
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return;
    } catch {
      /* fall through to the textarea path */
    }
  }
  const ta = document.createElement("textarea");
  ta.value = text;
  ta.setAttribute("readonly", "");
  ta.style.position = "fixed";
  ta.style.top = "0";
  ta.style.left = "0";
  ta.style.opacity = "0";
  document.body.appendChild(ta);
  const prevFocus = document.activeElement as HTMLElement | null;
  let ok = false;
  try {
    ta.select();
    ta.setSelectionRange(0, text.length);
    ok = document.execCommand("copy");
  } catch {
    ok = false;
  } finally {
    ta.remove();
    prevFocus?.focus?.();
  }
  if (!ok) throw new Error("pano kullanılamıyor");
}

export default function ConsolePanel(_props: IDockviewPanelProps) {
  const { consoleLines, pushConsole, clearConsole, jobLabel } = useStudio();
  const bodyRef = useRef<HTMLDivElement | null>(null);
  // Stick to the bottom only while the reader is already near it; scrolling
  // up to read history must not be yanked back on every streamed line.
  const pinnedRef = useRef(true);
  const scrollRafRef = useRef<number | null>(null);
  const [showAll, setShowAll] = useState(false);
  const [copied, setCopied] = useState(false);
  const copiedTimerRef = useRef<number | null>(null);

  const visibleLines = useMemo(
    () => (showAll ? consoleLines : consoleLines.slice(-RENDER_CAP)),
    [consoleLines, showAll],
  );
  const hiddenCount = consoleLines.length - visibleLines.length;

  // Auto-scroll (throttled to one rAF per frame) only when pinned.
  useEffect(() => {
    if (!pinnedRef.current) return;
    if (scrollRafRef.current !== null) return;
    scrollRafRef.current = requestAnimationFrame(() => {
      scrollRafRef.current = null;
      const el = bodyRef.current;
      if (el && pinnedRef.current) el.scrollTop = el.scrollHeight;
    });
  }, [consoleLines, visibleLines]);

  useEffect(
    () => () => {
      if (scrollRafRef.current !== null) cancelAnimationFrame(scrollRafRef.current);
      if (copiedTimerRef.current !== null) window.clearTimeout(copiedTimerRef.current);
    },
    [],
  );

  const onScroll = useCallback((e: UIEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    pinnedRef.current = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
  }, []);

  const copyDisabled = consoleLines.length === 0;

  const handleCopy = async () => {
    try {
      await copyText(consoleLines.join("\n"));
      setCopied(true);
      if (copiedTimerRef.current !== null) window.clearTimeout(copiedTimerRef.current);
      copiedTimerRef.current = window.setTimeout(() => setCopied(false), 1600);
    } catch (e) {
      pushConsole(`Konsol kopyalanamadı: ${String(e)}`);
    }
  };

  return (
    <>
      <style>{`@keyframes uw-console-spin { to { transform: rotate(360deg); } }`}</style>
      <div
        style={{
          display: "flex",
          flexDirection: "column",
          height: "100%",
          minHeight: 0,
          background: "var(--bg)",
        }}
      >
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
          }}
        >
          <Terminal size={14} color="var(--muted)" style={{ flexShrink: 0 }} />
          <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Konsol</span>
          {jobLabel ? (
            <span
              title={jobLabel}
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: 5,
                color: "var(--muted)",
                minWidth: 0,
                whiteSpace: "nowrap",
                overflow: "hidden",
                textOverflow: "ellipsis",
              }}
            >
              <Loader2
                size={13}
                color="var(--accent)"
                style={{ animation: "uw-console-spin 1s linear infinite", flexShrink: 0 }}
              />
              <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{jobLabel}</span>
            </span>
          ) : null}
          <span style={{ flex: 1 }} />
          <button
            type="button"
            disabled={copyDisabled}
            title="Çıktıyı kopyala"
            style={{
              ...headerBtnBase,
              opacity: copyDisabled ? 0.55 : 1,
              cursor: copyDisabled ? "default" : "pointer",
            }}
            onMouseEnter={(e) => btnHover(e, copyDisabled, true)}
            onMouseLeave={(e) => btnHover(e, copyDisabled, false)}
            onClick={() => void handleCopy()}
          >
            <Copy size={13} />
            {copied ? "Kopyalandı" : "Kopyala"}
          </button>
          <button
            type="button"
            disabled={consoleLines.length === 0}
            title="Konsolu temizle"
            style={{
              ...headerBtnBase,
              opacity: consoleLines.length === 0 ? 0.55 : 1,
              cursor: consoleLines.length === 0 ? "default" : "pointer",
            }}
            onMouseEnter={(e) => btnHover(e, consoleLines.length === 0, true)}
            onMouseLeave={(e) => btnHover(e, consoleLines.length === 0, false)}
            onClick={() => clearConsole()}
          >
            <Trash2 size={13} />
            Temizle
          </button>
        </div>

        {hiddenCount > 0 ? (
          <div
            style={{
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 8,
              padding: "3px 10px",
              borderBottom: "1px solid var(--border)",
              color: "var(--muted)",
              fontSize: 11.5,
            }}
          >
            <span>
              İlk {hiddenCount} satır gösterilmiyor (toplam {consoleLines.length} satır; kopyalama
              tümünü alır).
            </span>
            <button
              type="button"
              title="Tüm satırları göster (yavaş olabilir)"
              style={{ ...headerBtnBase, height: 20, fontSize: 11 }}
              onClick={() => {
                pinnedRef.current = false;
                setShowAll(true);
              }}
            >
              Tümünü göster
            </button>
          </div>
        ) : showAll && consoleLines.length > RENDER_CAP ? (
          <div
            style={{
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 8,
              padding: "3px 10px",
              borderBottom: "1px solid var(--border)",
              color: "var(--muted)",
              fontSize: 11.5,
            }}
          >
            <span>Tüm satırlar gösteriliyor ({consoleLines.length}).</span>
            <button
              type="button"
              title="Yalnız son satırları göster"
              style={{ ...headerBtnBase, height: 20, fontSize: 11 }}
              onClick={() => {
                pinnedRef.current = true;
                setShowAll(false);
              }}
            >
              Son {RENDER_CAP} satırı göster
            </button>
          </div>
        ) : null}

        <div
          ref={bodyRef}
          onScroll={onScroll}
          style={{
            flex: 1,
            minHeight: 0,
            overflowY: "auto",
            overflowX: "hidden",
            padding: "6px 10px 10px",
            userSelect: "text",
          }}
        >
          {consoleLines.length === 0 ? (
            <div style={{ color: "var(--muted)", fontSize: 12, paddingTop: 8 }}>
              Henüz çıktı yok — derleme/kontrol/decompile adımları burada görünür.
            </div>
          ) : (
            visibleLines.map((line, i) => (
              <ConsoleLine key={hiddenCount + i} text={line} />
            ))
          )}
        </div>
      </div>
    </>
  );
}
