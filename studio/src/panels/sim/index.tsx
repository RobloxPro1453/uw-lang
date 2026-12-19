// Sim panel: run one of the project's lowered scripts (`fn`s) on the
// headless `uw_sim` Vm and inspect observable end state — messages,
// globals, current menu/scene, step count. Selecting another script clears
// stale output immediately.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, CheckCircle2, Play, RefreshCw } from "lucide-react";
import {
  api,
  inTauri,
  type SimProjectResult,
  type SimRunResult,
  type SimScript,
} from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import { EmptyState, SearchField, StatStrip } from "../../components/ui";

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
    <div className="uw-panel">
      {/* Single unified toolbar */}
      <div className="uw-toolbar">
        <SearchField
          value={filter}
          onChange={setFilter}
          placeholder="Betik ara..."
          style={{ width: 220, height: 26 }}
        />
        {loaded && <span className="uw-toolbar-meta">{project.scripts.length} betik</span>}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          disabled={!inTauri || !workspace || loading}
          onClick={() => void load()}
        >
          <RefreshCw size={12} />
          Yenile
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Simülasyon masaüstü uygulamasında çalışır." />
      ) : !workspace ? (
        <CenterNote icon="info" title="Önce bir klasör açın." />
      ) : loading && !loaded ? (
        <CenterNote icon="info" title="Proje indiriliyor..." />
      ) : error && !loaded ? (
        <CenterNote icon="error" title="Proje indirilemedi." body={error} />
      ) : (
        <div className="uw-split">
          {/* Left: compact script list */}
          <div className="uw-pane-list" style={{ width: 248 }}>
            <div className="uw-scroll" style={{ padding: "4px 0" }}>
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
                        fontSize: "var(--fs-md)",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {s.name}
                    </span>
                    <span className="mono uw-num" style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>
                      {s.ops}
                    </span>
                  </div>
                );
              })}
              {scripts.length === 0 && (
                <div style={{ color: "var(--muted)", fontSize: "var(--fs-md)", padding: "12px 14px" }}>
                  {loaded && (project?.scripts.length ?? 0) === 0
                    ? "Çalıştırılabilir betik yok."
                    : "Eşleşen betik yok."}
                </div>
              )}
            </div>
          </div>

          {/* Right: flat VM runner + split output/globals */}
          <div className="uw-pane-detail">
            {error && loaded && (
              <div className="uw-banner uw-banner-error" style={{ margin: "8px 12px 0", userSelect: "text" }}>
                {error}
              </div>
            )}
            {(project?.warnings.length ?? 0) > 0 && (
              <div
                style={{
                  padding: "5px 14px",
                  borderBottom: "1px solid var(--border)",
                  color: "var(--warning)",
                  fontSize: "var(--fs-sm)",
                }}
              >
                {(project?.warnings ?? []).slice(0, 2).join(" · ")}
              </div>
            )}

            {!selected ? (
              <EmptyState title="Soldan bir betik seçin" />
            ) : (
              <>
                {/* Sticky command bar for selected script */}
                <div
                  style={{
                    flexShrink: 0,
                    display: "flex",
                    alignItems: "center",
                    gap: 8,
                    padding: "8px 14px",
                    borderBottom: "1px solid var(--border)",
                    background: "var(--surface-subtle)",
                    flexWrap: "wrap",
                  }}
                >
                  <span className="mono uw-heading" style={{ fontSize: "var(--fs-md)" }}>
                    {selected.name}
                  </span>
                  <span className="uw-badge">{selected.ops} op</span>
                  {selected.origin && <span className="uw-badge">{selected.origin}</span>}
                  <div style={{ flex: 1 }} />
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
                    placeholder="Parametre: 5, -2, 0"
                    style={{ width: 200, height: 26, fontSize: "var(--fs-md)" }}
                  />
                  <button
                    type="button"
                    className="uw-btn uw-btn-primary uw-btn-sm"
                    disabled={!workspace || running}
                    onClick={() => void runSelected()}
                  >
                    <Play size={11} />
                    {running ? "Koşuluyor..." : "Koş"}
                  </button>
                </div>

                {(paramsError || runError) && (
                  <div className="uw-banner uw-banner-error" style={{ margin: "8px 14px 0", userSelect: "text" }}>
                    {paramsError || runError}
                  </div>
                )}

                {activeResult ? (
                  <>
                    <StatStrip
                      items={[
                        {
                          label: "Durum",
                          value: (
                            <span style={{ display: "inline-flex", alignItems: "center", gap: 5 }}>
                              {activeResult.completed === null ? (
                                <AlertTriangle size={13} />
                              ) : (
                                <CheckCircle2 size={13} />
                              )}
                              {activeResult.completed === null
                                ? "Hata"
                                : activeResult.completed
                                  ? "Tamamlandı"
                                  : "Koşulda durdu"}
                            </span>
                          ),
                          tone: activeResult.completed === null ? "error" : "success",
                        },
                        { label: "Adım", value: activeResult.steps },
                        { label: "Sonuç", value: activeResult.triggerResult },
                        ...(activeResult.currentMenu !== null
                          ? [{ label: "Menü", value: activeResult.currentMenu }]
                          : []),
                        ...(activeResult.currentScene !== null
                          ? [{ label: "Sahne", value: activeResult.currentScene }]
                          : []),
                      ]}
                    />

                    {activeResult.error && (
                      <div className="uw-banner uw-banner-error" style={{ margin: "10px 14px 0", userSelect: "text" }}>
                        {activeResult.error.replace(
                          /^UnsupportedOp\("([^"]+)"\)$/,
                          "Simülatörde desteklenmeyen işlem: $1 (gerçek oyunda çalışır).",
                        )}
                      </div>
                    )}

                    {activeResult.unboundNames.length > 0 && (
                      <div className="uw-banner uw-banner-warn" style={{ margin: "8px 14px 0", userSelect: "text" }}>
                        Bağlanmamış adlar: {activeResult.unboundNames.join(", ")}
                      </div>
                    )}

                    {/* Split output: left messages/logs, right globals table */}
                    <div className="uw-split">
                      <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", borderRight: "1px solid var(--border)" }}>
                        <div style={{ padding: "6px 14px", borderBottom: "1px solid var(--border)", fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--muted)" }}>
                          Çıktı ({activeResult.messages.length + activeResult.logMessages.length})
                        </div>
                        <div className="uw-scroll mono" style={{ padding: "10px 14px", fontSize: "var(--fs-md)", lineHeight: 1.55, userSelect: "text" }}>
                          {activeResult.messages.length === 0 && activeResult.logMessages.length === 0 ? (
                            <span style={{ color: "var(--faint)" }}>Mesaj yok.</span>
                          ) : (
                            <>
                              {activeResult.messages.map((m, i) => (
                                <div key={`m-${i}`} style={{ color: "var(--text-strong)" }}>
                                  {m}
                                </div>
                              ))}
                              {activeResult.logMessages.map((m, i) => (
                                <div key={`l-${i}`} style={{ color: "var(--muted)" }}>
                                  {m}
                                </div>
                              ))}
                            </>
                          )}
                        </div>
                      </div>

                      <div style={{ width: 290, flexShrink: 0, display: "flex", flexDirection: "column" }}>
                        <div style={{ padding: "6px 12px", borderBottom: "1px solid var(--border)", fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--muted)" }}>
                          Değişen Globaller ({activeResult.globals.length})
                        </div>
                        <div className="uw-scroll">
                          {activeResult.globals.length === 0 ? (
                            <div style={{ padding: "10px 12px", fontSize: "var(--fs-md)", color: "var(--faint)" }}>
                              Global değişiklik yok.
                            </div>
                          ) : (
                            <table className="uw-table">
                              <tbody>
                                {activeResult.globals.map(([k, v]) => (
                                  <tr key={k}>
                                    <td className="mono" style={{ color: "var(--text)" }}>
                                      {k}
                                    </td>
                                    <td className="mono num" style={{ color: "var(--link)" }}>
                                      {v}
                                    </td>
                                  </tr>
                                ))}
                              </tbody>
                            </table>
                          )}
                        </div>
                      </div>
                    </div>
                  </>
                ) : (
                  <EmptyState
                    title="Çalıştırmaya hazır"
                    description="Koş düğmesine bastığınızda VM çıktısı ve değişen globaller burada görünür."
                  />
                )}
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
