// Problems panel: store diagnostics grouped by severity filter; clicking a
// row opens the file at that line via store.openEditor.

import { useState } from "react";
import type { CSSProperties, KeyboardEvent, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  AlertTriangle,
  CheckCircle2,
  Info,
  Play,
  XCircle,
} from "lucide-react";
import { inTauri } from "../api";
import type { Diagnostic } from "../api";
import { useStudio } from "../store";

type SeverityFilter = "all" | "error" | "warning";

const checkBtnBase: CSSProperties = {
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

function btnHover(e: MouseEvent<HTMLButtonElement>, on: boolean): void {
  e.currentTarget.style.background = on ? "var(--btn-secondary-hover)" : "var(--btn-secondary)";
}

function severityOf(d: Diagnostic): "error" | "warning" | "info" {
  if (d.severity === "error") return "error";
  if (d.severity === "warning") return "warning";
  return "info";
}

function splitPath(p: string): { name: string; dir: string } {
  const normalized = p.replace(/\\/g, "/");
  const idx = normalized.lastIndexOf("/");
  if (idx < 0) return { name: normalized, dir: "" };
  return { name: normalized.slice(idx + 1), dir: normalized.slice(0, idx + 1) };
}

export default function ProblemsPanel(_props: IDockviewPanelProps) {
  const { diagnostics, openEditor, runCheck, workspace } = useStudio();
  const [filter, setFilter] = useState<SeverityFilter>("all");

  const errorCount = diagnostics.filter((d) => d.severity === "error").length;
  const warningCount = diagnostics.filter((d) => d.severity === "warning").length;
  const filtered =
    filter === "all"
      ? diagnostics
      : diagnostics.filter((d) => severityOf(d) === filter);

  const chips: Array<{ key: SeverityFilter; label: string; count: number }> = [
    { key: "all", label: "Tümü", count: diagnostics.length },
    { key: "error", label: "Hata", count: errorCount },
    { key: "warning", label: "Uyarı", count: warningCount },
  ];

  const open = (d: Diagnostic) => openEditor(d.file, d.line);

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
      {/* Header */}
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
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>
          Sorunlar ({diagnostics.length})
        </span>
        <span style={{ flex: 1 }} />
        <button
          type="button"
          title="Çalışma alanını kontrol et"
          style={checkBtnBase}
          onMouseEnter={(e) => btnHover(e, true)}
          onMouseLeave={(e) => btnHover(e, false)}
          onClick={() => void runCheck()}
        >
          <Play size={13} />
          Kontrol et
        </button>
      </div>

      {/* Severity filter chips */}
      {diagnostics.length > 0 ? (
        <div
          style={{
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 6,
            padding: "6px 8px",
            borderBottom: "1px solid var(--border)",
          }}
        >
          {chips.map((chip) => {
            const active = filter === chip.key;
            return (
              <button
                key={chip.key}
                type="button"
                aria-pressed={active}
                title={`${chip.label}: ${chip.count}`}
                style={{
                  display: "inline-flex",
                  alignItems: "center",
                  gap: 5,
                  height: 22,
                  padding: "0 8px",
                  borderRadius: 2,
                  border: active ? "1px solid transparent" : "1px solid var(--border)",
                  background: active ? "var(--accent)" : "var(--btn-secondary)",
                  color: active ? "#fff" : "var(--text)",
                  fontSize: 12,
                  whiteSpace: "nowrap",
                }}
                onMouseEnter={(e) => {
                  if (!active) e.currentTarget.style.background = "var(--btn-secondary-hover)";
                }}
                onMouseLeave={(e) => {
                  if (!active) e.currentTarget.style.background = "var(--btn-secondary)";
                }}
                onClick={() => setFilter(chip.key)}
              >
                {chip.label}
                <span
                  style={{
                    fontFamily: "'Cascadia Code', Consolas, monospace",
                    fontSize: 11,
                    opacity: 0.85,
                  }}
                >
                  {chip.count}
                </span>
              </button>
            );
          })}
        </div>
      ) : null}

      {/* Body */}
      {!inTauri ? (
        <div
          style={{
            flex: 1,
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            gap: 8,
            padding: 16,
            textAlign: "center",
          }}
        >
          <Info size={20} color="var(--muted)" />
          <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 360 }}>
            Tarayıcı modunda kontrol çalışmaz — masaüstü uygulamasında açın.
          </span>
        </div>
      ) : diagnostics.length === 0 ? (
        workspace ? (
          <div
            style={{
              flex: 1,
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              gap: 8,
              padding: 16,
              textAlign: "center",
            }}
          >
            <CheckCircle2 size={20} color="var(--success)" />
            <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500 }}>
              Kontrol temiz görünüyor
            </span>
            <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 360 }}>
              Sorun bulunursa burada listelenir; satıra tıklayarak dosyada açabilirsiniz.
            </span>
          </div>
        ) : (
          <div
            style={{
              flex: 1,
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              gap: 8,
              padding: 16,
              textAlign: "center",
            }}
          >
            <Info size={20} color="var(--muted)" />
            <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500 }}>
              Önce bir klasör açın
            </span>
            <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 360 }}>
              Kontrol, açık proje kökünde çalışır. Klasörü açıp “Kontrol et”e basın.
            </span>
          </div>
        )
      ) : filtered.length === 0 ? (
        <div
          style={{
            flex: 1,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            padding: 16,
          }}
        >
          <span style={{ color: "var(--muted)", fontSize: 12 }}>Bu filtrede sorun yok.</span>
        </div>
      ) : (
        <div style={{ flex: 1, minHeight: 0, overflowY: "auto" }}>
          {filtered.map((d, i) => {
            const sev = severityOf(d);
            const { name, dir } = splitPath(d.file);
            const icon =
              sev === "error" ? (
                <XCircle size={14} color="var(--error)" style={{ flexShrink: 0, marginTop: 1 }} />
              ) : sev === "warning" ? (
                <AlertTriangle
                  size={14}
                  color="var(--warning)"
                  style={{ flexShrink: 0, marginTop: 1 }}
                />
              ) : (
                <Info size={14} color="var(--link)" style={{ flexShrink: 0, marginTop: 1 }} />
              );
            const fullMessage = d.code ? `[${d.code}] ${d.message}` : d.message;
            return (
              <div
                key={`${d.file}:${d.line}:${d.column}:${i}`}
                role="button"
                tabIndex={0}
                title={`${fullMessage}${dir ? `\n${d.file}` : ""}`}
                style={{
                  display: "flex",
                  alignItems: "flex-start",
                  gap: 8,
                  padding: "8px 10px",
                  borderBottom: "1px solid var(--border)",
                  cursor: "pointer",
                }}
                onMouseEnter={(e) => {
                  e.currentTarget.style.background = "var(--surface-hover)";
                }}
                onMouseLeave={(e) => {
                  e.currentTarget.style.background = "transparent";
                }}
                onClick={() => open(d)}
                onKeyDown={(e: KeyboardEvent<HTMLDivElement>) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    open(d);
                  }
                }}
              >
                {icon}
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 8,
                      minWidth: 0,
                    }}
                  >
                    <span
                      style={{
                        color: "var(--text-strong)",
                        fontWeight: 500,
                        fontSize: 12.5,
                        whiteSpace: "nowrap",
                        flexShrink: 0,
                      }}
                    >
                      {name}
                    </span>
                    {dir ? (
                      <span
                        style={{
                          color: "var(--muted)",
                          fontSize: 12,
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          minWidth: 0,
                        }}
                      >
                        {dir}
                      </span>
                    ) : null}
                    <span
                      style={{
                        fontFamily: "'Cascadia Code', Consolas, monospace",
                        fontSize: 11,
                        color: "var(--muted)",
                        background: "var(--surface)",
                        border: "1px solid var(--border)",
                        borderRadius: 2,
                        padding: "0 5px",
                        whiteSpace: "nowrap",
                        flexShrink: 0,
                        marginLeft: "auto",
                      }}
                    >
                      {d.line}:{d.column}
                    </span>
                  </div>
                  <div
                    title={fullMessage}
                    style={{
                      color: "var(--text)",
                      fontSize: 12,
                      whiteSpace: "nowrap",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      marginTop: 2,
                    }}
                  >
                    {fullMessage}
                  </div>
                  {d.help ? (
                    <div
                      style={{
                        color: "var(--muted)",
                        fontSize: 12,
                        marginTop: 3,
                      }}
                    >
                      {d.help}
                    </div>
                  ) : null}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
