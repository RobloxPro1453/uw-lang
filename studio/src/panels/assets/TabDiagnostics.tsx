// "Tanılama" tab of the S25a Asset Atelier: module-wide findings from the
// asset graph engine (missing / unused / duplicate / dds.compat / module.order
// / …), with severity+text filters, "only this file", multi-select, CSV copy,
// paged rows ("Devamı") and per-row jump actions to tabs or record sources.

import { useEffect, useMemo, useState } from "react";
import { RefreshCw, Search } from "lucide-react";
import {
  Btn,
  LoadMore,
  ReadOnlyNote,
  SeverityBadge,
  usePager,
} from "./uiBits";
import {
  ASSET_TABS,
  type AssetGraph,
  type AssetNode,
  type AssetTab,
  type GraphDiagnostic,
  type RecordRef,
} from "./types";

const DIAG_PAGE = 80;

function tabLabel(tab: AssetTab | undefined): string {
  if (!tab) return "Hedef";
  return ASSET_TABS.find((t) => t.id === tab)?.label ?? tab;
}

function severityRank(sev: GraphDiagnostic["severity"]): number {
  return sev === "error" ? 0 : sev === "warning" ? 1 : 2;
}

function csvEscape(s: string): string {
  return `"${s.replace(/"/g, '""')}"`;
}

function currentFileOf(node: AssetNode | null): string {
  if (!node) return "";
  if (node.kind === "record") return node.extra.record?.file ?? node.scope;
  return node.scope;
}

export default function TabDiagnostics({
  graph,
  selectedNode,
  scanning,
  scanComplete,
  onRescan,
  onJump,
  onOpenRecord,
  onOpenSource,
  externalQuery,
}: {
  graph: AssetGraph;
  selectedNode: AssetNode | null;
  scanning: boolean;
  scanComplete: boolean;
  onRescan: () => void;
  onJump: (d: GraphDiagnostic) => void;
  onOpenRecord: (ref: RecordRef) => void;
  onOpenSource: (ref: RecordRef) => void;
  externalQuery?: { code: string; nonce: number } | null;
}) {
  const [severity, setSeverity] = useState<"all" | "error" | "warning" | "info">("all");
  const [query, setQuery] = useState("");
  // Inspector / Material warnings can focus a diagnostic code (Tanılamada aç).
  useEffect(() => {
    if (!externalQuery) return;
    setSeverity("all");
    setOnlyFile(false);
    setQuery(externalQuery.code);
  }, [externalQuery?.nonce, externalQuery?.code]);
  const [onlyFile, setOnlyFile] = useState(false);
  const [showNotes, setShowNotes] = useState(false);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [expandedTried, setExpandedTried] = useState<Set<string>>(new Set());
  const [copied, setCopied] = useState<string | null>(null);

  // Stable graph node ids can shift between partial scans: clear selection on graph change.
  useEffect(() => {
    setSelectedIds(new Set());
  }, [graph]);

  const targetFile = currentFileOf(selectedNode);

  const filtered = useMemo(() => {
    const q = query.trim().toLocaleLowerCase("tr");
    return graph.diagnostics.filter((d) => {
      if (severity !== "all" && d.severity !== severity) return false;
      if (onlyFile && (!targetFile || d.file !== targetFile)) return false;
      if (!q) return true;
      const hay = `${d.code} ${d.message} ${d.file ?? ""} ${d.line ?? ""} ${(d.tried ?? []).join(" ")}`.toLocaleLowerCase("tr");
      if (!hay.includes(q)) return false;
      return true;
    });
  }, [graph, severity, query, onlyFile, targetFile]);

  const sorted = useMemo(
    () =>
      filtered
        .map((d, i) => ({ d, i }))
        .sort((a, b) => severityRank(a.d.severity) - severityRank(b.d.severity) || a.i - b.i)
        .map((x) => x.d),
    [filtered],
  );

  const pager = usePager(sorted, DIAG_PAGE, `${severity}|${query}|${onlyFile}|${targetFile}|${graph.diagnostics.length}`);

  const selectedFiltered = useMemo(() => sorted.filter((d) => selectedIds.has(d.id)), [sorted, selectedIds]);
  const allSelected = sorted.length > 0 && selectedFiltered.length === sorted.length;
  const csvRows = selectedFiltered.length > 0 ? selectedFiltered : sorted;

  const toggleSelected = (id: string): void => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleAll = (): void => {
    if (allSelected) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(sorted.map((d) => d.id)));
    }
  };

  const toggleTried = (id: string): void => {
    setExpandedTried((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const copyCsv = async (): Promise<void> => {
    if (csvRows.length === 0) return;
    const header = ["code", "severity", "message", "file", "line", "tried"].join(",");
    const lines = csvRows.map((d) =>
      [d.code, d.severity, d.message, d.file ?? "", d.line !== undefined ? String(d.line) : "", (d.tried ?? []).join(" | ")]
        .map(csvEscape)
        .join(","),
    );
    const csv = `\uFEFF${[header, ...lines].join("\r\n")}`;
    let copiedOk = false;
    let errText = "";
    try {
      if (!navigator.clipboard?.writeText) throw new Error("pano API'si yok");
      await navigator.clipboard.writeText(csv);
      copiedOk = true;
    } catch (e: unknown) {
      errText = e instanceof Error ? e.message : String(e);
    }
    if (!copiedOk) {
      // Fallback for webviews without the async clipboard API.
      try {
        const ta = document.createElement("textarea");
        ta.value = csv;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        const ok = document.execCommand("copy");
        ta.remove();
        copiedOk = ok;
      } catch {
        copiedOk = false;
      }
    }
    setCopied(copiedOk ? `${csvRows.length} satır CSV kopyalandı` : `Kopyalanamadı: ${errText || "pano erişimi yok"}`);
    window.setTimeout(() => setCopied(null), 3500);
  };

  const partial = scanning || !scanComplete || !graph.complete;

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, minWidth: 0 }}>
      {/* Summary + toolbar */}
      <div style={{ flexShrink: 0, padding: "5px 9px", borderBottom: "1px solid var(--border)", background: "var(--surface-subtle)", display: "flex", flexDirection: "column", gap: 5 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap", fontSize: "var(--fs-sm)" }}>
          <span style={{ fontWeight: 600, color: "var(--text-strong)" }}>Modül Tanılaması</span>
          <span style={{ color: "var(--error)" }}>{graph.stats.errors} hata</span>
          <span style={{ color: "var(--warning)" }}>{graph.stats.warnings} uyarı</span>
          <span style={{ color: "var(--link)" }}>{graph.stats.infos} bilgi</span>
          <span style={{ color: "var(--muted)" }}>· {graph.diagnostics.length} bulgu</span>
          <span style={{ color: "var(--faint)", fontSize: "var(--fs-xs)" }}>
            {graph.stats.brfScanned}/{graph.stats.brfFiles} BRF · {graph.stats.ddsInspected}/{graph.stats.ddsFiles} DDS · {graph.stats.records} kayıt
          </span>
          <span style={{ flex: 1 }} />
          <Btn primary onClick={onRescan} disabled={scanning} title="F5 — yeniden tara (dosyaya yazmaz)">
            <RefreshCw size={11} /> {scanning ? "Taranıyor…" : "Doğrula F5"}
          </Btn>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 4, flexWrap: "wrap" }}>
          <button type="button" className={`uw-pill${severity === "all" ? " active" : ""}`} aria-pressed={severity === "all"} onClick={() => setSeverity("all")} style={{ height: 21, fontSize: "var(--fs-xs)", padding: "0 7px" }}>
            Tümü <span className="mono" style={{ opacity: 0.7 }}>{graph.diagnostics.length}</span>
          </button>
          <button type="button" className={`uw-pill${severity === "error" ? " active" : ""}`} aria-pressed={severity === "error"} onClick={() => setSeverity("error")} style={{ height: 21, fontSize: "var(--fs-xs)", padding: "0 7px" }}>
            Hata <span className="mono" style={{ opacity: 0.7 }}>{graph.stats.errors}</span>
          </button>
          <button type="button" className={`uw-pill${severity === "warning" ? " active" : ""}`} aria-pressed={severity === "warning"} onClick={() => setSeverity("warning")} style={{ height: 21, fontSize: "var(--fs-xs)", padding: "0 7px" }}>
            Uyarı <span className="mono" style={{ opacity: 0.7 }}>{graph.stats.warnings}</span>
          </button>
          <button type="button" className={`uw-pill${severity === "info" ? " active" : ""}`} aria-pressed={severity === "info"} onClick={() => setSeverity("info")} style={{ height: 21, fontSize: "var(--fs-xs)", padding: "0 7px" }}>
            Bilgi <span className="mono" style={{ opacity: 0.7 }}>{graph.stats.infos}</span>
          </button>
          <div className="uw-search" style={{ width: 200, height: 24, marginLeft: 4 }}>
            <Search size={12} color="var(--muted)" style={{ flexShrink: 0 }} />
            <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Kod / mesaj / dosya ara…" />
          </div>
          <label
            title={selectedNode ? `Yalnız ${targetFile || selectedNode.name} dosyasındaki bulgular` : "Önce katalogdan bir nesne seçin"}
            style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-xs)", color: selectedNode ? "var(--text)" : "var(--faint)", cursor: selectedNode ? "pointer" : "not-allowed", marginLeft: 2 }}
          >
            <input
              type="checkbox"
              checked={onlyFile}
              disabled={!selectedNode}
              onChange={(e) => setOnlyFile(e.target.checked)}
              style={{ margin: 0 }}
            />
            Yalnız bu dosya{selectedNode ? ` (${targetFile.split("/").pop() || targetFile})` : ""}
          </label>
          <span style={{ flex: 1 }} />
          <Btn onClick={toggleAll} disabled={sorted.length === 0} title="Filtrelenen tüm bulguları seç / seçimi kaldır">
            {allSelected ? "Seçimi kaldır" : `Tümünü seç (${sorted.length})`}
          </Btn>
          <Btn onClick={() => void copyCsv()} disabled={csvRows.length === 0} title="Seçilen (yoksa filtrelenen tüm) bulguları CSV olarak panoya kopyala">
            CSV kopyala ({csvRows.length})
          </Btn>
          {copied && <span style={{ fontSize: "var(--fs-xs)", color: copied.startsWith("Kopyalanamadı") ? "var(--error)" : "var(--success)" }}>{copied}</span>}
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap", fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
          <span>Filtre: {sorted.length}/{graph.diagnostics.length} bulgu · seçili {selectedFiltered.length}</span>
          <span>·</span>
          <button type="button" onClick={() => setShowNotes((v) => !v)} style={{ border: "none", background: "transparent", color: "var(--link)", cursor: "pointer", padding: 0, fontSize: "var(--fs-xs)" }}>
            Tarama notları ({graph.scanNotes.length}) {showNotes ? "▾" : "▸"}
          </button>
          {graph.scanNotes.length > 0 && !showNotes && (
            <span style={{ color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", maxWidth: 480 }}>
              {graph.scanNotes[0]}
            </span>
          )}
        </div>
        {showNotes && graph.scanNotes.length > 0 && (
          <div style={{ maxHeight: 110, overflow: "auto", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", padding: "4px 7px", fontSize: "var(--fs-xs)", color: "var(--muted)", lineHeight: 1.55 }}>
            {graph.scanNotes.map((n, i) => (
              <div key={i}>• {n}</div>
            ))}
          </div>
        )}
      </div>

      {partial && (
        <div
          role="status"
          style={{
            flexShrink: 0,
            padding: "4px 10px",
            borderBottom: "1px solid var(--widget-border)",
            background: "var(--warning-soft)",
            color: "var(--warning)",
            fontSize: "var(--fs-sm)",
            lineHeight: 1.5,
          }}
        >
          {scanning
            ? "Tarama sürüyor — bulgular henüz eksik olabilir; tamamlanınca liste tazelenir."
            : "Tarama tamamlanmadı (iptal ya da kısmi); sonuçlar eksik olabilir. 'Doğrula F5' ile tam taramayı başlatın."}
        </div>
      )}

      {/* Findings list */}
      <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: "4px 8px 12px" }}>
        {sorted.length === 0 ? (
          <div style={{ padding: "22px 10px", textAlign: "center", fontSize: "var(--fs-md)", color: "var(--muted)", lineHeight: 1.7 }}>
            <div style={{ color: "var(--text-strong)", fontWeight: 600, marginBottom: 4 }}>
              {graph.diagnostics.length === 0 ? "Bulgu yok" : "Filtreye uyan bulgu yok"}
            </div>
            {graph.diagnostics.length === 0
              ? scanComplete && graph.complete
                ? "Eksik mesh/doku/ses, bilinmeyen malzeme/shader, çift tanım ya da DDS başlık uyarısı bulunamadı."
                : "Tarama tamamlandığında sonuçlar burada listelenir."
              : "Arama, önem ya da 'Yalnız bu dosya' filtresini gevşetin."}
          </div>
        ) : (
          <>
            {pager.visible.map((d) => {
              const checked = selectedIds.has(d.id);
              const triedOpen = expandedTried.has(d.id);
              const recRef = d.jump.record;
              const showJump = !!d.jump.tab && d.jump.tab !== "tanilama";
              return (
                <div
                  key={d.id}
                  style={{
                    display: "flex",
                    alignItems: "flex-start",
                    gap: 6,
                    padding: "4px 6px",
                    marginBottom: 2,
                    border: "1px solid var(--border)",
                    borderLeft: checked ? "3px solid var(--accent)" : d.severity === "error" ? "3px solid var(--error)" : d.severity === "warning" ? "3px solid var(--warning)" : "3px solid var(--border-strong)",
                    borderRadius: 2,
                    background: checked ? "var(--list-selected)" : "var(--surface)",
                  }}
                >
                  <input
                    type="checkbox"
                    aria-label="Bulgu seç"
                    checked={checked}
                    onChange={() => toggleSelected(d.id)}
                    title="CSV kopyalamak için seç"
                    style={{ marginTop: 3, flexShrink: 0 }}
                  />
                  <div style={{ flexShrink: 0, paddingTop: 1 }}>
                    <SeverityBadge severity={d.severity} />
                  </div>
                  <span className="mono" title={d.code} style={{ width: 168, flexShrink: 0, fontSize: "var(--fs-xs)", color: "var(--muted)", paddingTop: 2, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {d.code}
                  </span>
                  <div style={{ flex: 1, minWidth: 0 }}>
                    <div style={{ fontSize: "var(--fs-sm)", color: d.severity === "error" ? "var(--error)" : d.severity === "warning" ? "var(--text-strong)" : "var(--text)", lineHeight: 1.5, wordBreak: "break-word" }}>
                      {d.message}
                    </div>
                    <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap", marginTop: 1, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                      {(d.file || d.line !== undefined) && (
                        <span className="mono" title={d.file ?? ""}>
                          {d.file ?? ""}{d.line !== undefined ? `:${d.line}` : ""}
                        </span>
                      )}
                      {d.tried && d.tried.length > 0 && (
                        <button
                          type="button"
                          onClick={() => toggleTried(d.id)}
                          style={{ border: "none", background: "transparent", color: "var(--link)", cursor: "pointer", padding: 0, fontSize: "var(--fs-xs)" }}
                        >
                          Aranan yollar ({d.tried.length}) {triedOpen ? "▾" : "▸"}
                        </button>
                      )}
                    </div>
                    {triedOpen && d.tried && d.tried.length > 0 && (
                      <div style={{ marginTop: 3, maxHeight: 130, overflow: "auto", padding: "4px 6px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--bg)", fontFamily: "var(--font-mono, monospace)", fontSize: "var(--fs-xs)", color: "var(--muted)", lineHeight: 1.55 }}>
                        {d.tried.map((t, i) => (
                          <div key={i} style={{ color: t.includes("(bulundu)") ? "var(--success)" : undefined }}>{i + 1}. {t}</div>
                        ))}
                      </div>
                    )}
                  </div>
                  <div style={{ display: "flex", alignItems: "center", gap: 3, flexShrink: 0, flexWrap: "wrap", justifyContent: "flex-end", maxWidth: 300 }}>
                    {showJump && (
                      <Btn onClick={() => onJump(d)} title={`Hedefe git: ${tabLabel(d.jump.tab)}${d.jump.path ? ` · ${d.jump.path}` : ""}`} style={{ height: 21 }}>
                        {tabLabel(d.jump.tab)} →
                      </Btn>
                    )}
                    {recRef && (
                      <>
                        <Btn onClick={() => onOpenSource(recRef)} title={`Kaynak dosyada aç: ${recRef.file}:${recRef.line}`} style={{ height: 21 }}>
                          Kaynakta aç
                        </Btn>
                        <Btn onClick={() => onOpenRecord(recRef)} title="Kayıt Atölyesi'nde aç" style={{ height: 21 }}>
                          Kayıtta aç
                        </Btn>
                      </>
                    )}
                  </div>
                </div>
              );
            })}
            <LoadMore remaining={pager.remaining} onMore={pager.loadMore} label="Devamı" />
          </>
        )}

        <ReadOnlyNote>
          Tanılama motoru kayıtları (table_project_records), BRF özetlerini (parse_brf_summary — BRF_SCAN_CAP kaldırıldı, tüm dosyalar), DDS başlıklarını (inspect_dds) ve module.ini'yi tarar; hiçbir dosyayı değiştirmez. Kullanılmayan varlıklar bilgi amaçlıdır: UI/script/menu dosyaları da kullanabilir, otomatik silme yoktur. Doku arama sırası bilinen yollardır; oyunun kesin sırası ve module.ini sıra kuralı oyun deneyiyle doğrulanmalıdır.
        </ReadOnlyNote>
      </div>
    </div>
  );
}
