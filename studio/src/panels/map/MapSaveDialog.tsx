// Save summary dialog for `map.txt` (S16 §4.13.6): preflight shows target,
// semantic diff, backup requirement, warnings and errors before anything is
// written. Save re-checks TOCTOU + backup + atomic + verify on the backend.

import { useCallback, useEffect, useState } from "react";
import { Save, X } from "lucide-react";
import { mapApi, type DocSaveOut, type MapPreflightOut } from "./mapApi";
import { terrainName } from "./mapDocModel";

interface Props {
  workspace: string;
  docId: number;
  onClose: () => void;
  onSaved: (out: DocSaveOut) => void;
  onReloadRequested: () => Promise<void> | void;
  onLog: (msg: string) => void;
}

function fmtZ(v: number): string {
  return Number.isFinite(v) ? v.toFixed(2) : "—";
}

export default function MapSaveDialog({
  workspace,
  docId,
  onClose,
  onSaved,
  onReloadRequested,
  onLog,
}: Props) {
  const [pre, setPre] = useState<MapPreflightOut | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const out = await mapApi.preflight(workspace, docId);
      setPre(out);
    } catch (e: unknown) {
      setPre(null);
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, [workspace, docId]);

  useEffect(() => {
    void load();
  }, [load]);

  const commit = async () => {
    if (!pre || !pre.canSave || saving) return;
    setSaving(true);
    setError(null);
    try {
      const out = await mapApi.saveMap(workspace, docId, pre.planToken);
      onLog(`map.txt kaydedildi (${out.saved.bytes} bayt, yedek: ${out.saved.backupId ?? "yok"})`);
      onSaved(out);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
      // Refresh the preflight so a TOCTOU / stale plan shows the current file state.
      void load();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-label="map.txt kaydetme özeti"
      style={{
        position: "absolute",
        inset: 0,
        background: "rgba(0,0,0,0.45)",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        zIndex: 30,
      }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !saving) onClose();
      }}
    >
      <div
        className="uw-surface"
        style={{
          width: "min(640px, calc(100% - 32px))",
          maxHeight: "calc(100% - 40px)",
          overflow: "auto",
          background: "var(--surface)",
          border: "1px solid var(--border-strong)",
          borderRadius: 8,
          padding: "12px 14px",
          display: "flex",
          flexDirection: "column",
          gap: 10,
          fontSize: "var(--fs-md)",
          color: "var(--text)",
          boxShadow: "var(--shadow-menu)",
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <Save size={14} />
          <span style={{ fontWeight: 600, color: "var(--text-strong)" }}>map.txt kaydetme özeti</span>
          <span style={{ flex: 1 }} />
          <button type="button" className="uw-btn uw-btn-ghost uw-btn-sm" onClick={onClose} disabled={saving} aria-label="Kapat">
            <X size={13} />
          </button>
        </div>

        {loading && <span style={{ color: "var(--muted)" }}>Ön kontrol yapılıyor…</span>}

        {error && (
          <div className="uw-banner uw-banner-error" style={{ fontSize: "var(--fs-sm)", whiteSpace: "pre-wrap" }}>
            {error}
            <div style={{ marginTop: 6, display: "flex", gap: 6 }}>
              <button type="button" className="uw-btn uw-btn-sm" onClick={() => void load()} disabled={saving}>
                Ön Kontrolü Yenile
              </button>
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                onClick={() => void onReloadRequested()}
                disabled={saving}
              >
                Yeniden Yükle (kaydetmediklerin kaybolur)
              </button>
            </div>
          </div>
        )}

        {pre && (
          <>
            <div style={{ display: "grid", gridTemplateColumns: "110px minmax(0, 1fr)", gap: "4px 8px", fontSize: "var(--fs-sm)" }}>
              <span style={{ color: "var(--muted)" }}>Hedef</span>
              <span className="mono" style={{ wordBreak: "break-all" }}>{pre.targetPath}</span>
              <span style={{ color: "var(--muted)" }}>Kaynak</span>
              <span style={{ wordBreak: "break-all" }}>
                {pre.sourceKind === "borrowed" ? "Native'den ödünç (salt okunur)" : "Proje map.txt"} · {pre.sourcePath}
              </span>
              <span style={{ color: "var(--muted)" }}>Yedek</span>
              <span>
                {pre.backupRequired
                  ? ".uw-studio/backups/map/ (yazmadan önce, SHA-256 doğrulamalı)"
                  : "Gerekmiyor (yeni dosya)"}
              </span>
              <span style={{ color: "var(--muted)" }}>Aday dosya</span>
              <span className="mono">
                {pre.candidateBytes.toLocaleString("tr-TR")} bayt · SHA-256 {pre.candidateSha256.slice(0, 12)}…
              </span>
            </div>

            <div style={{ borderTop: "1px solid var(--border)", paddingTop: 8, display: "flex", flexDirection: "column", gap: 4 }}>
              <span style={{ fontWeight: 600, color: "var(--text-strong)" }}>Değişiklikler</span>
              <span>
                {pre.summary.changedVertices.toLocaleString("tr-TR")} köşe yüksekliği ·{" "}
                {pre.summary.changedFaces.toLocaleString("tr-TR")} yüz dokusu değişti
              </span>
              <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                z aralığı {fmtZ(pre.summary.minZBefore)}…{fmtZ(pre.summary.maxZBefore)} → {fmtZ(pre.summary.minZAfter)}…{fmtZ(pre.summary.maxZAfter)}
              </span>
              <span>
                Orman yüzü: {pre.summary.forestBefore.toLocaleString("tr-TR")} → {pre.summary.forestAfter.toLocaleString("tr-TR")}
              </span>
              {pre.summary.terrainTransitions.length > 0 && (
                <div style={{ display: "flex", flexWrap: "wrap", gap: 5 }}>
                  {pre.summary.terrainTransitions.map((tr) => (
                    <span key={`${tr.from}-${tr.to}`} className="uw-pill" style={{ height: 20, fontSize: "var(--fs-xs)" }}>
                      {tr.count} × {terrainName(tr.from)} → {terrainName(tr.to)}
                    </span>
                  ))}
                </div>
              )}
              {pre.summary.nonKitFaces > 0 && (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  {pre.summary.nonKitFaces} yüzde kit dışı ham değer (varyant / 15) dokunulmadan korunuyor.
                </span>
              )}
              {pre.summary.nonTriangleFaces > 0 && (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  {pre.summary.nonTriangleFaces} çokgen yüz korunuyor.
                </span>
              )}
            </div>

            {pre.warnings.length > 0 && (
              <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                <span style={{ fontWeight: 600, color: "#f59e0b" }}>Uyarılar (onayla geçilir)</span>
                {pre.warnings.map((w, i) => (
                  <span key={i} style={{ fontSize: "var(--fs-sm)" }}>• {w}</span>
                ))}
              </div>
            )}

            {pre.errors.length > 0 && (
              <div className="uw-banner uw-banner-error" style={{ fontSize: "var(--fs-sm)", whiteSpace: "pre-wrap" }}>
                <strong>Kaydetme engellendi:</strong>
                {pre.errors.map((e, i) => (
                  <div key={i}>• {e}</div>
                ))}
              </div>
            )}

            <div style={{ display: "flex", justifyContent: "flex-end", gap: 6, marginTop: 2 }}>
              <button type="button" className="uw-btn uw-btn-sm" onClick={onClose} disabled={saving}>
                İptal
              </button>
              {pre.sourceKind === "borrowed" ? (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", alignSelf: "center" }}>
                  Ödünç harita düzenlenemez; üstteki "Projeme Kopyala" düğmesini kullanın.
                </span>
              ) : (
                <button
                  type="button"
                  className="uw-btn uw-btn-primary uw-btn-sm"
                  disabled={!pre.canSave || saving}
                  onClick={() => void commit()}
                >
                  <Save size={12} /> {saving ? "Yazılıyor…" : "Kaydet"}
                </button>
              )}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
