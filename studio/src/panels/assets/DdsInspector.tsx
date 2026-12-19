// DDS Inspector: header/mip/compatibility facts, per-mip preview and
// DDS -> PNG export for the selected .dds file in the Assets panel.

import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import { AlertTriangle, Download, Image as ImageIcon, Layers, X } from "lucide-react";
import { inTauri } from "../../api";

export interface DdsLevelInfo {
  level: number;
  width: number;
  height: number;
  bytes: number;
}

export interface DdsWarning {
  code: string;
  detail: string;
}

export interface DdsInfo {
  width: number;
  height: number;
  format: string;
  fourcc: string | null;
  dx10: boolean;
  flags: number;
  caps: number;
  declaredMipCount: number;
  mipCount: number;
  levels: DdsLevelInfo[];
  dataBytes: number;
  fileBytes: number;
  expectedMaxMips: number;
  warbandCompatible: boolean;
  canPreview: boolean;
  warnings: DdsWarning[];
}

function warningText(warning: DdsWarning): string {
  const map: Record<string, string> = {
    dx10_header: "DX10 uzantılı başlık: Warband klasik DX9 başlığı bekler.",
    non_power_of_two: "Boyut 2'nin kuvveti değil.",
    single_mip_level: "Mip zinciri yok (tek seviye); uzakta titreme olabilir.",
    partial_mip_chain: "Mip zinciri tam değil.",
    trailing_data: "Son mip seviyesinden sonra fazla bayt var (yok sayılır).",
    mip_count_mismatch: "Başlıktaki mip sayısı veriyle uyuşmuyor.",
    not_2d_texture: "Küp haritası, dizi ya da hacim dokusu; burada önizlenemez.",
    non_classic_format: "Biçim klasik Warband DX9 kümesinin dışında.",
    unsupported_format: "Bu DDS başlığı/biçimi çözülemiyor.",
  };
  return map[warning.code] ?? "DDS uyarısı";
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function withPngExt(path: string): string {
  return /\.png$/i.test(path) ? path : `${path}.png`;
}

export default function DdsInspector({
  path,
  name,
  onClose,
  onOpenPhoto,
  pushConsole,
}: {
  path: string;
  name: string;
  onClose: () => void;
  onOpenPhoto: () => void;
  pushConsole: (line: string) => void;
}) {
  const [info, setInfo] = useState<DdsInfo | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [mip, setMip] = useState(0);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);
  const [actionMessage, setActionMessage] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  // Load header/mip inspection when the selected file changes.
  useEffect(() => {
    let cancelled = false;
    setInfo(null);
    setLoading(true);
    setError(null);
    setMip(0);
    setActionMessage(null);
    setActionError(null);
    (async () => {
      try {
        const raw = await invoke<string>("convert_image_to_png_data_url", { path, info: true });
        if (cancelled) return;
        setInfo(JSON.parse(raw) as DdsInfo);
      } catch (e) {
        if (!cancelled) setError(String(e));
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [path]);

  // Render the selected mip level through the backend decoder (PNG data URL).
  useEffect(() => {
    if (!info?.canPreview) {
      setPreviewUrl(null);
      return;
    }
    let cancelled = false;
    setPreviewUrl(null);
    setPreviewLoading(true);
    setPreviewError(null);
    (async () => {
      try {
        const url = await invoke<string>("convert_image_to_png_data_url", { path, mip });
        if (!cancelled) setPreviewUrl(url);
      } catch (e) {
        if (!cancelled) setPreviewError(String(e));
      } finally {
        if (!cancelled) setPreviewLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [path, mip, info]);

  const exportPng = async () => {
    if (!inTauri) {
      setActionError("Masaüstü uygulamasında çalışır.");
      return;
    }
    setExporting(true);
    setActionError(null);
    setActionMessage(null);
    try {
      // Convert first so a decode failure never opens a save dialog / writes.
      const pngDataUrl = await invoke<string>("convert_image_to_png_data_url", { path, mip });
      const base = name.replace(/\.dds$/i, "");
      const suffix = mip > 0 ? `_mip${mip}` : "";
      const chosen = await saveDialog({
        title: "PNG olarak kaydet",
        defaultPath: `${base}${suffix}.png`,
        filters: [{ name: "PNG görseli", extensions: ["png"] }],
      });
      if (!chosen) return;
      const dest = withPngExt(Array.isArray(chosen) ? chosen[0] : chosen);
      await invoke("write_image_file", { path: dest, pngDataUrl, format: "png" });
      setActionMessage(`PNG kaydedildi (mip ${mip}): ${dest}`);
      pushConsole(`DDS → PNG kaydedildi (mip ${mip}): ${dest}`);
    } catch (e) {
      setActionError(String(e));
      pushConsole(`DDS → PNG başarısız: ${String(e)}`);
    } finally {
      setExporting(false);
    }
  };

  const levels = info?.levels?.length
    ? info.levels
    : info && info.canPreview
      ? Array.from(
          { length: Math.min(Math.max(1, info.mipCount), Math.max(1, info.expectedMaxMips), 32) },
          (_, i) => ({
            level: i,
            width: Math.max(1, info.width >> i),
            height: Math.max(1, info.height >> i),
            bytes: 0,
          }),
        )
      : [];

  return (
    <div
      style={{
        borderTop: "1px solid var(--border)",
        background: "var(--bg)",
        display: "flex",
        flexDirection: "column",
        flexShrink: 0,
        maxHeight: "54%",
        minHeight: 0,
      }}
    >
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "6px 12px",
          borderBottom: "1px solid var(--border)",
          flexShrink: 0,
        }}
      >
        <ImageIcon size={14} style={{ color: "var(--syn-string)", flexShrink: 0 }} />
        <span style={{ fontSize: 12.5, fontWeight: 600, color: "var(--text-strong)", flexShrink: 0 }}>
          DDS İnceleme
        </span>
        <span
          className="mono"
          title={path}
          style={{
            flex: 1,
            minWidth: 0,
            fontSize: 11.5,
            color: "var(--muted)",
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
          }}
        >
          {name}
        </span>
        <button type="button" className="uw-btn uw-btn-sm" onClick={onOpenPhoto} title="Photo panelinde aç">
          Fotoğrafta aç
        </button>
        <button
          type="button"
          aria-label="DDS incelemesini kapat"
          title="Kapat"
          onClick={onClose}
          style={{
            display: "grid",
            placeItems: "center",
            width: 24,
            height: 22,
            padding: 0,
            border: "none",
            borderRadius: 2,
            background: "transparent",
            color: "var(--muted)",
            cursor: "pointer",
            flexShrink: 0,
          }}
        >
          <X size={13} />
        </button>
      </div>

      <div style={{ overflowY: "auto", padding: "8px 12px 10px", display: "flex", flexDirection: "column", gap: 8 }}>
        {loading && (
          <div style={{ fontSize: 12, color: "var(--muted)" }}>DDS başlığı okunuyor…</div>
        )}
        {error && (
          <div style={{ fontSize: 12, color: "var(--error)", wordBreak: "break-word" }}>
            DDS okunamadı: {error}
          </div>
        )}
        {info && (
          <>
            <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 6, fontSize: 11.5, color: "var(--muted)" }}>
              <span className="uw-badge uw-badge-accent" title={info.fourcc ?? "masks"}>
                {info.format}
              </span>
              <span className="mono" style={{ color: "var(--text)" }}>
                {info.width}×{info.height}
              </span>
              <span>
                Mip: <span className="mono" style={{ color: "var(--text)" }}>{info.mipCount}</span>
                {" / "}
                <span className="mono">{info.expectedMaxMips}</span>
              </span>
              <span>
                Boyut: <span className="mono" style={{ color: "var(--text)" }}>{formatBytes(info.fileBytes)}</span>
              </span>
              {info.warbandCompatible ? (
                <span className="uw-badge uw-badge-success">Warband DX9 uyumlu</span>
              ) : (
                <span className="uw-badge uw-badge-warning">Klasik DX9 uyumlu değil</span>
              )}
            </div>

            {info.warnings.length > 0 && (
              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  gap: 3,
                  padding: "6px 8px",
                  border: "1px solid var(--widget-border)",
                  borderRadius: 3,
                  background: "var(--warning-soft)",
                }}
              >
                {info.warnings.map((warning, idx) => (
                  <div
                    key={`${warning.code}-${idx}`}
                    style={{ display: "flex", alignItems: "flex-start", gap: 6, fontSize: 11.5, color: "var(--text)", lineHeight: 1.45 }}
                  >
                    <AlertTriangle size={13} style={{ color: "var(--warning)", flexShrink: 0, marginTop: 1 }} />
                    <span>
                      {warningText(warning)}
                      <span style={{ color: "var(--muted)" }}> ({warning.detail})</span>
                    </span>
                  </div>
                ))}
              </div>
            )}

            <div style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "flex-start" }}>
              <div
                style={{
                  flex: "1 1 220px",
                  minWidth: 180,
                  minHeight: 120,
                  maxHeight: 240,
                  display: "grid",
                  placeItems: "center",
                  overflow: "hidden",
                  border: "1px solid var(--border)",
                  borderRadius: 3,
                  background:
                    "repeating-conic-gradient(var(--surface) 0% 25%, var(--bg) 0% 50%) 50% / 16px 16px",
                }}
              >
                {!info.canPreview && (
                  <span style={{ fontSize: 12, color: "var(--muted)", padding: 12, textAlign: "center" }}>
                    Bu DDS türü burada önizlenemiyor.
                  </span>
                )}
                {info.canPreview && previewLoading && (
                  <span style={{ fontSize: 12, color: "var(--muted)" }}>Mip {mip} yükleniyor…</span>
                )}
                {info.canPreview && previewError && (
                  <span style={{ fontSize: 12, color: "var(--error)", padding: 12, textAlign: "center", wordBreak: "break-word" }}>
                    Önizleme açılamadı: {previewError}
                  </span>
                )}
                {info.canPreview && previewUrl && (
                  <img
                    src={previewUrl}
                    alt={`${name} mip ${mip} önizlemesi`}
                    style={{
                      maxWidth: "100%",
                      maxHeight: 232,
                      objectFit: "contain",
                      imageRendering: "pixelated",
                      display: "block",
                    }}
                  />
                )}
              </div>

              <div style={{ flex: "0 1 230px", minWidth: 190, display: "flex", flexDirection: "column", gap: 6 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 5, fontSize: 11.5, color: "var(--muted)" }}>
                  <Layers size={13} style={{ flexShrink: 0 }} />
                  <span>Mip seviyesi</span>
                </div>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
                  {levels.map((level) => {
                    const active = level.level === mip;
                    const disabled = !info.canPreview || level.level >= info.mipCount;
                    return (
                      <button
                        key={level.level}
                        type="button"
                        className={`uw-pill ${active ? "active" : ""}`}
                        style={{ height: 24, fontSize: 11 }}
                        aria-pressed={active}
                        disabled={disabled}
                        title={`Mip ${level.level}: ${level.width}×${level.height}${level.bytes > 0 ? ` — ${formatBytes(level.bytes)}` : ""}`}
                        onClick={() => setMip(level.level)}
                      >
                        <span className="mono">
                          {level.level}
                        </span>
                        <span style={{ opacity: 0.78 }}>
                          {level.width}×{level.height}
                        </span>
                      </button>
                    );
                  })}
                </div>
                <div style={{ fontSize: 11, color: "var(--faint)", lineHeight: 1.45 }}>
                  {info.dataBytes > 0 ? `Veri: ${formatBytes(info.dataBytes)} · ` : ""}
                  {info.fourcc ? `FOURCC: ${info.fourcc}` : "Sıkıştırılmamış (maske tabanlı)"}
                </div>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 6, marginTop: 2 }}>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    disabled={!info.canPreview || exporting || mip >= info.mipCount}
                    onClick={() => void exportPng()}
                    title="Seçili mip seviyesini PNG olarak kaydet"
                  >
                    <Download size={12} />
                    {exporting ? "Dönüştürülüyor…" : `PNG kaydet (mip ${mip})`}
                  </button>
                </div>
                {actionMessage && (
                  <div style={{ fontSize: 11.5, color: "var(--success)", wordBreak: "break-word" }}>
                    {actionMessage}
                  </div>
                )}
                {actionError && (
                  <div style={{ fontSize: 11.5, color: "var(--error)", wordBreak: "break-word" }}>
                    {actionError}
                  </div>
                )}
              </div>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
