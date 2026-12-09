// Forge — kayıt ızgarası (salt-okur v1).
// Morgh's üslubu tablo görünümü: solda tablo seçici + arama, ortada ham
// kayıt değerleri, altta seçili kaydın JSON detayı. Düzenleme bu panelde
// yok; skaler alanlar (X3c) gelince buraya eklenecek. Kayıtlar şimdilik
// decompile çıktısından (listRecords) besleniyor; hedef UW IR'ı.

import React, { useEffect, useMemo, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Anvil, Copy, Loader2, Search, X } from "lucide-react";
import { api, inTauri, type RecordRow } from "../api";
import { useStudio } from "../store";

const ROW_CAP = 250;
const COL_CAP = 10;
const OBJECT_COL_CAP = 6;

const btnSecondary: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  padding: "5px 12px",
  fontSize: 12,
  fontWeight: 500,
  color: "var(--text)",
  background: "var(--btn-secondary)",
  border: "1px solid var(--widget-border)",
  borderRadius: 4,
  cursor: "pointer",
  whiteSpace: "nowrap",
};

const inputStyle: React.CSSProperties = {
  background: "var(--input-bg)",
  border: "1px solid var(--input-border)",
  borderRadius: 4,
  color: "var(--text)",
  outline: "none",
  padding: "5px 8px",
  fontSize: 12.5,
};

function cellText(v: unknown): string {
  if (v === null || v === undefined) return "";
  if (typeof v === "object") {
    let s: string | undefined;
    try {
      s = JSON.stringify(v);
    } catch {
      s = undefined;
    }
    if (s === undefined) return String(v);
    return s.length > 40 ? `${s.slice(0, 40)}…` : s;
  }
  return String(v);
}

function cellTitle(v: unknown): string {
  if (v === undefined) return "";
  try {
    return JSON.stringify(v) ?? String(v);
  } catch {
    return String(v);
  }
}

function prettyJson(v: unknown): string {
  try {
    return JSON.stringify(v, null, 2) ?? String(v);
  } catch {
    return String(v);
  }
}

type ColumnPlan =
  | { kind: "array"; count: number; extra: number }
  | { kind: "object"; keys: string[]; extra: number }
  | { kind: "scalar" }
  | { kind: "empty" };

function computeColumns(rows: RecordRow[]): ColumnPlan {
  if (rows.length === 0) return { kind: "empty" };
  const first =
    rows.find((r) => r.value !== null && r.value !== undefined) ?? rows[0];
  const v = first.value;
  if (Array.isArray(v)) {
    let maxLen = 0;
    for (const r of rows) {
      if (Array.isArray(r.value)) maxLen = Math.max(maxLen, r.value.length);
    }
    return {
      kind: "array",
      count: Math.min(maxLen, COL_CAP),
      extra: maxLen - COL_CAP,
    };
  }
  if (v !== null && typeof v === "object") {
    const seen: string[] = [];
    for (const r of rows) {
      if (r.value !== null && typeof r.value === "object" && !Array.isArray(r.value)) {
        for (const k of Object.keys(r.value as Record<string, unknown>)) {
          if (!seen.includes(k)) seen.push(k);
        }
      }
    }
    return {
      kind: "object",
      keys: seen.slice(0, OBJECT_COL_CAP),
      extra: Math.max(0, seen.length - OBJECT_COL_CAP),
    };
  }
  return { kind: "scalar" };
}

function cellAt(row: RecordRow, plan: ColumnPlan, index: number): unknown {
  if (plan.kind === "array") {
    return Array.isArray(row.value) ? row.value[index] : undefined;
  }
  if (plan.kind === "object") {
    const key = plan.keys[index];
    if (key === undefined) return undefined;
    if (row.value !== null && typeof row.value === "object" && !Array.isArray(row.value)) {
      return (row.value as Record<string, unknown>)[key];
    }
    return undefined;
  }
  if (plan.kind === "scalar") return row.value;
  return undefined;
}

function valueColumnCount(plan: ColumnPlan): number {
  if (plan.kind === "array") return plan.count;
  if (plan.kind === "object") return plan.keys.length;
  if (plan.kind === "scalar") return 1;
  return 0;
}

function valueColumnLabel(plan: ColumnPlan, index: number): string {
  if (plan.kind === "array") return `v${index}`;
  if (plan.kind === "object") return plan.keys[index] ?? "";
  return "değer";
}

export default function ForgePanel(_props: IDockviewPanelProps) {
  const store = useStudio();
  const [table, setTable] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [rows, setRows] = useState<RecordRow[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);

  const tablesWithRecords = useMemo<Array<[string, number]>>(
    () =>
      store.mod
        ? Object.entries(store.mod.tables)
            .filter(([, t]) => t.records.length > 0)
            .map(([name, t]) => [name, t.records.length] as [string, number])
        : [],
    [store.mod],
  );

  const defaultTable = useMemo<string | null>(() => {
    const names = tablesWithRecords.map(([n]) => n);
    if (names.includes("troops")) return "troops";
    if (names.includes("items")) return "items";
    return names[0] ?? null;
  }, [tablesWithRecords]);

  const effectiveTable =
    table !== null && tablesWithRecords.some(([n]) => n === table)
      ? table
      : defaultTable;

  const modFolder = store.mod?.folder ?? null;

  useEffect(() => {
    setSelectedId(null);
  }, [effectiveTable, modFolder]);

  useEffect(() => {
    if (!effectiveTable) {
      setRows([]);
      setLoading(false);
      return;
    }
    if (!inTauri) {
      setRows([]);
      setError(
        "Tarayıcı modunda kayıtlar yüklenemez — uygulamayı masaüstü sürümünde açın.",
      );
      setLoading(false);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);
    api
      .listRecords(effectiveTable)
      .then((r) => {
        if (!cancelled) setRows(Array.isArray(r) ? r : []);
      })
      .catch((e: unknown) => {
        if (!cancelled) {
          setRows([]);
          setError(`Kayıtlar yüklenemedi: ${String(e)}`);
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [effectiveTable, modFolder, reloadKey]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return rows;
    return rows.filter((r) => r.id.toLowerCase().includes(q));
  }, [rows, search]);

  const visible = filtered.slice(0, ROW_CAP);
  const plan = useMemo(() => computeColumns(rows), [rows]);
  const colCount = valueColumnCount(plan);
  const planExtra =
    plan.kind === "array" || plan.kind === "object" ? plan.extra : 0;

  const selected = useMemo(
    () => rows.find((r) => r.id === selectedId) ?? null,
    [rows, selectedId],
  );

  const copySelected = async () => {
    if (!selected) return;
    const id = selected.id;
    try {
      await navigator.clipboard.writeText(id);
      store.pushConsole("Panoya kopyalandı: " + id);
    } catch (e) {
      store.pushConsole(
        `Panoya kopyalanamadı (${String(e)}): ${id}`,
      );
    }
  };

  const rootStyle: React.CSSProperties = {
    display: "flex",
    flexDirection: "column",
    height: "100%",
    background: "var(--bg)",
    color: "var(--text)",
    overflow: "hidden",
  };

  const styleTag = (
    <style>{`
      .uw-forge-row:hover { background: var(--surface-hover); }
      .uw-forge-row[data-selected="true"] { background: var(--list-selected); }
      .uw-forge-btn-secondary:hover { background: var(--btn-secondary-hover); }
      .uw-forge-btn-primary:hover { background: var(--accent-hover); }
      @keyframes uw-forge-spin { to { transform: rotate(360deg); } }
      .uw-forge-spin { animation: uw-forge-spin 0.9s linear infinite; }
    `}</style>
  );

  if (!store.mod) {
    return (
      <div style={rootStyle}>
        {styleTag}
        <div
          style={{
            flex: 1,
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            gap: 12,
            padding: 32,
            textAlign: "center",
          }}
        >
          <Anvil size={44} strokeWidth={1.2} style={{ color: "var(--faint)" }} />
          <div
            style={{
              fontSize: 15,
              fontWeight: 600,
              color: "var(--text-strong)",
            }}
          >
            Kayıt ızgarası
          </div>
          <p
            style={{
              margin: 0,
              maxWidth: 420,
              fontSize: 12.5,
              lineHeight: 1.6,
              color: "var(--muted)",
            }}
          >
            Kayıt ızgarası için önce decompile edilmiş bir mod klasörü açın.
          </p>
          <button
            type="button"
            className="uw-forge-btn-primary"
            onClick={() => void store.openFolderDialog()}
            style={{
              ...btnSecondary,
              background: "var(--accent)",
              border: "1px solid var(--accent)",
              color: "#fff",
              padding: "7px 16px",
              fontSize: 13,
            }}
          >
            Mod klasörü aç
          </button>
        </div>
      </div>
    );
  }

  const mod = store.mod;

  return (
    <div style={rootStyle}>
      {styleTag}

      {/* Araç çubuğu */}
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 10,
          flexWrap: "wrap",
          padding: "8px 12px",
          borderBottom: "1px solid var(--border)",
          background: "var(--chrome)",
          flexShrink: 0,
        }}
      >
        <select
          value={effectiveTable ?? ""}
          onChange={(e) => setTable(e.target.value)}
          disabled={tablesWithRecords.length === 0}
          style={{ ...inputStyle, minWidth: 170 }}
          title="Tablo seç"
        >
          {tablesWithRecords.map(([name, n]) => (
            <option key={name} value={name}>
              {`${name} (${n})`}
            </option>
          ))}
        </select>

        <div style={{ position: "relative" }}>
          <Search
            size={13}
            style={{
              position: "absolute",
              left: 8,
              top: "50%",
              transform: "translateY(-50%)",
              color: "var(--faint)",
              pointerEvents: "none",
            }}
          />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Kayıt ara (id)"
            style={{ ...inputStyle, paddingLeft: 27, width: 210 }}
          />
        </div>

        <span
          style={{
            marginLeft: "auto",
            fontSize: 11,
            lineHeight: 1.45,
            color: "var(--muted)",
            border: "1px solid var(--border)",
            background: "var(--surface)",
            borderRadius: 999,
            padding: "4px 10px",
            maxWidth: 480,
          }}
        >
          {
            "Salt-okur v1 — düzenleme, skaler alanlar (X3c) ile gelecek; kayıtlar UW IR'ından beslenecek."
          }
        </span>
      </div>

      {/* Gövde */}
      {tablesWithRecords.length === 0 ? (
        <div
          style={{
            flex: 1,
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            gap: 8,
            padding: 32,
            textAlign: "center",
          }}
        >
          <Anvil size={36} strokeWidth={1.2} style={{ color: "var(--faint)" }} />
          <div style={{ color: "var(--muted)", fontSize: 12.5 }}>
            Bu modda kayıt içeren tablo bulunamadı.
          </div>
          <div
            className="mono"
            style={{
              color: "var(--faint)",
              fontSize: 11,
              maxWidth: 560,
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
          >
            {mod.folder}
          </div>
        </div>
      ) : (
        <>
          <div style={{ flex: 1, overflow: "auto", minHeight: 0 }}>
            {loading ? (
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  gap: 10,
                  padding: 40,
                  color: "var(--muted)",
                  fontSize: 12.5,
                }}
              >
                <Loader2 size={16} className="uw-forge-spin" />
                Kayıtlar yükleniyor…
              </div>
            ) : error ? (
              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  alignItems: "center",
                  gap: 10,
                  padding: 40,
                  textAlign: "center",
                }}
              >
                <AlertTriangle size={28} style={{ color: "var(--error)" }} />
                <div
                  style={{
                    color: "var(--muted)",
                    fontSize: 12.5,
                    maxWidth: 480,
                    lineHeight: 1.6,
                    overflowWrap: "anywhere",
                  }}
                >
                  {error}
                </div>
                <button
                  type="button"
                  className="uw-forge-btn-secondary"
                  style={btnSecondary}
                  onClick={() => setReloadKey((k) => k + 1)}
                >
                  Yeniden dene
                </button>
              </div>
            ) : (
              <>
                <table
                  style={{
                    width: "100%",
                    borderCollapse: "collapse",
                    fontFamily: '"Cascadia Code", Consolas, monospace',
                    fontSize: 12,
                  }}
                >
                  <thead>
                    <tr>
                      <th
                        style={{
                          position: "sticky",
                          top: 0,
                          zIndex: 1,
                          background: "var(--chrome)",
                          color: "var(--muted)",
                          textAlign: "right",
                          padding: "6px 10px",
                          borderBottom: "1px solid var(--border-strong)",
                          fontWeight: 600,
                          whiteSpace: "nowrap",
                          width: 52,
                        }}
                      >
                        #
                      </th>
                      <th
                        style={{
                          position: "sticky",
                          top: 0,
                          zIndex: 1,
                          background: "var(--chrome)",
                          color: "var(--muted)",
                          textAlign: "left",
                          padding: "6px 10px",
                          borderBottom: "1px solid var(--border-strong)",
                          fontWeight: 600,
                          whiteSpace: "nowrap",
                        }}
                      >
                        id
                      </th>
                      {Array.from({ length: colCount }, (_, i) => (
                        <th
                          key={i}
                          style={{
                            position: "sticky",
                            top: 0,
                            zIndex: 1,
                            background: "var(--chrome)",
                            color: "var(--muted)",
                            textAlign: "left",
                            padding: "6px 10px",
                            borderBottom: "1px solid var(--border-strong)",
                            fontWeight: 600,
                            whiteSpace: "nowrap",
                          }}
                        >
                          {valueColumnLabel(plan, i)}
                        </th>
                      ))}
                      {planExtra > 0 && (
                        <th
                          style={{
                            position: "sticky",
                            top: 0,
                            zIndex: 1,
                            background: "var(--chrome)",
                            color: "var(--faint)",
                            textAlign: "left",
                            padding: "6px 10px",
                            borderBottom: "1px solid var(--border-strong)",
                            fontWeight: 400,
                            fontSize: 11,
                            whiteSpace: "nowrap",
                          }}
                        >
                          {`+${planExtra} sütun daha`}
                        </th>
                      )}
                    </tr>
                  </thead>
                  <tbody>
                    {visible.map((row, idx) => {
                      const isSelected = row.id === selectedId;
                      return (
                        <tr
                          key={`${row.id}-${idx}`}
                          className="uw-forge-row"
                          data-selected={isSelected ? "true" : "false"}
                          onClick={() => setSelectedId(row.id)}
                          style={{
                            cursor: "pointer",
                            borderBottom: "1px solid var(--border)",
                          }}
                        >
                          <td
                            style={{
                              padding: "5px 10px",
                              textAlign: "right",
                              color: "var(--faint)",
                              whiteSpace: "nowrap",
                            }}
                          >
                            {idx + 1}
                          </td>
                          <td
                            title={row.id}
                            style={{
                              padding: "5px 10px",
                              color: "var(--text-strong)",
                              fontWeight: 500,
                              maxWidth: 280,
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                              whiteSpace: "nowrap",
                            }}
                          >
                            {row.id}
                          </td>
                          {Array.from({ length: colCount }, (_, ci) => {
                            const cell = cellAt(row, plan, ci);
                            return (
                              <td
                                key={ci}
                                title={cellTitle(cell)}
                                style={{
                                  padding: "5px 10px",
                                  color: "var(--text)",
                                  maxWidth: 220,
                                  overflow: "hidden",
                                  textOverflow: "ellipsis",
                                  whiteSpace: "nowrap",
                                }}
                              >
                                {cellText(cell)}
                              </td>
                            );
                          })}
                          {planExtra > 0 && <td style={{ padding: "5px 10px" }} />}
                        </tr>
                      );
                    })}
                    {visible.length === 0 && (
                      <tr>
                        <td
                          colSpan={2 + colCount + (planExtra > 0 ? 1 : 0)}
                          style={{
                            padding: "32px 16px",
                            textAlign: "center",
                            color: "var(--muted)",
                            fontFamily: '"Inter", "Segoe UI", system-ui, sans-serif',
                            fontSize: 12.5,
                          }}
                        >
                          {search.trim()
                            ? `“${search.trim()}” ile eşleşen kayıt yok.`
                            : "Kayıt bulunamadı."}
                        </td>
                      </tr>
                    )}
                  </tbody>
                </table>

                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 12,
                    flexWrap: "wrap",
                    padding: "8px 12px",
                    color: "var(--muted)",
                    fontSize: 11.5,
                    borderTop: "1px solid var(--border)",
                    background: "var(--chrome)",
                  }}
                >
                  <span>
                    {filtered.length} / {rows.length} kayıt
                    {effectiveTable ? ` · ${effectiveTable}` : ""}
                  </span>
                  {filtered.length > ROW_CAP && (
                    <span style={{ marginLeft: "auto", color: "var(--faint)" }}>
                      {`… ve ${filtered.length - ROW_CAP} kayıt daha — aramayı daraltın`}
                    </span>
                  )}
                </div>
              </>
            )}
          </div>

          {/* Detay şeridi */}
          {selected && (
            <div
              style={{
                height: 180,
                flexShrink: 0,
                display: "flex",
                flexDirection: "column",
                borderTop: "1px solid var(--border-strong)",
                background: "var(--surface)",
              }}
            >
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 10,
                  padding: "7px 12px",
                  borderBottom: "1px solid var(--border)",
                  flexShrink: 0,
                }}
              >
                <span
                  className="mono"
                  style={{
                    fontSize: 15,
                    fontWeight: 600,
                    color: "var(--text-strong)",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                    maxWidth: 420,
                  }}
                >
                  {selected.id}
                </span>
                <span
                  className="mono"
                  style={{ fontSize: 11, color: "var(--muted)" }}
                >
                  {effectiveTable ?? ""}
                </span>
                <span style={{ marginLeft: "auto" }} />
                <button
                  type="button"
                  className="uw-forge-btn-secondary"
                  style={btnSecondary}
                  onClick={() => void copySelected()}
                  title="Kaydı değil, yalnızca id metnini panoya kopyalar"
                >
                  <Copy size={13} />
                  Panoya kopyala
                </button>
                <button
                  type="button"
                  className="uw-forge-btn-secondary"
                  style={{ ...btnSecondary, padding: "5px 8px" }}
                  onClick={() => setSelectedId(null)}
                  title="Kapat"
                  aria-label="Detayı kapat"
                >
                  <X size={13} />
                </button>
              </div>
              <pre
                className="mono"
                style={{
                  flex: 1,
                  overflow: "auto",
                  margin: 0,
                  padding: "10px 12px",
                  fontSize: 12,
                  lineHeight: 1.55,
                  color: "var(--text)",
                  minHeight: 0,
                }}
              >
                {prettyJson(selected.value)}
              </pre>
            </div>
          )}
        </>
      )}
    </div>
  );
}
