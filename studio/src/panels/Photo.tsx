// Photo — banner/fotoğraf tezgâhı.
// Tarayıcıda açılabilen görseller (png/jpg/…) panel içinde önizlenir;
// .dds/.tga dürüstçe "açılamaz" kartıyla dış editöre (PhotoCraft/GIMP)
// paslanır. Parlaklık/kontrast/doygunluk ve 140×344 ızgara yalnızca
// görsel yardımcıdır — dosyayı değiştirmez.

import React, { useEffect, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  Code,
  ExternalLink,
  FolderOpen,
  Image as ImageIcon,
  LayoutGrid,
} from "lucide-react";
import { api, dialogs, inTauri, opener } from "../api";
import { useStudio } from "../store";

const WEB_EXTS = new Set(["png", "jpg", "jpeg", "gif", "webp", "bmp"]);

const btnPrimary: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  padding: "6px 14px",
  fontSize: 12.5,
  fontWeight: 600,
  color: "#fff",
  background: "var(--accent)",
  border: "1px solid var(--accent)",
  borderRadius: 4,
  cursor: "pointer",
  whiteSpace: "nowrap",
};

const btnSecondary: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  padding: "6px 12px",
  fontSize: 12.5,
  fontWeight: 500,
  color: "var(--text)",
  background: "var(--btn-secondary)",
  border: "1px solid var(--widget-border)",
  borderRadius: 4,
  cursor: "pointer",
  whiteSpace: "nowrap",
};

function splitPath(path: string): { name: string; dir: string; ext: string } {
  const parts = path.split(/[\\/]/).filter((p) => p.length > 0);
  const name = parts[parts.length - 1] ?? path;
  const dir =
    parts.length > 1 ? parts.slice(0, -1).join("\\") : "";
  const dot = name.lastIndexOf(".");
  const ext = dot >= 0 ? name.slice(dot + 1).toLowerCase() : "";
  return { name, dir, ext };
}

export default function PhotoPanel(props: IDockviewPanelProps) {
  const store = useStudio();
  const paramPath =
    typeof props.params?.path === "string" ? (props.params.path as string) : undefined;

  const [path, setPath] = useState<string | undefined>(paramPath);
  const [imgError, setImgError] = useState(false);
  const [imgSrc, setImgSrc] = useState<string | null>(null);
  const [brightness, setBrightness] = useState(100);
  const [contrast, setContrast] = useState(100);
  const [saturation, setSaturation] = useState(100);
  const [showGrid, setShowGrid] = useState(false);

  // Panel zaten açıkken dışarıdan yeni path gelirse (setParameters) senkronla.
  useEffect(() => {
    if (paramPath) setPath(paramPath);
  }, [paramPath]);

  useEffect(() => {
    setImgError(false);
    setImgSrc(null);
  }, [path]);

  // Önizleme kaynağı: önce data URL yükle, o gelene dek <img> hiç kurma
  // (erken kurulan asset-protocol <img> hata verip kartı kalıcı yapıyordu).
  useEffect(() => {
    if (!path) return;
    const ext = path.split(".").pop()?.toLowerCase() ?? "";
    if (!WEB_EXTS.has(ext)) return;
    if (!inTauri) {
      setImgSrc(convertFileSrc(path));
      return;
    }
    let cancelled = false;
    api
      .readImageDataUrl(path)
      .then((url) => {
        if (!cancelled) setImgSrc(url);
      })
      .catch(() => {
        if (!cancelled) setImgSrc(convertFileSrc(path));
      });
    return () => {
      cancelled = true;
    };
  }, [path]);

  const pick = async () => {
    try {
      const picked = await dialogs.pickFile("Banner/fotoğraf seç", [
        {
          name: "Resimler",
          extensions: ["png", "jpg", "jpeg", "dds", "tga", "bmp"],
        },
      ]);
      if (picked) {
        setPath(picked);
        setImgError(false);
        store.openPhoto(picked); // son açılan görseli hatırla
      }
    } catch (e) {
      store.pushConsole(`Dosya seçilemedi: ${String(e)}`);
    }
  };

  const openExternal = async () => {
    if (!path) return;
    if (!inTauri) {
      store.pushConsole(
        "Tarayıcı modunda dosya açılamaz — masaüstü uygulamasında deneyin.",
      );
      return;
    }
    try {
      await opener.open(path);
    } catch (e) {
      store.pushConsole(`Dış editör açılamadı: ${String(e)}`);
    }
  };

  const rootStyle: React.CSSProperties = {
    display: "flex",
    flexDirection: "column",
    height: "100%",
    background: "var(--bg)",
    color: "var(--text)",
    overflow: "hidden",
  };

  const styleTag = (
    <style>{`
      .uw-photo-btn-primary:hover { background: var(--accent-hover); }
      .uw-photo-btn-secondary:hover { background: var(--btn-secondary-hover); }
    `}</style>
  );

  if (!path) {
    return (
      <div style={rootStyle}>
        {styleTag}
        <div
          style={{
            flex: 1,
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            gap: 12,
            padding: 32,
            textAlign: "center",
          }}
        >
          <ImageIcon size={44} strokeWidth={1.2} style={{ color: "var(--faint)" }} />
          <div
            style={{ fontSize: 15, fontWeight: 600, color: "var(--text-strong)" }}
          >
            Banner/fotoğraf tezgâhı
          </div>
          <p
            style={{
              margin: 0,
              maxWidth: 460,
              fontSize: 12.5,
              lineHeight: 1.65,
              color: "var(--muted)",
            }}
          >
            {
              "Aynı pencerede banner atlası önizleme + dış editör (PhotoCraft/GIMP) köprüsü. DDS tezgâhı (BC1/BC3 + mipmap) yakında — bkz. yol haritası."
            }
          </p>
          <button
            type="button"
            className="uw-photo-btn-primary"
            style={{ ...btnPrimary, padding: "7px 16px", fontSize: 13 }}
            onClick={() => void pick()}
          >
            <FolderOpen size={14} />
            Dosya seç
          </button>
          <button
            type="button"
            className="uw-photo-btn-secondary"
            style={btnSecondary}
            title="Kod çalışma alanına dön (Esc)"
            onClick={() => store.setWorkMode("code")}
          >
            <Code size={14} />
            Koda dön
          </button>
        </div>
      </div>
    );
  }

  const { name, dir, ext } = splitPath(path);
  const isWebViewable = WEB_EXTS.has(ext);
  const isDdsOrTga = ext === "dds" || ext === "tga";
  const filter = `brightness(${brightness}%) contrast(${contrast}%) saturate(${saturation}%)`;

  const sliders: Array<{
    label: string;
    value: number;
    min: number;
    max: number;
    onChange: (v: number) => void;
  }> = [
    { label: "Parlaklık", value: brightness, min: 50, max: 150, onChange: setBrightness },
    { label: "Kontrast", value: contrast, min: 50, max: 150, onChange: setContrast },
    { label: "Doygunluk", value: saturation, min: 0, max: 200, onChange: setSaturation },
  ];

  const fallbackCard = (title: string, body: React.ReactNode) => (
    <div
      style={{
        maxWidth: 480,
        background: "var(--surface)",
        border: "1px solid var(--border)",
        borderRadius: 6,
        padding: "24px 24px 20px",
        textAlign: "center",
        boxShadow: "0 6px 24px var(--shadow)",
      }}
    >
      <ImageIcon size={36} strokeWidth={1.2} style={{ color: "var(--faint)" }} />
      <div
        style={{
          marginTop: 10,
          fontSize: 14,
          fontWeight: 600,
          color: "var(--text-strong)",
        }}
      >
        {title}
      </div>
      <div
        style={{
          marginTop: 8,
          fontSize: 12.5,
          lineHeight: 1.65,
          color: "var(--muted)",
        }}
      >
        {body}
      </div>
      <div style={{ marginTop: 16 }}>
        <button
          type="button"
          className="uw-photo-btn-primary"
          style={{ ...btnPrimary, padding: "8px 18px", fontSize: 13 }}
          onClick={() => void openExternal()}
        >
          <ExternalLink size={14} />
          Dış editörde aç
        </button>
      </div>
    </div>
  );

  return (
    <div style={rootStyle}>
      {styleTag}

      {/* Başlık */}
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 10,
          flexWrap: "wrap",
          padding: "9px 14px",
          borderBottom: "1px solid var(--border)",
          background: "var(--chrome)",
          flexShrink: 0,
        }}
      >
        <div style={{ minWidth: 0, maxWidth: 520 }}>
          <div
            style={{
              fontSize: 13.5,
              fontWeight: 600,
              color: "var(--text-strong)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
            title={path}
          >
            {name}
          </div>
          {dir && (
            <div
              className="mono"
              style={{
                fontSize: 11,
                color: "var(--muted)",
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {dir}
            </div>
          )}
        </div>

        {ext && (
          <span
            className="mono"
            style={{
              fontSize: 11,
              fontWeight: 600,
              textTransform: "uppercase",
              color: "var(--muted)",
              background: "var(--btn-secondary)",
              border: "1px solid var(--widget-border)",
              borderRadius: 999,
              padding: "2px 9px",
            }}
          >
            {ext}
          </span>
        )}

        <span style={{ marginLeft: "auto" }} />
        <button
          type="button"
          className="uw-photo-btn-secondary"
          style={btnSecondary}
          title="Kod çalışma alanına dön (Esc)"
          onClick={() => store.setWorkMode("code")}
        >
          <Code size={14} />
          Koda dön
        </button>
        <button
          type="button"
          className="uw-photo-btn-primary"
          style={btnPrimary}
          onClick={() => void openExternal()}
        >
          <ExternalLink size={14} />
          Dış editörde aç
        </button>
        <button
          type="button"
          className="uw-photo-btn-secondary"
          style={btnSecondary}
          onClick={() => void pick()}
        >
          <FolderOpen size={14} />
          Değiştir
        </button>
      </div>

      {/* Önizleme */}
      <div
        style={{
          flex: 1,
          minHeight: 0,
          overflow: "hidden",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          padding: 20,
          backgroundColor: "var(--surface)",
          backgroundImage:
            "conic-gradient(var(--border) 25%, transparent 0 50%, var(--border) 0 75%, transparent 0)",
          backgroundSize: "18px 18px",
        }}
      >
        {isWebViewable && imgSrc && !imgError ? (
          <div
            style={{
              position: "relative",
              maxWidth: "100%",
              maxHeight: "100%",
              lineHeight: 0,
              border: "1px solid var(--border-strong)",
              boxShadow: "0 6px 24px var(--shadow)",
            }}
          >
            <img
              src={imgSrc}
              alt={name}
              onError={() => setImgError(true)}
              style={{
                display: "block",
                maxWidth: "100%",
                maxHeight: "68vh",
                width: "auto",
                height: "auto",
                objectFit: "contain",
                filter,
              }}
            />
            {showGrid && (
              <div
                aria-hidden="true"
                style={{
                  position: "absolute",
                  inset: 0,
                  pointerEvents: "none",
                  backgroundImage:
                    "linear-gradient(to right, color-mix(in srgb, var(--accent) 45%, transparent) 1px, transparent 1px), linear-gradient(to bottom, color-mix(in srgb, var(--accent) 45%, transparent) 1px, transparent 1px)",
                  backgroundSize: "140px 344px, 140px 344px",
                }}
              />
            )}
          </div>
        ) : isWebViewable && !imgSrc && !imgError ? (
          <div style={{ color: "var(--muted)", fontSize: 12.5 }}>Önizleme yükleniyor…</div>
        ) : isWebViewable && imgError ? (
          fallbackCard(
            "Önizleme açılamadı",
            <>
              <span
                className="mono"
                style={{ fontSize: 11.5, overflowWrap: "anywhere" }}
              >
                {path}
              </span>
              <div style={{ marginTop: 8 }}>
                Dosya tarayıcıda gösterilemiyor olabilir. Dış editörde açıp
                oradan düzenleyebilirsiniz.
              </div>
            </>,
          )
        ) : isDdsOrTga ? (
          fallbackCard(
            name,
            "Bu biçim tarayıcıda açılamaz — DDS önizleme image_dds tezgâhıyla gelecek. Şimdilik 'Dış editörde aç' ile PhotoCraft/GIMP kullanın; kaydetmeniz yeter, Studio dosyayı yeniden açar.",
          )
        ) : (
          fallbackCard(
            name,
            `Bu biçim tarayıcıda açılamaz (.${ext || "?"}). Dış editörde açıp düzenleyebilirsiniz; değişiklikler dosyaya kaydedilir, Studio dosyayı yeniden açar.`,
          )
        )}
      </div>

      {/* Kontroller — yalnızca panel içi önizlemede anlamlı */}
      {isWebViewable && !imgError && (
        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 20,
            flexWrap: "wrap",
            padding: "10px 14px",
            borderTop: "1px solid var(--border)",
            background: "var(--chrome)",
            flexShrink: 0,
          }}
        >
          {sliders.map((s) => (
            <label
              key={s.label}
              style={{ display: "flex", alignItems: "center", gap: 8 }}
            >
              <span style={{ fontSize: 11.5, color: "var(--muted)" }}>
                {s.label}
              </span>
              <input
                type="range"
                min={s.min}
                max={s.max}
                value={s.value}
                onChange={(e) => s.onChange(Number(e.target.value))}
                style={{ accentColor: "var(--accent)", width: 130 }}
              />
              <span
                className="mono"
                style={{ fontSize: 11, color: "var(--text)", minWidth: 36 }}
              >
                %{s.value}
              </span>
            </label>
          ))}

          <label
            style={{
              display: "flex",
              alignItems: "center",
              gap: 7,
              cursor: "pointer",
              fontSize: 12,
              color: "var(--text)",
            }}
          >
            <input
              type="checkbox"
              checked={showGrid}
              onChange={(e) => setShowGrid(e.target.checked)}
              style={{ accentColor: "var(--accent)" }}
            />
            <LayoutGrid size={14} style={{ color: "var(--muted)" }} />
            140×344 hücre ızgarası
            <span style={{ fontSize: 11, color: "var(--faint)" }}>
              (görsel yardımcı — gerçek hücre metriği değil)
            </span>
          </label>

          <span style={{ marginLeft: "auto" }} />
          <button
            type="button"
            className="uw-photo-btn-secondary"
            style={btnSecondary}
            onClick={() => {
              setBrightness(100);
              setContrast(100);
              setSaturation(100);
              setShowGrid(false);
            }}
          >
            Sıfırla
          </button>
        </div>
      )}

      {/* .dds/.tga durumunda ipucu şeridi */}
      {!isWebViewable && (
        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "8px 14px",
            borderTop: "1px solid var(--border)",
            background: "var(--chrome)",
            color: "var(--muted)",
            fontSize: 11.5,
            flexShrink: 0,
          }}
        >
          <AlertTriangle size={13} style={{ color: "var(--warning)", flexShrink: 0 }} />
          <span>
            Önizleme yok — düzenleme dış editörde yapılır; Studio dosyayı
            yeniden açar.
          </span>
        </div>
      )}
    </div>
  );
}
