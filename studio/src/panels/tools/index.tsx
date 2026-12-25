// External Warband Tool Hub (OpenBRF, Thorgrim, Morgh, Cartographer, W.R.E.C.K., WSE2 + Edit Mode).
// Neutral VS Code PageHeader + uw-tool-list layout backed by:
// - Staging workspace + backed-up config injection (Morgh/Thorgrim)
// - Live process & file-change watcher (tool_bridge.rs)
// - Safe approved + backed-up .txt/.brf/.sco back-sync dialog (tool_sync.rs)
// - Warband built-in Edit Mode & WSE2 game-folder backup/restore

import { useCallback, useEffect, useState, type ReactNode } from "react";
import {
  api,
  dialogs,
  inTauri,
  opener,
  type EditModeStatus,
  type ToolSessionInfo,
  type ToolStatus,
  type ToolSyncDiffReport,
  type Wse2BackupStatus,
} from "../../api";
import { EmptyState, PageHeader } from "../../components/kit";
import ToolSyncDialog from "../../components/ToolSyncDialog";
import { useStudio } from "../../store";

type Busy = Record<string, string | undefined>;

export default function ToolsPanel() {
  const { workspace, pushConsole } = useStudio();
  const [tools, setTools] = useState<ToolStatus[] | null>(null);
  const [sessions, setSessions] = useState<ToolSessionInfo[]>([]);
  const [editMode, setEditMode] = useState<EditModeStatus | null>(null);
  const [wse2Backup, setWse2Backup] = useState<Wse2BackupStatus | null>(null);
  const [syncReport, setSyncReport] = useState<ToolSyncDiffReport | null>(null);
  const [busy, setBusy] = useState<Busy>({});
  const [errors, setErrors] = useState<Busy>({});
  const [notices, setNotices] = useState<Busy>({});

  const refresh = useCallback(() => {
    if (!inTauri) return;
    void api.toolsList(workspace).then(setTools, (e) => setErrors((x) => ({ ...x, _: String(e) })));
    void api.toolSessionsList().then(setSessions).catch(() => undefined);
    void api.editModeStatus(workspace).then(setEditMode).catch(() => undefined);
    void api.wse2BackupStatus(workspace).then(setWse2Backup).catch(() => undefined);
  }, [workspace]);

  useEffect(() => {
    refresh();
    const t = window.setInterval(refresh, 4000);
    if (!inTauri) return () => window.clearInterval(t);
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    api
      .onToolEvent((ev) => {
        pushConsole(`· [${ev.toolId}] ${ev.note}`);
        void api.toolSessionsList().then(setSessions).catch(() => undefined);
      })
      .then((u) => {
        if (cancelled) u();
        else unlisten = u;
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      window.clearInterval(t);
      unlisten?.();
    };
  }, [refresh, pushConsole]);

  const run = async (id: string, label: string, job: () => Promise<unknown>, okText?: string) => {
    setBusy((b) => ({ ...b, [id]: label }));
    setErrors((e) => ({ ...e, [id]: undefined }));
    setNotices((n) => ({ ...n, [id]: undefined }));
    try {
      const res = await job();
      const msg = typeof res === "string" && res.trim() ? res : okText;
      if (msg) {
        setNotices((n) => ({ ...n, [id]: msg }));
        pushConsole(`✓ ${msg}`);
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErrors((x) => ({ ...x, [id]: msg }));
      pushConsole(`✖ Araç hatası (${id}): ${msg}`);
    } finally {
      setBusy((b) => ({ ...b, [id]: undefined }));
      refresh();
    }
  };

  const launchTracked = async (t: ToolStatus) => {
    await run(t.id, "Başlatılıyor…", async () => {
      const session = await api.toolLaunchSession(t.id, workspace);
      return session.note;
    });
  };

  const openSyncForSession = async (session: ToolSessionInfo) => {
    await run(session.toolId, "Fark taranıyor…", async () => {
      const report = await api.diffToolChanges(session.sessionId);
      setSyncReport(report);
      return undefined;
    });
  };

  const openBrfSync = async () => {
    if (!workspace) {
      setErrors((x) => ({ ...x, openbrf: "Önce bir mod klasörü açın." }));
      return;
    }
    await run("openbrf", "BRF taranıyor…", async () => {
      const brf = await api.syncBrfAssets(workspace, false);
      setSyncReport({
        sessionId: null,
        toolId: "openbrf",
        workspace,
        stagingDir: `${workspace}/Resource`,
        records: [],
        assets: [],
        brfReport: brf,
        warnings: [],
      });
      return undefined;
    });
  };

  const attachExistingExe = async (t: ToolStatus) => {
    const picked = await dialogs.pickFile(`${t.name} çalıştırılabilir (.exe) dosyasını seç`, [
      { name: "Çalıştırılabilir Dosya", extensions: ["exe"] },
    ]);
    if (!picked) return;
    await run(t.id, "Bağlanıyor…", () => api.toolAttachExe(t.id, picked), `${t.name} bağlandı: ${picked}`);
  };

  const installFromZip = async (t: ToolStatus) => {
    const picked = await dialogs.pickFile(`${t.name} arşiv (.zip) veya .exe dosyasını seç`, [
      { name: "Arşiv veya Exe", extensions: ["zip", "exe", "7z", "rar"] },
    ]);
    if (!picked) return;
    await run(t.id, "Kuruluyor…", () => api.toolInstallArchive(t.id, picked), `${t.name} kuruldu.`);
  };

  const detachOrUninstall = async (t: ToolStatus) => {
    const label = t.custom_attached ? "Bağlantı kaldırılsın mı?" : "Kurulum silinsin mi?";
    const detail = t.custom_attached
      ? `${t.name} bağlantısı Studio'dan kaldırılacak (diskteki kendi .exe dosyan silinmez).`
      : `${t.name} kurulumu (%LOCALAPPDATA%\\UW\\tools\\${t.id}) silinecek.`;
    const ok = await dialogs.confirm(`${label}\n\n${detail}`);
    if (!ok) return;
    await run(t.id, "Kaldırılıyor…", () => api.toolUninstall(t.id), `${t.name} kaldırıldı.`);
  };

  const latestSessionFor = (toolId: string): ToolSessionInfo | undefined =>
    sessions.find((s) => s.toolId === toolId);

  if (!inTauri) {
    return (
      <div className="uw-home">
        <PageHeader title="Harici Araçlar" lead="Topluluk araçlarını indirir, mevcut kurulumları bağlar ve açık modla başlatır." />
        <EmptyState title="Masaüstü uygulamasında çalışır." />
      </div>
    );
  }

  const editSession = latestSessionFor("edit_mode");

  return (
    <div className="uw-home">
      <PageHeader
        title="Harici Araçlar"
        lead="OpenBRF, Morgh's, Thorgrim, Cartographer, W.R.E.C.K., WSE2 ve Edit Mode — çalışma kopyası, canlı izleme ve yedekli geri aktarım."
        art="pic_mb_warrior_2"
        compact
      >
        <button type="button" className="uw-btn uw-btn-sm" onClick={refresh}>
          Yenile
        </button>
      </PageHeader>

      <div className="uw-home-body">
        {errors._ ? <p className="uw-home-error">{errors._}</p> : null}

        <div className="uw-tool-list">
          {/* Built-in Warband Edit Mode row (no external download required) */}
          <div className="uw-tool-row" style={{ gridTemplateColumns: "1fr 185px 270px" }}>
            <div className="uw-tool-text">
              <strong>Warband Edit Mode (Oyun İçi Sahne)</strong>
              <span>Pencereli Edit Mode açar, SceneObj/*.sco değişikliklerini izleyip projeye geri getirir</span>
              <span className="uw-tool-meta">
                Yerleşik · {editMode?.warbandFound ? "Warband kurulumu bulundu" : "Warband klasörü algılanmadı"}
                {editMode ? ` · ${editMode.sceneObjCount} .sco sahne` : ""}
              </span>
              {editSession ? (
                <span className="uw-tool-meta" style={{ color: "var(--text)" }}>
                  {editSession.status === "running"
                    ? `Açık (PID ${editSession.pid ?? "?"}) · ${editSession.changedFiles.length} sahne değişti`
                    : editSession.note}
                </span>
              ) : null}
              {notices.edit_mode ? (
                <span style={{ color: "var(--success)", fontSize: "var(--fs-xs)", marginTop: 2 }}>{notices.edit_mode}</span>
              ) : null}
              {errors.edit_mode ? <span className="uw-home-error">{errors.edit_mode}</span> : null}
            </div>
            <div className="uw-tool-state">
              {busy.edit_mode ??
                (editSession?.status === "running"
                  ? "Çalışıyor"
                  : editMode?.warbandFound
                    ? "Hazır"
                    : "Oyun bulunamadı")}
            </div>
            <div className="uw-tool-action">
              <button
                type="button"
                className="uw-btn uw-btn-primary uw-btn-sm"
                disabled={!!busy.edit_mode || !workspace}
                title={!workspace ? "Önce bir mod klasörü açın" : "rgl_config.txt yedekleyip Edit Mode ile başlat"}
                onClick={() =>
                  workspace &&
                  void run("edit_mode", "Başlatılıyor…", async () => {
                    const s = await api.launchEditMode(workspace);
                    return s.note;
                  })
                }
              >
                Edit Mode Aç
              </button>
              {editSession && editSession.changedFiles.length > 0 ? (
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  disabled={!!busy.edit_mode}
                  onClick={() => void openSyncForSession(editSession)}
                >
                  Projeye Getir ({editSession.changedFiles.length})
                </button>
              ) : null}
            </div>
          </div>

          {(tools ?? []).map((t) => {
            const b = busy[t.id];
            const err = errors[t.id];
            const note = notices[t.id];
            const sess = latestSessionFor(t.id);
            const hasChanges = (sess?.changedFiles.length ?? 0) > 0;
            let state: string;
            let action: ReactNode;

            if (t.installed) {
              if (sess?.status === "running") {
                state = `Açık${hasChanges ? ` · ${sess.changedFiles.length} değişti` : ""}`;
              } else if (sess?.status === "exited" && hasChanges) {
                state = `Kapandı · ${sess.changedFiles.length} değişti`;
              } else {
                state = t.custom_attached ? "Hazır (elle bağlı)" : "Hazır (kurulu)";
              }

              action = (
                <>
                  {t.exe_path ? (
                    <button
                      type="button"
                      className="uw-btn uw-btn-primary uw-btn-sm"
                      disabled={!!b}
                      onClick={() => void launchTracked(t)}
                    >
                      Aç
                    </button>
                  ) : null}
                  {sess && hasChanges ? (
                    <button
                      type="button"
                      className="uw-btn uw-btn-sm"
                      disabled={!!b}
                      onClick={() => void openSyncForSession(sess)}
                    >
                      Projeye Getir
                    </button>
                  ) : null}
                  {t.id === "openbrf" && workspace ? (
                    <button
                      type="button"
                      className="uw-btn uw-btn-sm"
                      disabled={!!b}
                      title="Resource/*.brf dosyalarını module.ini ile eşitle ve eksik .dds dokularını tara"
                      onClick={() => void openBrfSync()}
                    >
                      module.ini
                    </button>
                  ) : null}
                  {t.id === "wse2" ? (
                    <>
                      <button
                        type="button"
                        className="uw-btn uw-btn-sm"
                        disabled={!!b}
                        title="WSE2 kurmadan önce orijinal Warband dosyalarını yedekle"
                        onClick={() =>
                          void run(
                            t.id,
                            "Yedekleniyor…",
                            () => api.wse2BackupGame(workspace),
                            "Orijinal Warband dosyaları yedeklendi.",
                          )
                        }
                      >
                        Yedek Al
                      </button>
                      {wse2Backup?.hasBackup ? (
                        <button
                          type="button"
                          className="uw-btn uw-btn-sm"
                          disabled={!!b}
                          onClick={() =>
                            void (async () => {
                              const ok = await dialogs.confirm(
                                "Orijinal Warband dosyaları yedekten geri yüklensin mi?",
                              );
                              if (ok) await run(t.id, "Geri yükleniyor…", () => api.wse2RestoreGame());
                            })()
                          }
                        >
                          Geri Al
                        </button>
                      ) : null}
                    </>
                  ) : null}
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    disabled={!!b}
                    title={t.install_dir}
                    onClick={() =>
                      void api.revealInExplorer(t.install_dir).catch((e) => setErrors((x) => ({ ...x, [t.id]: String(e) })))
                    }
                  >
                    Klasör
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-ghost uw-btn-sm"
                    disabled={!!b}
                    onClick={() => void detachOrUninstall(t)}
                  >
                    {t.custom_attached ? "Ayır" : "Kaldır"}
                  </button>
                </>
              );
            } else if (t.route === "direct") {
              state = "Kurulu değil";
              action = (
                <>
                  <button
                    type="button"
                    className="uw-btn uw-btn-primary uw-btn-sm"
                    disabled={!!b}
                    onClick={() => void run(t.id, "İndiriliyor…", () => api.toolInstall(t.id), `${t.name} kuruldu.`)}
                  >
                    İndir ve kur
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    disabled={!!b}
                    onClick={() => void attachExistingExe(t)}
                  >
                    .exe bağla
                  </button>
                </>
              );
            } else if (t.pending_download) {
              const kindLabel =
                t.pending_download_kind === "exe"
                  ? ".exe bulundu"
                  : t.pending_download_kind === "archive"
                    ? ".7z/.rar bulundu"
                    : ".zip bulundu";
              state = `İndirilenler'de ${kindLabel}`;
              action = (
                <>
                  <button
                    type="button"
                    className="uw-btn uw-btn-primary uw-btn-sm"
                    disabled={!!b}
                    onClick={() =>
                      void run(t.id, "Kuruluyor…", () => api.toolInstallFromDownload(t.id), `${t.name} kuruldu.`)
                    }
                  >
                    Kur
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    disabled={!!b}
                    onClick={() => void attachExistingExe(t)}
                  >
                    .exe bağla
                  </button>
                </>
              );
            } else {
              state = "Kurulu değil";
              action = (
                <>
                  <button type="button" className="uw-btn uw-btn-sm" onClick={() => void opener.openUrl(t.page)}>
                    İndir
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    disabled={!!b}
                    onClick={() => void installFromZip(t)}
                  >
                    Arşiv seç
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    disabled={!!b}
                    onClick={() => void attachExistingExe(t)}
                  >
                    .exe bağla
                  </button>
                  {t.id === "wse2" && wse2Backup?.hasBackup ? (
                    <button
                      type="button"
                      className="uw-btn uw-btn-sm"
                      disabled={!!b}
                      onClick={() => void run(t.id, "Geri yükleniyor…", () => api.wse2RestoreGame())}
                    >
                      Geri Al
                    </button>
                  ) : null}
                </>
              );
            }

            return (
              <div key={t.id} className="uw-tool-row" style={{ gridTemplateColumns: "1fr 185px 270px" }}>
                <div className="uw-tool-text">
                  <strong>{t.name}</strong>
                  <span>{t.job}</span>
                  <span className="uw-tool-meta">
                    {t.author} · {t.license}
                    {t.context_hint ? ` · ${t.context_hint}` : ""}
                    {t.id === "wse2" && wse2Backup?.hasBackup ? ` · ${wse2Backup.fileCount} dosya yedekli` : ""}
                  </span>
                  {t.exe_path ? (
                    <span className="uw-tool-meta mono" style={{ fontSize: "var(--fs-xs)" }}>
                      {t.exe_path}
                    </span>
                  ) : null}
                  {sess ? (
                    <span className="uw-tool-meta" style={{ color: hasChanges ? "var(--text)" : "var(--muted)" }}>
                      {sess.note}
                    </span>
                  ) : null}
                  {note ? (
                    <span style={{ color: "var(--success)", fontSize: "var(--fs-xs)", marginTop: 2 }}>{note}</span>
                  ) : null}
                  {err ? <span className="uw-home-error">{err}</span> : null}
                </div>
                <div className="uw-tool-state">{b ?? state}</div>
                <div className="uw-tool-action">{action}</div>
              </div>
            );
          })}
        </div>
      </div>

      {syncReport ? (
        <ToolSyncDialog
          report={syncReport}
          onClose={() => setSyncReport(null)}
          onApplied={(res) => {
            setNotices((n) => ({ ...n, [syncReport.toolId]: res.note }));
            pushConsole(`✓ ${res.note} (yedek: ${res.backupDir})`);
            if (syncReport.sessionId) {
              void api.toolSessionDismiss(syncReport.sessionId).catch(() => undefined);
            }
            setSyncReport(null);
            refresh();
          }}
        />
      ) : null}
    </div>
  );
}
