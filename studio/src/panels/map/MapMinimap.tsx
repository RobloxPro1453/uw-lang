// Floating minimap for the Map Atelier (S16): four sizes (small/large/full/
// closed), textured (live raster) or flat biome colors, settlement/zone
// overlay, current viewport rectangle and click/drag focus.

import { useEffect, useRef, useState } from "react";
import type { CSSProperties, PointerEvent as ReactPointerEvent } from "react";
import type { MapZone } from "../../api";
import { terrainColor, type TerrainModel } from "./mapDocModel";

export type MinimapSize = "small" | "large" | "full" | "closed";

interface Props {
  model: TerrainModel | null;
  tick: number;
  rasterUrl: string | null;
  size: MinimapSize;
  textured: boolean;
  dark: boolean;
  view: { cx: number; cy: number; scale: number };
  viewport: { w: number; h: number };
  parties: Array<{ x: number; y: number; color: string }>;
  zones: MapZone[];
  onFocus: (x: number, y: number) => void;
  onCycleSize: () => void;
  onToggleTextured: () => void;
  hudStyle: CSSProperties;
}

const PIXELS: Record<Exclude<MinimapSize, "closed">, number> = {
  small: 180,
  large: 320,
  full: 640,
};

export default function MapMinimap({
  model,
  tick,
  rasterUrl,
  size,
  textured,
  dark,
  view,
  viewport,
  parties,
  zones,
  onFocus,
  onCycleSize,
  onToggleTextured,
  hudStyle,
}: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const imgRef = useRef<HTMLImageElement | null>(null);
  const [imgTick, setImgTick] = useState(0);
  const dragRef = useRef(false);

  useEffect(() => {
    if (!textured || !rasterUrl) {
      imgRef.current = null;
      return;
    }
    let alive = true;
    const img = new Image();
    img.onload = () => {
      if (!alive) return;
      imgRef.current = img;
      setImgTick((t) => t + 1);
    };
    img.src = rasterUrl;
    return () => {
      alive = false;
    };
  }, [rasterUrl, textured]);

  const px = size === "closed" ? 0 : Math.min(PIXELS[size], Math.max(160, Math.round(Math.min(viewport.w * 0.75, viewport.h * 0.75 || 640))));
  const aspect = model ? Math.max(0.35, Math.min(1.8, (model.maxY - model.minY) / Math.max(1e-3, model.maxX - model.minX))) : 0.8;
  const cw = px;
  const ch = size === "full" ? Math.round(px * aspect) : Math.round(px * aspect);

  useEffect(() => {
    if (size === "closed") return;
    const timer = window.setTimeout(() => {
      const canvas = canvasRef.current;
      if (!canvas || !model) return;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      if (canvas.width !== Math.round(cw * dpr) || canvas.height !== Math.round(ch * dpr)) {
        canvas.width = Math.round(cw * dpr);
        canvas.height = Math.round(ch * dpr);
      }
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.fillStyle = dark ? "#0d1520" : "#9ab6d0";
      ctx.fillRect(0, 0, cw, ch);
      const spanX = Math.max(1e-3, model.maxX - model.minX);
      const spanY = Math.max(1e-3, model.maxY - model.minY);
      const sx = (x: number) => ((x - model.minX) / spanX) * cw;
      const sy = (y: number) => ((model.maxY - y) / spanY) * ch;
      const img = imgRef.current;
      if (textured && img && img.complete) {
        ctx.imageSmoothingEnabled = true;
        ctx.drawImage(img, 0, 0, cw, ch);
      } else {
        const v = model.verts;
        for (let f = 0; f < model.faceCount; f++) {
          const start = model.offsets[f]!;
          const end = model.offsets[f + 1]!;
          if (end - start < 3) continue;
          const rgb = terrainColor(model.terrain[f]!, dark);
          ctx.fillStyle = `rgb(${rgb[0]},${rgb[1]},${rgb[2]})`;
          ctx.beginPath();
          for (let i = start; i < end; i++) {
            const vi = model.indices[i]! * 3;
            const x = sx(v[vi]!);
            const y = sy(v[vi + 1]!);
            if (i === start) ctx.moveTo(x, y);
            else ctx.lineTo(x, y);
          }
          ctx.closePath();
          ctx.fill();
        }
      }
      // Zones
      for (const z of zones) {
        ctx.strokeStyle = z.color || "#ef4444";
        ctx.lineWidth = 1;
        if (z.kind === "circle" && z.points.length > 0) {
          const [cx, cy] = z.points[0]!;
          ctx.beginPath();
          ctx.ellipse(sx(cx), sy(cy), (z.radius / spanX) * cw, (z.radius / spanY) * ch, 0, 0, Math.PI * 2);
          ctx.stroke();
        } else if (z.points.length >= 2) {
          ctx.beginPath();
          z.points.forEach(([x, y], i) => {
            if (i === 0) ctx.moveTo(sx(x), sy(y));
            else ctx.lineTo(sx(x), sy(y));
          });
          if (z.kind === "polygon" || z.looping) ctx.closePath();
          ctx.stroke();
        }
      }
      // Settlements / project parties
      for (const p of parties) {
        ctx.fillStyle = p.color;
        ctx.beginPath();
        ctx.arc(sx(p.x), sy(p.y), 2.2, 0, Math.PI * 2);
        ctx.fill();
      }
      // Current viewport rectangle
      if (viewport.w > 0 && viewport.h > 0) {
        const halfW = viewport.w / 2 / Math.max(view.scale, 1e-6);
        const halfH = viewport.h / 2 / Math.max(view.scale, 1e-6);
        const rx = sx(view.cx - halfW);
        const ry = sy(view.cy + halfH);
        const rw = (halfW * 2 / spanX) * cw;
        const rh = (halfH * 2 / spanY) * ch;
        ctx.strokeStyle = "#ffffff";
        ctx.lineWidth = 1.4;
        ctx.strokeRect(rx, ry, rw, rh);
      }
    }, 90);
    return () => window.clearTimeout(timer);
  }, [model, tick, size, textured, imgTick, dark, cw, ch, view, viewport.w, viewport.h, parties, zones]);

  if (size === "closed") {
    return (
      <button
        type="button"
        className="uw-btn uw-btn-sm"
        onClick={onCycleSize}
        title="Mini haritayı aç (Space)"
        style={{ ...hudStyle, position: "absolute", top: 10, right: 10, zIndex: 6, height: 24, fontSize: "var(--fs-sm)" }}
      >
        Mini harita (Space)
      </button>
    );
  }

  const focusFromEvent = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (!model) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const fx = (e.clientX - rect.left) / Math.max(1, rect.width);
    const fy = (e.clientY - rect.top) / Math.max(1, rect.height);
    const x = model.minX + fx * (model.maxX - model.minX);
    const y = model.maxY - fy * (model.maxY - model.minY);
    onFocus(x, y);
  };

  return (
    <div
      style={{
        ...hudStyle,
        position: "absolute",
        top: 10,
        right: 10,
        zIndex: size === "full" ? 8 : 6,
        padding: 4,
        display: "flex",
        flexDirection: "column",
        gap: 4,
        boxShadow: "var(--shadow-menu)",
        background: dark ? "rgba(13,21,32,0.94)" : "rgba(248,249,251,0.95)",
      }}
      aria-label="Mini harita"
    >
      <div style={{ display: "flex", alignItems: "center", gap: 4, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
        <span style={{ fontWeight: 600 }}>Mini harita</span>
        <span style={{ flex: 1 }} />
        <button
          type="button"
          className={`uw-pill ${textured ? "active" : ""}`}
          onClick={onToggleTextured}
          title="Dokulu / dokusuz mini harita"
          style={{ height: 18, fontSize: "var(--fs-xs)", padding: "0 5px" }}
        >
          {textured ? "Dokulu" : "Dokusuz"}
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-ghost uw-btn-sm"
          onClick={onCycleSize}
          title="Boyut: küçük → büyük → tam ekran → kapalı (Space)"
          style={{ height: 18, fontSize: "var(--fs-xs)", padding: "0 5px" }}
        >
          {size === "small" ? "Küçük" : size === "large" ? "Büyük" : "Tam"}
        </button>
      </div>
      <canvas
        ref={canvasRef}
        style={{ width: cw, height: ch, display: "block", cursor: "crosshair", borderRadius: 3 }}
        onPointerDown={(e) => {
          dragRef.current = true;
          try {
            e.currentTarget.setPointerCapture(e.pointerId);
          } catch {
            /* ignore */
          }
          focusFromEvent(e);
        }}
        onPointerMove={(e) => {
          if (dragRef.current) focusFromEvent(e);
        }}
        onPointerUp={(e) => {
          dragRef.current = false;
          try {
            e.currentTarget.releasePointerCapture(e.pointerId);
          } catch {
            /* ignore */
          }
        }}
        onPointerCancel={(e) => {
          dragRef.current = false;
          try {
            e.currentTarget.releasePointerCapture(e.pointerId);
          } catch {
            /* ignore */
          }
        }}
      />
    </div>
  );
}
