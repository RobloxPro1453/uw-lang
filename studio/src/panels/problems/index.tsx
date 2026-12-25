// Problems panel: store diagnostics grouped by severity filter; clicking a
// row opens the file at that line via store.openEditor.

import { useEffect, useState } from "react";
import type { KeyboardEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  AlertTriangle,
  CheckCircle2,
  Info,
  XCircle,
} from "lucide-react";
import { api, dialogs, inTauri, severityOf } from "../../api";
import type { Diagnostic } from "../../api";
import { useStudio } from "../../store";

type SeverityFilter = "all" | "error" | "warning" | "info";

/* Şiddet normalizasyonu tek kaynaktan gelir (`api.severityOf`): burada
   sayım ve filtre aynı işlevi kullanır, StatusBar/ActivityBar/Play ile de
   sayılar çelişemez. */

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
  const { diagnostics, checkState, openEditor, workspace, pushConsole } = useStudio();
  const [filter, setFilter] = useState<SeverityFilter>("all");
  const [bundling, setBundling] = useState(false);

  const exportSupportZip = async () => {
    if (!inTauri || !workspace || bundling) return;
    const outZip = await dialogs.saveFile("Hata destek paketini kaydet (.zip)", "uw-hata-raporu.zip");
    if (!outZip) return;
    setBundling(true);
    try {
      const res = await api.exportDiagnosticBundle(workspace, outZip);
      pushConsole(`✓ Hata destek paketi kaydedildi (${res.snippetCount} kod parçası): ${res.zipPath}`);
    } catch (e) {
      pushConsole(`✖ Hata paketi oluşturulamadı: ${String(e)}`);
    } finally {
      setBundling(false);
    }
  };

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
    <div className="uw-panel">
      {/* Single unified toolbar: severity pills + run check */}
      <div className="uw-toolbar">
        {diagnostics.length > 0 ? (
          <div style={{ display: "flex", gap: 4 }}>
            {chips.map((chip) => {
              const active = effectiveFilter === chip.key;
              return (
                <button
                  key={chip.key}
                  type="button"
                  aria-pressed={active}
                  className={`uw-pill ${active ? "active" : ""}`}
                  style={{ height: 24, fontSize: "var(--fs-sm)" }}
                  onClick={() => setFilter(chip.key)}
                >
                  {chip.label}
                  <span className="mono uw-num" style={{ fontSize: "var(--fs-sm)", opacity: 0.8 }}>
                    {chip.count}
                  </span>
                </button>
              );
            })}
          </div>
        ) : (
          <span className="uw-toolbar-meta">0 sorun</span>
        )}
        <span style={{ flex: 1 }} />
        {inTauri && workspace ? (
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            disabled={bundling}
            title="Anonimleştirilmiş hata raporu paketi (.zip) oluştur"
            onClick={() => void exportSupportZip()}
          >
            {bundling ? "Paketleniyor…" : "Rapor Paketle"}
          </button>
        ) : null}
      </div>

      {/* Body */}
      {!inTauri ? (
        <div className="uw-empty">
          <div className="uw-empty-desc">Kontrol masaüstü uygulamasında çalışır.</div>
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
            <span style={{ color: "var(--text)", fontSize: "var(--fs-md)", fontWeight: 500 }}>
              Kontrol ediliyor…
            </span>
            <span style={{ color: "var(--muted)", fontSize: "var(--fs-md)", maxWidth: 360 }}>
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
            <span style={{ color: "var(--text)", fontSize: "var(--fs-md)", fontWeight: 500 }}>
              Kontrol yapılamadı
            </span>
            <span
              style={{ color: "var(--muted)", fontSize: "var(--fs-md)", maxWidth: 360, wordBreak: "break-word" }}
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
            <span style={{ color: "var(--text)", fontSize: "var(--fs-md)", fontWeight: 500 }}>
              Önce bir klasör açın
            </span>
            <span style={{ color: "var(--muted)", fontSize: "var(--fs-md)", maxWidth: 360 }}>
              Kontrol, açık proje kökünde çalışır. Klasörü açıp üst çubuktaki kontrol simgesini kullanın.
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
            <span style={{ color: "var(--text)", fontSize: "var(--fs-md)", fontWeight: 500 }}>
              Kontrol temiz görünüyor
            </span>
            <span style={{ color: "var(--muted)", fontSize: "var(--fs-md)", maxWidth: 360 }}>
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
            <span style={{ color: "var(--text)", fontSize: "var(--fs-md)", fontWeight: 500 }}>
              Henüz kontrol edilmedi
            </span>
            <span style={{ color: "var(--muted)", fontSize: "var(--fs-md)", maxWidth: 360 }}>
              Üst çubuktaki kontrol simgesiyle projeyi doğrulayabilirsiniz.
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
          <span style={{ color: "var(--muted)", fontSize: "var(--fs-md)" }}>Bu filtrede sorun yok.</span>
        </div>
      ) : (
        <div style={{ flex: 1, minHeight: 0, overflowY: "auto" }}>
          {filtered.map((d, i) => {
            const sev = severityOf(d);
            const normFile = d.file.replace(/\\/g, "/");
            const wsNorm = workspace?.replace(/\\/g, "/").replace(/\/+$/, "");
            const relFile =
              wsNorm && normFile.toLowerCase().startsWith(`${wsNorm.toLowerCase()}/`)
                ? normFile.slice(wsNorm.length + 1)
                : normFile;
            const { name, dir } = splitPath(relFile);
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
                        fontSize: "var(--fs-md)",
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
                          fontSize: "var(--fs-md)",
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
                        fontSize: "var(--fs-sm)",
                        color: "var(--muted)",
                        background: "var(--surface)",
                        border: "1px solid var(--border)",
                        borderRadius: 2,
                        padding: "1px 5px",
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
                      fontSize: "var(--fs-md)",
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
                        fontSize: "var(--fs-md)",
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
