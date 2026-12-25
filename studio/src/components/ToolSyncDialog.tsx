// Safe external tool back-sync dialog (Faz 3).
// Neutral VS Code modal: left list of changed records/assets/BRF entries with
// conflict resolution, right before/after + proposed .uw preview, backed-up apply.

import { useEffect, useMemo, useState } from "react";
import { X } from "lucide-react";
import {
  api,
  type ApprovedAssetSync,
  type ApprovedRecordSync,
  type ToolSyncApplyResult,
  type ToolSyncDiffReport,
} from "../api";

interface Props {
  report: ToolSyncDiffReport;
  onClose: () => void;
  onApplied: (res: ToolSyncApplyResult) => void;
}

export default function ToolSyncDialog({ report, onClose, onApplied }: Props) {
  const [selectedRecords, setSelectedRecords] = useState<Record<string, "tool" | "keep_project">>(() => {
    const init: Record<string, "tool" | "keep_project"> = {};
    for (const r of report.records) {
      const key = `${r.table}:${r.recordId}`;
      init[key] = r.conflict ? "keep_project" : "tool";
    }
    return init;
  });

  const [selectedAssets, setSelectedAssets] = useState<Record<string, boolean>>(() => {
    const init: Record<string, boolean> = {};
    for (const a of report.assets) init[a.relPath] = true;
    return init;
  });

  const [applyBrfs, setApplyBrfs] = useState<boolean>(
    () => (report.brfReport?.missingModuleIniEntries.length ?? 0) > 0,
  );
  const [activeKey, setActiveKey] = useState<string | null>(() => {
    if (report.records[0]) return `${report.records[0].table}:${report.records[0].recordId}`;
    return null;
  });
  const [applying, setApplying] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !applying) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [applying, onClose]);

  const activeRecord = useMemo(
    () => report.records.find((r) => `${r.table}:${r.recordId}` === activeKey) ?? report.records[0] ?? null,
    [report.records, activeKey],
  );

  const selectedRecordCount = useMemo(
    () => Object.values(selectedRecords).filter((v) => v === "tool").length,
    [selectedRecords],
  );
  const selectedAssetCount = useMemo(
    () => Object.values(selectedAssets).filter(Boolean).length,
    [selectedAssets],
  );
  const missingBrfCount = report.brfReport?.missingModuleIniEntries.length ?? 0;
  const totalSelected = selectedRecordCount + selectedAssetCount + (applyBrfs && missingBrfCount > 0 ? missingBrfCount : 0);

  const handleApply = async () => {
    setApplying(true);
    setError(null);
    try {
      const records: ApprovedRecordSync[] = report.records.map((r) => ({
        table: r.table,
        recordId: r.recordId,
        targetFile: r.targetFile,
        proposedUw: r.proposedUw,
        resolution: selectedRecords[`${r.table}:${r.recordId}`] ?? "keep_project",
      }));
      const assets: ApprovedAssetSync[] = report.assets
        .filter((a) => selectedAssets[a.relPath])
        .map((a) => ({
          sourcePath: a.sourcePath,
          targetPath: a.targetPath,
          relPath: a.relPath,
        }));
      const res = await api.applyToolChanges(report.workspace, records, assets, applyBrfs && missingBrfCount > 0);
      onApplied(res);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setApplying(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Harici Araç Değişikliklerini Projeye Getir"
      style={{
        position: "fixed",
        inset: 0,
        zIndex: 90,
        background: "rgba(0,0,0,0.58)",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 20,
      }}
    >
      <div
        style={{
          width: "min(960px, 94vw)",
          height: "min(640px, 88vh)",
          background: "var(--panel)",
          border: "1px solid var(--border)",
          borderRadius: 4,
          display: "flex",
          flexDirection: "column",
          overflow: "hidden",
          color: "var(--text)",
        }}
      >
        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            padding: "10px 14px",
            borderBottom: "1px solid var(--border)",
            background: "var(--chrome)",
          }}
        >
          <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
            <strong style={{ fontSize: "var(--fs-md)" }}>Değişiklikleri Projeye Getir ({report.toolId})</strong>
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
              Seçili değişiklikler önce .uw-studio/backups/tool-sync/ altına yedeklenir, atomik yazılır ve uw check ile doğrulanır.
            </span>
          </div>
          <button
            type="button"
            className="uw-btn uw-btn-ghost uw-btn-sm"
            disabled={applying}
            onClick={onClose}
            aria-label="Kapat"
          >
            <X size={14} />
          </button>
        </div>

        <div style={{ flex: 1, minHeight: 0, display: "grid", gridTemplateColumns: "330px 1fr" }}>
          <div
            style={{
              borderRight: "1px solid var(--border)",
              overflowY: "auto",
              padding: 10,
              display: "flex",
              flexDirection: "column",
              gap: 10,
            }}
          >
            {report.warnings.length > 0 ? (
              <div
                style={{
                  padding: "6px 8px",
                  border: "1px solid var(--border)",
                  background: "var(--surface)",
                  fontSize: "var(--fs-xs)",
                  color: "var(--warning)",
                }}
              >
                {report.warnings.map((w, i) => (
                  <div key={i}>{w}</div>
                ))}
              </div>
            ) : null}

            {report.records.length > 0 ? (
              <div>
                <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginBottom: 6, fontWeight: 600 }}>
                  Kayıt Değişiklikleri ({report.records.length})
                </div>
                <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                  {report.records.map((r) => {
                    const key = `${r.table}:${r.recordId}`;
                    const res = selectedRecords[key] ?? "keep_project";
                    const isSelected = activeRecord && `${activeRecord.table}:${activeRecord.recordId}` === key;
                    return (
                      <div
                        key={key}
                        onClick={() => setActiveKey(key)}
                        style={{
                          padding: "6px 8px",
                          border: "1px solid var(--border)",
                          background: isSelected ? "var(--surface)" : "transparent",
                          cursor: "pointer",
                          display: "flex",
                          flexDirection: "column",
                          gap: 4,
                        }}
                      >
                        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                          <input
                            type="checkbox"
                            checked={res === "tool"}
                            onChange={(e) => {
                              e.stopPropagation();
                              setSelectedRecords((prev) => ({
                                ...prev,
                                [key]: e.target.checked ? "tool" : "keep_project",
                              }));
                            }}
                          />
                          <span className="mono" style={{ fontSize: "var(--fs-sm)", fontWeight: 500 }}>
                            {r.recordId}
                          </span>
                          <span style={{ marginLeft: "auto", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                            {r.table} · {r.kind === "added" ? "yeni" : r.kind === "deleted" ? "silindi" : "değişti"}
                          </span>
                        </div>
                        <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>{r.summary}</div>
                        <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>Hedef: {r.targetFile}</div>
                        {r.conflict ? (
                          <div style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>
                            Çakışma: {res === "tool" ? "Araçtaki alınacak" : "Projedeki korunacak"}
                          </div>
                        ) : null}
                      </div>
                    );
                  })}
                </div>
              </div>
            ) : null}

            {report.assets.length > 0 ? (
              <div>
                <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginBottom: 6, fontWeight: 600 }}>
                  Harita / Sahne Dosyaları ({report.assets.length})
                </div>
                {report.assets.map((a) => (
                  <label
                    key={a.relPath}
                    style={{
                      display: "flex",
                      alignItems: "flex-start",
                      gap: 6,
                      padding: "6px 8px",
                      border: "1px solid var(--border)",
                      marginBottom: 4,
                      cursor: "pointer",
                    }}
                  >
                    <input
                      type="checkbox"
                      checked={!!selectedAssets[a.relPath]}
                      onChange={(e) => setSelectedAssets((p) => ({ ...p, [a.relPath]: e.target.checked }))}
                    />
                    <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
                      <span className="mono" style={{ fontSize: "var(--fs-sm)" }}>
                        {a.relPath}
                      </span>
                      <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>{a.summary}</span>
                    </div>
                  </label>
                ))}
              </div>
            ) : null}

            {report.brfReport && (missingBrfCount > 0 || report.brfReport.missingTextures.length > 0) ? (
              <div>
                <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginBottom: 6, fontWeight: 600 }}>
                  OpenBRF / module.ini Varlıkları
                </div>
                {missingBrfCount > 0 ? (
                  <label
                    style={{
                      display: "flex",
                      alignItems: "flex-start",
                      gap: 6,
                      padding: "6px 8px",
                      border: "1px solid var(--border)",
                      cursor: "pointer",
                    }}
                  >
                    <input
                      type="checkbox"
                      checked={applyBrfs}
                      onChange={(e) => setApplyBrfs(e.target.checked)}
                    />
                    <div style={{ fontSize: "var(--fs-xs)" }}>
                      <div>module.ini içine {missingBrfCount} eksik load_mod_resource satırı ekle:</div>
                      <div className="mono" style={{ color: "var(--muted)", marginTop: 2 }}>
                        {report.brfReport.missingModuleIniEntries.join(", ")}
                      </div>
                    </div>
                  </label>
                ) : null}
                {report.brfReport.missingTextures.length > 0 ? (
                  <div
                    style={{
                      marginTop: 6,
                      padding: "6px 8px",
                      border: "1px solid var(--border)",
                      fontSize: "var(--fs-xs)",
                      color: "var(--warning)",
                    }}
                  >
                    Textures/ içinde bulunamayan .dds referansları ({report.brfReport.missingTextures.length}):{" "}
                    <span className="mono">{report.brfReport.missingTextures.slice(0, 8).join(", ")}</span>
                  </div>
                ) : null}
              </div>
            ) : null}

            {report.records.length === 0 && report.assets.length === 0 && missingBrfCount === 0 ? (
              <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", padding: 8 }}>
                Projeye aktarılacak yeni değişiklik bulunamadı.
              </div>
            ) : null}
          </div>

          <div style={{ overflowY: "auto", padding: 12, display: "flex", flexDirection: "column", gap: 10 }}>
            {activeRecord ? (
              <>
                <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                  <div>
                    <strong className="mono">{activeRecord.recordId}</strong>
                    <span style={{ marginLeft: 8, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                      {activeRecord.targetFile}
                    </span>
                  </div>
                  {activeRecord.conflict ? (
                    <div style={{ display: "flex", gap: 6 }}>
                      <button
                        type="button"
                        className={`uw-btn uw-btn-sm ${
                          selectedRecords[`${activeRecord.table}:${activeRecord.recordId}`] === "tool"
                            ? "uw-btn-primary"
                            : ""
                        }`}
                        onClick={() =>
                          setSelectedRecords((p) => ({
                            ...p,
                            [`${activeRecord.table}:${activeRecord.recordId}`]: "tool",
                          }))
                        }
                      >
                        Araçtakini al
                      </button>
                      <button
                        type="button"
                        className={`uw-btn uw-btn-sm ${
                          selectedRecords[`${activeRecord.table}:${activeRecord.recordId}`] !== "tool"
                            ? "uw-btn-primary"
                            : ""
                        }`}
                        onClick={() =>
                          setSelectedRecords((p) => ({
                            ...p,
                            [`${activeRecord.table}:${activeRecord.recordId}`]: "keep_project",
                          }))
                        }
                      >
                        Projedekini koru
                      </button>
                    </div>
                  ) : null}
                </div>

                {activeRecord.conflictReason ? (
                  <div style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>{activeRecord.conflictReason}</div>
                ) : null}

                <div>
                  <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginBottom: 4 }}>
                    Projeye Yazılacak .uw Bloğu
                  </div>
                  <pre
                    className="mono"
                    style={{
                      margin: 0,
                      padding: 10,
                      background: "var(--bg)",
                      border: "1px solid var(--border)",
                      fontSize: "var(--fs-xs)",
                      overflowX: "auto",
                    }}
                  >
                    {activeRecord.proposedUw}
                  </pre>
                </div>

                <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
                  <div>
                    <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginBottom: 4 }}>
                      Önce (Başlangıç .txt)
                    </div>
                    <pre
                      className="mono"
                      style={{
                        margin: 0,
                        padding: 8,
                        background: "var(--bg)",
                        border: "1px solid var(--border)",
                        fontSize: "11px",
                        maxHeight: 200,
                        overflow: "auto",
                      }}
                    >
                      {activeRecord.beforePreview}
                    </pre>
                  </div>
                  <div>
                    <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginBottom: 4 }}>
                      Sonra (Araç Çıktısı .txt)
                    </div>
                    <pre
                      className="mono"
                      style={{
                        margin: 0,
                        padding: 8,
                        background: "var(--bg)",
                        border: "1px solid var(--border)",
                        fontSize: "11px",
                        maxHeight: 200,
                        overflow: "auto",
                      }}
                    >
                      {activeRecord.afterPreview}
                    </pre>
                  </div>
                </div>
              </>
            ) : (
              <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                Soldan bir kayıt seçerek farkı ve önerilen .uw çıktısını inceleyebilirsin.
              </div>
            )}
          </div>
        </div>

        <div
          style={{
            padding: "10px 14px",
            borderTop: "1px solid var(--border)",
            background: "var(--chrome)",
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 10,
          }}
        >
          <div style={{ fontSize: "var(--fs-xs)", color: error ? "var(--error)" : "var(--muted)" }}>
            {error ? `Hata: ${error}` : `${totalSelected} değişiklik uygulanmaya hazır`}
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            <button type="button" className="uw-btn uw-btn-sm" disabled={applying} onClick={onClose}>
              İptal
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-primary uw-btn-sm"
              disabled={applying || totalSelected === 0}
              onClick={() => void handleApply()}
            >
              {applying ? "Yedekleniyor ve yazılıyor…" : "Yedekle ve Projeye Yaz"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
