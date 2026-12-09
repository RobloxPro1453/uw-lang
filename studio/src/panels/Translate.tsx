// Çeviri — strings/kayıt metin tarayıcısı (salt-okur v1). Tablo seçimi,
// id/metin araması, durum (boş/dolu) çipleri ve satır detayı; panoya kopyalama
// var, düzenleme sonraki adımda (kayıtlar UW IR'ından yazılacak).

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Check, Copy, Languages, Loader2, Search } from "lucide-react";
import { api, inTauri, type RecordRow } from "../api";
import { useStudio } from "../store";

const ROW_CAP = 300;
const OBJECT_PREVIEW_MAX = 160;

function cellToText(cell: unknown): string {
  if (typeof cell === "string") return cell;
  if (cell === null || cell === undefined) return "";
  if (typeof cell === "number" || typeof cell === "boolean" || typeof cell === "bigint") {
    return String(cell);
  }
  try {
    return JSON.stringify(cell) ?? "";
  } catch {
    return String(cell);
  }
}

/** Value'yu düz metne çevirir: string kendisi, dizi hücrelerin " · " birleşimi
 *  (boş hücreler atılır; iç içe dizi/obje hücreler sıkışık JSON olur),
 *  obje sıkışık JSON, sayı/boole String, null/undefined "". */
function valueToText(value: unknown): string {
  if (typeof value === "string") return value;
  if (Array.isArray(value)) {
    return value.map(cellToText).filter((t) => t.trim().length > 0).join(" · ");
  }
  if (value === null || value === undefined) return "";
  if (typeof value === "number" || typeof value === "boolean" || typeof value === "bigint") {
    return String(value);
  }
  try {
    return JSON.stringify(value) ?? "";
  } catch {
    return String(value);
  }
}

function previewText(value: unknown): string {
  // Dizi dışındaki objelerde JSON önizlemesini kısalt (tam metin title'da).
  if (value !== null && typeof value === "object" && !Array.isArray(value)) {
    const full = cellToText(value);
    return full.length > OBJECT_PREVIEW_MAX ? `${full.slice(0, OBJECT_PREVIEW_MAX)}…` : full;
  }
  return valueToText(value);
}

function isEmptyValue(value: unknown): boolean {
  if (value === null || value === undefined) return true;
  if (typeof value === "string") return value.trim() === "";
  if (Array.isArray(value)) return value.every((cell) => isEmptyValue(cell));
  if (typeof value === "object") return Object.keys(value).length === 0;
  return false;
}

function prettyValue(value: unknown): string {
  try {
    return JSON.stringify(value, null, 2) ?? "";
  } catch {
    return String(value);
  }
}

function StatusChip({ empty }: { empty: boolean }) {
  return (
    <span
      style={{
        display: "inline-block",
        fontSize: 11,
        lineHeight: "16px",
        padding: "0 6px",
        borderRadius: 2,
        border: "1px solid var(--border)",
        background: "var(--btn-secondary)",
        color: empty ? "var(--warning)" : "var(--muted)",
        fontWeight: 600,
        whiteSpace: "nowrap",
      }}
    >
      {empty ? "boş" : "dolu"}
    </span>
  );
}

const copyBtnStyle: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 5,
  height: 26,
  padding: "0 9px",
  borderRadius: 2,
  border: "1px solid var(--widget-border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12,
  flexShrink: 0,
};

export default function TranslatePanel(props: IDockviewPanelProps) {
  const store = useStudio();
  const mod = store.mod;
  const modFolder = mod?.folder ?? null;
  const rawParamTable = (props.params as { table?: unknown } | undefined)?.table;
  const paramTable = typeof rawParamTable === "string" && rawParamTable.length > 0 ? rawParamTable : null;

  const [selectedTable, setSelectedTable] = useState<string | null>(null);
  const [records, setRecords] = useState<RecordRow[]>([]);
  const [loading, setLoading] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [reloadNonce, setReloadNonce] = useState(0);
  const [query, setQuery] = useState("");
  const [selectedRow, setSelectedRow] = useState<RecordRow | null>(null);
  const [copiedKind, setCopiedKind] = useState<"id" | "text" | null>(null);
  const copiedTimer = useRef<number | undefined>(undefined);

  useEffect(() => {
    return () => window.clearTimeout(copiedTimer.current);
  }, []);

  // Mod değişince seçim/arama sıfırlanır.
  useEffect(() => {
    setSelectedTable(null);
    setQuery("");
    setSelectedRow(null);
    setCopiedKind(null);
  }, [modFolder]);

  const tableNames = useMemo(() => {
    if (!mod) return [];
    return Object.keys(mod.tables).filter((t) => mod.tables[t].records.length > 0);
  }, [mod]);

  const effectiveTable: string | null =
    selectedTable !== null && tableNames.includes(selectedTable)
      ? selectedTable
      : paramTable !== null && tableNames.includes(paramTable)
        ? paramTable
        : tableNames.includes("strings")
          ? "strings"
          : (tableNames[0] ?? null);

  // Tablo (ya da mod) değişince kayıtları yeniden çek; geç yanıtlar iptal edilir.
  useEffect(() => {
    if (!mod || !inTauri || !effectiveTable) {
      setRecords([]);
      setLoading(false);
      setLoadError(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setLoadError(null);
    setRecords([]);
    setSelectedRow(null);
    api
      .listRecords(effectiveTable)
      .then((rows) => {
        if (!cancelled) setRecords(Array.isArray(rows) ? rows : []);
      })
      .catch((e: unknown) => {
        if (!cancelled) setLoadError(String(e));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [mod, effectiveTable, reloadNonce]);

  const stats = useMemo(() => {
    let empty = 0;
    const ids = new Set<string>();
    for (const r of records) {
      ids.add(r.id);
      if (isEmptyValue(r.value)) empty += 1;
    }
    return { total: records.length, empty, unique: ids.size };
  }, [records]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return records;
    return records.filter(
      (r) => r.id.toLowerCase().includes(q) || valueToText(r.value).toLowerCase().includes(q),
    );
  }, [records, query]);

  const visible = filtered.slice(0, ROW_CAP);

  const copyToClipboard = useCallback(
    async (kind: "id" | "text", text: string, id: string) => {
      try {
        await navigator.clipboard.writeText(text);
        setCopiedKind(kind);
        store.pushConsole(`Panoya kopyalandı: ${id}`);
        window.clearTimeout(copiedTimer.current);
        copiedTimer.current = window.setTimeout(() => setCopiedKind(null), 1500);
      } catch {
        store.pushConsole(`Panoya kopyalanamadı: ${id}`);
      }
    },
    [store],
  );

  const changeTable = useCallback((table: string) => {
    setSelectedTable(table);
    setQuery("");
    setSelectedRow(null);
    setCopiedKind(null);
  }, []);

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
            maxWidth: 420,
            textAlign: "center",
            background: "var(--surface)",
            border: "1px solid var(--border)",
            borderRadius: 6,
            padding: "28px 24px",
            boxShadow: "0 4px 20px var(--shadow)",
          }}
        >
          <Languages size={32} style={{ color: "var(--faint)", marginBottom: 12 }} />
          <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.5, marginBottom: 16 }}>
            Çeviri tablosu için decompile edilmiş bir mod klasörü açın.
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
            Mod klasörü aç
          </button>
        </div>
      </div>
    );
  }

  if (!inTauri) {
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
        <div style={{ maxWidth: 420, textAlign: "center" }}>
          <Languages size={28} style={{ color: "var(--faint)", marginBottom: 10 }} />
          <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.5 }}>
            Çeviri tablosu masaüstü uygulamasında açılır — kayıtlar tarayıcı modunda yüklenemez.
          </div>
        </div>
      </div>
    );
  }

  if (tableNames.length === 0) {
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
        <div style={{ maxWidth: 420, textAlign: "center" }}>
          <Languages size={28} style={{ color: "var(--faint)", marginBottom: 10 }} />
          <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.5 }}>
            Açık modda kayıt içeren tablo görünmüyor.
          </div>
        </div>
      </div>
    );
  }

  const selectedEmpty = selectedRow ? isEmptyValue(selectedRow.value) : false;
  const selectedText = selectedRow ? valueToText(selectedRow.value) : "";

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        background: "var(--bg)",
        color: "var(--text)",
        overflow: "hidden",
      }}
    >
      <style>{`
        @keyframes uw-tr-spin{to{transform:rotate(360deg)}}
        .uw-tr-spin{animation:uw-tr-spin 1s linear infinite}
        .uw-tr-row:not(.uw-tr-selected):hover{background:var(--surface-hover)}
      `}</style>

      {/* Başlık + salt-okur rozeti */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          flexWrap: "wrap",
          gap: 8,
          padding: "7px 10px",
          background: "var(--chrome)",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <Languages size={15} style={{ color: "var(--muted)", flexShrink: 0 }} />
        <span style={{ fontWeight: 600, color: "var(--text-strong)", fontSize: 13 }}>Çeviri</span>
        <span
          title="Salt-okur v1: çeviri düzenleme sonraki adımda (kayıtlar UW IR'ından yazılacak)."
          style={{
            fontSize: 11,
            lineHeight: "18px",
            padding: "0 7px",
            borderRadius: 2,
            border: "1px solid var(--border-strong)",
            background: "var(--btn-secondary)",
            color: "var(--warning)",
            minWidth: 0,
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
            maxWidth: "100%",
          }}
        >
          Salt-okur v1: çeviri düzenleme sonraki adımda (kayıtlar UW IR'ından yazılacak).
        </span>
      </div>

      {/* Tablo seçimi + arama */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "8px 10px 6px",
          flexWrap: "wrap",
        }}
      >
        <label htmlFor="uw-tr-table" style={{ fontSize: 12, color: "var(--muted)", flexShrink: 0 }}>
          Tablo
        </label>
        <select
          id="uw-tr-table"
          aria-label="Çeviri tablosu"
          value={effectiveTable ?? ""}
          onChange={(e) => changeTable(e.target.value)}
          style={{
            height: 28,
            minWidth: 170,
            maxWidth: 260,
            padding: "0 6px",
            borderRadius: 2,
            border: "1px solid var(--input-border)",
            background: "var(--input-bg)",
            color: "var(--text)",
            fontSize: 12,
            outline: "none",
          }}
        >
          {tableNames.map((t) => (
            <option key={t} value={t}>
              {t} ({mod.tables[t].records.length.toLocaleString("tr-TR")} kayıt)
            </option>
          ))}
        </select>

        <div style={{ position: "relative", flex: "1 1 200px", maxWidth: 460, minWidth: 160 }}>
          <Search
            size={14}
            style={{ position: "absolute", left: 8, top: "50%", transform: "translateY(-50%)", color: "var(--faint)", pointerEvents: "none" }}
          />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="id veya metin ara…"
            aria-label="id veya metin ara"
            spellCheck={false}
            style={{
              width: "100%",
              height: 28,
              padding: "0 10px 0 28px",
              borderRadius: 2,
              border: "1px solid var(--input-border)",
              background: "var(--input-bg)",
              color: "var(--text)",
              fontSize: 12,
              outline: "none",
            }}
          />
        </div>
      </div>

      {/* İstatistik çipleri */}
      <div style={{ flexShrink: 0, display: "flex", gap: 6, flexWrap: "wrap", padding: "0 10px 8px" }}>
        {[
          { label: "Toplam kayıt", value: stats.total },
          { label: "Boş metin", value: stats.empty },
          { label: "Benzersiz id", value: stats.unique },
        ].map((chip) => (
          <span
            key={chip.label}
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: 6,
              fontSize: 11,
              lineHeight: "18px",
              padding: "0 7px",
              borderRadius: 2,
              border: "1px solid var(--border)",
              background: "var(--surface)",
              color: "var(--muted)",
              whiteSpace: "nowrap",
            }}
          >
            {chip.label}
            <span style={{ color: "var(--text-strong)", fontWeight: 600, fontVariantNumeric: "tabular-nums" }}>
              {loading ? "…" : chip.value.toLocaleString("tr-TR")}
            </span>
          </span>
        ))}
      </div>

      {/* Izgara */}
      <div style={{ flex: 1, minHeight: 0, overflow: "auto", borderTop: "1px solid var(--border)" }}>
        {loading && records.length === 0 ? (
          <div style={{ padding: 16, display: "flex", alignItems: "center", gap: 8, color: "var(--muted)", fontSize: 13 }}>
            <Loader2 className="uw-tr-spin" size={16} />
            Kayıtlar yükleniyor…
          </div>
        ) : loadError !== null ? (
          <div style={{ padding: 16 }}>
            <div style={{ color: "var(--error)", fontSize: 13, lineHeight: 1.5, marginBottom: 10 }}>
              Kayıtlar yüklenemedi: {loadError}
            </div>
            <button type="button" onClick={() => setReloadNonce((n) => n + 1)} style={copyBtnStyle}>
              Tekrar dene
            </button>
          </div>
        ) : records.length === 0 ? (
          <div style={{ padding: 16, fontSize: 13, color: "var(--muted)" }}>Bu tabloda kayıt yok.</div>
        ) : filtered.length === 0 ? (
          <div style={{ padding: 16, fontSize: 13, color: "var(--muted)" }}>Aramayla eşleşen kayıt yok.</div>
        ) : (
          <>
            <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 13 }}>
              <colgroup>
                <col style={{ width: 280 }} />
                <col />
                <col style={{ width: 84 }} />
              </colgroup>
              <thead>
                <tr>
                  {["id", "metin", "durum"].map((h) => (
                    <th
                      key={h}
                      style={{
                        position: "sticky",
                        top: 0,
                        zIndex: 1,
                        textAlign: "left",
                        fontSize: 11,
                        fontWeight: 600,
                        textTransform: "uppercase",
                        letterSpacing: "0.04em",
                        color: "var(--faint)",
                        background: "var(--chrome)",
                        borderBottom: "1px solid var(--border)",
                        padding: "5px 10px",
                      }}
                    >
                      {h}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {visible.map((row, i) => {
                  const empty = isEmptyValue(row.value);
                  const isSel = selectedRow === row;
                  return (
                    <tr
                      key={`${row.id}#${i}`}
                      onClick={() => {
                        setSelectedRow(row);
                        setCopiedKind(null);
                      }}
                      className={`uw-tr-row${isSel ? " uw-tr-selected" : ""}`}
                      style={{
                        cursor: "pointer",
                        borderBottom: "1px solid var(--border)",
                        background: isSel ? "var(--list-selected)" : undefined,
                      }}
                    >
                      <td
                        className="mono"
                        title={row.id}
                        style={{
                          fontSize: 12,
                          color: "var(--link)",
                          padding: "4px 10px",
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          maxWidth: 280,
                        }}
                      >
                        {row.id}
                      </td>
                      <td
                        title={valueToText(row.value)}
                        style={{
                          fontSize: 13,
                          color: empty ? "var(--faint)" : "var(--text)",
                          padding: "4px 10px",
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          maxWidth: 0,
                        }}
                      >
                        {previewText(row.value) || "—"}
                      </td>
                      <td style={{ padding: "4px 10px", whiteSpace: "nowrap" }}>
                        <StatusChip empty={empty} />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            {filtered.length > ROW_CAP && (
              <div style={{ padding: "7px 10px", fontSize: 12, color: "var(--muted)", fontStyle: "italic" }}>
                … ve {(filtered.length - ROW_CAP).toLocaleString("tr-TR")} kayıt daha — aramayı daraltın
              </div>
            )}
          </>
        )}
      </div>

      {/* Satır detayı */}
      {selectedRow && (
        <div
          style={{
            flexShrink: 0,
            height: 170,
            display: "flex",
            flexDirection: "column",
            borderTop: "1px solid var(--border)",
            background: "var(--surface)",
          }}
        >
          <div
            style={{
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 8,
              padding: "7px 10px",
              borderBottom: "1px solid var(--border)",
            }}
          >
            <span
              className="mono"
              title={selectedRow.id}
              style={{
                fontSize: 15,
                fontWeight: 600,
                color: "var(--text-strong)",
                minWidth: 0,
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {selectedRow.id}
            </span>
            <span className="mono" style={{ fontSize: 11, color: "var(--faint)", flexShrink: 0 }}>
              {effectiveTable}
            </span>
            <StatusChip empty={selectedEmpty} />
            <span style={{ flex: 1 }} />
            <button
              type="button"
              title="Kimliği kopyala"
              onClick={() => void copyToClipboard("id", selectedRow.id, selectedRow.id)}
              style={copyBtnStyle}
            >
              {copiedKind === "id" ? <Check size={13} /> : <Copy size={13} />}
              Kimliği kopyala
            </button>
            <button
              type="button"
              title="Metni kopyala"
              disabled={selectedText.length === 0}
              onClick={() => void copyToClipboard("text", selectedText, selectedRow.id)}
              style={{
                ...copyBtnStyle,
                color: selectedText.length === 0 ? "var(--faint)" : "var(--text)",
                cursor: selectedText.length === 0 ? "default" : "pointer",
              }}
            >
              {copiedKind === "text" ? <Check size={13} /> : <Copy size={13} />}
              Metni kopyala
            </button>
          </div>
          <pre
            className="mono"
            style={{
              flex: 1,
              minHeight: 0,
              margin: 0,
              padding: "8px 12px",
              overflow: "auto",
              fontSize: 12,
              lineHeight: 1.5,
              color: "var(--text)",
              whiteSpace: "pre",
              userSelect: "text",
            }}
          >
            {prettyValue(selectedRow.value)}
          </pre>
        </div>
      )}
    </div>
  );
}
