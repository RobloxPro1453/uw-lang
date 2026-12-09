// Çeviri — strings/kayıt metin tarayıcısı (salt-okur v1). Tablo seçimi,
// id/metin araması, durum (boş/dolu) çipleri ve satır detayı; panoya kopyalama
// var, düzenleme sonraki adımda (kayıtlar UW IR'ından yazılacak).

import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Check, Copy, Languages, Loader2, Search } from "lucide-react";
import { api, inTauri, type RecordRow } from "../../api";
import { useStudio } from "../../store";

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

const NATIVE_HINT =
  "İpucu: Native tabloları için oyunun Native/ModuleSystem klasörünü (kökte .txt dosyaları olan) açın; strings decompile çıktısıyla görünür. UW projesi açarsanız strings doğrudan .uw kaynaklarından okunur.";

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

function TranslateEmptyState(props: {
  title: string;
  message: string;
  path?: string | null;
  showDecompile: boolean;
  showRetry: boolean;
  onOpenFolder: () => void;
  onDecompile: () => void;
  onRetry: () => void;
}) {
  const primaryStyle: React.CSSProperties = {
    display: "inline-flex",
    alignItems: "center",
    gap: 6,
    height: 28,
    padding: "0 14px",
    borderRadius: 2,
    border: "1px solid var(--accent)",
    background: "var(--accent)",
    color: "#fff",
    fontWeight: 600,
    fontSize: 12,
  };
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
          maxWidth: 460,
          textAlign: "center",
          background: "var(--surface)",
          border: "1px solid var(--border)",
          borderRadius: 6,
          padding: "28px 24px",
          boxShadow: "0 4px 20px var(--shadow)",
        }}
      >
        <Languages size={32} style={{ color: "var(--faint)", marginBottom: 12 }} />
        <div style={{ fontSize: 13, fontWeight: 600, color: "var(--text-strong)", marginBottom: 8 }}>
          {props.title}
        </div>
        <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.5, marginBottom: 10, overflowWrap: "anywhere" }}>
          {props.message}
        </div>
        {props.path && (
          <div
            className="mono"
            title={props.path}
            style={{
              fontSize: 11,
              color: "var(--faint)",
              marginBottom: 12,
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
          >
            {props.path}
          </div>
        )}
        <div style={{ display: "flex", gap: 8, justifyContent: "center", flexWrap: "wrap", marginBottom: 12 }}>
          {props.showDecompile && (
            <button type="button" onClick={props.onDecompile} style={primaryStyle}>
              Decompile et
            </button>
          )}
          <button
            type="button"
            onClick={props.onOpenFolder}
            style={props.showDecompile ? copyBtnStyle : primaryStyle}
          >
            Mod klasörü aç
          </button>
          {props.showRetry && (
            <button type="button" onClick={props.onRetry} style={copyBtnStyle}>
              Yeniden dene
            </button>
          )}
        </div>
        <div style={{ fontSize: 11.5, color: "var(--faint)", lineHeight: 1.55 }}>{NATIVE_HINT}</div>
      </div>
    </div>
  );
}

export default function TranslatePanel(props: IDockviewPanelProps) {
  const store = useStudio();
  const mod = store.mod;
  const modFolder = mod?.folder ?? null;
  const rawParamTable = (props.params as { table?: unknown } | undefined)?.table;
  const paramTable = typeof rawParamTable === "string" && rawParamTable.length > 0 ? rawParamTable : null;

  const workspace = store.workspace;
  const sourceKey = mod ? `mod:${mod.folder}` : workspace ? `uw:${workspace}` : "none";
  const isUwSource = !mod && workspace !== null;

  const [selectedTable, setSelectedTable] = useState<string | null>(null);
  const [records, setRecords] = useState<RecordRow[]>([]);
  const [loading, setLoading] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [reloadNonce, setReloadNonce] = useState(0);
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [copiedKind, setCopiedKind] = useState<"id" | "text" | null>(null);
  const copiedTimer = useRef<number | undefined>(undefined);
  const recordsSeqRef = useRef(0);
  const projSeqRef = useRef(0);
  // UW-project fallback (mod yokken): .uw kaynaklarından kayıtlar.
  const [projData, setProjData] = useState<Record<string, RecordRow[]> | null>(null);
  const [projLoading, setProjLoading] = useState(false);
  const [projError, setProjError] = useState<string | null>(null);
  const [hasTxt, setHasTxt] = useState<boolean | null>(null);
  const [hasUw, setHasUw] = useState<boolean | null>(null);

  useEffect(() => {
    return () => window.clearTimeout(copiedTimer.current);
  }, []);

  // Kaynak (mod/uw klasörü) değişince seçim/arama sıfırlanır.
  useEffect(() => {
    setSelectedTable(null);
    setQuery("");
    setSelectedKey(null);
    setCopiedKind(null);
  }, [sourceKey]);

  const tableEntries = useMemo<Array<[string, number]>>(() => {
    if (mod) {
      return Object.entries(mod.tables)
        .filter(([, t]) => t && t.records.length > 0)
        .map(([name, t]) => [name, t.records.length] as [string, number]);
    }
    if (projData) {
      return Object.entries(projData)
        .filter(([, rs]) => rs.length > 0)
        .map(([name, rs]) => [name, rs.length] as [string, number]);
    }
    return [];
  }, [mod, projData]);

  const tableNames = useMemo(() => tableEntries.map(([n]) => n), [tableEntries]);

  const effectiveTable: string | null =
    selectedTable !== null && tableNames.includes(selectedTable)
      ? selectedTable
      : paramTable !== null && tableNames.includes(paramTable)
        ? paramTable
        : tableNames.includes("strings")
          ? "strings"
          : (tableNames[0] ?? null);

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
        const isTopLevel = (rel: string) =>
          !rel.replace(/\\/g, "/").replace(/\/$/, "").includes("/");
        setHasTxt(
          arr.some(
            (e) =>
              e.kind === "file" &&
              extOf(e.name, e.ext) === "txt" &&
              isTopLevel(e.rel || e.name),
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
    if (mod || !workspace) {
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
  }, [mod, workspace, reloadNonce]);

  // Decompile kaynağı: tablo değişince kayıtları yeniden çek; geç yanıtlar iptal edilir.
  useEffect(() => {
    if (!mod) return;
    if (!inTauri || !effectiveTable) {
      setRecords([]);
      setLoading(false);
      setLoadError(null);
      setSelectedKey(null);
      return;
    }
    let cancelled = false;
    const seq = ++recordsSeqRef.current;
    setLoading(true);
    setLoadError(null);
    setRecords([]);
    setSelectedKey(null);
    api
      .listRecords(effectiveTable)
      .then((rows) => {
        if (!cancelled && seq === recordsSeqRef.current)
          setRecords(Array.isArray(rows) ? rows : []);
      })
      .catch((e: unknown) => {
        if (!cancelled && seq === recordsSeqRef.current) setLoadError(String(e));
      })
      .finally(() => {
        if (!cancelled && seq === recordsSeqRef.current) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [mod, effectiveTable, reloadNonce]);

  // UW kaynağı: satırlar tablodan yerel türetilir.
  useEffect(() => {
    if (mod) return;
    setRecords(effectiveTable && projData ? (projData[effectiveTable] ?? []) : []);
    setLoadError(null);
    setSelectedKey(null);
  }, [mod, effectiveTable, projData]);

  // Arama/önizleme metinleri kayıt yüklenince bir kez hesaplanır; tuş başına
  // JSON.stringify turu yok.
  const indexed = useMemo(() => {
    return records.map((row, idx) => {
      const text = valueToText(row.value);
      return {
        row,
        idx,
        key: `${idx}:${row.id}`,
        text,
        empty: isEmptyValue(row.value),
        hay: `${row.id.toLowerCase()}\n${text.slice(0, 2000).toLowerCase()}`,
      };
    });
  }, [records]);

  type IndexedRow = (typeof indexed)[number];

  const indexedByKey = useMemo(() => {
    const m = new Map<string, IndexedRow>();
    for (const e of indexed) m.set(e.key, e);
    return m;
  }, [indexed]);

  const selectedEntry = selectedKey !== null ? (indexedByKey.get(selectedKey) ?? null) : null;
  const selectedRow = selectedEntry?.row ?? null;

  const stats = useMemo(() => {
    let empty = 0;
    const ids = new Set<string>();
    for (const e of indexed) {
      ids.add(e.row.id);
      if (e.empty) empty += 1;
    }
    return { total: indexed.length, empty, unique: ids.size };
  }, [indexed]);

  const filteredIndexed = useMemo(() => {
    const q = deferredQuery.trim().toLowerCase();
    if (!q) return indexed;
    return indexed.filter((e) => e.hay.includes(q));
  }, [indexed, deferredQuery]);

  const filtered = filteredIndexed;
  const visibleIndexed = filteredIndexed.slice(0, ROW_CAP);

  const copyToClipboard = useCallback(
    async (kind: "id" | "text", text: string, id: string) => {
      const ok = await copyTextToClipboard(text);
      if (ok) {
        setCopiedKind(kind);
        store.pushConsole(`Panoya kopyalandı: ${id}`);
        window.clearTimeout(copiedTimer.current);
        copiedTimer.current = window.setTimeout(() => setCopiedKind(null), 1500);
      } else {
        store.pushConsole(
          `Panoya kopyalanamadı: ${id} — metni detaydan elle seçip kopyalayın.`,
        );
      }
    },
    [store],
  );

  const changeTable = useCallback((table: string) => {
    setSelectedTable(table);
    setQuery("");
    setSelectedKey(null);
    setCopiedKind(null);
  }, []);

  const emptyStateProps = {
    path: mod?.folder ?? workspace,
    showDecompile: hasTxt === true && workspace !== null,
    onOpenFolder: () => void store.openFolderDialog(),
    onDecompile: () => void store.runDecompile(),
    onRetry: () => setReloadNonce((n) => n + 1),
  };

  if (!inTauri) {
    return (
      <TranslateEmptyState
        title="Tarayıcı modu"
        message="Çeviri tablosu masaüstü uygulamasında açılır — kayıtlar tarayıcı modunda yüklenemez."
        showRetry={false}
        {...emptyStateProps}
        showDecompile={false}
      />
    );
  }

  if (!mod && !workspace) {
    return (
      <TranslateEmptyState
        title="Çeviri"
        message="Önce bir proje/mod klasörü açın. UW projesi (.uw) açarsanız strings doğrudan kaynaklardan okunur; .txt modunda Decompile et düğmesi decompile çıktısını hazırlar."
        showRetry={false}
        {...emptyStateProps}
      />
    );
  }

  if (isUwSource && projLoading && projData === null) {
    return (
      <div
        style={{
          height: "100%",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          gap: 8,
          padding: 24,
          background: "var(--bg)",
          color: "var(--muted)",
          fontSize: 13,
        }}
      >
        <style>{`@keyframes uw-tr-spin{to{transform:rotate(360deg)}}.uw-tr-spin{animation:uw-tr-spin 1s linear infinite}`}</style>
        <Loader2 className="uw-tr-spin" size={16} />
        UW proje kayıtları (.uw kaynakları) okunuyor…
      </div>
    );
  }

  if (tableEntries.length === 0) {
    const message = mod
      ? "Açık modda kayıt içeren tablo görünmüyor. Klasörde .txt dosyaları varsa Decompile et ile decompile çıktısını yenileyebilirsiniz."
      : projError
        ? `UW proje kayıtları (.uw kaynakları) okunamadı: ${projError}`
        : hasUw
          ? "Bu UW projesinde strings/kayıt bulunamadı — .uw dosyalarında tablo kaydı görünmüyor. Klasörde .txt varsa Decompile et kullanabilirsiniz."
          : "Bu klasörde UW kaydı bulunamadı. .uw projesi açtıysanız strings burada görünür; .txt modundaysanız Decompile et düğmesiyle başlayın.";
    return (
      <TranslateEmptyState
        title="Çeviri"
        message={message}
        showRetry={isUwSource}
        {...emptyStateProps}
      />
    );
  }

  const selectedEmpty = selectedEntry ? selectedEntry.empty : false;
  const selectedText = selectedEntry ? selectedEntry.text : "";
  const displayLoading = mod ? loading : projLoading;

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
          title={
            isUwSource
              ? "Kaynak: UW projesi (.uw) — strings doğrudan .uw kaynaklarından. Salt-okur v1."
              : "Salt-okur v1: çeviri düzenleme sonraki adımda (kayıtlar UW IR'ından yazılacak)."
          }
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
          {isUwSource
            ? "Kaynak: UW projesi (.uw) — salt-okur v1."
            : "Salt-okur v1: çeviri düzenleme sonraki adımda (kayıtlar UW IR'ından yazılacak)."}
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
          {tableEntries.map(([t, n]) => (
            <option key={t} value={t}>
              {t} ({n.toLocaleString("tr-TR")} kayıt)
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
              {displayLoading ? "…" : chip.value.toLocaleString("tr-TR")}
            </span>
          </span>
        ))}
      </div>

      {/* Izgara */}
      <div style={{ flex: 1, minHeight: 0, overflow: "auto", borderTop: "1px solid var(--border)" }}>
        {displayLoading && records.length === 0 ? (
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
                {visibleIndexed.map((entry) => {
                  const row = entry.row;
                  const empty = entry.empty;
                  const isSel = selectedKey === entry.key;
                  const preview =
                    row.value !== null && typeof row.value === "object" && !Array.isArray(row.value) && entry.text.length > OBJECT_PREVIEW_MAX
                      ? `${entry.text.slice(0, OBJECT_PREVIEW_MAX)}…`
                      : entry.text;
                  return (
                    <tr
                      key={entry.key}
                      onClick={() => {
                        setSelectedKey(entry.key);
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
                        title={entry.text}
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
                        {preview || "—"}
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
