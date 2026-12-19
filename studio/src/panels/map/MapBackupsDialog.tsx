// "Yedekler" dialog: lists `.uw-studio/backups/map/` backups (newest first)
// and restores one after confirmation. Restore backs up the current content as
// `pre_restore` first and writes atomically on the backend.

import { useCallback, useEffect, useState } from "react";
import { RefreshCw, RotateCcw, X } from "lucide-react";
import { dialogs } from "../../api";
import { mapApi, type BackupEntry } from "./mapApi";

interface Props {
  workspace: string;
  onClose: () => void;
  onRestored: (originalRel: string) => Promise<void> | void;
  onLog: (msg: string) => void;
}

const REASON_LABELS: Record<string, string> = {
  save: "Kaydetme öncesi",
  pre_delete: "Silme öncesi",
  pre_restore: "Geri yükleme öncesi",
  zones_corrupt_reset: "Bozuk bölge sıfırlama",
  main_import_sync: "Import eşitleme öncesi",
};

function reasonLabel(reason: string): string {
  return REASON_LABELS[reason] ?? reason;
}

function fmtCreated(stamp: string): string {
  // `YYYYMMDD-HHMMSS` -> `YYYY-MM-DD HH:MM:SS` (UTC)
  const m = stamp.match(/^(\d{4})(\d{2})(\d{2})-(\d{2})(\d{2})(\d{2})$/);
  if (!m) return stamp;
  return `${m[1]}-${m[2]}-${m[3]} ${m[4]}:${m[5]}:${m[6]}`;
}

function fmtBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MB`;
}

export default function MapBackupsDialog({ workspace, onClose, onRestored, onLog }: Props) {
  const [entries, setEntries] = useState<BackupEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await mapApi.listBackups(workspace);
      setEntries(list);
    } catch (e: unknown) {
      setEntries([]);
      setError(
        `Yedek listesi okunamadı: ${e instanceof Error ? e.message : String(e)}. ` +
          "(`map_backups_list` komutunun lib.rs'e kaydedildiğinden emin olun.)",
      );
    } finally {
      setLoading(false);
    }
  }, [workspace]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const restore = async (entry: BackupEntry) => {
    if (busyId) return;
    const ok = await dialogs.confirm(
      `"${entry.originalRel}" dosyası ${fmtCreated(entry.createdAt)} (UTC) tarihli yedekten geri yüklenecek.\n` +
        `Mevcut içerik önce "geri yükleme öncesi" yedeği olarak saklanır.\n\nDevam edilsin mi?`,
    );
    if (!ok) return;
    setBusyId(entry.id);
    setError(null);
    try {
      const out = await mapApi.restoreBackup(workspace, entry.id);
      onLog(
        `✔ Yedek geri yüklendi: ${out.originalRel} (${fmtBytes(out.bytes)}, SHA-256 ${out.sha256.slice(0, 12)}…)` +
          (out.preRestoreId ? ` · önceki hâl yedeği: ${out.preRestoreId}` : ""),
      );
      await onRestored(out.originalRel);
      await refresh();
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      onLog(`✖ Yedek geri yüklenemedi: ${msg}`);
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div
      role="dialog"
      aria-label="Harita Yedekleri"
      style={{
        position: "absolute",
        top: 42,
        left: "50%",
        transform: "translateX(-50%)",
        width: "min(760px, calc(100% - 32px))",
        maxHeight: "calc(100% - 70px)",
        display: "flex",
        flexDirection: "column",
        background: "var(--surface)",
        border: "1px solid var(--border-strong)",
        borderRadius: "var(--radius-control)",
        boxShadow: "var(--shadow-menu)",
        zIndex: 30,
        overflow: "hidden",
      }}
    >
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "8px 12px",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <RotateCcw size={14} color="var(--accent)" />
        <span className="uw-heading" style={{ fontSize: "var(--fs-md)" }}>
          Harita Yedekleri
        </span>
        <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
          .uw-studio/backups/map · dosya başına son 20 yedek
        </span>
        <span style={{ flex: 1 }} />
        <button
          type="button"
          className="uw-btn uw-btn-ghost uw-btn-sm"
          style={{ padding: "0 6px" }}
          title="Yedek listesini yenile"
          onClick={() => void refresh()}
          disabled={loading || busyId !== null}
        >
          <RefreshCw size={12} />
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-ghost uw-btn-sm"
          style={{ padding: "0 6px" }}
          title="Kapat (Esc)"
          aria-label="Kapat"
          onClick={onClose}
        >
          <X size={13} />
        </button>
      </div>

      <div className="uw-scroll" style={{ padding: 12, overflow: "auto", display: "flex", flexDirection: "column", gap: 8 }}>
        {error && (
          <div className="uw-banner uw-banner-error" style={{ fontSize: "var(--fs-sm)" }}>
            {error}
          </div>
        )}
        {loading ? (
          <div style={{ fontSize: "var(--fs-md)", color: "var(--muted)" }}>Yedekler okunuyor…</div>
        ) : entries.length === 0 && !error ? (
          <div style={{ fontSize: "var(--fs-md)", color: "var(--muted)" }}>
            Henüz yedek yok. Harita dosyalarını ilk kez kaydettiğinizde mevcut hâl otomatik yedeklenir.
          </div>
        ) : (
          entries.map((e) => (
            <div
              key={e.id}
              style={{
                display: "flex",
                alignItems: "center",
                gap: 10,
                padding: "7px 9px",
                border: "1px solid var(--border)",
                borderRadius: 4,
                background: "var(--bg)",
              }}
            >
              <div style={{ display: "flex", flexDirection: "column", gap: 2, minWidth: 0, flex: 1 }}>
                <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                  {e.originalRel}
                </span>
                <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  {fmtCreated(e.createdAt)} UTC · {reasonLabel(e.reason)} · {fmtBytes(e.bytes)}
                  {typeof e.vertices === "number" && typeof e.faces === "number"
                    ? ` · ${e.vertices.toLocaleString("tr-TR")} köşe / ${e.faces.toLocaleString("tr-TR")} yüz`
                    : ""}
                  {" "}· sha {e.sha256.slice(0, 12)}…
                </span>
              </div>
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                disabled={busyId !== null}
                onClick={() => void restore(e)}
                title={`Bu yedeği geri yükle (${e.id})`}
              >
                <RotateCcw size={12} /> {busyId === e.id ? "Geri yükleniyor…" : "Geri yükle"}
              </button>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
