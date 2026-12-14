// Sim panel: run one of the project's lowered scripts (`fn`s) on the
// headless `uw_sim` Vm and inspect the observable end state — messages,
// globals, current menu/scene, step count. Backend lowers the project
// with the core compiler (`sim_project` / `sim_run`).
//
// Honest bounds (also stated in the panel): the Vm executes only its
// supported op classes; an unsupported op returns as the run's error.
// A sim run is NOT in-game proof — the engine owns anything it does not
// model (party movement, presentation rendering, ...).

import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { CSSProperties, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, FlaskConical, Info, Play, RefreshCw, Search } from "lucide-react";
import {
  api,
  inTauri,
  type SimProjectResult,
  type SimRunResult,
  type SimScript,
} from "../../api";
import { useStudio } from "../../store";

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

function rowHover(e: MouseEvent<HTMLDivElement>, on: boolean): void {
  e.currentTarget.style.background = on ? "var(--surface-hover)" : "transparent";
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

function SectionTitle({ children }: { children: ReactNode }) {
  return (
    <div style={{ color: "var(--text-strong)", fontSize: 12, fontWeight: 600, marginBottom: 4 }}>
      {children}
    </div>
  );
}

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
  // Workspace-scoped token for sim runs: a run started in workspace A must
  // never write its result into workspace B's panel after a switch.
  const simRunSeqRef = useRef(0);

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

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, background: "var(--bg)" }}>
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
        <FlaskConical size={13} color="var(--muted)" />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Simülasyon</span>
        {loaded ? (
          <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
            {project.scripts.length} betik
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          disabled={!inTauri || !workspace || loading}
          title={
            !inTauri
              ? "Tarayıcı modunda çalışmaz — masaüstü uygulamasında açın"
              : !workspace
                ? "Önce bir klasör açın"
                : "Projeyi yeniden indirip betik listesini yenile"
          }
          style={{
            ...btnBase,
            opacity: !inTauri || !workspace || loading ? 0.55 : 1,
            cursor: !inTauri || !workspace || loading ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || !workspace || loading, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || !workspace || loading, false)}
          onClick={() => void load()}
        >
          <RefreshCw size={13} />
          Yenile
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda bu panel çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Betikler, açık UW projesinin core derleyicisiyle indirilip başsız Vm'de koşulur."
        />
      ) : loading && !loaded ? (
        <CenterNote icon="info" title="Proje indiriliyor…" body="Kaynaklar ayrıştırılıp core derleyiciyle indiriliyor." />
      ) : error && !loaded ? (
        <CenterNote icon="error" title="Proje indirilemedi." body={error} />
      ) : (
        <>
          <div
            style={{
              flexShrink: 0,
              padding: "8px 12px",
              borderBottom: "1px solid var(--border)",
              display: "flex",
              alignItems: "center",
              gap: 8,
            }}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: 6,
                background: "var(--input-bg)",
                border: "1px solid var(--input-border)",
                borderRadius: 4,
                padding: "0 8px",
                height: 27,
                width: 260,
              }}
            >
              <Search size={13} color="var(--muted)" />
              <input
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder="Betik ara"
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
            <span style={{ color: "var(--faint)", fontSize: 11.5 }}>
              Başsız Vm koşusu — oyunda kanıt değildir; kaynaklar bu paneli değiştirmez.
            </span>
          </div>

          {error && loaded ? (
            <div
              style={{
                flexShrink: 0,
                margin: "8px 12px 0",
                padding: "6px 8px",
                border: "1px solid var(--border)",
                borderRadius: 4,
                background: "var(--chrome)",
                color: "var(--error)",
                fontSize: 12,
                userSelect: "text",
                whiteSpace: "pre-wrap",
              }}
            >
              Yenileme başarısız, önceki liste gösteriliyor: {error}
            </div>
          ) : null}
          {(project?.warnings.length ?? 0) > 0 ? (
            <div
              style={{
                flexShrink: 0,
                margin: "8px 12px 0",
                padding: "6px 8px",
                border: "1px solid var(--border)",
                borderRadius: 4,
                background: "var(--chrome)",
                color: "var(--muted)",
                fontSize: 12,
                userSelect: "text",
                whiteSpace: "pre-wrap",
              }}
            >
              {(project?.warnings ?? []).slice(0, 3).join("\n")}
            </div>
          ) : null}

          <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
            {/* Script list */}
            <div
              style={{
                width: 300,
                flexShrink: 0,
                borderRight: "1px solid var(--border)",
                overflowY: "auto",
                padding: "4px 0",
              }}
            >
              {scripts.map((s) => {
                const isSelected = selectedName === s.name;
                const ranHere = result !== null && result.script === s.name;
                return (
                  <div
                    key={s.name}
                    role="button"
                    tabIndex={0}
                    title={s.origin ?? undefined}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 6,
                      padding: "4px 12px",
                      cursor: "pointer",
                      background: isSelected ? "var(--list-selected)" : "transparent",
                      color: isSelected ? "var(--text-strong)" : "var(--text)",
                    }}
                    onMouseEnter={(e) => {
                      if (!isSelected) rowHover(e, true);
                    }}
                    onMouseLeave={(e) => rowHover(e, false)}
                    onClick={() => setSelectedName(s.name)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        setSelectedName(s.name);
                      }
                    }}
                  >
                    <span className="mono" style={{ flex: 1, minWidth: 0, fontSize: 12, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {s.name}
                    </span>
                    <span className="mono" style={{ color: "var(--faint)", fontSize: 10.5 }}>
                      {s.ops} op
                    </span>
                    {ranHere && result.completed === null ? (
                      <span title={result.error ?? undefined} style={{ color: "var(--error)", display: "inline-flex" }}>
                        <AlertTriangle size={13} />
                      </span>
                    ) : null}
                  </div>
                );
              })}
              {scripts.length === 0 ? (
                <div style={{ color: "var(--muted)", fontSize: 12, padding: "10px 12px" }}>
                  {loaded && (project?.scripts.length ?? 0) === 0
                    ? "Bu projede çalıştırılabilir betik yok (fn tanımlanmamış olabilir)."
                    : "Eşleşen betik yok."}
                </div>
              ) : null}
            </div>

            {/* Runner + result */}
            <div style={{ flex: 1, minWidth: 0, overflowY: "auto", padding: "12px 14px" }}>
              {!selected ? (
                <div style={{ color: "var(--muted)", fontSize: 12.5 }}>
                  Soldan bir betik seçin; parametreleriyle Vm'de koşup sonucu burada görün.
                </div>
              ) : (
                <>
                  <div className="mono" style={{ color: "var(--text-strong)", fontSize: 13, fontWeight: 600, wordBreak: "break-word" }}>
                    {selected.name}
                  </div>
                  <div className="mono" style={{ color: "var(--faint)", fontSize: 11.5, marginTop: 3 }}>
                    {selected.ops} işlem{selected.origin ? ` · ${selected.origin}` : ""}
                  </div>

                  <div style={{ display: "flex", alignItems: "center", gap: 8, marginTop: 12, flexWrap: "wrap" }}>
                    <input
                      value={paramsText}
                      onChange={(e) => {
                        setParamsText(e.target.value);
                        setParamsError(null);
                      }}
                      placeholder="Parametreler: 5, -2, 0 (isteğe bağlı)"
                      className="mono"
                      style={{
                        width: 280,
                        height: 27,
                        background: "var(--input-bg)",
                        border: "1px solid var(--input-border)",
                        borderRadius: 4,
                        color: "var(--text)",
                        fontSize: 12.5,
                        padding: "0 8px",
                        fontFamily: "inherit",
                      }}
                    />
                    <button
                      type="button"
                      disabled={!workspace || running}
                      title="Seçili betiği Vm'de koş"
                      style={{
                        ...btnBase,
                        opacity: !workspace || running ? 0.55 : 1,
                        cursor: !workspace || running ? "default" : "pointer",
                      }}
                      onMouseEnter={(e) => btnHover(e, !workspace || running, true)}
                      onMouseLeave={(e) => btnHover(e, !workspace || running, false)}
                      onClick={() => void runSelected()}
                    >
                      <Play size={13} />
                      {running ? "Koşuluyor…" : "Koş"}
                    </button>
                  </div>
                  {paramsError ? (
                    <div style={{ color: "var(--error)", fontSize: 12, marginTop: 6 }}>{paramsError}</div>
                  ) : null}
                  {runError ? (
                    <div
                      style={{
                        marginTop: 10,
                        padding: "6px 8px",
                        border: "1px solid var(--border)",
                        borderRadius: 4,
                        background: "var(--chrome)",
                        color: "var(--error)",
                        fontSize: 12,
                        userSelect: "text",
                        whiteSpace: "pre-wrap",
                      }}
                    >
                      {runError}
                    </div>
                  ) : null}

                  {result ? (
                    <div style={{ marginTop: 16 }}>
                      <SectionTitle>
                        {result.script} —{" "}
                        {result.completed === null
                          ? "hata"
                          : result.completed
                            ? "tamamlandı"
                            : "üst koşulda durdu"}
                      </SectionTitle>
                      <div className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
                        {result.steps} adım
                        {result.currentMenu !== null ? ` · menü ${result.currentMenu}` : ""}
                        {result.currentScene !== null ? ` · sahne ${result.currentScene}` : ""}
                        {` · sonuç ${result.triggerResult}`}
                      </div>
                      {result.error ? (
                        <div
                          style={{
                            marginTop: 8,
                            padding: "6px 8px",
                            border: "1px solid var(--border)",
                            borderRadius: 4,
                            background: "var(--chrome)",
                            color: "var(--error)",
                            fontSize: 12,
                            userSelect: "text",
                            wordBreak: "break-word",
                          }}
                        >
                          {result.error}
                        </div>
                      ) : null}
                      {result.messages.length > 0 ? (
                        <div style={{ marginTop: 12 }}>
                          <SectionTitle>Mesajlar</SectionTitle>
                          {result.messages.map((m, i) => (
                            <div key={i} style={{ color: "var(--text)", fontSize: 12.5, padding: "2px 0", userSelect: "text" }}>
                              {m}
                            </div>
                          ))}
                        </div>
                      ) : null}
                      {result.logMessages.length > 0 ? (
                        <div style={{ marginTop: 12 }}>
                          <SectionTitle>Log mesajları</SectionTitle>
                          {result.logMessages.map((m, i) => (
                            <div key={i} style={{ color: "var(--muted)", fontSize: 12.5, padding: "2px 0", userSelect: "text" }}>
                              {m}
                            </div>
                          ))}
                        </div>
                      ) : null}
                      {result.globals.length > 0 ? (
                        <div style={{ marginTop: 12 }}>
                          <SectionTitle>Globaller</SectionTitle>
                          <div style={{ display: "flex", flexDirection: "column", gap: 1 }}>
                            {result.globals.map(([k, v]) => (
                              <div
                                key={k}
                                style={{
                                  display: "grid",
                                  gridTemplateColumns: "1fr auto",
                                  gap: 12,
                                  padding: "2px 8px",
                                  borderRadius: 4,
                                  background: "var(--chrome)",
                                }}
                              >
                                <span className="mono" style={{ color: "var(--text)", fontSize: 12 }}>{k}</span>
                                <span className="mono" style={{ color: "var(--muted)", fontSize: 12 }}>{v}</span>
                              </div>
                            ))}
                          </div>
                        </div>
                      ) : null}
                      {result.unboundNames.length > 0 ? (
                        <div style={{ color: "var(--warning)", fontSize: 12, marginTop: 10, userSelect: "text" }}>
                          Bağlanmamış adlar (yazım hatası olabilir): {result.unboundNames.join(", ")}
                        </div>
                      ) : null}
                    </div>
                  ) : (
                    <div style={{ color: "var(--faint)", fontSize: 12, marginTop: 16 }}>
                      Henüz koşulmadı. Koş sonuçları: durum, mesajlar, globaller ve adım sayısı burada görünür.
                    </div>
                  )}
                </>
              )}
            </div>
          </div>
        </>
      )}
    </div>
  );
}
