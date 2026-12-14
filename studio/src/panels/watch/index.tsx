// Watch panel: polls a stateless backend snapshot of the project's `.uw`
// files every 2 seconds; on change it debounces, runs `uw check` through
// the store (single-job lock), and optionally builds when clean. The
// backend holds no watcher state — this panel owns the diff and the loop.

import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Eye, Info, Play, Square } from "lucide-react";
import { api, inTauri, type WatchEntry } from "../../api";
import { useStudio } from "../../store";

const POLL_MS = 2000;
const DEBOUNCE_MS = 900;
const EVENT_CAP = 50;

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

interface WatchEvent {
  time: string;
  files: string[];
  total: number;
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
      <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500, maxWidth: 440 }}>{title}</span>
      {body ? (
        <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 440, userSelect: "text", lineHeight: 1.5 }}>
          {body}
        </span>
      ) : null}
    </div>
  );
}

export default function WatchPanel(_props: IDockviewPanelProps) {
  const { workspace, openEditor, runCheck, runBuild, checkState, pushConsole } = useStudio();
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
        if (!autoCheckRef.current) return;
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

  const toggleBtn = (
    active: boolean,
    label: string,
    title: string,
    onClick: () => void,
  ) => (
    <button
      type="button"
      aria-pressed={active}
      title={title}
      style={{
        ...btnBase,
        height: 24,
        fontSize: 11.5,
        color: active ? "var(--text-strong)" : "var(--text)",
        fontWeight: active ? 600 : 500,
      }}
      onMouseEnter={(e) => btnHover(e, false, true)}
      onMouseLeave={(e) => btnHover(e, false, false)}
      onClick={onClick}
    >
      {label}
    </button>
  );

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
        <Eye size={13} color={watching ? "var(--accent)" : "var(--muted)"} />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Watch</span>
        <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
          {watching
            ? `izleniyor${fileCount !== null ? ` · ${fileCount} dosya` : ""}${lastChange ? ` · son değişiklik ${lastChange}` : ""}`
            : "durdu"}
        </span>
        <span style={{ flex: 1 }} />
        <button
          type="button"
          disabled={!inTauri || !workspace}
          title={
            !inTauri
              ? "Tarayıcı modunda çalışmaz — masaüstü uygulamasında açın"
              : !workspace
                ? "Önce bir klasör açın"
                : watching
                  ? "İzlemeyi durdur"
                  : "Dosya değişikliklerini izlemeye başla"
          }
          style={{
            ...btnBase,
            opacity: !inTauri || !workspace ? 0.55 : 1,
            cursor: !inTauri || !workspace ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || !workspace, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || !workspace, false)}
          onClick={toggleWatching}
        >
          {watching ? <Square size={12} /> : <Play size={12} />}
          {watching ? "Durdur" : "Başlat"}
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda watch çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Watch, açık projenin .uw dosyalarını izler; değişince otomatik kontrol (ve istersen derleme) koşar."
        />
      ) : (
        <>
          <div
            style={{
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 8,
              padding: "8px 12px",
              borderBottom: "1px solid var(--border)",
              flexWrap: "wrap",
            }}
          >
            {toggleBtn(autoCheck, "Otomatik kontrol", "Değişiklikte uw check koş (Sorunlar paneline yazar)", () =>
              setAutoCheck((v) => !v),
            )}
            {toggleBtn(autoBuild, "Temizse derle", "Kontrol temizse uw build de koş (Konsol panelinde izlenir)", () =>
              setAutoBuild((v) => !v),
            )}
            <span style={{ flex: 1 }} />
            <span style={{ color: "var(--faint)", fontSize: 11.5 }}>
              2 sn'de bir yoklama · değişiklikten ~1 sn sonra kontrol
            </span>
          </div>

          {error ? (
            <div
              style={{
                flexShrink: 0,
                padding: "6px 12px",
                borderBottom: "1px solid var(--border)",
                background: "var(--chrome)",
                color: "var(--error)",
                fontSize: 12,
                userSelect: "text",
              }}
            >
              Anlık görüntü alınamadı: {error}
            </div>
          ) : null}
          {truncated ? (
            <div
              style={{
                flexShrink: 0,
                padding: "6px 12px",
                borderBottom: "1px solid var(--border)",
                color: "var(--warning)",
                fontSize: 11.5,
              }}
            >
              Dosya sayısı üst sınırı aştı; izleme kısmi olabilir.
            </div>
          ) : null}

          <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "10px 12px" }}>
            {!watching && events.length === 0 ? (
              <div style={{ color: "var(--muted)", fontSize: 12.5, lineHeight: 1.6, userSelect: "text" }}>
                Başlat'a basın: proje .uw dosyalarındaki her değişiklik burada listelenir ve
                (seçiliyse) otomatik kontrol koşar. Derle-kur döngüsünün ilk adımı bu —
                oyun başlatma Başlat düğmesi Oyna panelinde.
              </div>
            ) : events.length === 0 ? (
              <div style={{ color: "var(--muted)", fontSize: 12.5 }}>
                İzleniyor — henüz değişiklik yok.
              </div>
            ) : (
              events.map((ev, i) => (
                <div
                  key={`${ev.time}-${i}`}
                  style={{ padding: "6px 0", borderBottom: "1px solid var(--border)" }}
                >
                  <div style={{ display: "flex", gap: 8, alignItems: "baseline" }}>
                    <span className="mono" style={{ color: "var(--faint)", fontSize: 11 }}>
                      {ev.time}
                    </span>
                    <span style={{ color: "var(--text)", fontSize: 12.5 }}>
                      {ev.total} dosya değişti
                    </span>
                  </div>
                  <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 4 }}>
                    {ev.files.slice(0, 6).map((f) => (
                      <button
                        key={f}
                        type="button"
                        className="mono"
                        title={f}
                        style={{ ...btnBase, height: 22, fontSize: 11, padding: "0 7px" }}
                        onMouseEnter={(e) => btnHover(e, false, true)}
                        onMouseLeave={(e) => btnHover(e, false, false)}
                        onClick={() => openFile(f)}
                      >
                        {f}
                      </button>
                    ))}
                    {ev.total > 6 ? (
                      <span style={{ color: "var(--faint)", fontSize: 11.5, alignSelf: "center" }}>
                        +{ev.total - 6} dosya daha
                      </span>
                    ) : null}
                  </div>
                </div>
              ))
            )}
          </div>
        </>
      )}
    </div>
  );
}
