// Problems panel: store diagnostics grouped by severity filter; clicking a
// row opens the file at that line via store.openEditor.

import { useEffect, useState } from "react";
import type { CSSProperties, KeyboardEvent, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  AlertTriangle,
  CheckCircle2,
  Info,
  Play,
  XCircle,
} from "lucide-react";
import { inTauri } from "../../api";
import type { Diagnostic } from "../../api";
import { useStudio } from "../../store";

type SeverityFilter = "all" | "error" | "warning" | "info";

const checkBtnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  height: 27,
  padding: "0 10px",
  borderRadius: 8,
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

/** Single severity normalization used for both counts and filtering, so the
 *  chip counts can never disagree with what the filter shows. Backend emits
 *  "error"/"warning", but tolerate case/whitespace and common aliases. */
function severityOf(d: Diagnostic): "error" | "warning" | "info" {
  const s = (d.severity ?? "").trim().toLowerCase();
  if (s === "error" || s === "err" || s === "fatal" || s === "critical") return "error";
  if (s === "warning" || s === "warn") return "warning";
  return "info";
}

/** Resolve a diagnostic file to an absolute, slash-normalized path. `uw check`
 *  may report relative paths (relative to the checked root) and, on Windows,
 *  backslash paths; the editor reads files by absolute path, so anchor
 *  relative ones at the workspace and fold `.`/`..` segments. */
function resolveDiagnosticFile(file: string, workspace: string | null): string {
  let raw = file.trim();
  if (raw.length >= 2 && raw.startsWith('"') && raw.endsWith('"')) raw = raw.slice(1, -1).trim();
  if (raw === "") return "";
  const norm = raw.replace(/\\/g, "/");
  const isAbsolute = /^[a-zA-Z]:\//.test(norm) || norm.startsWith("/");
  if (isAbsolute || !workspace) return norm;
  const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
  const joined = norm.startsWith("./") ? `${ws}/${norm.slice(2)}` : `${ws}/${norm}`;
  const out: string[] = [];
  for (const seg of joined.split("/")) {
    if (seg === "" || seg === ".") {
      if (out.length === 0 && seg === "") out.push(seg); // keep root/drive anchor shape
      continue;
    }
    if (seg === "..") {
      const last = out[out.length - 1];
      if (out.length > 0 && last !== "" && !/^[a-zA-Z]:$/.test(last)) out.pop();
      continue;
    }
    out.push(seg);
  }
  return out.join("/");
}

function splitPath(p: string): { name: string; dir: string } {
  const normalized = p.replace(/\\/g, "/");
  const idx = normalized.lastIndexOf("/");
  if (idx < 0) return { name: normalized, dir: "" };
  return { name: normalized.slice(idx + 1), dir: normalized.slice(0, idx + 1) };
}

export default function ProblemsPanel(_props: IDockviewPanelProps) {
  const { diagnostics, checkState, openEditor, runCheck, workspace } = useStudio();
  const [filter, setFilter] = useState<SeverityFilter>("all");

  const errorCount = diagnostics.filter((d) => severityOf(d) === "error").length;
  const warningCount = diagnostics.filter((d) => severityOf(d) === "warning").length;
  const infoCount = diagnostics.length - errorCount - warningCount;
  // Hide the Bilgi chip entirely when there are no info diagnostics (incl.
  // ""/unknown severities, which severityOf counts as info when present).
  // Derived effective filter applies in the same render; the effect persists
  // the reset to Tümü so a stale "info" filter cannot resurrect later.
  const effectiveFilter: SeverityFilter =
    filter === "info" && infoCount === 0 ? "all" : filter;
  useEffect(() => {
    if (filter === "info" && infoCount === 0) setFilter("all");
  }, [filter, infoCount]);
  const filtered =
    effectiveFilter === "all"
      ? diagnostics
      : diagnostics.filter((d) => severityOf(d) === effectiveFilter);

  const chips: Array<{ key: SeverityFilter; label: string; count: number }> = [
    { key: "all", label: "Tümü", count: diagnostics.length },
    { key: "error", label: "Hata", count: errorCount },
    { key: "warning", label: "Uyarı", count: warningCount },
    ...(infoCount > 0 ? [{ key: "info" as const, label: "Bilgi", count: infoCount }] : []),
  ];

  const open = (d: Diagnostic) => {
    const file = resolveDiagnosticFile(d.file, workspace);
    if (file === "") return;
    openEditor(file, d.line >= 1 ? d.line : undefined);
  };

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
          disabled={!inTauri || !workspace}
          title={
            !inTauri
              ? "Tarayıcı modunda kontrol çalışmaz — masaüstü uygulamasında açın"
              : !workspace
                ? "Önce bir klasör açın"
                : "Çalışma alanını kontrol et"
          }
          style={{
            ...checkBtnBase,
            opacity: !inTauri || !workspace ? 0.55 : 1,
            cursor: !inTauri || !workspace ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || !workspace, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || !workspace, false)}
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
            const active = effectiveFilter === chip.key;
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
                  height: 24,
                  padding: "0 11px",
                  borderRadius: 999,
                  border: active ? "1px solid transparent" : "1px solid var(--border)",
                  background: active ? "var(--accent)" : "var(--btn-secondary)",
                  color: active ? "#fff" : "var(--text)",
                  fontSize: 12,
                  fontWeight: 500,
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
        checkState.status === "running" ? (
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
              Kontrol ediliyor…
            </span>
            <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 360 }}>
              Sonuçlar geldiğinde burada listelenir.
            </span>
          </div>
        ) : checkState.status === "failed" ? (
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
            <XCircle size={20} color="var(--error)" />
            <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500 }}>
              Kontrol yapılamadı
            </span>
            <span
              style={{ color: "var(--muted)", fontSize: 12, maxWidth: 360, wordBreak: "break-word" }}
            >
              {checkState.message}
            </span>
          </div>
        ) : !workspace ? (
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
        ) : checkState.status === "clean" ? (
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
              Henüz kontrol edilmedi
            </span>
            <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 360 }}>
              Kontrol etmek için yukarıdaki “Kontrol et”e basın.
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
            const { name, dir } = splitPath(d.file.replace(/\\/g, "/"));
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
            const resolvedFile = resolveDiagnosticFile(d.file, workspace);
            const hasFile = resolvedFile !== "";
            const rowTitle = `${fullMessage}${hasFile ? `\n${resolvedFile}` : ""}`;
            return (
              <div
                key={`${d.file}:${d.line}:${d.column}:${i}`}
                role={hasFile ? "button" : undefined}
                tabIndex={hasFile ? 0 : undefined}
                title={rowTitle}
                style={{
                  display: "flex",
                  alignItems: "flex-start",
                  gap: 8,
                  padding: "8px 10px",
                  borderBottom: "1px solid var(--border)",
                  cursor: hasFile ? "pointer" : "default",
                }}
                onMouseEnter={(e) => {
                  if (hasFile) e.currentTarget.style.background = "var(--surface-hover)";
                }}
                onMouseLeave={(e) => {
                  e.currentTarget.style.background = "transparent";
                }}
                onClick={() => {
                  if (hasFile) open(d);
                }}
                onKeyDown={
                  hasFile
                    ? (e: KeyboardEvent<HTMLDivElement>) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          open(d);
                        }
                      }
                    : undefined
                }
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
                        borderRadius: 6,
                        padding: "1px 6px",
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
