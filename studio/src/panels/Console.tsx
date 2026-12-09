// Console panel: streamed job output (store.consoleLines) with auto-scroll,
// prefix colorizing (✔ / ✖ / ▶) and copy/clear actions.

import { useEffect, useRef } from "react";
import type { CSSProperties, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Copy, Loader2, Terminal, Trash2 } from "lucide-react";
import { useStudio } from "../store";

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

export default function ConsolePanel(_props: IDockviewPanelProps) {
  const { consoleLines, pushConsole, clearConsole, jobLabel } = useStudio();
  const bodyRef = useRef<HTMLDivElement | null>(null);

  // Auto-scroll to the newest line.
  useEffect(() => {
    const el = bodyRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [consoleLines]);

  const copyDisabled = consoleLines.length === 0;

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(consoleLines.join("\n"));
      pushConsole("Konsol kopyalandı");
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
            Kopyala
          </button>
          <button
            type="button"
            title="Konsolu temizle"
            style={headerBtnBase}
            onMouseEnter={(e) => btnHover(e, false, true)}
            onMouseLeave={(e) => btnHover(e, false, false)}
            onClick={() => clearConsole()}
          >
            <Trash2 size={13} />
            Temizle
          </button>
        </div>

        <div
          ref={bodyRef}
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
            consoleLines.map((line, i) => (
              <div
                key={i}
                style={{
                  fontFamily: "'Cascadia Code', Consolas, monospace",
                  fontSize: 12,
                  lineHeight: 1.55,
                  color: lineColor(line),
                  whiteSpace: "pre-wrap",
                  wordBreak: "break-word",
                }}
              >
                {line || " "}
              </div>
            ))
          )}
        </div>
      </div>
    </>
  );
}
