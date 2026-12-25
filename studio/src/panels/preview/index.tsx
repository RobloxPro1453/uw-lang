// Live Screen & HUD Preview Panel (`uw preview`).
// Renders every mod `screen` and `hud` through Warband's calibrated 1000×750
// layout model directly inside Studio, auto-refreshes when a `.uw` file is
// saved, and surfaces layout defects (offscreen, overlap, black-on-dark, size).

import { useCallback, useEffect, useRef, useState } from "react";
import {
  ExternalLink,
  Eye,
  Loader2,
  RefreshCw,
} from "lucide-react";
import { api, inTauri, opener, type PreviewResult } from "../../api";
import { useStudio } from "../../store";

export const UW_FILE_SAVED_EVENT = "uw-file-saved";

interface PreviewPanelProps {
  params?: {
    screen?: string;
  };
}

export default function PreviewPanel({ params }: PreviewPanelProps) {
  const { workspace, openFolderDialog, pushConsole } = useStudio();
  const [selectedScreen, setSelectedScreen] = useState<string>(params?.screen ?? "");
  const [autoRefresh, setAutoRefresh] = useState<boolean>(true);
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<PreviewResult | null>(null);
  const [showAudit, setShowAudit] = useState<boolean>(true);
  const runningRef = useRef(false);

  useEffect(() => {
    if (params?.screen && params.screen !== selectedScreen) {
      setSelectedScreen(params.screen);
    }
  }, [params?.screen, selectedScreen]);

  const runNow = useCallback(
    async (screenOverride?: string) => {
      if (!inTauri || !workspace || runningRef.current) return;
      runningRef.current = true;
      setLoading(true);
      setError(null);
      try {
        const target = screenOverride !== undefined ? screenOverride : selectedScreen;
        const res = await api.runPreview(workspace, target.trim() || null);
        setResult(res);
        if (res.exitCode !== 0 && !res.html) {
          const msg = res.stderr.trim() || res.stdout.trim() || `uw preview çıkış kodu: ${res.exitCode}`;
          setError(msg);
        }
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        setError(msg);
        pushConsole(`✖ Ekran önizleme başarısız: ${msg}`);
      } finally {
        runningRef.current = false;
        setLoading(false);
      }
    },
    [workspace, selectedScreen, pushConsole],
  );

  useEffect(() => {
    if (workspace && inTauri) {
      void runNow();
    } else {
      setResult(null);
      setError(null);
    }
  }, [workspace, runNow]);

  // Auto-refresh when any .uw file is saved in the Editor.
  useEffect(() => {
    if (!autoRefresh || !workspace || !inTauri) return;
    const onSaved = () => {
      void runNow();
    };
    window.addEventListener(UW_FILE_SAVED_EVENT, onSaved);
    return () => window.removeEventListener(UW_FILE_SAVED_EVENT, onSaved);
  }, [autoRefresh, workspace, runNow]);

  if (!inTauri) {
    return (
      <div className="uw-panel-page">
        <div className="uw-panel-toolbar">
          <h2 className="uw-panel-title">
            <Eye size={16} /> Ekran & HUD Önizleme
          </h2>
        </div>
        <div className="uw-panel-scroll">
          <p style={{ color: "var(--muted)" }}>Canlı ekran önizleme masaüstü uygulamasında çalışır.</p>
        </div>
      </div>
    );
  }

  if (!workspace) {
    return (
      <div className="uw-panel-page">
        <div className="uw-panel-toolbar">
          <h2 className="uw-panel-title">
            <Eye size={16} /> Ekran & HUD Önizleme
          </h2>
        </div>
        <div className="uw-panel-scroll" style={{ display: "grid", placeItems: "center" }}>
          <div style={{ textAlign: "center", maxWidth: 420 }}>
            <h3 style={{ margin: "0 0 8px", color: "var(--text-strong)" }}>Önizlemek için bir mod aç</h3>
            <p style={{ margin: "0 0 14px", color: "var(--muted)", fontSize: "var(--fs-sm)" }}>
              Modundaki tüm `screen` ve `hud` tanımlarını 1000×750 gerçek Warband koordinatlarında gör ve çakışmaları yakala.
            </p>
            <button type="button" className="uw-btn uw-btn-primary" onClick={() => void openFolderDialog()}>
              Mod Klasörü Aç
            </button>
          </div>
        </div>
      </div>
    );
  }

  const issueCount = result?.issues.length ?? 0;

  return (
    <div className="uw-panel-page">
      <div className="uw-panel-toolbar">
        <div className="uw-panel-toolbar-left">
          <h2 className="uw-panel-title">
            <Eye size={14} />
            <span>Ekran & HUD Önizleme</span>
          </h2>
          {result ? (
            <span style={{ fontSize: "var(--fs-xs)", color: issueCount > 0 ? "var(--warning)" : "var(--success)" }}>
              {issueCount > 0 ? `${issueCount} bulgu` : "Düzen temiz"}
            </span>
          ) : null}
          {result && result.screens.length > 0 ? (
            <select
              className="uw-input"
              aria-label="Ekran filtresi"
              value={selectedScreen}
              onChange={(e) => {
                const v = e.target.value;
                setSelectedScreen(v);
                void runNow(v);
              }}
              style={{ height: 26, padding: "0 8px", width: "auto", minWidth: 160 }}
            >
              <option value="">Tüm ekranlar ({result.screens.length})</option>
              {result.screens.map((s) => (
                <option key={s} value={s}>
                  {s}
                </option>
              ))}
            </select>
          ) : null}
        </div>

        <div className="uw-panel-toolbar-right">
          <label
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: 6,
              fontSize: "var(--fs-xs)",
              color: "var(--muted)",
              cursor: "pointer",
            }}
          >
            <input
              type="checkbox"
              checked={autoRefresh}
              onChange={(e) => setAutoRefresh(e.target.checked)}
            />
            Kaydedince yenile
          </label>

          <button
            type="button"
            className="uw-btn uw-btn-sm"
            onClick={() => setShowAudit((v) => !v)}
          >
            {showAudit ? "Denetimi Gizle" : `Denetim (${issueCount})`}
          </button>

          {result?.htmlPath ? (
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              title="Oluşturulan HTML önizlemeyi varsayılan tarayıcıda aç"
              onClick={() => void opener.open(result.htmlPath)}
            >
              <ExternalLink size={13} /> Tarayıcıda Aç
            </button>
          ) : null}

          <button
            type="button"
            className="uw-btn uw-btn-primary uw-btn-sm"
            disabled={loading}
            onClick={() => void runNow()}
          >
            {loading ? <Loader2 size={13} className="uw-spin" /> : <RefreshCw size={13} />}
            <span>{loading ? "Çiziliyor…" : "Yenile"}</span>
          </button>
        </div>
      </div>

      {error ? (
        <div style={{ padding: "12px 16px" }}>
          <div role="alert" className="uw-banner-err">
            {error}
          </div>
        </div>
      ) : null}

      <div className="uw-preview-body">
        <div className="uw-preview-frame-wrap">
          {result?.html ? (
            <iframe
              title="UW Ekran ve HUD Önizleme"
              className="uw-preview-iframe"
              sandbox="allow-scripts"
              srcDoc={result.html}
            />
          ) : (
            <div
              style={{
                height: "100%",
                display: "grid",
                placeItems: "center",
                padding: 24,
                color: "var(--muted)",
                textAlign: "center",
              }}
            >
              {loading ? (
                <div style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
                  <Loader2 size={16} className="uw-spin" />
                  <span>Ekranlar 1000×750 modelinde çiziliyor…</span>
                </div>
              ) : (
                <div style={{ maxWidth: 440 }}>
                  <p style={{ margin: "0 0 8px", color: "var(--text-strong)", fontWeight: 600 }}>
                    Bu modda çizilecek `screen` veya `hud` bulunamadı
                  </p>
                  <p style={{ margin: 0, fontSize: "var(--fs-sm)" }}>
                    Bir `.uw` dosyasına `screen` ya da `hud` bloğu ekle (veya Parçalar sekmesinden `ledger` ekle) ve Yenile'ye bas.
                  </p>
                </div>
              )}
            </div>
          )}
        </div>

        {showAudit ? (
          <aside className="uw-preview-audit" aria-label="Yerleşim denetimi">
            <div className="uw-preview-audit-head">
              <span>Yerleşim Denetimi</span>
              <span style={{ color: "var(--muted)", fontSize: "var(--fs-xs)" }}>{issueCount}</span>
            </div>
            <div className="uw-preview-audit-list">
              {result && result.issues.length > 0 ? (
                result.issues.map((issue, idx) => (
                  <div key={`${issue.screen}-${idx}`} className={`uw-audit-item ${issue.severity}`}>
                    {issue.screen ? (
                      <div style={{ fontSize: "var(--fs-xs)", fontWeight: 600, color: "var(--accent)", marginBottom: 3 }}>
                        {issue.screen}
                      </div>
                    ) : null}
                    <div>{issue.message}</div>
                  </div>
                ))
              ) : (
                <div style={{ padding: 12, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  {result
                    ? "Taşma, çakışma, koyu üstüne siyah metin veya bozuk buton boyutu bulunmadı."
                    : "Denetim sonuçları önizleme tamamlanınca burada listelenir."}
                </div>
              )}
              {result?.stdout.trim() ? (
                <details style={{ marginTop: 8 }}>
                  <summary style={{ cursor: "pointer", fontSize: "var(--fs-xs)", color: "var(--muted)", padding: "4px 2px" }}>
                    Ham `uw preview` çıktısı
                  </summary>
                  <pre className="uw-code-output" style={{ marginTop: 6, fontSize: "var(--fs-xs)" }}>
                    {result.stdout.trim()}
                  </pre>
                </details>
              ) : null}
            </div>
          </aside>
        ) : null}
      </div>
    </div>
  );
}
