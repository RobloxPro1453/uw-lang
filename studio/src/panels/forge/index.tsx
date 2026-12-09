// Forge — kayıt ızgarası (salt-okur v1).
// Morgh's üslubu tablo görünümü: solda tablo seçici + arama, ortada ham
// kayıt değerleri, altta seçili kaydın JSON detayı. Düzenleme bu panelde
// yok; skaler alanlar (X3c) gelince buraya eklenecek. Kayıtlar şimdilik
// decompile çıktısından (listRecords) besleniyor; hedef UW IR'ı.

import React, { useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Anvil, Copy, Loader2, Search, X } from "lucide-react";
import { api, inTauri, type RecordRow } from "../../api";
import { useStudio } from "../../store";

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

/** Clipboard with a fallback: navigator.clipboard is absent/denied in some
 *  WebView contexts, so retry via a temporary textarea + execCommand. */
async function copyTextToClipboard(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
    throw new Error("clipboard API yok");
  } catch {
    /* fall through to the textarea fallback */
  }
  let ta: HTMLTextAreaElement | null = null;
  try {
    ta = document.createElement("textarea");
    ta.value = text;
    ta.readOnly = true;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    return document.execCommand("copy");
  } catch {
    return false;
  } finally {
    ta?.remove();
  }
}

/** Küçük-arama metni: id + değerin ilk parçaları (büyük değerlerde perf için kırpılır). */
function rowSearchText(row: RecordRow): string {
  const parts = [row.id.toLowerCase()];
  const v = row.value;
  if (typeof v === "string") {
    parts.push(v.slice(0, 300).toLowerCase());
  } else if (Array.isArray(v)) {
    parts.push(v.slice(0, 20).map((c) => cellText(c)).join(" ").slice(0, 400).toLowerCase());
  } else if (v !== null && typeof v === "object") {
    parts.push(cellText(v).toLowerCase());
  } else if (v !== null && v !== undefined) {
    parts.push(String(v).toLowerCase());
  }
  return parts.join("\n");
}

const COLUMN_SAMPLE_CAP = 600;

type ColumnPlan =
  | { kind: "array"; count: number; extra: number }
  | { kind: "object"; keys: string[]; extra: number }
  | { kind: "scalar" }
  | { kind: "empty" };

function computeColumns(rows: RecordRow[]): ColumnPlan {
  if (rows.length === 0) return { kind: "empty" };
  // Sütun planı yalnız görünür dilime (ROW_CAP) lazım; tüm tabloda taramak
  // (maxLen / anahtar birliği) büyük tablolarda her yüklemede O(n) gereksiz iş.
  const sample = rows.length > COLUMN_SAMPLE_CAP ? rows.slice(0, COLUMN_SAMPLE_CAP) : rows;
  const first =
    sample.find((r) => r.value !== null && r.value !== undefined) ?? sample[0];
  const v = first.value;
  if (Array.isArray(v)) {
    let maxLen = 0;
    for (const r of sample) {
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
    for (const r of sample) {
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

const NATIVE_HINT =
  "İpucu: Native tabloları için oyunun Native/ModuleSystem klasörünü (kökte .txt dosyaları olan) açın; kayıtlar decompile çıktısıyla görünür. UW projesi açarsanız kayıtlar .uw kaynaklarından okunur.";

function ForgeEmptyState(props: {
  title: string;
  message: string;
  path?: string | null;
  showDecompile: boolean;
  showRetry: boolean;
  onOpenFolder: () => void;
  onDecompile: () => void;
  onRetry: () => void;
}) {
  return (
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
      <div style={{ fontSize: 15, fontWeight: 600, color: "var(--text-strong)" }}>
        {props.title}
      </div>
      <p
        style={{
          margin: 0,
          maxWidth: 460,
          fontSize: 12.5,
          lineHeight: 1.6,
          color: "var(--muted)",
          overflowWrap: "anywhere",
        }}
      >
        {props.message}
      </p>
      {props.path && (
        <div
          className="mono"
          title={props.path}
          style={{
            color: "var(--faint)",
            fontSize: 11,
            maxWidth: 560,
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
          }}
        >
          {props.path}
        </div>
      )}
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap", justifyContent: "center" }}>
        {props.showDecompile && (
          <button
            type="button"
            className="uw-forge-btn-primary"
            onClick={props.onDecompile}
            style={{
              ...btnSecondary,
              background: "var(--accent)",
              border: "1px solid var(--accent)",
              color: "#fff",
              padding: "7px 16px",
              fontSize: 13,
            }}
          >
            Decompile et
          </button>
        )}
        <button
          type="button"
          className="uw-forge-btn-secondary"
          onClick={props.onOpenFolder}
          style={props.showDecompile ? btnSecondary : {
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
        {props.showRetry && (
          <button
            type="button"
            className="uw-forge-btn-secondary"
            style={btnSecondary}
            onClick={props.onRetry}
          >
            Yeniden dene
          </button>
        )}
      </div>
      <p style={{ margin: 0, maxWidth: 460, fontSize: 11.5, lineHeight: 1.55, color: "var(--faint)" }}>
        {NATIVE_HINT}
      </p>
    </div>
  );
}

export default function ForgePanel(_props: IDockviewPanelProps) {
  const store = useStudio();
  const [table, setTable] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const deferredSearch = useDeferredValue(search);
  const [rows, setRows] = useState<RecordRow[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  // UW-project fallback (store.mod yokken): .uw kaynaklarından kayıtlar.
  const [projData, setProjData] = useState<Record<string, RecordRow[]> | null>(null);
  const [projLoading, setProjLoading] = useState(false);
  const [projError, setProjError] = useState<string | null>(null);
  const [hasTxt, setHasTxt] = useState<boolean | null>(null);
  const [hasUw, setHasUw] = useState<boolean | null>(null);
  const recordsSeqRef = useRef(0);
  const projSeqRef = useRef(0);

  const workspace = store.workspace;
  const sourceKey = store.mod ? `mod:${store.mod.folder}` : workspace ? `uw:${workspace}` : "none";
  const isUwSource = !store.mod && workspace !== null;

  const tablesWithRecords = useMemo<Array<[string, number]>>(() => {
    if (store.mod) {
      return Object.entries(store.mod.tables)
        .filter(([, t]) => t && t.records.length > 0)
        .map(([name, t]) => [name, t.records.length] as [string, number]);
    }
    if (projData) {
      return Object.entries(projData)
        .filter(([, rs]) => rs.length > 0)
        .map(([name, rs]) => [name, rs.length] as [string, number]);
    }
    return [];
  }, [store.mod, projData]);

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

  useEffect(() => {
    setSelectedId(null);
  }, [effectiveTable, sourceKey]);

  // Workspace kökünde .txt / .uw var mı? (boş-durum düğmeleri için tek yoklama)
  useEffect(() => {
    if (!workspace || !inTauri) {
      setHasTxt(false);
      setHasUw(false);
      return;
    }
    let cancelled = false;
    setHasTxt(null);
    setHasUw(null);
    api
      .listFiles(workspace)
      .then((list) => {
        if (cancelled) return;
        const arr = Array.isArray(list) ? list : [];
        const extOf = (name: string, ext: string) =>
          (ext || name.split(".").pop() || "").toLowerCase().replace(/^\./, "");
        const isTopLevel = (rel: string, name: string) =>
          !rel.replace(/\\/g, "/").replace(/\/$/, "").includes("/");
        setHasTxt(
          arr.some(
            (e) =>
              e.kind === "file" &&
              extOf(e.name, e.ext) === "txt" &&
              isTopLevel(e.rel || e.name, e.name),
          ),
        );
        setHasUw(arr.some((e) => e.kind === "file" && extOf(e.name, e.ext) === "uw"));
      })
      .catch(() => {
        if (!cancelled) {
          setHasTxt(false);
          setHasUw(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [workspace]);

  // UW projesi yolu: decompile çıktısı yoksa kayıtları .uw kaynaklarından al.
  useEffect(() => {
    if (store.mod || !workspace) {
      setProjData(null);
      setProjLoading(false);
      setProjError(null);
      return;
    }
    if (!inTauri) {
      setProjData(null);
      setProjLoading(false);
      setProjError("Tarayıcı modunda kayıtlar yüklenemez — masaüstü sürümünde açın.");
      return;
    }
    let cancelled = false;
    const seq = ++projSeqRef.current;
    setProjLoading(true);
    setProjError(null);
    setProjData(null);
    api
      .projectRecords(workspace)
      .then((data) => {
        if (cancelled || seq !== projSeqRef.current) return;
        const norm: Record<string, RecordRow[]> = {};
        if (data !== null && typeof data === "object" && !Array.isArray(data)) {
          for (const [name, list] of Object.entries(data)) {
            if (Array.isArray(list)) {
              norm[name] = list.filter(
                (r): r is RecordRow =>
                  r !== null && typeof r === "object" && typeof r.id === "string",
              );
            }
          }
        }
        setProjData(norm);
      })
      .catch((e: unknown) => {
        if (cancelled || seq !== projSeqRef.current) return;
        setProjData(null);
        setProjError(String(e));
      })
      .finally(() => {
        if (!cancelled && seq === projSeqRef.current) setProjLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [store.mod, workspace, reloadKey]);

  // Decompile kaynağı: seçili tablo için listRecords (yarış korumalı).
  useEffect(() => {
    if (!store.mod) return;
    if (!effectiveTable) {
      setRows([]);
      setLoading(false);
      setError(null);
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
    const seq = ++recordsSeqRef.current;
    setLoading(true);
    setError(null);
    setRows([]);
    setSelectedId(null);
    api
      .listRecords(effectiveTable)
      .then((r) => {
        if (!cancelled && seq === recordsSeqRef.current) setRows(Array.isArray(r) ? r : []);
      })
      .catch((e: unknown) => {
        if (!cancelled && seq === recordsSeqRef.current) {
          setRows([]);
          setError(`Kayıtlar yüklenemedi: ${String(e)}`);
        }
      })
      .finally(() => {
        if (!cancelled && seq === recordsSeqRef.current) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [store.mod, effectiveTable, reloadKey]);

  // UW kaynağı: satırlar tablodan yerel türetilir (istek yarışı yok).
  useEffect(() => {
    if (store.mod) return;
    setRows(effectiveTable && projData ? (projData[effectiveTable] ?? []) : []);
  }, [store.mod, effectiveTable, projData]);

  const searchIndex = useMemo(
    () => rows.map((row) => ({ row, hay: rowSearchText(row) })),
    [rows],
  );

  const filtered = useMemo(() => {
    const q = deferredSearch.trim().toLowerCase();
    if (!q) return rows;
    const out: RecordRow[] = [];
    for (const it of searchIndex) {
      if (it.hay.includes(q)) out.push(it.row);
    }
    return out;
  }, [rows, searchIndex, deferredSearch]);

  const visible = filtered.slice(0, ROW_CAP);
  const plan = useMemo(() => computeColumns(rows), [rows]);
  const colCount = valueColumnCount(plan);
  const planExtra =
    plan.kind === "array" || plan.kind === "object" ? plan.extra : 0;

  const rowsById = useMemo(() => {
    const m = new Map<string, RecordRow>();
    for (const r of rows) {
      if (!m.has(r.id)) m.set(r.id, r);
    }
    return m;
  }, [rows]);

  const selected = selectedId !== null ? (rowsById.get(selectedId) ?? null) : null;

  const copySelected = async () => {
    if (!selected) return;
    const id = selected.id;
    const ok = await copyTextToClipboard(id);
    if (ok) {
      store.pushConsole("Panoya kopyalandı: " + id);
    } else {
      store.pushConsole(
        `Panoya kopyalanamadı: ${id} — kimliği detay başlığından elle seçip kopyalayın.`,
      );
    }
  };

  const displayLoading = store.mod ? loading : projLoading;
  const displayError = store.mod ? error : projError;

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

  const emptyStateProps = {
    path: store.mod?.folder ?? workspace,
    showDecompile: hasTxt === true && workspace !== null,
    onOpenFolder: () => void store.openFolderDialog(),
    onDecompile: () => void store.runDecompile(),
    onRetry: () => setReloadKey((k) => k + 1),
  };

  if (!inTauri) {
    return (
      <div style={rootStyle}>
        {styleTag}
        <ForgeEmptyState
          title="Tarayıcı modu"
          message="Kayıt ızgarası masaüstü sürümünde çalışır — tarayıcı önizlemesinde kayıtlar yüklenemez."
          showRetry={false}
          {...emptyStateProps}
          showDecompile={false}
        />
      </div>
    );
  }

  if (!store.mod && !workspace) {
    return (
      <div style={rootStyle}>
        {styleTag}
        <ForgeEmptyState
          title="Kayıt ızgarası"
          message="Önce bir proje/mod klasörü açın. UW projesi (.uw) açarsanız kayıtlar doğrudan kaynaklardan okunur; .txt modunda Decompile et düğmesi decompile çıktısını hazırlar."
          showRetry={false}
          {...emptyStateProps}
        />
      </div>
    );
  }

  if (isUwSource && projLoading && projData === null) {
    return (
      <div style={rootStyle}>
        {styleTag}
        <div
          style={{
            flex: 1,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            gap: 10,
            color: "var(--muted)",
            fontSize: 12.5,
          }}
        >
          <Loader2 size={16} className="uw-forge-spin" />
          UW proje kayıtları (.uw kaynakları) okunuyor…
        </div>
      </div>
    );
  }

  if (tablesWithRecords.length === 0) {
    const message = store.mod
      ? "Bu modda kayıt içeren tablo bulunamadı. Klasörde .txt dosyaları varsa Decompile et ile decompile çıktısını yenileyebilirsiniz."
      : projError
        ? `UW proje kayıtları (.uw kaynakları) okunamadı: ${projError}`
        : hasUw
          ? "Bu UW projesinde kayıt bulunamadı — .uw dosyalarında tablo kaydı görünmüyor. Klasörde .txt varsa Decompile et kullanabilirsiniz."
          : "Bu klasörde UW kaydı bulunamadı. .uw projesi açtıysanız kayıtlar burada görünür; .txt modundaysanız Decompile et düğmesiyle başlayın.";
    return (
      <div style={rootStyle}>
        {styleTag}
        <ForgeEmptyState
          title="Kayıt ızgarası"
          message={message}
          showRetry={isUwSource}
          {...emptyStateProps}
        />
      </div>
    );
  }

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
          onChange={(e) => {
            setTable(e.target.value);
            setSelectedId(null);
          }}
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
            placeholder="Kayıt ara (id veya değer)"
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
          {isUwSource
            ? "Kaynak: UW projesi (.uw) — kayıtlar doğrudan .uw kaynaklarından okundu. Salt-okur v1."
            : "Salt-okur v1 — düzenleme, skaler alanlar (X3c) ile gelecek; kayıtlar UW IR'ından beslenecek."}
        </span>
      </div>

      {/* Gövde */}
      <>
          <div style={{ flex: 1, overflow: "auto", minHeight: 0 }}>
            {displayLoading ? (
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
            ) : displayError ? (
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
                  {displayError}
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
    </div>
  );
}
