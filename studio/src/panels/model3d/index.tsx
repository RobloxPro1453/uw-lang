// Model3d — 3B model görüntüleyici (yer tutucu).
// Panel içi önizleme henüz yok: BRF ayrıştırıcı + three-d hattı planlı.
// Şimdilik dürüst bir yol haritası kartı + dışarıda aç köprüsü gösterir;
// mesh flag 30000 gibi BRF tuzakları ayrıştırıcı gelince burada listelenecek.

import React, { useEffect, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Box, ExternalLink, FolderOpen, Info } from "lucide-react";
import { dialogs, inTauri, opener } from "../../api";
import { useStudio } from "../../store";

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

const ROADMAP: Array<{ n: number; text: string }> = [
  {
    n: 1,
    text: "Rust BRF ayrıştırıcı (Swyter Unlicense şablonesi) — planlandı",
  },
  {
    n: 2,
    text: "three-d ile panel içi önizleme (mesh + DDS doku) — planlandı",
  },
  { n: 3, text: "İskelet/animasyon + yazma — sonra" },
];

function splitPath(path: string): { name: string; dir: string; ext: string } {
  const parts = path.split(/[\\/]/).filter((p) => p.length > 0);
  const name = parts[parts.length - 1] ?? path;
  const sep = path.includes("\\") ? "\\" : "/";
  const dir = parts.length > 1 ? parts.slice(0, -1).join(sep) : "";
  const dot = name.lastIndexOf(".");
  const ext = dot >= 0 ? name.slice(dot + 1).toLowerCase() : "";
  return { name, dir, ext };
}

const IMAGE_EXTS = new Set(["dds", "png", "jpg", "jpeg", "tga", "bmp", "webp", "gif"]);

export default function Model3dPanel(props: IDockviewPanelProps) {
  const store = useStudio();
  const paramPath =
    typeof props.params?.path === "string" ? (props.params.path as string) : undefined;

  const [path, setPath] = useState<string | undefined>(paramPath);

  // Koşulsuz yaz: params başka dosyaya/boşa güncellenirse eski yol takılı kalmasın.
  useEffect(() => {
    setPath(paramPath);
  }, [paramPath]);

  const pick = async () => {
    try {
      const picked = await dialogs.pickFile("3B model seç", [
        { name: "3B Modeller", extensions: ["brf", "obj", "gltf", "glb"] },
      ]);
      if (picked) setPath(picked);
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
      store.pushConsole(
        splitPath(path).ext === "brf"
          ? `BRF açılamadı — OpenBRF dosya ilişkilendirmesi yoksa Blender ile açın: ${String(e)}`
          : `Dış editör açılamadı: ${String(e)}`,
      );
    }
  };

  const info = path ? splitPath(path) : null;
  const isBrf = info?.ext === "brf";
  const isImage = !!info && IMAGE_EXTS.has(info.ext);

  return (
    <div
      style={{
        height: "100%",
        overflow: "auto",
        background: "var(--bg)",
        color: "var(--text)",
      }}
    >
      <style>{`
        .uw-model3d-btn-primary:hover { background: var(--accent-hover); }
        .uw-model3d-btn-secondary:hover { background: var(--btn-secondary-hover); }
        .uw-model3d-btn-primary:disabled { opacity: 0.45; cursor: default; }
        .uw-model3d-btn-primary:disabled:hover { background: var(--accent); }
      `}</style>

      <div
        style={{
          maxWidth: 640,
          width: "100%",
          margin: "0 auto",
          padding: "28px 20px 20px",
        }}
      >
        <div
          style={{
            background: "var(--surface)",
            border: "1px solid var(--border)",
            borderRadius: 6,
            padding: "26px 24px 22px",
            textAlign: "center",
            boxShadow: "0 6px 24px var(--shadow)",
          }}
        >
          <Box size={48} strokeWidth={1.1} style={{ color: "var(--faint)" }} />

          <div
            style={{
              marginTop: 12,
              fontSize: 16,
              fontWeight: 600,
              color: "var(--text-strong)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
            title={path}
          >
            {info ? info.name : "3B Model Görüntüleyici"}
          </div>

          {info?.dir && (
            <div
              className="mono"
              style={{
                marginTop: 4,
                fontSize: 11,
                color: "var(--muted)",
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {info.dir}
            </div>
          )}

          {info?.ext && (
            <div style={{ marginTop: 8 }}>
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
                {info.ext}
              </span>
            </div>
          )}

          {/* Yol haritası */}
          <div
            style={{
              marginTop: 20,
              display: "flex",
              flexDirection: "column",
              gap: 8,
              textAlign: "left",
            }}
          >
            {ROADMAP.map((item) => {
              const highlighted = isBrf && item.n === 1;
              return (
                <div
                  key={item.n}
                  style={{
                    display: "flex",
                    alignItems: "flex-start",
                    gap: 10,
                    padding: "10px 12px",
                    border: highlighted
                      ? "1px solid var(--accent)"
                      : "1px solid var(--border)",
                    borderRadius: 4,
                    background: highlighted
                      ? "color-mix(in srgb, var(--accent) 12%, var(--surface))"
                      : "var(--bg)",
                  }}
                >
                  <span
                    style={{
                      width: 22,
                      height: 22,
                      flexShrink: 0,
                      borderRadius: "50%",
                      display: "inline-flex",
                      alignItems: "center",
                      justifyContent: "center",
                      fontSize: 11,
                      fontWeight: 600,
                      background: highlighted
                        ? "var(--accent)"
                        : "var(--btn-secondary)",
                      color: highlighted ? "#fff" : "var(--muted)",
                      border: highlighted
                        ? "1px solid var(--accent)"
                        : "1px solid var(--widget-border)",
                    }}
                  >
                    {item.n}
                  </span>
                  <span
                    style={{
                      fontSize: 12.5,
                      lineHeight: 1.55,
                      color: highlighted ? "var(--text-strong)" : "var(--muted)",
                    }}
                  >
                    {item.text}
                  </span>
                </div>
              );
            })}
          </div>

          {/* Düğmeler */}
          <div
            style={{
              marginTop: 22,
              display: "flex",
              justifyContent: "center",
              gap: 10,
              flexWrap: "wrap",
            }}
          >
            <button
              type="button"
              className="uw-model3d-btn-secondary"
              style={btnSecondary}
              onClick={() => void pick()}
            >
              <FolderOpen size={14} />
              {path ? "Değiştir" : "Dosya seç"}
            </button>
            <button
              type="button"
              className="uw-model3d-btn-primary"
              style={btnPrimary}
              disabled={!path}
              onClick={() => void openExternal()}
            >
              <ExternalLink size={14} />
              Dışarıda aç
            </button>
          </div>

          {isBrf && (
            <p
              style={{
                margin: "14px 0 0",
                fontSize: 12,
                lineHeight: 1.65,
                color: "var(--muted)",
              }}
            >
              {
                "OpenBRF yüklüyse dosya ilişkilendirmesiyle açılır; yoksa Blender'a sürükleyin (OBJ aktarımı OpenBRF'den)."
              }
            </p>
          )}

          {isImage && path && (
            <div
              style={{
                marginTop: 14,
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                gap: 8,
              }}
            >
              <p
                style={{
                  margin: 0,
                  fontSize: 12,
                  lineHeight: 1.65,
                  color: "var(--muted)",
                  textAlign: "center",
                }}
              >
                Bu bir görüntü dosyası — 3B görüntüleyici yerine fotoğraf
                tezgâhında açılır.
              </p>
              <button
                type="button"
                className="uw-model3d-btn-secondary"
                style={btnSecondary}
                onClick={() => store.openPhoto(path)}
              >
                <Box size={14} />
                Fotoğraf tezgâhında aç
              </button>
            </div>
          )}

          {path && (
            <div
              className="mono"
              style={{
                marginTop: 14,
                fontSize: 11,
                lineHeight: 1.5,
                color: "var(--faint)",
                overflowWrap: "anywhere",
              }}
            >
              {path}
            </div>
          )}
        </div>

        {/* Bilgi kartı */}
        <div
          style={{
            marginTop: 14,
            display: "flex",
            gap: 10,
            alignItems: "flex-start",
            padding: "12px 14px",
            background: "var(--surface)",
            border: "1px solid var(--border)",
            borderRadius: 6,
          }}
        >
          <Info
            size={16}
            style={{ color: "var(--accent)", flexShrink: 0, marginTop: 1 }}
          />
          <span
            style={{ fontSize: 12, lineHeight: 1.65, color: "var(--muted)" }}
          >
            <span style={{ color: "var(--text)", fontWeight: 600 }}>
              BRF tuzakları:
            </span>{" "}
            mesh flag 30000 uyarısı gibi BRF tuzakları, ayrıştırıcı geldiğinde
            bu panelde gösterilecek.
          </span>
        </div>
      </div>
    </div>
  );
}
