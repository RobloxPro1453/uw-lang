// S19c terrain toolbar helpers: compact sliders, layer picker (16 items per
// page with "Devamı" pagination) and a live top-down 2D preview canvas for the
// selected layer (elevation ramp / texture weight grayscale / hypothetical
// color tint). Pure presentation; no Tauri access.

import { useEffect, useRef, useState } from "react";
import type { ScenePreviewResult, SceneTerrainLayerSummary } from "../../../api";
import { b64Bytes, decodeF32, decodeU32 } from "../../../lib/brfThree";

export function BrushSlider({
  label,
  value,
  min,
  max,
  step,
  onChange,
  format,
  disabled,
  title,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (v: number) => void;
  format?: (v: number) => string;
  disabled?: boolean;
  title?: string;
}) {
  return (
    <label
      title={title}
      style={{
        display: "inline-flex",
        alignItems: "center",
        gap: 4,
        fontSize: "var(--fs-sm)",
        opacity: disabled ? 0.55 : 1,
      }}
    >
      {label}
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(Number(e.target.value))}
        style={{ width: 74 }}
      />
      <span className="mono" style={{ minWidth: 34, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
        {format ? format(value) : value}
      </span>
    </label>
  );
}

const LAYER_PAGE_SIZE = 16;

export function LayerPills({
  layers,
  value,
  onChange,
  disabled,
  emptyText,
}: {
  layers: SceneTerrainLayerSummary[];
  value: number | null;
  onChange: (spec: number) => void;
  disabled?: boolean;
  emptyText: string;
}) {
  const [page, setPage] = useState(0);
  useEffect(() => {
    setPage(0);
  }, [layers.length]);
  if (layers.length === 0) {
    return <span style={{ color: "var(--muted)" }}>{emptyText}</span>;
  }
  const pageCount = Math.max(1, Math.ceil(layers.length / LAYER_PAGE_SIZE));
  const safePage = Math.min(page, pageCount - 1);
  const pageItems = layers.slice(safePage * LAYER_PAGE_SIZE, (safePage + 1) * LAYER_PAGE_SIZE);
  return (
    <span style={{ display: "inline-flex", alignItems: "center", gap: 3, flexWrap: "wrap" }}>
      <span style={{ color: "var(--text)" }}>Katman:</span>
      {pageItems.map((l) => (
        <button
          key={l.specNo}
          type="button"
          className={`uw-pill ${value === l.specNo ? "active" : ""}`}
          style={{ fontSize: "var(--fs-xs)", padding: "2px 7px" }}
          disabled={disabled}
          onClick={() => onChange(l.specNo)}
          title={`spec ${l.specNo} · ${l.name || "adsız"} · ${l.kind}${l.enabled ? "" : " (kapalı)"}`}
        >
          {l.name || `spec ${l.specNo}`}
          <span className="mono" style={{ color: "var(--faint)", marginLeft: 4 }}>
            {l.specNo}
          </span>
        </button>
      ))}
      {pageCount > 1 && (
        <>
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            style={{ fontSize: "var(--fs-xs)", padding: "1px 6px" }}
            disabled={safePage <= 0}
            onClick={() => setPage(safePage - 1)}
          >
            Önceki 16
          </button>
          <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
            {safePage + 1}/{pageCount}
          </span>
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            style={{ fontSize: "var(--fs-xs)", padding: "1px 6px" }}
            disabled={safePage >= pageCount - 1}
            onClick={() => setPage(safePage + 1)}
          >
            Devamı (16)
          </button>
        </>
      )}
    </span>
  );
}

function heightColor(t: number): [number, number, number] {
  const x = Math.min(1, Math.max(0, t));
  if (x < 0.35) {
    const k = x / 0.35;
    return [40 + 20 * k, 70 + 80 * k, 160 - 60 * k];
  }
  if (x < 0.7) {
    const k = (x - 0.35) / 0.35;
    return [60 + 130 * k, 150 + 20 * k, 100 - 25 * k];
  }
  const k = (x - 0.7) / 0.3;
  return [190 + 55 * k, 170 + 75 * k, 75 + 165 * k];
}

/** Live 2D top-down canvas of the selected terrain layer. */
export function Terrain2DPreview({
  preview,
  layerSpec,
  width = 168,
  height = 168,
}: {
  preview: ScenePreviewResult;
  layerSpec: number | null;
  width?: number;
  height?: number;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.fillStyle = "#14171c";
    ctx.fillRect(0, 0, width, height);
    const t = preview.terrain;
    const layer = layerSpec === null ? undefined : t?.layers.find((l) => l.specNo === layerSpec);
    if (!t || !layer || !layer.cellsB64 || layer.enabled === 0) {
      ctx.fillStyle = "#8b95a5";
      ctx.font = "11px sans-serif";
      ctx.textAlign = "center";
      ctx.fillText("Katman önizlemesi yok", width / 2, height / 2);
      return;
    }
    const w = t.width;
    const h = t.height;
    if (w <= 0 || h <= 0) return;
    const tmp = document.createElement("canvas");
    tmp.width = w;
    tmp.height = h;
    const tctx = tmp.getContext("2d");
    if (!tctx) return;
    const img = tctx.createImageData(w, h);
    const data = img.data;
    try {
      if (layer.kind === "f32") {
        const vals = decodeF32(layer.cellsB64);
        let min = Infinity;
        let max = -Infinity;
        for (let i = 0; i < w * h; i += 1) {
          const v = vals[i] ?? 0;
          if (Number.isFinite(v)) {
            min = Math.min(min, v);
            max = Math.max(max, v);
          }
        }
        const span = max - min > 1e-6 ? max - min : 1;
        for (let i = 0; i < w * h; i += 1) {
          const v = vals[i] ?? 0;
          const [r, g, b] = heightColor(Number.isFinite(v) ? (v - min) / span : 0);
          data[i * 4] = r;
          data[i * 4 + 1] = g;
          data[i * 4 + 2] = b;
          data[i * 4 + 3] = 255;
        }
      } else if (layer.kind === "u8") {
        const bytes = b64Bytes(layer.cellsB64);
        for (let i = 0; i < w * h; i += 1) {
          const v = bytes[i] ?? 0;
          data[i * 4] = v;
          data[i * 4 + 1] = v;
          data[i * 4 + 2] = v;
          data[i * 4 + 3] = 255;
        }
      } else {
        const vals = decodeU32(layer.cellsB64);
        for (let i = 0; i < w * h; i += 1) {
          const c = vals[i] ?? 0xffffff;
          const rgb = c & 0xffffff;
          if (c === 0) {
            data[i * 4] = 24;
            data[i * 4 + 1] = 26;
            data[i * 4 + 2] = 30;
          } else if (rgb === 0xffffff) {
            data[i * 4] = 120;
            data[i * 4 + 1] = 120;
            data[i * 4 + 2] = 120;
          } else {
            data[i * 4] = (c >>> 16) & 0xff;
            data[i * 4 + 1] = (c >>> 8) & 0xff;
            data[i * 4 + 2] = c & 0xff;
          }
          data[i * 4 + 3] = 255;
        }
      }
    } catch {
      ctx.fillStyle = "#e06c75";
      ctx.font = "11px sans-serif";
      ctx.textAlign = "center";
      ctx.fillText("2B çözümleme hatası", width / 2, height / 2);
      return;
    }
    tctx.putImageData(img, 0, 0);
    const scale = Math.min(width / w, height / h);
    const dw = w * scale;
    const dh = h * scale;
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(tmp, (width - dw) / 2, (height - dh) / 2, dw, dh);
    ctx.strokeStyle = "rgba(255,255,255,0.12)";
    ctx.strokeRect((width - dw) / 2 + 0.5, (height - dh) / 2 + 0.5, dw - 1, dh - 1);
  }, [preview, layerSpec, width, height]);

  return (
    <div
      style={{
        background: "rgba(18,21,26,0.86)",
        border: "1px solid var(--border, #343a44)",
        borderRadius: 6,
        padding: 5,
        pointerEvents: "none",
      }}
    >
      <canvas ref={canvasRef} width={width} height={height} style={{ display: "block", borderRadius: 3 }} />
      <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted, #9aa4b2)", marginTop: 3, textAlign: "center" }}>
        {layerSpec === null
          ? "2B önizleme"
          : layerSpec === -7793
            ? "2B yükseklik (düşük→yüksek)"
            : layerSpec === -12565
              ? "2B renk — varsayımsal 0x00RRGGBB"
              : `2B doku ağırlığı · spec ${layerSpec}`}
      </div>
    </div>
  );
}
