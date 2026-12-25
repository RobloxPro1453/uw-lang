// Unified Test & Play Center (UW Studio v2).
// Three clean tabs replacing the legacy manual-exe launcher:
//   1. Oyunda Başlat (`uw run [--windowed] [--no-build]`)
//   2. Otomatik Robot (`uw test [--days N] [--steps N] [--seed N]`)
//   3. Hızlı Simülasyon (`uw play` deterministic interactive session)

import { useCallback, useEffect, useRef, useState } from "react";
import {
  Bot,
  Gamepad2,
  Loader2,
  Play,
  RotateCcw,
  Send,
  Terminal,
  Trash2,
  Undo2,
} from "lucide-react";
import { api, dialogs, inTauri, type ProjectMeta, type RglLogAnalysis } from "../../api";
import { useStudio } from "../../store";

type PlayTab = "run" | "robot" | "sim";

export default function PlayPanel() {
  const { workspace, openFolderDialog, openEditor, pushConsole } = useStudio();
  const [tab, setTab] = useState<PlayTab>("run");
  const [meta, setMeta] = useState<ProjectMeta | null>(null);

  // Tab 1: uw run + rgl_log analysis
  const [windowed, setWindowed] = useState<boolean>(true);
  const [noBuild, setNoBuild] = useState<boolean>(false);
  const [runBusy, setRunBusy] = useState<boolean>(false);
  const [runExit, setRunExit] = useState<number | null>(null);
  const [runLines, setRunLines] = useState<string[]>([]);
  const [rglAnalysis, setRglAnalysis] = useState<RglLogAnalysis | null>(null);
  const [rglBusy, setRglBusy] = useState<boolean>(false);
  const [bundleBusy, setBundleBusy] = useState<boolean>(false);
  const [bundleNote, setBundleNote] = useState<string | null>(null);

  // Tab 2: uw test (robot)
  const [robotDays, setRobotDays] = useState<number>(14);
  const [robotSteps, setRobotSteps] = useState<number>(400);
  const [robotSeed, setRobotSeed] = useState<number>(1);
  const [robotBusy, setRobotBusy] = useState<boolean>(false);
  const [robotExit, setRobotExit] = useState<number | null>(null);
  const [robotLines, setRobotLines] = useState<string[]>([]);

  // Tab 3: uw play (interactive simulation)
  const [simSeed, setSimSeed] = useState<number>(1);
  const [simHistory, setSimHistory] = useState<string[]>(["look"]);
  const [simInput, setSimInput] = useState<string>("");
  const [simBusy, setSimBusy] = useState<boolean>(false);
  const [simOutput, setSimOutput] = useState<string>("");
  const [simError, setSimError] = useState<string | null>(null);

  const logEndRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!inTauri || !workspace) {
      setMeta(null);
      return;
    }
    let live = true;
    void api
      .detectProjectMeta(workspace)
      .then((m) => {
        if (live) setMeta(m);
      })
      .catch(() => {
        if (live) setMeta(null);
      });
    return () => {
      live = false;
    };
  }, [workspace]);

  const streamJob = useCallback(
    async (
      args: string[],
      setBusy: (b: boolean) => void,
      setExit: (code: number | null) => void,
      setLines: React.Dispatch<React.SetStateAction<string[]>>,
    ) => {
      if (!inTauri || !workspace) return;
      setBusy(true);
      setExit(null);
      setLines([`$ uw ${args.join(" ")}`]);
      const unlisten = await api.onLog((line) => {
        setLines((prev) => (prev.length > 4000 ? [...prev.slice(-3500), line] : [...prev, line]));
      });
      try {
        const code = await api.runJob(args, workspace);
        setExit(code);
        setLines((prev) => [...prev, `--- bitti (çıkış kodu ${code}) ---`]);
        pushConsole(`uw ${args[0]} bitti (çıkış ${code})`);
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        setExit(-1);
        setLines((prev) => [...prev, `HATA: ${msg}`]);
        pushConsole(`✖ uw ${args[0]} başarısız: ${msg}`);
      } finally {
        unlisten();
        setBusy(false);
      }
    },
    [workspace, pushConsole],
  );

  const analyzeLogNow = useCallback(async () => {
    if (!inTauri || !workspace) return;
    setRglBusy(true);
    try {
      const res = await api.analyzeRglLog(workspace);
      setRglAnalysis(res);
    } catch (e) {
      pushConsole(`✖ rgl_log çözümlenemedi: ${String(e)}`);
    } finally {
      setRglBusy(false);
    }
  }, [workspace, pushConsole]);

  const exportBundle = useCallback(async () => {
    if (!inTauri || !workspace || bundleBusy) return;
    const outZip = await dialogs.saveFile("Hata destek paketini kaydet (.zip)", "uw-hata-raporu.zip");
    if (!outZip) return;
    setBundleBusy(true);
    setBundleNote(null);
    try {
      const res = await api.exportDiagnosticBundle(workspace, outZip);
      const msg = `Hata paketi kaydedildi (${res.snippetCount} kod parçası): ${res.zipPath}`;
      setBundleNote(msg);
      pushConsole(`✓ ${msg}`);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setBundleNote(`Hata: ${msg}`);
      pushConsole(`✖ Hata paketi oluşturulamadı: ${msg}`);
    } finally {
      setBundleBusy(false);
    }
  }, [workspace, bundleBusy, pushConsole]);

  const launchWarband = () => {
    if (!workspace || runBusy) return;
    const args = ["run", workspace];
    if (windowed) args.push("--windowed");
    if (noBuild) args.push("--no-build");
    void streamJob(args, setRunBusy, setRunExit, setRunLines).then(() => {
      void analyzeLogNow();
    });
  };

  const startRobot = () => {
    if (!workspace || robotBusy) return;
    const args = [
      "test",
      workspace,
      "--days",
      String(Math.max(1, robotDays)),
      "--steps",
      String(Math.max(50, robotSteps)),
      "--seed",
      String(Math.max(1, robotSeed)),
    ];
    void streamJob(args, setRobotBusy, setRobotExit, setRobotLines);
  };

  const runSim = useCallback(
    async (commands: string[]) => {
      if (!inTauri || !workspace) return;
      setSimBusy(true);
      setSimError(null);
      try {
        const res = await api.runPlayScript(workspace, commands, simSeed);
        const text = [res.stdout.trim(), res.stderr.trim()].filter(Boolean).join("\n\n");
        setSimOutput(text);
        if (res.exitCode !== 0 && !res.stdout.trim()) {
          setSimError(res.stderr.trim() || `uw play çıkış kodu: ${res.exitCode}`);
        }
      } catch (e) {
        setSimError(e instanceof Error ? e.message : String(e));
      } finally {
        setSimBusy(false);
      }
    },
    [workspace, simSeed],
  );

  useEffect(() => {
    if (tab === "sim" && workspace && inTauri && !simOutput && !simBusy) {
      void runSim(simHistory);
    }
  }, [tab, workspace, simOutput, simBusy, simHistory, runSim]);

  const sendSimCommand = (cmd: string) => {
    const clean = cmd.trim();
    if (!clean || simBusy) return;
    const next = [...simHistory, clean];
    setSimHistory(next);
    setSimInput("");
    void runSim(next);
  };

  const undoSim = () => {
    if (simHistory.length <= 1 || simBusy) return;
    const next = simHistory.slice(0, -1);
    setSimHistory(next);
    void runSim(next);
  };

  const resetSim = () => {
    if (simBusy) return;
    const next = ["look"];
    setSimHistory(next);
    void runSim(next);
  };

  if (!inTauri) {
    return (
      <div className="uw-panel-page">
        <div className="uw-panel-toolbar">
          <h2 className="uw-panel-title">
            <Play size={16} /> Test & Oyna
          </h2>
        </div>
        <div className="uw-panel-scroll">
          <p style={{ color: "var(--muted)" }}>Test ve oyun başlatma merkezi masaüstü uygulamasında çalışır.</p>
        </div>
      </div>
    );
  }

  if (!workspace) {
    return (
      <div className="uw-panel-page">
        <div className="uw-panel-toolbar">
          <h2 className="uw-panel-title">
            <Play size={16} /> Test & Oyna
          </h2>
        </div>
        <div className="uw-panel-scroll" style={{ display: "grid", placeItems: "center" }}>
          <div style={{ textAlign: "center", maxWidth: 420 }}>
            <h3 style={{ margin: "0 0 8px", color: "var(--text-strong)" }}>Denemek için bir mod aç</h3>
            <p style={{ margin: "0 0 14px", color: "var(--muted)", fontSize: "var(--fs-sm)" }}>
              Modunu tek tıkla pencere kipinde Warband'da başlat, otomatik robotla test et veya hızlı simülasyonda oyna.
            </p>
            <button type="button" className="uw-btn uw-btn-primary" onClick={() => void openFolderDialog()}>
              Mod Klasörü Aç
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="uw-panel-page">
      <div className="uw-panel-toolbar">
        <div className="uw-panel-toolbar-left">
          <div className="uw-seg-tabs" role="tablist" aria-label="Test ve oyun kipleri">
            <button
              type="button"
              role="tab"
              aria-selected={tab === "run"}
              className={`uw-seg-tab${tab === "run" ? " active" : ""}`}
              onClick={() => setTab("run")}
            >
              <Gamepad2 size={13} /> Oyunda Başlat (`uw run`)
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "robot"}
              className={`uw-seg-tab${tab === "robot" ? " active" : ""}`}
              onClick={() => setTab("robot")}
            >
              <Bot size={13} /> Otomatik Robot (`uw test`)
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "sim"}
              className={`uw-seg-tab${tab === "sim" ? " active" : ""}`}
              onClick={() => setTab("sim")}
            >
              <Terminal size={13} /> Hızlı Simülasyon (`uw play`)
            </button>
          </div>
        </div>

        <div className="uw-panel-toolbar-right">
          {meta?.warbandPath ? (
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--success)" }} title={meta.warbandPath}>
              Warband bulundu
            </span>
          ) : (
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>Warband otomatik aranır</span>
          )}
        </div>
      </div>

      <div className="uw-panel-scroll" style={{ display: "flex", flexDirection: "column", minHeight: 0 }}>
        {tab === "run" ? (
          <div className="uw-play-grid">
            <section className="uw-play-card">
              <h3>Warband'da Çalıştır</h3>
              <p style={{ margin: 0, fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.5 }}>
                Modunu derleyip `Modules` içine kurar, Warband başlatıcısında modunu otomatik seçer, oyunu açar ve çıkışta `rgl_log.txt` hatalarını `.uw` satırıyla raporlar.
              </p>

              <label className="uw-play-toggle">
                <span>
                  <strong>Pencere Kipi (`--windowed`)</strong>
                  <span style={{ display: "block", fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                    `rgl_config.txt` içinde `start_windowed = 1` ayarlar
                  </span>
                </span>
                <input type="checkbox" checked={windowed} onChange={(e) => setWindowed(e.target.checked)} />
              </label>

              <label className="uw-play-toggle">
                <span>
                  <strong>Derlemeden Başlat (`--no-build`)</strong>
                  <span style={{ display: "block", fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                    Son kurulu derlemeyi doğrudan açar
                  </span>
                </span>
                <input type="checkbox" checked={noBuild} onChange={(e) => setNoBuild(e.target.checked)} />
              </label>

              <button
                type="button"
                className="uw-btn uw-btn-primary"
                disabled={runBusy}
                onClick={launchWarband}
                style={{ justifyContent: "center", height: 34 }}
              >
                {runBusy ? <Loader2 size={14} className="uw-spin" /> : <Play size={14} />}
                <span>{runBusy ? "Çalışıyor…" : noBuild ? "Warband'ı Başlat" : "Derle ve Warband'ı Başlat"}</span>
              </button>

              {runExit !== null ? (
                <div className={runExit === 0 ? "uw-banner-ok" : "uw-banner-err"}>
                  {runExit === 0 ? "Oturum temiz tamamlandı (çıkış 0)." : `Çıkış kodu ${runExit} — ayrıntılar sağdaki günlükte.`}
                </div>
              ) : null}

              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  disabled={rglBusy}
                  onClick={() => void analyzeLogNow()}
                >
                  {rglBusy ? "Taranıyor…" : "rgl_log Tara"}
                </button>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  disabled={bundleBusy}
                  title="Kişisel yolları maskeleyerek destek ZIP paketi oluştur"
                  onClick={() => void exportBundle()}
                >
                  {bundleBusy ? "Paketleniyor…" : "Rapor Paketle (.zip)"}
                </button>
              </div>

              {bundleNote ? (
                <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>{bundleNote}</div>
              ) : null}
            </section>

            <section className="uw-play-card" style={{ minHeight: 0 }}>
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                <h3>Derleme ve `rgl_log.txt` Çıktısı</h3>
                <button
                  type="button"
                  className="uw-btn uw-btn-ghost uw-btn-sm"
                  disabled={runLines.length === 0}
                  onClick={() => setRunLines([])}
                >
                  <Trash2 size={12} /> Temizle
                </button>
              </div>

              {rglAnalysis && rglAnalysis.entries.length > 0 ? (
                <div
                  style={{
                    border: "1px solid var(--border)",
                    background: "var(--bg)",
                    maxHeight: 160,
                    overflowY: "auto",
                    marginBottom: 8,
                  }}
                >
                  <div
                    style={{
                      padding: "4px 8px",
                      borderBottom: "1px solid var(--border)",
                      fontSize: "var(--fs-xs)",
                      color: "var(--muted)",
                    }}
                  >
                    rgl_log Bulguları ({rglAnalysis.errorCount} hata · {rglAnalysis.entries.length} satır)
                  </div>
                  {rglAnalysis.entries.map((entry, i) => {
                    const targetAbs =
                      entry.uwFile && workspace
                        ? /^[a-zA-Z]:[\\/]|^\//.test(entry.uwFile)
                          ? entry.uwFile
                          : `${workspace.replace(/[\\/]+$/, "")}/${entry.uwFile}`
                        : null;
                    return (
                      <div
                        key={i}
                        style={{
                          padding: "4px 8px",
                          borderBottom: "1px solid var(--border)",
                          fontSize: "var(--fs-xs)",
                          display: "flex",
                          alignItems: "center",
                          justifyContent: "space-between",
                          gap: 8,
                        }}
                      >
                        <span
                          className="mono"
                          style={{
                            color: entry.severity === "error" ? "var(--error)" : "var(--warning)",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                          }}
                          title={entry.rawLine}
                        >
                          {entry.rawLine}
                        </span>
                        {targetAbs ? (
                          <button
                            type="button"
                            className="uw-btn uw-btn-sm"
                            style={{ flexShrink: 0 }}
                            onClick={() => openEditor(targetAbs, entry.uwLine ?? undefined)}
                          >
                            {entry.uwFile}:{entry.uwLine}
                          </button>
                        ) : null}
                      </div>
                    );
                  })}
                </div>
              ) : null}
              <pre className="uw-code-output" style={{ flex: 1, minHeight: 240 }}>
                {runLines.length > 0
                  ? runLines.join("\n")
                  : "Henüz bir oyun oturumu başlatılmadı. Soldan 'Derle ve Warband'ı Başlat' düğmesine basın."}
              </pre>
              <div ref={logEndRef} />
            </section>
          </div>
        ) : null}

        {tab === "robot" ? (
          <div className="uw-play-grid">
            <section className="uw-play-card">
              <h3>Otomatik Robot Testi</h3>
              <p style={{ margin: 0, fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.5 }}>
                Robot önce `.play` testlerini koşar; ardından moddaki menüleri, konuşmaları, görevleri, ekranları ve savaşları tek başına dolaşıp bozulan yeri dosya + satırıyla bildirir.
              </p>

              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
                <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  <span>Gün (`--days`)</span>
                  <input
                    type="number"
                    className="uw-input"
                    min={1}
                    max={365}
                    value={robotDays}
                    onChange={(e) => setRobotDays(Math.max(1, Number(e.target.value) || 14))}
                  />
                </label>
                <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  <span>Adım (`--steps`)</span>
                  <input
                    type="number"
                    className="uw-input"
                    min={50}
                    max={5000}
                    value={robotSteps}
                    onChange={(e) => setRobotSteps(Math.max(50, Number(e.target.value) || 400))}
                  />
                </label>
              </div>

              <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                <span>Rastgelelik Tohumu (`--seed`)</span>
                <input
                  type="number"
                  className="uw-input"
                  min={1}
                  value={robotSeed}
                  onChange={(e) => setRobotSeed(Math.max(1, Number(e.target.value) || 1))}
                />
              </label>

              <button
                type="button"
                className="uw-btn uw-btn-primary"
                disabled={robotBusy}
                onClick={startRobot}
                style={{ justifyContent: "center", height: 34 }}
              >
                {robotBusy ? <Loader2 size={14} className="uw-spin" /> : <Bot size={14} />}
                <span>{robotBusy ? "Robot Oynuyor…" : "Robot Testini Başlat"}</span>
              </button>

              {robotExit !== null ? (
                <div className={robotExit === 0 ? "uw-banner-ok" : "uw-banner-err"}>
                  {robotExit === 0
                    ? "Tüm robot ve .play kontrolleri temiz geçti."
                    : `Robot hata buldu (çıkış ${robotExit}) — ayrıntılar sağdaki raporda.`}
                </div>
              ) : null}
            </section>

            <section className="uw-play-card" style={{ minHeight: 0 }}>
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                <h3>Robot Kapsam ve Hata Raporu</h3>
                <button
                  type="button"
                  className="uw-btn uw-btn-ghost uw-btn-sm"
                  disabled={robotLines.length === 0}
                  onClick={() => setRobotLines([])}
                >
                  <Trash2 size={12} /> Temizle
                </button>
              </div>
              <pre className="uw-code-output" style={{ flex: 1, minHeight: 240 }}>
                {robotLines.length > 0
                  ? robotLines.join("\n")
                  : "Henüz robot çalıştırılmadı. Soldan 'Robot Testini Başlat' düğmesine basın."}
              </pre>
            </section>
          </div>
        ) : null}

        {tab === "sim" ? (
          <div style={{ display: "flex", flexDirection: "column", gap: 12, flex: 1, minHeight: 0 }}>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8, flexWrap: "wrap" }}>
              <div className="uw-sim-choices">
                {["look", "status", "camp", "rest", "1", "2", "3", "4", "5"].map((cmd) => (
                  <button
                    key={cmd}
                    type="button"
                    className="uw-btn uw-btn-sm"
                    disabled={simBusy}
                    onClick={() => sendSimCommand(cmd)}
                  >
                    {cmd}
                  </button>
                ))}
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  <span>Seed:</span>
                  <input
                    type="number"
                    className="uw-input"
                    value={simSeed}
                    min={1}
                    onChange={(e) => setSimSeed(Math.max(1, Number(e.target.value) || 1))}
                    style={{ width: 64, height: 24, padding: "0 6px" }}
                  />
                </label>
                <button type="button" className="uw-btn uw-btn-sm" disabled={simBusy || simHistory.length <= 1} onClick={undoSim}>
                  <Undo2 size={12} /> Geri Al
                </button>
                <button type="button" className="uw-btn uw-btn-sm" disabled={simBusy} onClick={resetSim}>
                  <RotateCcw size={12} /> Sıfırla
                </button>
              </div>
            </div>

            {simError ? (
              <div role="alert" className="uw-banner-err">
                {simError}
              </div>
            ) : null}

            <pre className="uw-code-output" style={{ flex: 1, minHeight: 260 }}>
              {simBusy && !simOutput ? "Simülasyon çalıştırılıyor…" : simOutput || "Simülasyon hazır."}
            </pre>

            <div style={{ display: "flex", gap: 8 }}>
              <input
                className="uw-input"
                style={{ flex: 1 }}
                placeholder="Komut yaz (ör. 1, town Praven, talk, rest, days 5, help)…"
                value={simInput}
                disabled={simBusy}
                onChange={(e) => setSimInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    sendSimCommand(simInput);
                  }
                }}
              />
              <button
                type="button"
                className="uw-btn uw-btn-primary"
                disabled={simBusy || !simInput.trim()}
                onClick={() => sendSimCommand(simInput)}
              >
                {simBusy ? <Loader2 size={13} className="uw-spin" /> : <Send size={13} />}
                <span>Gönder</span>
              </button>
            </div>
          </div>
        ) : null}
      </div>
    </div>
  );
}
