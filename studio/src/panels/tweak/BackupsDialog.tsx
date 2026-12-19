import { useEffect, useState } from "react";
import { RotateCcw, X } from "lucide-react";
import { dialogs, inTauri } from "../../api";
import {
  backupChangeSummary,
  backupLabel,
  describeError,
  errorTextFromUnknown,
  type BackupEntry,
  type RestoreOk,
} from "./model";
import { tweakApi } from "./tweakApi";

export interface BackupsDialogProps {
  root: string;
  currentSha: string | null;
  currentChanged: Record<string, number>;
  backups: BackupEntry[];
  onClose(): void;
  onRestored(result: RestoreOk): void;
}

async function confirmRestore(message: string): Promise<boolean> {
  if (inTauri) {
    try {
      return await dialogs.confirm(message, "Oyun Ayarları — Yedekten geri yükle");
    } catch {
      return false;
    }
  }
  return window.confirm(message);
}

export default function BackupsDialog({
  root,
  currentSha,
  currentChanged,
  backups,
  onClose,
  onRestored,
}: BackupsDialogProps) {
  const [busyFile, setBusyFile] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const restore = async (entry: BackupEntry) => {
    if (busyFile) return;
    const ok = await confirmRestore(
      `${entry.original} dosyası şu yedekten geri yüklenecek:\n${backupLabel(entry)}\n\n` +
        "Mevcut dosya önce yeni bir yedek olarak saklanacak. Devam edilsin mi?",
    );
    if (!ok) return;
    setBusyFile(entry.file);
    setError(null);
    try {
      const res = await tweakApi.restoreBackup(root, entry.file, currentSha);
      if (!res.ok) {
        setError(describeError(res.error));
        return;
      }
      onRestored(res);
    } catch (e) {
      setError(errorTextFromUnknown(e));
    } finally {
      setBusyFile(null);
    }
  };

  return (
    <div
      className="tweak-modal-backdrop"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="tweak-modal" role="dialog" aria-modal="true" aria-label="Yedeklerden geri yükle">
        <div className="tweak-modal-head">
          <div>
            <div className="tweak-modal-title">Yedeklerden geri yükle</div>
            <div className="tweak-muted">
              <code>.uw-studio/backups/tweak/</code> · manifest.json · dosya başına son 20 yedek
            </div>
          </div>
          <button type="button" className="tweak-icon-btn" onClick={onClose} aria-label="Kapat" title="Kapat">
            <X size={14} />
          </button>
        </div>
        <div className="tweak-modal-body">
          {error && (
            <div className="tweak-callout warn" role="alert">
              {error}
            </div>
          )}
          {backups.length === 0 ? (
            <div className="tweak-empty-note">
              Henüz yedek yok. İlk kez üzerine yazıldığında önceki <code>ayarlar/denge.uw</code> (veya{" "}
              <code>main.uw</code> import değişikliği) buraya kopyalanır.
            </div>
          ) : (
            <ul className="tweak-backup-list">
              {backups.map((entry) => {
                const summary = backupChangeSummary(entry, currentChanged);
                return (
                <li key={entry.file} className="tweak-backup-row">
                  <div className="tweak-backup-main">
                    <div className="tweak-backup-original">
                      <code>{entry.original}</code>
                      <span className="tweak-backup-file">{entry.file}</span>
                      {entry.original === "ayarlar/denge.uw" && (
                        <span className="tweak-pill">
                          {summary.stored === null
                            ? "ayar özeti okunamadı"
                            : `${summary.stored} ayar`}
                          {summary.diff !== null
                            ? summary.diff === 0
                              ? " · disktekiyle aynı"
                              : ` · diskten fark: ${summary.diff} ayar`
                            : ""}
                        </span>
                      )}
                    </div>
                    <div className="tweak-muted">
                      {new Date(entry.created_at).toString() === "Invalid Date"
                        ? entry.created_at
                        : new Date(entry.created_at).toLocaleString("tr-TR")}{" "}
                      · {entry.bytes} bayt · sha256 <code>{entry.sha256.slice(0, 12)}…</code>
                    </div>
                  </div>
                  <button
                    type="button"
                    className="tweak-btn"
                    disabled={busyFile !== null}
                    onClick={() => void restore(entry)}
                    title="Bu yedeği atomik yaz; mevcut dosya önce yeniden yedeklenir"
                  >
                    <RotateCcw size={12} /> {busyFile === entry.file ? "Geri yükleniyor…" : "Geri yükle"}
                  </button>
                </li>
                );
              })}
            </ul>
          )}
        </div>
        <div className="tweak-modal-foot">
          <span className="tweak-muted">
            Geri yükleme önce hedefin özetini doğrular; dışarıdan değişmişse reddeder. Yalnız proje içi{" "}
            <code>.uw</code> dosyaları geri yüklenir; kit klasörüne asla yazılmaz.
          </span>
          <button type="button" className="tweak-btn" onClick={onClose}>
            Kapat
          </button>
        </div>
      </div>
    </div>
  );
}
