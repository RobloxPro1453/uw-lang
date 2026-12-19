// Watch panel: polls a stateless backend snapshot of the project's `.uw`
// files every 2 seconds; on change it debounces, runs `uw check` through
// the store (single-job lock), and optionally builds when clean. The
// backend holds no watcher state — this panel owns the diff and the loop.

import { useCallback, useEffect, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Play, Square } from "lucide-react";
import { api, inTauri, type WatchEntry } from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import { EmptyState } from "../../components/ui";

const POLL_MS = 2000;
const DEBOUNCE_MS = 900;
const EVENT_CAP = 50;

interface WatchEvent {
  time: string;
  files: string[];
  total: number;
}


export default function WatchPanel(_props: IDockviewPanelProps) {
  const { workspace, workspaceMode, openEditor, runCheck, runBuild, checkState, pushConsole } = useStudio();
  const modeRef = useRef(workspaceMode);
  modeRef.current = workspaceMode;
  const [watching, setWatching] = useState(false);
  const [autoCheck, setAutoCheck] = useState(true);
  const [autoBuild, setAutoBuild] = useState(false);
  const [fileCount, setFileCount] = useState<number | null>(null);
  const [truncated, setTruncated] = useState(false);
  const [lastChange, setLastChange] = useState<string | null>(null);
  const [events, setEvents] = useState<WatchEvent[]>([]);
  const [error, setError] = useState<string | null>(null);
  const prevRef = useRef<Map<string, WatchEntry> | null>(null);
  const timerRef = useRef<number | undefined>(undefined);
  const autoCheckRef = useRef(autoCheck);
  autoCheckRef.current = autoCheck;
  const autoBuildRef = useRef(autoBuild);
  autoBuildRef.current = autoBuild;
  const checkStateRef = useRef(checkState);
  checkStateRef.current = checkState;

  // Workspace değişince taban sıfırlanır (yeni klasörün ilk anlık görüntüsü taban olur).
  useEffect(() => {
    prevRef.current = null;
    setEvents([]);
    setLastChange(null);
    setFileCount(null);
  }, [workspace]);

  const scheduleCheck = useCallback(() => {
    window.clearTimeout(timerRef.current);
    timerRef.current = window.setTimeout(() => {
      void (async () => {
        if (!autoCheckRef.current || modeRef.current !== "uw") return;
        await runCheck();
        if (autoBuildRef.current && checkStateRef.current.status === "clean") {
          pushConsole("✔ Watch: kontrol temiz — derleniyor");
          await runBuild();
        }
      })();
    }, DEBOUNCE_MS);
  }, [runCheck, runBuild, pushConsole]);

  useEffect(() => {
    if (!watching || !workspace || !inTauri) return;
    let cancelled = false;
    const poll = async () => {
      try {
        const snapshot = await api.watchSnapshot(workspace);
        if (cancelled) return;
        setError(null);
        setTruncated(snapshot.truncated);
        setFileCount(snapshot.entries.length);
        const current = new Map(snapshot.entries.map((e) => [e.path, e]));
        const prev = prevRef.current;
        prevRef.current = current;
        if (!prev) return; // ilk görüntü: taban
        const changed: string[] = [];
        for (const [path, entry] of current) {
          const before = prev.get(path);
          if (!before || before.mtime !== entry.mtime || before.len !== entry.len) {
            changed.push(path);
          }
        }
        for (const path of prev.keys()) {
          if (!current.has(path)) changed.push(path);
        }
        if (changed.length > 0) {
          const now = new Date().toLocaleTimeString("tr-TR");
          setLastChange(now);
          setEvents((prevEvents) =>
            [{ time: now, files: changed.slice(0, 50), total: changed.length }, ...prevEvents].slice(
              0,
              EVENT_CAP,
            ),
          );
          scheduleCheck();
        }
      } catch (e: unknown) {
        if (!cancelled) setError(e instanceof Error ? e.message : String(e));
      }
    };
    void poll();
    const id = window.setInterval(() => void poll(), POLL_MS);
    return () => {
      cancelled = true;
      window.clearInterval(id);
      window.clearTimeout(timerRef.current);
    };
  }, [watching, workspace, scheduleCheck]);

  const toggleWatching = () => {
    if (!watching) {
      prevRef.current = null;
      setEvents([]);
      setLastChange(null);
      setFileCount(null);
    }
    setWatching((v) => !v);
  };

  const openFile = (rel: string) => {
    if (!workspace) return;
    const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
    openEditor(`${ws}/${rel.replace(/\\/g, "/")}`);
  };

  return (
    <div className="uw-panel">
      {/* Single unified toolbar */}
      <div className="uw-toolbar">
        <button
          type="button"
          className={watching ? "uw-btn uw-btn-sm" : "uw-btn uw-btn-primary uw-btn-sm"}
          disabled={!inTauri || !workspace}
          onClick={toggleWatching}
        >
          {watching ? <Square size={11} /> : <Play size={11} />}
          {watching ? "Durdur" : "Başlat"}
        </button>
        <button
          type="button"
          aria-pressed={autoCheck}
          className={`uw-pill ${autoCheck ? "active" : ""}`}
          style={{ height: 24, fontSize: "var(--fs-sm)" }}
          title="Değişiklikte uw check çalıştır"
          onClick={() => setAutoCheck((v) => !v)}
        >
          Otomatik kontrol
        </button>
        <button
          type="button"
          aria-pressed={autoBuild}
          className={`uw-pill ${autoBuild ? "active" : ""}`}
          style={{ height: 24, fontSize: "var(--fs-sm)" }}
          title="Kontrol temizse uw build çalıştır"
          onClick={() => setAutoBuild((v) => !v)}
        >
          Temizse derle
        </button>
        <span style={{ flex: 1 }} />
        <span className="uw-toolbar-meta">
          {watching
            ? `İzleniyor${fileCount !== null ? ` · ${fileCount} dosya` : ""}${lastChange ? ` · son ${lastChange}` : ""}`
            : "Durdu"}
        </span>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Watch masaüstü uygulamasında çalışır." />
      ) : !workspace ? (
        <CenterNote icon="info" title="Önce bir klasör açın." />
      ) : (
        <>
          {error && (
            <div className="uw-banner uw-banner-error" style={{ margin: "8px 12px 0", userSelect: "text" }}>
              {error}
            </div>
          )}
          {truncated && (
            <div style={{ padding: "5px 12px", borderBottom: "1px solid var(--border)", color: "var(--warning)", fontSize: "var(--fs-sm)" }}>
              Dosya sayısı üst sınırı aştı; izleme kısmi olabilir.
            </div>
          )}

          <div className="uw-scroll">
            {events.length === 0 ? (
              <EmptyState
                title={watching ? "Değişiklik bekleniyor" : "İzleme durduruldu"}
                description={
                  watching
                    ? "Proje .uw dosyaları kaydedildiğinde burada listelenir."
                    : "Başlat'a bastığınızda dosya değişiklikleri otomatik denetlenir."
                }
              />
            ) : (
              <table className="uw-table">
                <thead>
                  <tr>
                    <th style={{ width: 92 }}>Saat</th>
                    <th className="num" style={{ width: 80 }}>Değişen</th>
                    <th>Dosyalar</th>
                  </tr>
                </thead>
                <tbody>
                  {events.map((ev, i) => (
                    <tr key={`${ev.time}-${i}`}>
                      <td className="mono uw-num" style={{ color: "var(--muted)" }}>
                        {ev.time}
                      </td>
                      <td className="mono num" style={{ color: "var(--text-strong)" }}>
                        {ev.total}
                      </td>
                      <td>
                        <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
                          {ev.files.slice(0, 8).map((f) => (
                            <button
                              key={f}
                              type="button"
                              className="mono uw-btn uw-btn-sm"
                              title={f}
                              onClick={() => openFile(f)}
                            >
                              {f}
                            </button>
                          ))}
                          {ev.total > 8 && (
                            <span style={{ color: "var(--faint)", fontSize: "var(--fs-sm)", alignSelf: "center" }}>
                              +{ev.total - 8}
                            </span>
                          )}
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </>
      )}
    </div>
  );
}
