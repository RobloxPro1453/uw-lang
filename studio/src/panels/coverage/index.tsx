// Coverage panel: `uw coverage --json` report in Studio — on-demand only
// (never auto-runs when opened), with cached instant view, cancel support,
// stat summary tiles, section progress cards, and searchable empty cells.

import { useCallback, useEffect, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Copy, Play, RefreshCw, Square } from "lucide-react";
import { api, inTauri, type CoverageReport, type CoverageSection } from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import { EmptyState, SearchField, StatStrip } from "../../components/ui";

const EMPTY_RENDER_CAP = 400;
const CACHE_KEY = "uw-coverage-cache-v1";

interface CachedCoverage {
  at: number;
  all: boolean;
  report: CoverageReport;
}

function pct(n: number): string {
  return `%${n.toFixed(1).replace(".", ",")}`;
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
    /* best-effort cache */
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

function ProgressBar({ percent }: { percent: number }) {
  const w = Math.max(0, Math.min(100, percent));
  return (
    <div
      style={{
        height: 6,
        borderRadius: 1,
        background: "var(--surface-hover)",
        border: "1px solid var(--border)",
        overflow: "hidden",
      }}
    >
      <div
        style={{
          width: `${w}%`,
          height: "100%",
          borderRadius: 0,
          background: w >= 100 ? "var(--success)" : "var(--accent)",
          transition: "width 120ms ease",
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
  const runRef = useRef(0);

  // Load cached report on mount if present — NEVER auto-run the expensive CLI.
  useEffect(() => {
    const cached = readCache();
    if (cached) {
      setData(cached.report);
      setAll(cached.all);
      setMeasuredAt(new Date(cached.at));
      setFromCache(true);
    }
    return () => {
      runRef.current += 1;
    };
  }, []);

  const runMeasure = useCallback(async (includeAll: boolean) => {
    if (!inTauri) return;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    startedRef.current = Date.now();
    setLoading(true);
    setError(null);
    try {
      const text = await api.coverageJson(includeAll);
      if (stale()) return;
      const parsed = JSON.parse(text) as CoverageReport;
      if (!parsed || typeof parsed.overall !== "number" || !parsed.tables || !parsed.ops) {
        throw new Error("Kapsam raporu okunamadı (beklenmedik çıktı).");
      }
      setData(parsed);
      setMeasuredAt(new Date());
      setFromCache(false);
      writeCache(includeAll, parsed);
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setLoading(false);
    }
  }, []);

  const cancelMeasure = () => {
    runRef.current += 1;
    setLoading(false);
  };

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
    const copied = () => pushConsole(`Kapsam hücresi kopyalandı: ${cell}`);
    try {
      const p = navigator.clipboard?.writeText(cell);
      if (p) void p.then(copied, () => {});
    } catch {
      /* ignore */
    }
  };

  return (
    <div className="uw-panel">
      {/* Single functional toolbar */}
      <div className="uw-toolbar">
        <button
          type="button"
          className={`uw-pill ${all ? "active" : ""}`}
          style={{ height: 24, fontSize: "var(--fs-sm)" }}
          aria-pressed={all}
          disabled={!inTauri || loading}
          title="Boş hücre listesine kanca ve işlem hücrelerini de dahil et"
          onClick={() => setAll((v) => !v)}
        >
          Tüm hücreler
        </button>
        {data && fromCache && measuredAt && (
          <span className="uw-toolbar-meta">
            Önbellek · {measuredAt.toLocaleTimeString("tr-TR")}
          </span>
        )}
        <span style={{ flex: 1 }} />
        {loading ? (
          <button type="button" className="uw-btn uw-btn-sm" onClick={cancelMeasure}>
            <Square size={11} />
            İptal ({elapsed}s)
          </button>
        ) : (
          <button
            type="button"
            className="uw-btn uw-btn-primary uw-btn-sm"
            disabled={!inTauri}
            onClick={() => void runMeasure(all)}
          >
            {data ? <RefreshCw size={12} /> : <Play size={11} />}
            {data ? "Yeniden ölç" : "Kapsamı ölç"}
          </button>
        )}
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Kapsam ölçümü masaüstü uygulamasında çalışır." />
      ) : !data && !loading && !error ? (
        <EmptyState
          title="Derleyici kapsam ölçümü"
          description="İşlem, tablo, kanca ve çekirdek kelime kapsamını ölçer. Yalnızca siz başlattığınızda çalışır."
          action={
            <button type="button" className="uw-btn uw-btn-primary" onClick={() => void runMeasure(all)}>
              <Play size={12} />
              Kapsamı Ölç
            </button>
          }
        />
      ) : loading && !data ? (
        <EmptyState
          title={`Kapsam ölçülüyor (${elapsed}s)`}
          description="uw coverage çalışıyor. Başka sekmelerde devam edebilir veya iptal edebilirsiniz."
          action={
            <button type="button" className="uw-btn" onClick={cancelMeasure}>
              <Square size={12} />
              İptal et
            </button>
          }
        />
      ) : error && !data ? (
        <CenterNote
          icon="error"
          title="Kapsam ölçülemedi."
          body={error}
          actionLabel="Tekrar dene"
          onAction={() => void runMeasure(all)}
        />
      ) : data ? (
        <>
          <StatStrip
            items={[
              { label: "Genel kapsam", value: pct(data.overall), tone: data.overall >= 80 ? "success" : "accent" },
              { label: "İşlemler", value: `${data.ops.filled}/${data.ops.total}` },
              { label: "Tablolar", value: `${data.tables.filled}/${data.tables.total}` },
              {
                label: "Boş hücre",
                value: emptyAll.length,
                tone: emptyAll.length === 0 ? "success" : "warning",
              },
            ]}
          />

          {loading && (
            <div className="uw-banner uw-banner-info" style={{ margin: "8px 12px 0" }}>
              <span style={{ flex: 1 }}>Yeni ölçüm sürüyor ({elapsed}s), önceki sonuç gösteriliyor.</span>
              <button type="button" className="uw-btn uw-btn-sm" onClick={cancelMeasure}>
                İptal
              </button>
            </div>
          )}

          {error && (
            <div className="uw-banner uw-banner-error" style={{ margin: "8px 12px 0", userSelect: "text" }}>
              Son ölçüm başarısız: {error}
            </div>
          )}

          {/* Two-column flat workbench: left breakdown table, right searchable empty cells */}
          <div className="uw-split">
            <div className="uw-pane-detail uw-scroll" style={{ borderRight: "1px solid var(--border)" }}>
              <table className="uw-table">
                <thead>
                  <tr>
                    <th>Bölüm</th>
                    <th className="num" style={{ width: 96 }}>Dolu / Toplam</th>
                    <th className="num" style={{ width: 80 }}>Oran</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((r) => (
                    <tr key={r.label}>
                      <td>
                        <div style={{ color: "var(--text-strong)", fontWeight: 500 }}>{r.label}</div>
                        {r.note && <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>{r.note}</div>}
                        <div style={{ marginTop: 5 }}>
                          <ProgressBar percent={r.percent} />
                        </div>
                      </td>
                      <td className="mono num" style={{ color: "var(--muted)" }}>
                        {r.filled}/{r.total}
                      </td>
                      <td
                        className="mono num"
                        style={{
                          fontWeight: 600,
                          color: r.percent >= 100 ? "var(--success)" : "var(--text-strong)",
                        }}
                      >
                        {pct(r.percent)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            <div className="uw-pane-inspector" style={{ width: 340, borderLeft: "none" }}>
              <div style={{ padding: "8px 10px", borderBottom: "1px solid var(--border)", display: "flex", alignItems: "center", gap: 8 }}>
                <SearchField
                  value={filter}
                  onChange={setFilter}
                  placeholder={`Boş hücre ara (${emptyShown.length})...`}
                  style={{ flex: 1, height: 26 }}
                />
              </div>
              <div className="uw-scroll" style={{ padding: "4px 0" }}>
                {emptyCapped.length === 0 ? (
                  <div style={{ padding: "12px 14px", color: "var(--muted)", fontSize: "var(--fs-md)" }}>
                    {emptyAll.length === 0 ? "Boş hücre yok." : "Eşleşen hücre yok."}
                  </div>
                ) : (
                  <>
                    {emptyCapped.map((cell) => (
                      <div
                        key={cell}
                        className="uw-list-row"
                        onClick={() => copyCell(cell)}
                        title="Kopyalamak için tıklayın"
                      >
                        <span className="mono" style={{ flex: 1, fontSize: "var(--fs-md)" }}>
                          {cell}
                        </span>
                        <Copy size={12} color="var(--faint)" />
                      </div>
                    ))}
                    {emptyShown.length > EMPTY_RENDER_CAP && (
                      <div style={{ padding: "6px 12px", fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
                        İlk {EMPTY_RENDER_CAP} hücre gösteriliyor (toplam {emptyShown.length}).
                      </div>
                    )}
                  </>
                )}
              </div>
            </div>
          </div>
        </>
      ) : null}
    </div>
  );
}
