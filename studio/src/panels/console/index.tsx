// Console panel: streamed job output (store.consoleLines) with auto-scroll,
// prefix colorizing (✔ / ✖ / ▶), copy/clear actions, a substring filter
// (tr-locale case-insensitive) and a view-only clear (store/backend log kept).

import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, MouseEvent, UIEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Check, Copy, Eraser, Loader2, Search, Terminal, Trash2 } from "lucide-react";
import { useStudio } from "../../store";

const headerBtnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  height: 27,
  padding: "0 10px",
  borderRadius: 4,
  border: "1px solid var(--border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12.5,
  fontWeight: 500,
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
  const [filter, setFilter] = useState("");
  // View-only clear: how many leading store lines are hidden from this panel.
  // Store lines (and any backend log) are untouched; "Göster" restores them.
  const [clearedCount, setClearedCount] = useState(0);
  const copiedTimerRef = useRef<number | null>(null);

  // If the store was emptied (header "Temizle") past the hidden prefix, the
  // count no longer refers to hidden lines — drop it so new lines show.
  useEffect(() => {
    if (clearedCount > consoleLines.length) setClearedCount(consoleLines.length);
  }, [clearedCount, consoleLines.length]);

  const effectiveCleared = Math.min(clearedCount, consoleLines.length);
  const viewLines = useMemo(
    () => consoleLines.slice(effectiveCleared),
    [consoleLines, effectiveCleared],
  );
  const needle = filter.trim().toLocaleLowerCase("tr");
  const filteredLines = useMemo(
    () =>
      needle
        ? viewLines.filter((line) => line.toLocaleLowerCase("tr").includes(needle))
        : viewLines,
    [viewLines, needle],
  );
  const visibleLines = useMemo(
    () => (showAll ? filteredLines : filteredLines.slice(-RENDER_CAP)),
    [filteredLines, showAll],
  );
  const hiddenCount = filteredLines.length - visibleLines.length;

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

  const handleStoreClear = () => {
    clearConsole();
    setClearedCount(0);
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
            aria-label="Kopyala"
            title={copied ? "Kopyalandı" : "Çıktıyı kopyala"}
            style={{
              ...headerBtnBase,
              width: 24,
              height: 24,
              padding: 0,
              justifyContent: "center",
              border: "none",
              background: "transparent",
              opacity: copyDisabled ? 0.55 : 1,
              cursor: copyDisabled ? "default" : "pointer",
            }}
            onMouseEnter={(e) => {
              if (!copyDisabled) e.currentTarget.style.background = "var(--surface-hover)";
            }}
            onMouseLeave={(e) => {
              e.currentTarget.style.background = "transparent";
            }}
            onClick={() => void handleCopy()}
          >
            {copied ? <Check size={14} /> : <Copy size={14} />}
          </button>
          <button
            type="button"
            disabled={consoleLines.length === 0}
            aria-label="Temizle"
            title="Kayıtlı satırları temizle"
            style={{
              ...headerBtnBase,
              width: 24,
              height: 24,
              padding: 0,
              justifyContent: "center",
              border: "none",
              background: "transparent",
              opacity: consoleLines.length === 0 ? 0.55 : 1,
              cursor: consoleLines.length === 0 ? "default" : "pointer",
            }}
            onMouseEnter={(e) => {
              if (consoleLines.length > 0) e.currentTarget.style.background = "var(--surface-hover)";
            }}
            onMouseLeave={(e) => {
              e.currentTarget.style.background = "transparent";
            }}
            onClick={handleStoreClear}
          >
            <Trash2 size={14} />
          </button>
        </div>

        <div
          style={{
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "3px 8px",
            background: "var(--chrome)",
            borderBottom: "1px solid var(--border)",
            fontSize: 12,
          }}
        >
          <Search size={13} color="var(--muted)" style={{ flexShrink: 0 }} />
          <input
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") setFilter("");
            }}
            placeholder="Filtrele (örn. hata)"
            aria-label="Konsol filtresi"
            title="Metin filtresi: içeren satırlar (büyük/küçük harf duyarsız, Esc temizler)"
            style={{
              height: 22,
              width: 220,
              maxWidth: "45vw",
              minWidth: 90,
              padding: "0 8px",
              borderRadius: 2,
              background: "var(--input-bg)",
              border: "1px solid var(--input-border)",
              color: "var(--text)",
              outline: "none",
              fontSize: 12,
              fontFamily: "inherit",
              boxSizing: "border-box",
            }}
          />
          {needle ? (
            <span style={{ color: "var(--muted)", whiteSpace: "nowrap" }}>
              {filteredLines.length}/{viewLines.length} satır
            </span>
          ) : null}
          <span style={{ flex: 1 }} />
          {effectiveCleared > 0 ? (
            <>
              <span style={{ color: "var(--muted)", whiteSpace: "nowrap" }}>
                {effectiveCleared} satır gizli (kayıt silinmedi)
              </span>
              <button
                type="button"
                title="Gizlenen satırları yeniden göster"
                style={{ ...headerBtnBase, height: 20, fontSize: 11 }}
                onClick={() => setClearedCount(0)}
              >
                Göster
              </button>
            </>
          ) : (
            <button
              type="button"
              disabled={consoleLines.length === 0}
              aria-label="Görünümü temizle"
              title="Yalnız görünümü temizle (kayıt silinmez)"
              style={{
                ...headerBtnBase,
                width: 22,
                height: 22,
                padding: 0,
                justifyContent: "center",
                border: "none",
                background: "transparent",
                opacity: consoleLines.length === 0 ? 0.55 : 1,
                cursor: consoleLines.length === 0 ? "default" : "pointer",
              }}
              onMouseEnter={(e) => {
                if (consoleLines.length > 0) e.currentTarget.style.background = "var(--surface-hover)";
              }}
              onMouseLeave={(e) => {
                e.currentTarget.style.background = "transparent";
              }}
              onClick={() => setClearedCount(consoleLines.length)}
            >
              <Eraser size={13} />
            </button>
          )}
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
              İlk {hiddenCount} eşleşen satır gösterilmiyor (görünümde {filteredLines.length}{" "}
              satır; kopyalama kayıtlı tüm satırları alır).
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
        ) : showAll && filteredLines.length > RENDER_CAP ? (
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
            <span>Tüm eşleşen satırlar gösteriliyor ({filteredLines.length}).</span>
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
          ) : viewLines.length === 0 ? (
            <div
              style={{
                color: "var(--muted)",
                fontSize: 12,
                paddingTop: 8,
                display: "flex",
                alignItems: "center",
                gap: 8,
              }}
            >
              <span>Görünüm temizlendi — kayıt silinmedi.</span>
              <button
                type="button"
                title="Gizlenen satırları yeniden göster"
                style={{ ...headerBtnBase, height: 20, fontSize: 11 }}
                onClick={() => setClearedCount(0)}
              >
                Göster
              </button>
            </div>
          ) : filteredLines.length === 0 ? (
            <div
              style={{
                color: "var(--muted)",
                fontSize: 12,
                paddingTop: 8,
                display: "flex",
                alignItems: "center",
                gap: 8,
              }}
            >
              <span>Filtreyle eşleşen satır yok.</span>
              <button
                type="button"
                title="Filtreyi temizle"
                style={{ ...headerBtnBase, height: 20, fontSize: 11 }}
                onClick={() => setFilter("")}
              >
                Filtreyi temizle
              </button>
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
