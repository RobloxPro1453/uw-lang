// Coverage panel: `uw coverage --json` report in Studio — on-demand only
// (never auto-runs when opened), with cached instant view, cancel support,
// stat summary tiles, section progress cards, and searchable empty cells.

import { useCallback, useEffect, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Copy, Gauge, Play, RefreshCw, Square } from "lucide-react";
import { api, inTauri, type CoverageReport, type CoverageSection } from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import { Badge, PanelShell, PanelToolbar, SearchField, StatTile } from "../../components/ui";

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
        borderRadius: 999,
        background: "var(--surface-hover)",
        overflow: "hidden",
      }}
    >
      <div
        style={{
          width: `${w}%`,
          height: "100%",
          borderRadius: 999,
          background: w >= 100 ? "var(--success)" : "var(--accent)",
          transition: "width 220ms ease",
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
    <PanelShell>
      <PanelToolbar
        icon={<Gauge size={14} />}
        title="Kapsam"
        meta={
          data ? (
            <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <Badge tone={data.overall >= 80 ? "success" : "accent"}>{pct(data.overall)}</Badge>
              {fromCache && measuredAt && (
                <Badge title="Son ölçümden önbellek">Önbellek</Badge>
              )}
            </span>
          ) : (
            "İsteğe bağlı ölçüm"
          )
        }
        actions={
          <>
            <button
              type="button"
              className={`uw-pill ${all ? "active" : ""}`}
              aria-pressed={all}
              disabled={!inTauri || loading}
              title="Boş hücre listesine kanca ve işlem hücrelerini de dahil et (daha yavaş)"
              onClick={() => setAll((v) => !v)}
            >
              Tüm hücreler
            </button>
            {loading ? (
              <button
                type="button"
                className="uw-btn"
                onClick={cancelMeasure}
                title="Ölçüm beklemeyi iptal et"
              >
                <Square size={12} />
                İptal ({elapsed}s)
              </button>
            ) : (
              <button
                type="button"
                className="uw-btn uw-btn-primary"
                disabled={!inTauri}
                onClick={() => void runMeasure(all)}
                title="uw coverage ölçümünü başlat"
              >
                {data ? <RefreshCw size={12} /> : <Play size={12} />}
                {data ? "Yeniden ölç" : "Kapsamı ölç"}
              </button>
            )}
          </>
        }
      />

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda bu panel çalışmaz — masaüstü uygulamasında açın." />
      ) : !data && !loading && !error ? (
        <div
          style={{
            flex: 1,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            padding: 32,
          }}
        >
          <div
            className="uw-card"
            style={{
              maxWidth: 460,
              width: "100%",
              padding: "26px 28px",
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              textAlign: "center",
              gap: 12,
            }}
          >
            <div
              style={{
                width: 44,
                height: 44,
                borderRadius: 10,
                display: "grid",
                placeItems: "center",
                background: "var(--accent-soft)",
                color: "var(--link)",
              }}
            >
              <Gauge size={22} />
            </div>
            <div className="uw-heading" style={{ fontSize: 15 }}>
              Derleyici Kapsam Ölçümü
            </div>
            <div style={{ fontSize: 12.5, color: "var(--muted)", lineHeight: 1.6 }}>
              UW derleyicisinin işlem, tablo, kanca ve çekirdek kelime kapsamını ölçer.
              Büyük depolarda 30–90 saniye sürebildiği için siz başlatmadıkça otomatik çalışmaz.
            </div>
            <button
              type="button"
              className="uw-btn uw-btn-primary"
              style={{ marginTop: 4, height: 34, padding: "0 18px" }}
              onClick={() => void runMeasure(all)}
            >
              <Play size={13} />
              Kapsamı Ölç
            </button>
          </div>
        </div>
      ) : loading && !data ? (
        <div
          style={{
            flex: 1,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            padding: 32,
          }}
        >
          <div
            className="uw-card"
            style={{
              maxWidth: 440,
              width: "100%",
              padding: "24px 26px",
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              textAlign: "center",
              gap: 10,
            }}
          >
            <div className="uw-heading" style={{ fontSize: 14.5 }}>
              Kapsam ölçülüyor… ({elapsed}s)
            </div>
            <div style={{ fontSize: 12.5, color: "var(--muted)", lineHeight: 1.55 }}>
              <span className="mono">uw coverage</span> çalışıyor. İsterseniz başka sekmelerde
              çalışmaya devam edebilir veya iptal edebilirsiniz.
            </div>
            <button type="button" className="uw-btn" style={{ marginTop: 6 }} onClick={cancelMeasure}>
              <Square size={12} />
              İptal et
            </button>
          </div>
        </div>
      ) : error && !data ? (
        <CenterNote
          icon="error"
          title="Kapsam ölçülemedi."
          body={error}
          actionLabel="Tekrar dene"
          onAction={() => void runMeasure(all)}
        />
      ) : data ? (
        <div className="uw-scroll" style={{ padding: "18px 20px 28px" }}>
          <div style={{ maxWidth: 960, margin: "0 auto", display: "flex", flexDirection: "column", gap: 16 }}>
            {loading && (
              <div className="uw-banner uw-banner-info">
                <span style={{ flex: 1 }}>
                  Yeni ölçüm arka planda çalışıyor ({elapsed}s) — önceki sonuç gösteriliyor.
                </span>
                <button type="button" className="uw-btn uw-btn-sm" onClick={cancelMeasure}>
                  İptal
                </button>
              </div>
            )}

            {error && (
              <div className="uw-banner uw-banner-error" style={{ userSelect: "text" }}>
                Son ölçüm başarısız: {error}
              </div>
            )}

            {/* Summary stat tiles */}
            <div
              style={{
                display: "grid",
                gridTemplateColumns: "repeat(auto-fit, minmax(170px, 1fr))",
                gap: 10,
              }}
            >
              <StatTile
                value={pct(data.overall)}
                label="Genel Kapsam"
                sub={measuredAt ? `Ölçüm: ${measuredAt.toLocaleTimeString("tr-TR")}` : undefined}
                tone={data.overall >= 80 ? "success" : "accent"}
              />
              <StatTile
                value={`${data.ops.filled} / ${data.ops.total}`}
                label="İşlemler (Ops)"
                sub={pct(data.ops.percent)}
              />
              <StatTile
                value={`${data.tables.filled} / ${data.tables.total}`}
                label="Tablolar"
                sub={pct(data.tables.percent)}
              />
              <StatTile
                value={emptyAll.length}
                label="Boş Hücre"
                sub={all ? "Tüm hücreler dahil" : "Özet kapsam"}
                tone={emptyAll.length === 0 ? "success" : "warning"}
              />
            </div>

            {/* Section breakdown */}
            <div className="uw-card">
              <div className="uw-section-title">Bölüm Dağılımı</div>
              <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
                {rows.map((r) => (
                  <div key={r.label} style={{ display: "flex", flexDirection: "column", gap: 5 }}>
                    <div style={{ display: "flex", alignItems: "baseline", gap: 8 }}>
                      <span style={{ fontSize: 12.5, fontWeight: 500, color: "var(--text-strong)" }}>
                        {r.label}
                      </span>
                      {r.note && (
                        <span style={{ fontSize: 11.5, color: "var(--faint)" }}>{r.note}</span>
                      )}
                      <span style={{ flex: 1 }} />
                      <span className="mono" style={{ fontSize: 11.5, color: "var(--muted)" }}>
                        {r.filled}/{r.total}
                      </span>
                      <span
                        className="mono"
                        style={{
                          fontSize: 12,
                          fontWeight: 600,
                          color: r.percent >= 100 ? "var(--success)" : "var(--text-strong)",
                          minWidth: 52,
                          textAlign: "right",
                        }}
                      >
                        {pct(r.percent)}
                      </span>
                    </div>
                    <ProgressBar percent={r.percent} />
                  </div>
                ))}
              </div>
            </div>

            {/* Empty cells */}
            <div className="uw-card" style={{ padding: 0, overflow: "hidden" }}>
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 10,
                  padding: "12px 14px",
                  borderBottom: "1px solid var(--border)",
                }}
              >
                <span className="uw-section-title" style={{ margin: 0 }}>
                  Boş Hücreler ({emptyShown.length})
                </span>
                <div style={{ flex: 1 }} />
                <SearchField
                  value={filter}
                  onChange={setFilter}
                  placeholder="Hücre ara…"
                  style={{ width: 240 }}
                />
              </div>
              {emptyCapped.length === 0 ? (
                <div style={{ padding: "16px 14px", color: "var(--muted)", fontSize: 12.5 }}>
                  {emptyAll.length === 0 ? "Boş hücre yok." : "Filtreyle eşleşen hücre yok."}
                </div>
              ) : (
                <div style={{ maxHeight: 320, overflowY: "auto", padding: "6px 0" }}>
                  {emptyCapped.map((cell) => (
                    <div
                      key={cell}
                      className="uw-list-row"
                      onClick={() => copyCell(cell)}
                      title="Kopyalamak için tıklayın"
                    >
                      <span className="mono" style={{ flex: 1, fontSize: 12 }}>
                        {cell}
                      </span>
                      <Copy size={12} color="var(--faint)" />
                    </div>
                  ))}
                  {emptyShown.length > EMPTY_RENDER_CAP && (
                    <div style={{ padding: "8px 16px", fontSize: 11.5, color: "var(--faint)" }}>
                      İlk {EMPTY_RENDER_CAP} hücre gösteriliyor (toplam {emptyShown.length}). Daraltmak için filtreleyin.
                    </div>
                  )}
                </div>
              )}
            </div>
          </div>
        </div>
      ) : null}
    </PanelShell>
  );
}
