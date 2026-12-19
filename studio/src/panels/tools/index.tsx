// Tool hub page (ARAC_MERKEZI_PLANI §4): one card per community tool. Studio
// fetches the tool from its own source, checks it and opens it. The page shows
// only the state and one button per card.

import { useCallback, useEffect, useState, type ReactNode } from "react";
import { api, inTauri, opener, type ToolStatus } from "../../api";
import { EmptyState, PageHeader } from "../../components/kit";

type Busy = Record<string, string | undefined>;

export default function ToolsPanel() {
  const [tools, setTools] = useState<ToolStatus[] | null>(null);
  const [busy, setBusy] = useState<Busy>({});
  const [errors, setErrors] = useState<Busy>({});

  const refresh = useCallback(() => {
    if (!inTauri) return;
    void api.toolsList().then(setTools, (e) => setErrors({ _: String(e) }));
  }, []);

  useEffect(() => {
    refresh();
    // Manual route: notice the zip as soon as it lands in Downloads.
    const t = window.setInterval(refresh, 4000);
    return () => window.clearInterval(t);
  }, [refresh]);

  const run = async (id: string, label: string, job: () => Promise<unknown>) => {
    setBusy((b) => ({ ...b, [id]: label }));
    setErrors((e) => ({ ...e, [id]: undefined }));
    try {
      await job();
    } catch (e) {
      setErrors((x) => ({ ...x, [id]: String(e) }));
    } finally {
      setBusy((b) => ({ ...b, [id]: undefined }));
      refresh();
    }
  };

  if (!inTauri) {
    return (
      <div className="uw-home">
        <PageHeader title="Araçlar" lead="Topluluğun araçlarını indirir, kurar ve açar." />
        <EmptyState title="Masaüstü uygulamasında çalışır." />
      </div>
    );
  }

  return (
    <div className="uw-home">
      <PageHeader title="Araçlar" lead="Topluluğun araçları. Studio indirir, kurar ve açar." art="pic_mb_warrior_2" compact />
      <div className="uw-home-body">
        {errors._ ? <p className="uw-home-error">{errors._}</p> : null}
        <div className="uw-tool-list">
          {(tools ?? []).map((t) => {
            const b = busy[t.id];
            const err = errors[t.id];
            let state: string;
            let action: ReactNode;
            if (t.installed) {
              state = "Hazır";
              action = t.exe_path ? (
                <button type="button" className="uw-btn uw-btn-primary" disabled={!!b} onClick={() => void run(t.id, "Açılıyor…", () => api.toolLaunch(t.id))}>
                  Aç
                </button>
              ) : null;
            } else if (t.route === "direct") {
              state = "Kurulu değil";
              action = (
                <button type="button" className="uw-btn uw-btn-primary" disabled={!!b} onClick={() => void run(t.id, "İndiriliyor…", () => api.toolInstall(t.id))}>
                  İndir ve kur
                </button>
              );
            } else if (t.pending_download) {
              state = "İndirildi, kurulmayı bekliyor";
              action = (
                <button type="button" className="uw-btn uw-btn-primary" disabled={!!b} onClick={() => void run(t.id, "Kuruluyor…", () => api.toolInstallFromDownload(t.id))}>
                  Kur
                </button>
              );
            } else {
              state = "Sayfasından indir (zip); Studio İndirilenler'de bulup kurar";
              action = (
                <button type="button" className="uw-btn" onClick={() => void opener.openUrl(t.page)}>
                  İndirme sayfasını aç
                </button>
              );
            }
            return (
              <div key={t.id} className="uw-tool-row">
                <div className="uw-tool-text">
                  <strong>{t.name}</strong>
                  <span>{t.job}</span>
                  <span className="uw-tool-meta">
                    {t.author} · {t.license}
                    {t.tested_1174 === "unknown" ? " · 1.174 ile henüz denenmedi" : ""}
                  </span>
                  {err ? <span className="uw-home-error">{err}</span> : null}
                </div>
                <div className="uw-tool-state">{b ?? state}</div>
                <div className="uw-tool-action">{action}</div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
