// Deterministic Release Packager panel (Faz 5).
// Neutral VS Code PageHeader + preflight checklist table + deterministic .zip & uw-pack.json export.

import { useCallback, useEffect, useState } from "react";
import { api, dialogs, inTauri, type ReleasePackResult, type ReleasePreflight } from "../../api";
import { EmptyState, PageHeader } from "../../components/kit";
import { useStudio } from "../../store";

function fmtBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MB`;
}

export default function ReleasePanel() {
  const { workspace, openFolderDialog, pushConsole } = useStudio();
  const [preflight, setPreflight] = useState<ReleasePreflight | null>(null);
  const [version, setVersion] = useState("0.1.0");
  const [loading, setLoading] = useState(false);
  const [packing, setPacking] = useState(false);
  const [result, setResult] = useState<ReleasePackResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const runPreflight = useCallback(async () => {
    if (!inTauri || !workspace) return;
    setLoading(true);
    setError(null);
    try {
      const res = await api.releasePreflight(workspace);
      setPreflight(res);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, [workspace]);

  useEffect(() => {
    void runPreflight();
  }, [runPreflight]);

  const handlePack = async () => {
    if (!inTauri || !workspace || packing) return;
    const defaultName = `${preflight?.modName ?? "uw-mod"}-${version.trim() || "0.1.0"}.zip`;
    const outZip = await dialogs.saveFile("Yayın paketini kaydet (.zip)", defaultName);
    if (!outZip) return;
    setPacking(true);
    setError(null);
    try {
      const res = await api.exportReleaseZip(workspace, outZip, version.trim() || "0.1.0");
      setResult(res);
      pushConsole(`✓ Yayın paketi oluşturuldu: ${res.zipPath} (${res.fileCount} dosya, sha256=${res.zipSha256.slice(0, 12)}…)`);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      pushConsole(`✖ Yayın paketi oluşturulamadı: ${msg}`);
    } finally {
      setPacking(false);
    }
  };

  if (!inTauri) {
    return (
      <div className="uw-home">
        <PageHeader title="Yayınla" lead="Deterministik Warband mod paketi (.zip) ve SHA-256 manifesti (uw-pack.json) üretir." compact />
        <EmptyState title="Masaüstü uygulamasında çalışır." />
      </div>
    );
  }

  if (!workspace) {
    return (
      <div className="uw-home">
        <PageHeader title="Yayınla" lead="Modunu temiz, tekrar üretilebilir .zip paketi olarak dışa aktar." compact />
        <EmptyState
          title="Önce bir mod klasörü açın"
          action={
            <button type="button" className="uw-btn uw-btn-primary uw-btn-sm" onClick={() => void openFolderDialog()}>
              Klasör Aç
            </button>
          }
        />
      </div>
    );
  }

  return (
    <div className="uw-home">
      <PageHeader
        title="Yayınla"
        lead="Ön kontrolleri doğrula, .git/target/kit dosyalarını dışla ve SHA-256 doğrulamalı .zip paketi oluştur."
        compact
      >
        <button type="button" className="uw-btn uw-btn-sm" disabled={loading} onClick={() => void runPreflight()}>
          {loading ? "Kontrol ediliyor…" : "Ön Kontrolü Yenile"}
        </button>
      </PageHeader>

      <div className="uw-home-body" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        {error ? <p className="uw-home-error">{error}</p> : null}

        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 12,
            padding: "10px 12px",
            border: "1px solid var(--border)",
            background: "var(--surface)",
          }}
        >
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <label style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              Sürüm:
              <input
                type="text"
                className="uw-input mono"
                value={version}
                onChange={(e) => setVersion(e.target.value)}
                style={{ width: 110, height: 26, marginLeft: 8, padding: "0 8px" }}
              />
            </label>
            {preflight ? (
              <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                {preflight.includedFileCount} dosya · {fmtBytes(preflight.totalBytes)}
              </span>
            ) : null}
          </div>
          <button
            type="button"
            className="uw-btn uw-btn-primary uw-btn-sm"
            disabled={packing || loading || (preflight !== null && !preflight.ready)}
            onClick={() => void handlePack()}
          >
            {packing ? "Paketleniyor…" : "Paketi Oluştur (.zip)"}
          </button>
        </div>

        <div className="uw-tool-list">
          {(preflight?.checks ?? []).map((c) => (
            <div key={c.id} className="uw-tool-row" style={{ gridTemplateColumns: "1fr 110px" }}>
              <div className="uw-tool-text">
                <strong>{c.label}</strong>
                <span>{c.detail}</span>
              </div>
              <div
                className="uw-tool-state"
                style={{
                  color:
                    c.status === "pass"
                      ? "var(--success)"
                      : c.status === "fail"
                        ? "var(--error)"
                        : "var(--warning)",
                }}
              >
                {c.status === "pass" ? "Geçti" : c.status === "fail" ? "Hata" : "Uyarı"}
              </div>
            </div>
          ))}
        </div>

        {result ? (
          <div
            style={{
              padding: "10px 12px",
              border: "1px solid var(--border)",
              background: "var(--surface)",
              display: "flex",
              flexDirection: "column",
              gap: 6,
              fontSize: "var(--fs-sm)",
            }}
          >
            <strong style={{ color: "var(--success)" }}>Paket oluşturuldu</strong>
            <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--text)" }}>
              ZIP: {result.zipPath}
            </div>
            <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
              Manifest: {result.manifestPath}
            </div>
            <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
              SHA-256: {result.zipSha256}
            </div>
            <div>
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                onClick={() => void api.revealInExplorer(result.zipPath)}
              >
                Klasörde Göster
              </button>
            </div>
          </div>
        ) : null}
      </div>
    </div>
  );
}
