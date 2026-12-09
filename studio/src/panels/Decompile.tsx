// Decompile — gezgini: solda tablo blok/kayıt listesi (filtreli, 250'şer
// satır tavanı), ortada CodeView ile blok/kayıt metni, sağda "Kim kullanıyor"
// (xrefs). Seçim store.selectedBlock ve dockview params.select ile senkron.

import { useCallback, useEffect, useMemo, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  Check,
  ChevronRight,
  Copy,
  Database,
  FileCode2,
  FileText,
  FolderOpen,
  Loader2,
  Search,
  X,
} from "lucide-react";
import { api, type XrefHit } from "../api";
import { useStudio } from "../store";
import { CodeView } from "./Editor";

type Selection =
  | { type: "block"; label: string; table: string; id: string }
  | { type: "record"; id: string; table: string }
  | null;

const TABLE_ORDER = [
  "menus",
  "scripts",
  "dialogs",
  "triggers",
  "mission_templates",
  "presentations",
  "quests",
  "quest",
  "items",
  "troops",
  "heroes",
  "characters",
  "factions",
  "towns",
  "parties",
  "party_templates",
  "map_icons",
  "info_pages",
  "quick_strings",
  "variables",
  "tableaus",
  "music",
  "sounds",
];

const ROW_CAP = 250;

function sortTables(names: string[]): string[] {
  const rank = (name: string) => {
    const i = TABLE_ORDER.indexOf(name.toLowerCase());
    return i === -1 ? TABLE_ORDER.length : i;
  };
  return [...names].sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
}

const headingStyle: React.CSSProperties = {
  fontSize: 11,
  fontWeight: 600,
  textTransform: "uppercase",
  letterSpacing: "0.04em",
  color: "var(--faint)",
};

export default function DecompilePanel(props: IDockviewPanelProps) {
  const store = useStudio();
  const mod = store.mod;
  const rawSelect = (props.params as { select?: unknown } | undefined)?.select;
  const paramSelect = typeof rawSelect === "string" && rawSelect.length > 0 ? rawSelect : null;

  const [query, setQuery] = useState("");
  const [selection, setSelection] = useState<Selection>(null);
  const [showReport, setShowReport] = useState(false);
  const [content, setContent] = useState<string | null>(null);
  const [contentLoading, setContentLoading] = useState(false);
  const [contentError, setContentError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [hits, setHits] = useState<XrefHit[]>([]);
  const [hitsLoading, setHitsLoading] = useState(false);
  const [hitsError, setHitsError] = useState<string | null>(null);

  const tableNames = useMemo(() => (mod ? sortTables(Object.keys(mod.tables)) : []), [mod]);

  const blockByLabel = useMemo(() => {
    const map = new Map<string, { table: string; id: string }>();
    if (!mod) return map;
    for (const table of Object.keys(mod.tables)) {
      for (const b of mod.tables[table].blocks) {
        if (!map.has(b.label)) map.set(b.label, { table, id: b.id });
      }
    }
    return map;
  }, [mod]);

  const applyBlockLabel = useCallback(
    (label: string, fallbackTable?: string, fallbackId?: string) => {
      const found = blockByLabel.get(label);
      const table = found?.table ?? fallbackTable ?? "";
      const id = found?.id ?? fallbackId ?? label;
      setShowReport(false);
      setSelection((prev) =>
        prev?.type === "block" && prev.label === label ? prev : { type: "block", label, table, id },
      );
      store.setSelectedBlock(label);
    },
    [blockByLabel, store],
  );

  // Mod değişince seçim sıfırlanır…
  const modFolder = mod?.folder ?? null;
  useEffect(() => {
    setSelection(null);
    setShowReport(false);
    setQuery("");
    setContent(null);
    setContentError(null);
  }, [modFolder]);

  // …sonra store / params ile gelen seçim (yalnız özetin bloklarında varsa) uygulanır.
  useEffect(() => {
    const label = paramSelect ?? store.selectedBlock;
    if (label && blockByLabel.has(label)) applyBlockLabel(label);
  }, [paramSelect, store.selectedBlock, blockByLabel, applyBlockLabel]);

  const selectBlock = useCallback(
    (label: string, table: string, id: string) => {
      setShowReport(false);
      setSelection((prev) =>
        prev?.type === "block" && prev.label === label ? prev : { type: "block", label, table, id },
      );
      store.setSelectedBlock(label);
    },
    [store],
  );

  const selectRecord = useCallback((table: string, id: string) => {
    setShowReport(false);
    setSelection((prev) =>
      prev?.type === "record" && prev.id === id && prev.table === table
        ? prev
        : { type: "record", id, table },
    );
  }, []);

  // Orta panel içeriği.
  useEffect(() => {
    if (showReport) {
      setContent(mod?.report ?? null);
      setContentLoading(false);
      setContentError(null);
      return;
    }
    if (!selection) {
      setContent(null);
      setContentLoading(false);
      setContentError(null);
      return;
    }
    let cancelled = false;
    setContent(null);
    setContentError(null);
    setContentLoading(true);
    const request = selection.type === "block" ? api.getBlockText(selection.label) : api.getRecordText(selection.id);
    request
      .then((text) => {
        if (!cancelled) setContent(text);
      })
      .catch((e: unknown) => {
        if (!cancelled) setContentError(String(e));
      })
      .finally(() => {
        if (!cancelled) setContentLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [selection, showReport, mod]);

  // Sağ panel: xref hedefi.
  const xrefTarget: string | null = showReport
    ? null
    : selection === null
      ? null
      : selection.type === "block"
        ? blockByLabel.get(selection.label)?.id || selection.id || selection.label
        : selection.id;

  useEffect(() => {
    if (!xrefTarget) {
      setHits([]);
      setHitsError(null);
      setHitsLoading(false);
      return;
    }
    let cancelled = false;
    setHits([]);
    setHitsError(null);
    setHitsLoading(true);
    api
      .xrefsFor(xrefTarget)
      .then((res) => {
        if (!cancelled) setHits(Array.isArray(res) ? res : []);
      })
      .catch((e: unknown) => {
        if (!cancelled) setHitsError(String(e));
      })
      .finally(() => {
        if (!cancelled) setHitsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [xrefTarget]);

  const copyContent = useCallback(async () => {
    if (content === null) return;
    try {
      await navigator.clipboard.writeText(content);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      /* pano erişilemezse sessiz geç */
    }
  }, [content]);

  if (!mod) {
    return (
      <div
        style={{
          height: "100%",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          padding: 24,
          background: "var(--bg)",
          color: "var(--text)",
        }}
      >
        <div
          style={{
            maxWidth: 400,
            textAlign: "center",
            background: "var(--surface)",
            border: "1px solid var(--border)",
            borderRadius: 6,
            padding: "28px 24px",
            boxShadow: "0 4px 20px var(--shadow)",
          }}
        >
          <FileCode2 size={32} style={{ color: "var(--faint)", marginBottom: 12 }} />
          <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.5, marginBottom: 16 }}>
            Önce bir mod klasörü açın — decompile çıktısı burada gezilir.
          </div>
          <button
            type="button"
            onClick={() => void store.openFolderDialog()}
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: 6,
              height: 28,
              padding: "0 14px",
              borderRadius: 2,
              border: "none",
              background: "var(--accent)",
              color: "#fff",
              fontWeight: 600,
              fontSize: 12,
            }}
          >
            <FolderOpen size={14} />
            Mod klasörü aç
          </button>
        </div>
      </div>
    );
  }

  const q = query.trim().toLowerCase();
  const breadcrumb = showReport
    ? "REPORT.txt"
    : selection === null
      ? null
      : selection.type === "block"
        ? selection.label
        : `records/${selection.table}/${selection.id}`;

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "row",
        height: "100%",
        minHeight: 0,
        background: "var(--bg)",
        color: "var(--text)",
        overflow: "hidden",
      }}
    >
      <style>{`
        @keyframes uw-dec-spin{to{transform:rotate(360deg)}}
        .uw-dec-spin{animation:uw-dec-spin 1s linear infinite}
        .uw-dec-summary::-webkit-details-marker{display:none}
        .uw-dec-chev{transition:transform .12s ease;display:inline-flex}
        .uw-dec-details[open] .uw-dec-chev{transform:rotate(90deg)}
        .uw-dec-row:not(.uw-dec-selected):hover{background:var(--surface-hover)}
      `}</style>

      {/* Sol: liste */}
      <div
        style={{
          width: 300,
          flexShrink: 0,
          display: "flex",
          flexDirection: "column",
          minHeight: 0,
          borderRight: "1px solid var(--border)",
          background: "var(--surface)",
        }}
      >
        <div
          style={{
            height: 36,
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "0 10px",
            borderBottom: "1px solid var(--border)",
          }}
          title={mod.folder}
        >
          <FileCode2 size={14} style={{ color: "var(--muted)", flexShrink: 0 }} />
          <span style={{ fontWeight: 600, color: "var(--text-strong)" }}>Decompile</span>
          <span style={{ fontSize: 12, color: "var(--muted)", whiteSpace: "nowrap" }}>
            {mod.blockCount} blok · {mod.recordCount} kayıt
          </span>
        </div>

        <div style={{ flexShrink: 0, padding: "8px 10px 6px" }}>
          <div style={{ position: "relative" }}>
            <Search
              size={14}
              style={{ position: "absolute", left: 8, top: "50%", transform: "translateY(-50%)", color: "var(--faint)", pointerEvents: "none" }}
            />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Blok veya kayıt ara…"
              spellCheck={false}
              style={{
                width: "100%",
                height: 28,
                padding: "0 26px 0 28px",
                borderRadius: 2,
                border: "1px solid var(--input-border)",
                background: "var(--input-bg)",
                color: "var(--text)",
                fontSize: 12,
                outline: "none",
              }}
            />
            {query.length > 0 && (
              <button
                type="button"
                title="Filtreyi temizle"
                onClick={() => setQuery("")}
                style={{
                  position: "absolute",
                  right: 4,
                  top: "50%",
                  transform: "translateY(-50%)",
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  width: 20,
                  height: 20,
                  borderRadius: 2,
                  border: "none",
                  background: "transparent",
                  color: "var(--muted)",
                }}
              >
                <X size={12} />
              </button>
            )}
          </div>
        </div>

        <div style={{ flex: 1, minHeight: 0, overflowY: "auto", paddingBottom: 8 }}>
          {tableNames.map((table) => {
            const info = mod.tables[table];
            const matchedBlocks = q
              ? info.blocks.filter(
                  (b) => b.label.toLowerCase().includes(q) || b.id.toLowerCase().includes(q),
                )
              : info.blocks;
            const matchedRecords = q
              ? info.records.filter((r) => r.id.toLowerCase().includes(q))
              : info.records;
            const total = info.blocks.length + info.records.length;
            if (total === 0) return null;
            if (q && matchedBlocks.length === 0 && matchedRecords.length === 0) return null;

            const shownBlocks = matchedBlocks.slice(0, ROW_CAP);
            const shownRecords = matchedRecords.slice(0, ROW_CAP);
            const countText = q
              ? `${matchedBlocks.length + matchedRecords.length}/${total} eşleşme`
              : `${info.blocks.length} blok · ${info.records.length} kayıt`;

            return (
              <details key={table} open className="uw-dec-details" style={{ marginTop: 2 }}>
                <summary
                  className="uw-dec-summary"
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 4,
                    padding: "5px 10px",
                    cursor: "pointer",
                    listStyle: "none",
                    userSelect: "none",
                  }}
                >
                  <span className="uw-dec-chev" style={{ color: "var(--faint)" }}>
                    <ChevronRight size={13} />
                  </span>
                  <span className="mono" style={{ fontSize: 12, fontWeight: 600, color: "var(--text-strong)" }}>
                    {table}
                  </span>
                  <span style={{ marginLeft: "auto", fontSize: 11, color: "var(--muted)", whiteSpace: "nowrap" }}>
                    {countText}
                  </span>
                </summary>

                {matchedBlocks.length > 0 && (
                  <div style={{ padding: "2px 6px 0 24px" }}>
                    <div style={{ ...headingStyle, padding: "2px 4px 3px" }}>Bloklar</div>
                    {shownBlocks.map((b) => {
                      const isSel = !showReport && selection?.type === "block" && selection.label === b.label;
                      return (
                        <button
                          key={b.label}
                          type="button"
                          title={b.label}
                          onClick={() => selectBlock(b.label, table, b.id)}
                          className={`uw-dec-row${isSel ? " uw-dec-selected" : ""}`}
                          style={{
                            width: "100%",
                            display: "flex",
                            alignItems: "center",
                            gap: 6,
                            padding: "4px 6px",
                            borderRadius: 2,
                            border: "none",
                            cursor: "pointer",
                            textAlign: "left",
                            background: isSel ? "var(--accent)" : "transparent",
                            color: isSel ? "#fff" : "var(--text)",
                          }}
                        >
                          <FileCode2 size={12} style={{ flexShrink: 0, color: isSel ? "#fff" : "var(--faint)" }} />
                          <span className="mono" style={{ fontSize: 12, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                            {b.label}
                          </span>
                        </button>
                      );
                    })}
                    {matchedBlocks.length > ROW_CAP && (
                      <div style={{ padding: "3px 6px 4px 24px", fontSize: 11, color: "var(--muted)", fontStyle: "italic" }}>
                        … ve {matchedBlocks.length - ROW_CAP} tane daha (filtreleyin)
                      </div>
                    )}
                  </div>
                )}

                {matchedRecords.length > 0 && (
                  <div style={{ padding: "4px 6px 0 24px" }}>
                    <div style={{ display: "flex", alignItems: "center", gap: 5, padding: "2px 4px 3px" }}>
                      <Database size={11} style={{ color: "var(--faint)" }} />
                      <span style={headingStyle}>Kayıtlar</span>
                    </div>
                    {shownRecords.map((r) => {
                      const isSel =
                        !showReport && selection?.type === "record" && selection.id === r.id && selection.table === table;
                      return (
                        <button
                          key={r.id}
                          type="button"
                          title={r.id}
                          onClick={() => selectRecord(table, r.id)}
                          className={`uw-dec-row${isSel ? " uw-dec-selected" : ""}`}
                          style={{
                            width: "100%",
                            display: "flex",
                            alignItems: "center",
                            gap: 6,
                            padding: "4px 6px",
                            borderRadius: 2,
                            border: "none",
                            cursor: "pointer",
                            textAlign: "left",
                            background: isSel ? "var(--list-selected)" : "transparent",
                            color: isSel ? "var(--text-strong)" : "var(--text)",
                          }}
                        >
                          <Database size={12} style={{ flexShrink: 0, color: isSel ? "var(--text)" : "var(--faint)" }} />
                          <span className="mono" style={{ fontSize: 12, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                            {r.id}
                          </span>
                        </button>
                      );
                    })}
                    {matchedRecords.length > ROW_CAP && (
                      <div style={{ padding: "3px 6px 4px 24px", fontSize: 11, color: "var(--muted)", fontStyle: "italic" }}>
                        … ve {matchedRecords.length - ROW_CAP} tane daha (filtreleyin)
                      </div>
                    )}
                  </div>
                )}
              </details>
            );
          })}

          {q &&
            tableNames.every((t) => {
              const info = mod.tables[t];
              return (
                !info.blocks.some((b) => b.label.toLowerCase().includes(q) || b.id.toLowerCase().includes(q)) &&
                !info.records.some((r) => r.id.toLowerCase().includes(q))
              );
            }) && (
              <div style={{ padding: "14px 12px", fontSize: 12, color: "var(--muted)", textAlign: "center" }}>
                Sonuç bulunamadı.
              </div>
            )}
        </div>

        <div style={{ flexShrink: 0, borderTop: "1px solid var(--border)", padding: 8 }}>
          <button
            type="button"
            disabled={mod.report === null}
            onClick={() => setShowReport((v) => !v)}
            title={mod.report === null ? "REPORT.txt bulunamadı" : "REPORT.txt dosyasını göster/gizle"}
            style={{
              width: "100%",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              gap: 6,
              height: 26,
              borderRadius: 2,
              border: "1px solid var(--widget-border)",
              background: showReport ? "var(--accent)" : "var(--btn-secondary)",
              color: showReport ? "#fff" : mod.report === null ? "var(--faint)" : "var(--text)",
              fontSize: 12,
              cursor: mod.report === null ? "default" : "pointer",
            }}
          >
            <FileText size={13} />
            {showReport ? "Raporu gizle" : "Raporu göster"}
          </button>
        </div>
      </div>

      {/* Orta: içerik */}
      <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", minHeight: 0 }}>
        <div
          style={{
            height: 36,
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "0 10px",
            background: "var(--chrome)",
            borderBottom: "1px solid var(--border)",
          }}
        >
          {breadcrumb ? (
            <span
              className="mono"
              title={breadcrumb}
              style={{
                flex: 1,
                minWidth: 0,
                fontSize: 12,
                color: "var(--text-strong)",
                whiteSpace: "nowrap",
                overflow: "hidden",
                textOverflow: "ellipsis",
              }}
            >
              {breadcrumb}
            </span>
          ) : (
            <span style={{ flex: 1, fontSize: 12, color: "var(--muted)" }}>Bir blok veya kayıt seçin</span>
          )}
          {!showReport && selection && (
            <span
              style={{
                fontSize: 11,
                lineHeight: "18px",
                padding: "0 6px",
                borderRadius: 2,
                background: "var(--btn-secondary)",
                border: "1px solid var(--border)",
                color: "var(--muted)",
                flexShrink: 0,
              }}
            >
              {selection.type === "block" ? "blok" : "kayıt"}
            </span>
          )}
          <button
            type="button"
            onClick={() => void copyContent()}
            disabled={content === null}
            title="İçeriği kopyala"
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: 5,
              height: 24,
              padding: "0 8px",
              borderRadius: 2,
              border: "1px solid var(--widget-border)",
              background: "var(--btn-secondary)",
              color: content === null ? "var(--faint)" : "var(--text)",
              fontSize: 12,
              cursor: content === null ? "default" : "pointer",
              flexShrink: 0,
            }}
          >
            {copied ? <Check size={12} /> : <Copy size={12} />}
            {copied ? "Kopyalandı" : "Kopyala"}
          </button>
        </div>

        {/* CodeView kökü absolute inset:0 — konumlanmış sarmalayıcı şart. */}
        <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column", position: "relative" }}>
          {contentLoading ? (
            <div style={{ padding: 16, display: "flex", alignItems: "center", gap: 8, color: "var(--muted)", fontSize: 13 }}>
              <Loader2 className="uw-dec-spin" size={16} />
              Yükleniyor…
            </div>
          ) : contentError !== null ? (
            <div style={{ padding: 16, color: "var(--error)", fontSize: 13, lineHeight: 1.5 }}>{contentError}</div>
          ) : content !== null ? (
            <CodeView
              content={content}
              language={showReport ? "plaintext" : undefined}
              readOnly
            />
          ) : (
            <div
              style={{
                flex: 1,
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                justifyContent: "center",
                gap: 10,
                color: "var(--muted)",
                fontSize: 13,
                padding: 24,
                textAlign: "center",
              }}
            >
              <FileCode2 size={28} style={{ color: "var(--faint)" }} />
              Soldan bir blok veya kayıt seçin.
            </div>
          )}
        </div>
      </div>

      {/* Sağ: Kim kullanıyor */}
      <div
        style={{
          width: 264,
          flexShrink: 0,
          display: "flex",
          flexDirection: "column",
          minHeight: 0,
          borderLeft: "1px solid var(--border)",
          background: "var(--surface)",
        }}
      >
        <div
          style={{
            height: 36,
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            padding: "0 10px",
            borderBottom: "1px solid var(--border)",
            fontWeight: 600,
            color: "var(--text-strong)",
            fontSize: 13,
          }}
        >
          Kim kullanıyor
        </div>
        {xrefTarget && (
          <div
            className="mono"
            title={xrefTarget}
            style={{
              flexShrink: 0,
              padding: "5px 10px",
              fontSize: 11,
              color: "var(--muted)",
              borderBottom: "1px solid var(--border)",
              whiteSpace: "nowrap",
              overflow: "hidden",
              textOverflow: "ellipsis",
            }}
          >
            {xrefTarget}
          </div>
        )}
        <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "6px 0" }}>
          {!xrefTarget ? (
            <div style={{ padding: "10px 12px", fontSize: 12, color: "var(--muted)", lineHeight: 1.5 }}>
              Bir blok veya kayıt seçin — başvuruları burada listelenir.
            </div>
          ) : hitsLoading ? (
            <div style={{ padding: "10px 12px", display: "flex", alignItems: "center", gap: 7, color: "var(--muted)", fontSize: 12 }}>
              <Loader2 className="uw-dec-spin" size={14} />
              Aranıyor…
            </div>
          ) : hitsError !== null ? (
            <div style={{ padding: "10px 12px", color: "var(--error)", fontSize: 12, lineHeight: 1.5 }}>{hitsError}</div>
          ) : hits.length === 0 ? (
            <div style={{ padding: "10px 12px", fontSize: 12, color: "var(--muted)" }}>Başvuru bulunamadı</div>
          ) : (
            hits.map((hit, i) => (
              <button
                key={`${hit.blockLabel}-${hit.opName}-${i}`}
                type="button"
                title={`${hit.opName} — ${hit.blockLabel}`}
                onClick={() => applyBlockLabel(hit.blockLabel, hit.table || undefined)}
                className="uw-dec-row"
                style={{
                  width: "100%",
                  display: "flex",
                  flexDirection: "column",
                  gap: 2,
                  padding: "5px 10px",
                  borderRadius: 2,
                  border: "none",
                  background: "transparent",
                  cursor: "pointer",
                  textAlign: "left",
                  color: "var(--text)",
                }}
              >
                <span style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0 }}>
                  <span
                    style={{
                      fontSize: 10,
                      lineHeight: "16px",
                      padding: "0 5px",
                      borderRadius: 2,
                      background: "var(--btn-secondary)",
                      border: "1px solid var(--border)",
                      color: "var(--muted)",
                      flexShrink: 0,
                      fontWeight: 600,
                    }}
                  >
                    {hit.kind}
                  </span>
                  <span className="mono" style={{ fontSize: 12, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {hit.opName}
                  </span>
                </span>
                <span
                  className="mono"
                  style={{
                    fontSize: 11,
                    color: "var(--muted)",
                    paddingLeft: 2,
                    minWidth: 0,
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                >
                  {hit.blockLabel}
                </span>
              </button>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
