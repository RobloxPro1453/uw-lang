// Sim panel: run one of the project's lowered scripts (`fn`s) on the
// headless `uw_sim` Vm and inspect observable end state — messages,
// globals, current menu/scene, step count. Selecting another script clears
// stale output immediately.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, CheckCircle2, FlaskConical, Play, RefreshCw } from "lucide-react";
import {
  api,
  inTauri,
  type SimProjectResult,
  type SimRunResult,
  type SimScript,
} from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import { Badge, PanelShell, PanelToolbar, SearchField, StatTile } from "../../components/ui";

export default function SimPanel(_props: IDockviewPanelProps) {
  const { workspace } = useStudio();
  const [project, setProject] = useState<SimProjectResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [selectedName, setSelectedName] = useState<string | null>(null);
  const [paramsText, setParamsText] = useState("");
  const [paramsError, setParamsError] = useState<string | null>(null);
  const [running, setRunning] = useState(false);
  const [runError, setRunError] = useState<string | null>(null);
  const [result, setResult] = useState<SimRunResult | null>(null);
  const runRef = useRef(0);
  const simRunSeqRef = useRef(0);

  const selectScript = useCallback((name: string) => {
    simRunSeqRef.current += 1;
    setSelectedName(name);
    setRunning(false);
    setResult(null);
    setRunError(null);
    setParamsError(null);
  }, []);

  const load = useCallback(async () => {
    if (!inTauri || !workspace) return;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    setError(null);
    try {
      const out = await api.simProject(workspace);
      if (stale()) return;
      setProject(out);
      setSelectedName((prev) =>
        prev && out.scripts.some((s) => s.name === prev) ? prev : (out.scripts[0]?.name ?? null),
      );
      setResult(null);
      setRunError(null);
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setLoading(false);
    }
  }, [workspace]);

  useEffect(() => {
    void load();
    return () => {
      runRef.current += 1;
    };
  }, [load]);

  useEffect(() => {
    simRunSeqRef.current += 1;
    setRunning(false);
    setProject(null);
    setFilter("");
    setSelectedName(null);
    setResult(null);
    setParamsText("");
    setParamsError(null);
    setRunError(null);
  }, [workspace]);

  const scripts = useMemo(() => {
    const needle = filter.trim().toLowerCase();
    const all = project?.scripts ?? [];
    return needle ? all.filter((s) => s.name.toLowerCase().includes(needle)) : all;
  }, [project, filter]);

  const selected: SimScript | null =
    project?.scripts.find((s) => s.name === selectedName) ?? null;

  const parseParams = (): number[] | null => {
    const trimmed = paramsText.trim();
    if (!trimmed) return [];
    const parts = trimmed.split(/[,\s]+/).filter(Boolean);
    const values: number[] = [];
    for (const part of parts) {
      const n = Number(part);
      if (!Number.isInteger(n)) {
        setParamsError(`Parametre tam sayı olmalı: "${part}"`);
        return null;
      }
      values.push(n);
    }
    setParamsError(null);
    return values;
  };

  const runSelected = async () => {
    if (!workspace || !selected || running) return;
    const params = parseParams();
    if (params === null) return;
    const seq = ++simRunSeqRef.current;
    const stale = () => simRunSeqRef.current !== seq;
    setRunning(true);
    setRunError(null);
    setResult(null);
    try {
      const out = await api.simRun(workspace, selected.name, params);
      if (!stale()) setResult(out);
    } catch (e: unknown) {
      if (!stale()) setRunError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setRunning(false);
    }
  };

  const loaded = project !== null;
  const activeResult = result && selected && result.script === selected.name ? result : null;

  return (
    <PanelShell>
      <PanelToolbar
        icon={<FlaskConical size={14} />}
        title="Simülasyon"
        meta={loaded ? <Badge>{project.scripts.length} betik</Badge> : undefined}
        actions={
          <button
            type="button"
            className="uw-btn"
            disabled={!inTauri || !workspace || loading}
            onClick={() => void load()}
            title="Projeyi yeniden indirip betik listesini yenile"
          >
            <RefreshCw size={12} />
            Yenile
          </button>
        }
      />

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda bu panel çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Betikler, açık UW projesinin core derleyicisiyle indirilip başsız VM'de koşulur."
        />
      ) : loading && !loaded ? (
        <CenterNote icon="info" title="Proje indiriliyor…" body="Kaynaklar ayrıştırılıp core derleyiciyle indiriliyor." />
      ) : error && !loaded ? (
        <CenterNote icon="error" title="Proje indirilemedi." body={error} />
      ) : (
        <div className="uw-split">
          {/* Left pane: searchable script list */}
          <div className="uw-pane-list" style={{ width: 290 }}>
            <div style={{ padding: "10px 10px 8px", borderBottom: "1px solid var(--border)" }}>
              <SearchField value={filter} onChange={setFilter} placeholder="Betik ara…" />
            </div>
            <div className="uw-scroll" style={{ padding: "6px 0" }}>
              {scripts.map((s) => {
                const isSelected = selectedName === s.name;
                return (
                  <div
                    key={s.name}
                    role="button"
                    tabIndex={0}
                    title={s.origin ?? undefined}
                    className={`uw-list-row ${isSelected ? "selected" : ""}`}
                    onClick={() => selectScript(s.name)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        selectScript(s.name);
                      }
                    }}
                  >
                    <span
                      className="mono"
                      style={{
                        flex: 1,
                        minWidth: 0,
                        fontSize: 12,
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {s.name}
                    </span>
                    <span className="mono" style={{ color: "var(--faint)", fontSize: 11 }}>
                      {s.ops} op
                    </span>
                  </div>
                );
              })}
              {scripts.length === 0 && (
                <div style={{ color: "var(--muted)", fontSize: 12, padding: "12px 14px" }}>
                  {loaded && (project?.scripts.length ?? 0) === 0
                    ? "Bu projede çalıştırılabilir betik yok."
                    : "Eşleşen betik yok."}
                </div>
              )}
            </div>
          </div>

          {/* Right pane: runner card + output card */}
          <div className="uw-pane-detail uw-scroll" style={{ padding: "18px 22px 28px" }}>
            <div style={{ maxWidth: 820, display: "flex", flexDirection: "column", gap: 14 }}>
              {error && loaded && (
                <div className="uw-banner uw-banner-error" style={{ userSelect: "text" }}>
                  Yenileme başarısız, önceki liste gösteriliyor: {error}
                </div>
              )}
              {(project?.warnings.length ?? 0) > 0 && (
                <div className="uw-banner uw-banner-warn" style={{ userSelect: "text", whiteSpace: "pre-wrap" }}>
                  {(project?.warnings ?? []).slice(0, 3).join("\n")}
                </div>
              )}

              {!selected ? (
                <div className="uw-card" style={{ color: "var(--muted)", fontSize: 12.5 }}>
                  Soldan bir betik seçin; isteğe bağlı parametrelerle başsız VM'de çalıştırıp sonucu burada görün.
                </div>
              ) : (
                <>
                  {/* Runner card */}
                  <div className="uw-card" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
                    <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                      <span className="mono uw-heading" style={{ fontSize: 14, wordBreak: "break-word" }}>
                        {selected.name}
                      </span>
                      <Badge tone="accent">{selected.ops} işlem</Badge>
                      {selected.origin && <Badge>{selected.origin}</Badge>}
                    </div>
                    <div style={{ fontSize: 12, color: "var(--muted)" }}>
                      Başsız VM koşusu — kaynak dosyaları değiştirmez; oyunda kesin kanıt değildir.
                    </div>
                    <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                      <input
                        className="uw-input mono"
                        value={paramsText}
                        onChange={(e) => {
                          setParamsText(e.target.value);
                          setParamsError(null);
                        }}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") void runSelected();
                        }}
                        placeholder="Parametreler: 5, -2, 0 (isteğe bağlı)"
                        style={{ flex: "1 1 240px", maxWidth: 360 }}
                      />
                      <button
                        type="button"
                        className="uw-btn uw-btn-primary"
                        disabled={!workspace || running}
                        onClick={() => void runSelected()}
                      >
                        <Play size={12} />
                        {running ? "Koşuluyor…" : "Betiği Koş"}
                      </button>
                    </div>
                    {paramsError && (
                      <div style={{ color: "var(--error)", fontSize: 12 }}>{paramsError}</div>
                    )}
                    {runError && (
                      <div className="uw-banner uw-banner-error" style={{ userSelect: "text" }}>
                        {runError}
                      </div>
                    )}
                  </div>

                  {/* Result card */}
                  {activeResult ? (
                    <div className="uw-card" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
                      <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                        {activeResult.completed === null ? (
                          <AlertTriangle size={15} color="var(--error)" />
                        ) : (
                          <CheckCircle2 size={15} color="var(--success)" />
                        )}
                        <span className="uw-heading" style={{ fontSize: 13.5 }}>
                          {activeResult.completed === null
                            ? "Koşu Hata ile Durdu"
                            : activeResult.completed
                              ? "Koşu Tamamlandı"
                              : "Üst Koşulda Durdu"}
                        </span>
                      </div>

                      <div
                        style={{
                          display: "grid",
                          gridTemplateColumns: "repeat(auto-fit, minmax(120px, 1fr))",
                          gap: 8,
                        }}
                      >
                        <StatTile value={activeResult.steps} label="Adım" />
                        <StatTile value={activeResult.triggerResult} label="Sonuç" />
                        {activeResult.currentMenu !== null && (
                          <StatTile value={activeResult.currentMenu} label="Menü" />
                        )}
                        {activeResult.currentScene !== null && (
                          <StatTile value={activeResult.currentScene} label="Sahne" />
                        )}
                      </div>

                      {activeResult.error && (
                        <div className="uw-banner uw-banner-error" style={{ userSelect: "text" }}>
                          {activeResult.error.replace(
                            /^UnsupportedOp\("([^"]+)"\)$/,
                            "Bu işlem simülatörde henüz desteklenmiyor: $1 (gerçek oyunda çalışır).",
                          )}
                        </div>
                      )}

                      {activeResult.messages.length > 0 && (
                        <div>
                          <div className="uw-section-title">Mesajlar</div>
                          <div className="uw-code-block">
                            {activeResult.messages.map((m, i) => (
                              <div key={i}>{m}</div>
                            ))}
                          </div>
                        </div>
                      )}

                      {activeResult.logMessages.length > 0 && (
                        <div>
                          <div className="uw-section-title">Log Mesajları</div>
                          <div className="uw-code-block" style={{ color: "var(--muted)" }}>
                            {activeResult.logMessages.map((m, i) => (
                              <div key={i}>{m}</div>
                            ))}
                          </div>
                        </div>
                      )}

                      {activeResult.globals.length > 0 && (
                        <div>
                          <div className="uw-section-title">Değişen Globaller</div>
                          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                            {activeResult.globals.map(([k, v]) => (
                              <div
                                key={k}
                                style={{
                                  display: "flex",
                                  justifyContent: "space-between",
                                  padding: "6px 10px",
                                  borderRadius: 6,
                                  background: "var(--input-bg)",
                                  border: "1px solid var(--border)",
                                }}
                              >
                                <span className="mono" style={{ fontSize: 12, color: "var(--text-strong)" }}>
                                  {k}
                                </span>
                                <span className="mono" style={{ fontSize: 12, color: "var(--link)" }}>
                                  {v}
                                </span>
                              </div>
                            ))}
                          </div>
                        </div>
                      )}

                      {activeResult.unboundNames.length > 0 && (
                        <div className="uw-banner uw-banner-warn" style={{ userSelect: "text" }}>
                          Bağlanmamış adlar: {activeResult.unboundNames.join(", ")}
                        </div>
                      )}
                    </div>
                  ) : (
                    <div
                      className="uw-card"
                      style={{
                        color: "var(--muted)",
                        fontSize: 12.5,
                        textAlign: "center",
                        padding: "24px 16px",
                      }}
                    >
                      Bu betik henüz koşulmadı. Yukarıdaki <strong>Betiği Koş</strong> düğmesine basınca durum, mesajlar ve globaller burada görünür.
                    </div>
                  )}
                </>
              )}
            </div>
          </div>
        </div>
      )}
    </PanelShell>
  );
}
