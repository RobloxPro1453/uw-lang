// Coverage panel: `uw coverage --json` report in Studio — per-section
// filled/total with bars, the empty (unproven) cell list with search, and
// the golden-cell names. Data comes from the `coverage_json` backend command
// (raw stdout, parsed here); "Tüm hücreler" re-measures with `--all` so the
// empty list also carries hook/op cells. This is the coverage axis only —
// the weighted v1 headline (%45,8) is a different scale and is not shown.

import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Gauge, Info, RefreshCw, Search } from "lucide-react";
import { api, inTauri, type CoverageReport, type CoverageSection } from "../../api";
import { useStudio } from "../../store";

const EMPTY_RENDER_CAP = 400;

const btnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  height: 27,
  padding: "0 10px",
  borderRadius: 4,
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

/** Turkish percent: 56.3 -> "%56,3". */
function pct(n: number): string {
  return `%${n.toFixed(1).replace(".", ",")}`;
}

function rowHover(e: MouseEvent<HTMLDivElement>, on: boolean): void {
  e.currentTarget.style.background = on ? "var(--surface-hover)" : "transparent";
}

/** Last successful report, shown instantly while a fresh measurement runs
 *  (a measurement can take over a minute on this repo — never a blank
 *  "ölçülüyor" wall). */
const CACHE_KEY = "uw-coverage-cache-v1";

interface CachedCoverage {
  at: number;
  all: boolean;
  report: CoverageReport;
}

function readCache(): CachedCoverage | null {
  try {
    const raw = window.localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as CachedCoverage;
    return parsed && parsed.report && typeof parsed.at === "number" ? parsed : null;
  } catch {
    return null;
  }
}

function writeCache(all: boolean, report: CoverageReport): void {
  try {
    window.localStorage.setItem(CACHE_KEY, JSON.stringify({ at: Date.now(), all, report }));
  } catch {
    /* storage full/unavailable: cache is best-effort */
  }
}

interface SectionRow {
  label: string;
  filled: number;
  total: number;
  percent: number;
  note?: string;
}

function sectionRow(label: string, s: CoverageSection): SectionRow {
  return { label, filled: s.filled, total: s.total, percent: s.percent };
}

function CenterNote({ icon, title, body }: { icon: "info" | "error"; title: string; body?: string }) {
  const Icon = icon === "error" ? AlertTriangle : Info;
  return (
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
      <Icon size={20} color={icon === "error" ? "var(--error)" : "var(--muted)"} />
      <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500, maxWidth: 420 }}>{title}</span>
      {body ? (
        <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 420, userSelect: "text" }}>{body}</span>
      ) : null}
    </div>
  );
}

function Bar({ percent }: { percent: number }) {
  const w = Math.max(0, Math.min(100, percent));
  return (
    <div
      style={{
        height: 5,
        borderRadius: 3,
        background: "var(--surface-hover)",
        overflow: "hidden",
      }}
    >
      <div
        style={{
          width: `${w}%`,
          height: "100%",
          borderRadius: 3,
          background: w >= 100 ? "var(--success)" : "var(--accent)",
          transition: "width 0.2s ease",
        }}
      />
    </div>
  );
}

export default function CoveragePanel(_props: IDockviewPanelProps) {
  const { pushConsole } = useStudio();
  const [all, setAll] = useState(false);
  const [data, setData] = useState<CoverageReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [measuredAt, setMeasuredAt] = useState<Date | null>(null);
  const [filter, setFilter] = useState("");
  const [elapsed, setElapsed] = useState(0);
  const [fromCache, setFromCache] = useState(false);
  const startedRef = useRef(0);

  // One measurement path for mount, `all` toggle and Yenile. `isCancelled`
  // lets the mount effect drop its result on unmount / StrictMode remount;
  // the run counter keeps a slow earlier measurement from overwriting a
  // newer toggle's result.
  const runRef = useRef(0);
  const measure = useCallback(
    async (isCancelled: () => boolean) => {
      const run = ++runRef.current;
      const stale = () => isCancelled() || runRef.current !== run;
      startedRef.current = Date.now();
      setLoading(true);
      try {
        const text = await api.coverageJson(all);
        if (stale()) return;
        const parsed = JSON.parse(text) as CoverageReport;
        if (!parsed || typeof parsed.overall !== "number" || !parsed.tables || !parsed.ops) {
          throw new Error("Kapsam raporu okunamadı (beklenmedik çıktı).");
        }
        setData(parsed);
        setMeasuredAt(new Date());
        setFromCache(false);
        writeCache(all, parsed);
        setError(null);
      } catch (e: unknown) {
        if (!stale()) setError(e instanceof Error ? e.message : String(e));
      } finally {
        if (!stale()) setLoading(false);
      }
    },
    [all],
  );

  // Show the cached report instantly (if any), then measure fresh behind it.
  useEffect(() => {
    const cached = readCache();
    if (cached) {
      setData(cached.report);
      setMeasuredAt(new Date(cached.at));
      setFromCache(true);
    }
  }, []);

  useEffect(() => {
    if (!inTauri) return;
    let cancelled = false;
    void measure(() => cancelled);
    return () => {
      cancelled = true;
    };
  }, [measure]);

  // Live elapsed counter while a measurement runs (it can take a minute+).
  useEffect(() => {
    if (!loading) {
      setElapsed(0);
      return;
    }
    const tick = () =>
      setElapsed(Math.max(0, Math.floor((Date.now() - startedRef.current) / 1000)));
    tick();
    const id = window.setInterval(tick, 500);
    return () => window.clearInterval(id);
  }, [loading]);

  const refresh = () => {
    if (!inTauri || loading) return;
    void measure(() => false);
  };

  const toggleAll = () => {
    if (loading) return;
    setAll((v) => !v);
  };

  const rows: SectionRow[] = data
    ? [
        sectionRow("İşlemler", data.ops),
        sectionRow("Tablolar", data.tables),
        sectionRow("ti_* kancaları", data.hooks),
        sectionRow("game_* kancaları", data.game_hooks),
        {
          label: "Çekirdek kelimeler",
          filled: data.core.reachable,
          total: data.core.total,
          percent: data.core.percent,
          note: `${data.core.words} kelime · ${data.core.lowered} iniyor · ${data.core.skipped} atlanıyor`,
        },
      ]
    : [];

  const emptyAll = data?.empty ?? [];
  const needle = filter.trim().toLowerCase();
  const emptyShown = needle
    ? emptyAll.filter((c) => c.toLowerCase().includes(needle))
    : emptyAll;
  const emptyCapped = emptyShown.slice(0, EMPTY_RENDER_CAP);

  const copyCell = (cell: string) => {
    const copied = () => pushConsole(`Kapsam hücresi panoya kopyalandı: ${cell}`);
    const fallback = () => pushConsole(`Hücre: ${cell}`);
    try {
      const pending = navigator.clipboard?.writeText(cell);
      if (pending) {
        void pending.then(copied, fallback);
      } else {
        fallback();
      }
    } catch {
      fallback();
    }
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
        <Gauge size={13} color="var(--muted)" />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Kapsam</span>
        {data ? (
          <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
            {pct(data.overall)} genel
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          aria-pressed={all}
          disabled={!inTauri || loading}
          title={
            !inTauri
              ? "Tarayıcı modunda ölçüm çalışmaz — masaüstü uygulamasında açın"
              : "Boş hücre listesine kanca/işlem hücrelerini de kat (daha yavaş)"
          }
          style={{
            ...btnBase,
            color: all ? "var(--text-strong)" : "var(--text)",
            fontWeight: all ? 600 : 500,
            opacity: !inTauri || loading ? 0.55 : 1,
            cursor: !inTauri || loading ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || loading, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || loading, false)}
          onClick={toggleAll}
        >
          Tüm hücreler
        </button>
        <button
          type="button"
          disabled={!inTauri || loading}
          title={
            !inTauri
              ? "Tarayıcı modunda ölçüm çalışmaz — masaüstü uygulamasında açın"
              : "Kapsamı yeniden ölç (uw coverage)"
          }
          style={{
            ...btnBase,
            opacity: !inTauri || loading ? 0.55 : 1,
            cursor: !inTauri || loading ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || loading, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || loading, false)}
          onClick={refresh}
        >
          <RefreshCw size={13} />
          Yenile
        </button>
      </div>

      {/* Body */}
      {!inTauri ? (
        <CenterNote
          icon="info"
          title="Tarayıcı modunda kapsam ölçülemez — masaüstü uygulamasında açın."
        />
      ) : loading && !data ? (
        <CenterNote
          icon="info"
          title={`Kapsam ölçülüyor… (${elapsed}s)`}
          body="uw coverage çalışıyor; bu depoda bir dakikayı bulabilir. Sonuç gelince otomatik görünür."
        />
      ) : !data ? (
        <CenterNote
          icon="error"
          title="Kapsam ölçümü başarısız oldu."
          body={error ?? "Bilinmeyen hata — Yenile ile tekrar deneyin."}
        />
      ) : (
        <div style={{ flex: 1, minHeight: 0, overflowY: "auto" }}>
          {fromCache && loading ? (
            <div
              style={{
                padding: "6px 12px",
                background: "var(--chrome)",
                borderBottom: "1px solid var(--border)",
                color: "var(--muted)",
                fontSize: 12,
              }}
            >
              Önceki ölçüm gösteriliyor; yenisi arka planda ölçülüyor ({elapsed}s)…
            </div>
          ) : null}
          {error ? (
            <div
              style={{
                padding: "6px 12px",
                background: "var(--chrome)",
                borderBottom: "1px solid var(--border)",
                color: "var(--error)",
                fontSize: 12,
                userSelect: "text",
              }}
            >
              Yenileme başarısız oldu (aşağıdaki sonuçlar önceki ölçüme ait): {error}
            </div>
          ) : null}

          {/* Overall */}
          <div style={{ padding: "12px 12px 4px" }}>
            <div style={{ display: "flex", alignItems: "baseline", gap: 8 }}>
              <span style={{ color: "var(--text-strong)", fontSize: 15, fontWeight: 600 }}>
                Genel {pct(data.overall)}
              </span>
              {measuredAt ? (
                <span className="mono" style={{ color: "var(--faint)", fontSize: 11 }}>
                  son ölçüm {measuredAt.toLocaleTimeString("tr-TR")}
                </span>
              ) : null}
            </div>
            <div style={{ marginTop: 6 }}>
              <Bar percent={data.overall} />
            </div>
          </div>

          {/* Sections */}
          <div style={{ padding: "8px 12px 0", display: "flex", flexDirection: "column", gap: 10 }}>
            {rows.map((r) => (
              <div key={r.label}>
                <div style={{ display: "flex", alignItems: "baseline", gap: 8 }}>
                  <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500 }}>{r.label}</span>
                  <span style={{ flex: 1 }} />
                  <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
                    {r.filled}/{r.total} · {pct(r.percent)}
                  </span>
                </div>
                <div style={{ marginTop: 4 }}>
                  <Bar percent={r.percent} />
                </div>
                {r.note ? (
                  <div style={{ color: "var(--faint)", fontSize: 11, marginTop: 2 }}>{r.note}</div>
                ) : null}
              </div>
            ))}
          </div>

          {/* Golden cells */}
          <div style={{ padding: "14px 12px 0" }}>
            <span style={{ color: "var(--text-strong)", fontSize: 12.5, fontWeight: 500 }}>
              Altın hücreler ({data.gold_cells.length})
            </span>
            <div
              className="mono"
              style={{ color: "var(--muted)", fontSize: 11.5, marginTop: 4, userSelect: "text", wordBreak: "break-word" }}
            >
              {data.gold_cells.length > 0 ? data.gold_cells.join(", ") : "—"}
            </div>
            {(data.tags_without_proof?.length ?? 0) > 0 ? (
              <div style={{ color: "var(--warning)", fontSize: 12, marginTop: 6 }}>
                Kanıtsız etiket: {data.tags_without_proof?.length}
              </div>
            ) : null}
          </div>

          {/* Empty cells */}
          <div style={{ padding: "14px 12px 0" }}>
            <span style={{ color: "var(--text-strong)", fontSize: 12.5, fontWeight: 500 }}>
              Boş hücreler ({emptyAll.length})
            </span>
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: 6,
                marginTop: 6,
                background: "var(--input-bg)",
                border: "1px solid var(--input-border)",
                borderRadius: 4,
                padding: "0 8px",
                height: 27,
              }}
            >
              <Search size={13} color="var(--muted)" />
              <input
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder="Hücre ara (örn. troops.disable)"
                style={{
                  flex: 1,
                  minWidth: 0,
                  background: "transparent",
                  border: "none",
                  outline: "none",
                  color: "var(--text)",
                  fontSize: 12.5,
                  fontFamily: "inherit",
                }}
              />
            </div>
          </div>

          <div style={{ padding: "4px 4px 12px" }}>
            {emptyShown.length === 0 ? (
              <div style={{ color: "var(--muted)", fontSize: 12, padding: "6px 8px" }}>
                Eşleşen hücre yok.
              </div>
            ) : (
              emptyCapped.map((cell) => (
                <div
                  key={cell}
                  role="button"
                  tabIndex={0}
                  title="Panoya kopyala"
                  className="mono"
                  style={{
                    color: "var(--text)",
                    fontSize: 12,
                    padding: "3px 8px",
                    borderRadius: 3,
                    cursor: "pointer",
                    userSelect: "text",
                    wordBreak: "break-word",
                  }}
                  onMouseEnter={(e) => rowHover(e, true)}
                  onMouseLeave={(e) => rowHover(e, false)}
                  onClick={() => copyCell(cell)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      copyCell(cell);
                    }
                  }}
                >
                  {cell}
                </div>
              ))
            )}
            {emptyShown.length > EMPTY_RENDER_CAP ? (
              <div style={{ color: "var(--faint)", fontSize: 11.5, padding: "4px 8px" }}>
                +{emptyShown.length - EMPTY_RENDER_CAP} hücre daha — aramayı daraltın.
              </div>
            ) : null}
            <div style={{ color: "var(--faint)", fontSize: 11.5, padding: "8px 8px 0", lineHeight: 1.45 }}>
              Tablolardaki disable/hook hücreleri tasarımla boştur (kayıtlar korunduğundan
              silinemezler); ölçü standardı: docs/bilgi/ilerleme-yuzdesi.md.
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
