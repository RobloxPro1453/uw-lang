// Backups & safe import dialog for the Scene Atelier (S19b).
// Lists `.uw-studio/backups/scenes/` manifest entries for this scene (newest
// first, last 20 per file) and restores a chosen backup after backing up the
// current file first. "İçe Al" copies an external valid `.sco` into
// `assets/scenes/<id>.sco` with conflict/overwrite confirmation and backup.

import { useCallback, useEffect, useState } from "react";
import { AlertTriangle, RefreshCw, RotateCcw, Upload } from "lucide-react";
import { api, dialogs, type SceneBackupEntry } from "../../../api";
import { humanSceneError } from "./transform";

function reasonLabel(reason: string): string {
  switch (reason) {
    case "save":
      return "kayıt öncesi";
    case "conflict-overwrite":
      return "çakışma üzerine yazma";
    case "pre-restore":
      return "geri yükleme öncesi";
    case "import":
      return "içe alma öncesi";
    case "editmode-import":
      return "Edit Mode içe alma";
    default:
      return reason;
  }
}

function fmtTime(compact: string): string {
  // YYYYMMDD-HHMMSS -> YYYY-MM-DD HH:MM:SS
  if (/^\d{8}-\d{6}$/.test(compact)) {
    return `${compact.slice(0, 4)}-${compact.slice(4, 6)}-${compact.slice(6, 8)} ${compact.slice(9, 11)}:${compact.slice(11, 13)}:${compact.slice(13, 15)} UTC`;
  }
  return compact;
}

function fmtBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MB`;
}

interface Props {
  workspace: string;
  sceneId: string;
  currentSha?: string | null;
  onClose: () => void;
  onReload: () => void | Promise<void>;
}

export default function SceneBackupsDialog({ workspace, sceneId, currentSha, onClose, onReload }: Props) {
  const [entries, setEntries] = useState<SceneBackupEntry[]>([]);
  const [relDir, setRelDir] = useState(".uw-studio/backups/scenes");
  const [loading, setLoading] = useState(false);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.sceneBackupList(workspace, sceneId);
      setEntries(res.entries);
      setRelDir(res.relDir);
    } catch (e: unknown) {
      setError(humanSceneError(e instanceof Error ? e.message : String(e)));
    } finally {
      setLoading(false);
    }
  }, [workspace, sceneId]);

  useEffect(() => {
    void load();
  }, [load]);

  const restore = async (entry: SceneBackupEntry) => {
    const ok = window.confirm(
      `"${fmtTime(entry.createdAt)}" yedeği geri yüklenecek.\n\nMevcut dosya önce yedeklenecek, sonra bu yedek atomik olarak yazılacaktır. Açık sahne oturumu yeniden yüklenecek. Devam edilsin mi?`,
    );
    if (!ok) return;
    setBusyId(entry.id);
    setError(null);
    setInfo(null);
    try {
      const res = await api.sceneRestoreBackup(workspace, sceneId, entry.id, currentSha ?? null, false);
      setInfo(
        `Geri yüklendi: ${fmtBytes(res.bytesWritten)} · sürüm v${res.version ?? "?"} · mevcut durum önce yedeklendi (${res.preRestoreBackupId ?? "yok"}).`,
      );
      await onReload();
      onClose();
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      if (msg.startsWith("SCENE_BACKUP_CORRUPT")) {
        const force = window.confirm(
          `${humanSceneError(msg)}\n\nYedek baytlarını doğrulama olmadan ham kopya olarak geri yüklemek istiyor musunuz? (Mevcut dosya yine yedeklenir.)`,
        );
        if (force) {
          try {
            await api.sceneRestoreBackup(workspace, sceneId, entry.id, currentSha ?? null, true);
            await onReload();
            onClose();
            return;
          } catch (e2: unknown) {
            setError(humanSceneError(e2 instanceof Error ? e2.message : String(e2)));
          }
        }
      } else {
        setError(humanSceneError(msg));
      }
    } finally {
      setBusyId(null);
    }
  };

  const importFromFile = async () => {
    setError(null);
    setInfo(null);
    let picked: string | null = null;
    try {
      picked = await dialogs.pickFile("İçe alınacak .sco dosyası seç", [{ name: "Warband SCO", extensions: ["sco"] }]);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
      return;
    }
    if (!picked) return;
    setBusyId("__import__");
    try {
      let res;
      try {
        res = await api.sceneImport(workspace, sceneId, picked, currentSha ?? null, false);
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : String(e);
        if (msg.startsWith("SCENE_EXISTS")) {
          const overwrite = window.confirm(
            `assets/scenes/${sceneId}.sco zaten var. Mevcut dosya önce yedeklenecek, sonra seçilen dosya bayt-aynı kopyalanacak. Devam edilsin mi?`,
          );
          if (!overwrite) return;
          res = await api.sceneImport(workspace, sceneId, picked, currentSha ?? null, true);
        } else {
          throw e;
        }
      }
      setInfo(
        `İçe alındı: ${res.targetRel} · v${res.version ?? "?"} · ${res.objectCount} nesne · ${fmtBytes(res.bytesWritten)}${res.backupId ? ` · önceki dosya yedeklendi` : ""}.`,
      );
      await onReload();
    } catch (e: unknown) {
      setError(humanSceneError(e instanceof Error ? e.message : String(e)));
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Yedekler ve İçe Al"
      style={{
        position: "fixed",
        inset: 0,
        zIndex: 1150,
        background: "rgba(8,10,14,0.55)",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 20,
      }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="uw-panel"
        style={{
          width: "min(700px, 94vw)",
          maxHeight: "84vh",
          display: "flex",
          flexDirection: "column",
          background: "var(--surface, #232730)",
          border: "1px solid var(--border, #3a404b)",
          borderRadius: 8,
          padding: 14,
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 6 }}>
          <span className="uw-heading" style={{ fontSize: "var(--fs-md)", flex: 1 }}>
            Yedekler — <span className="mono">{sceneId}</span>
          </span>
          <button type="button" className="uw-btn uw-btn-sm" onClick={() => void load()} disabled={loading}>
            <RefreshCw size={11} /> Yenile
          </button>
          <button type="button" className="uw-btn uw-btn-sm" onClick={onClose}>
            Kapat
          </button>
        </div>
        <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", marginBottom: 8, lineHeight: 1.45 }}>
          Yedekler <span className="mono">{relDir}/</span> klasöründe <span className="mono">manifest.json</span> ile
          tutulur; dosya başına en yeni 20 yedek saklanır. Her kayıt yazmadan önce mevcut dosya buraya kopyalanır.
        </div>
        {error && (
          <div className="uw-banner uw-banner-error" style={{ fontSize: "var(--fs-sm)", marginBottom: 6, whiteSpace: "pre-wrap" }}>
            <AlertTriangle size={12} /> {error}
          </div>
        )}
        {info && (
          <div className="uw-banner" style={{ fontSize: "var(--fs-sm)", marginBottom: 6 }}>
            {info}
          </div>
        )}
        <div className="uw-scroll" style={{ flex: 1, minHeight: 120, maxHeight: "48vh", overflowY: "auto", border: "1px solid var(--border)", borderRadius: 4, marginBottom: 8 }}>
          {loading && entries.length === 0 ? (
            <div style={{ padding: 12, fontSize: "var(--fs-md)", color: "var(--muted)" }}>Yedekler okunuyor…</div>
          ) : entries.length === 0 ? (
            <div style={{ padding: 12, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
              Bu sahne için henüz yedek yok. İlk kayıt yazmadan önce otomatik yedek oluşturulur.
            </div>
          ) : (
            entries.map((entry) => (
              <div
                key={entry.id}
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 8,
                  padding: "6px 8px",
                  borderBottom: "1px solid var(--border)",
                  fontSize: "var(--fs-sm)",
                }}
              >
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div className="mono" style={{ fontSize: "var(--fs-sm)" }}>
                    {fmtTime(entry.createdAt)} · v{entry.version ?? "?"} · {entry.objectCount ?? "?"} nesne ·{" "}
                    {fmtBytes(entry.bytes)}
                  </div>
                  <div style={{ color: "var(--muted)", fontSize: "var(--fs-xs)" }}>
                    {reasonLabel(entry.reason)} · <span className="mono">{entry.sha256.slice(0, 12)}…</span> ·{" "}
                    <span className="mono">{entry.id}</span>
                  </div>
                </div>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  disabled={busyId !== null}
                  onClick={() => void restore(entry)}
                  title="Mevcut dosyayı yedekleyip bu yedeği geri yükle"
                >
                  <RotateCcw size={11} /> {busyId === entry.id ? "Geri yükleniyor…" : "Geri Yükle"}
                </button>
              </div>
            ))
          )}
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            disabled={busyId !== null}
            onClick={() => void importFromFile()}
            title="Harici geçerli bir .sco dosyasını assets/scenes/<id>.sco hedefine içe al (yedekli, atomik)"
          >
            <Upload size={11} /> {busyId === "__import__" ? "İçe alınıyor…" : "İçe Al (.sco seç)…"}
          </button>
          <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
            İçe alma yalnız geçerli SCO'yu bayt-aynı kopyalar; mevcut dosya önce yedeklenir. Boş v4 şablon üretilmez.
          </span>
        </div>
      </div>
    </div>
  );
}
