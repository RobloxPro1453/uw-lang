// Bottom brush bar for the Map Atelier terrain tools (S16): height/smooth
// brush settings, level cap, water scope, static water, paint palette and
// live forest/fill counters.

import type { CSSProperties } from "react";
import { Lock } from "lucide-react";
import { QUICK_PALETTE, TERRAIN_LIST, terrainName } from "./mapDocModel";

export type BrushMode = "raise" | "lower" | "flatten";
export type LevelCapKind = "none" | "upper" | "lower" | "fixed";
export type WaterScope = "land" | "water" | "both";
export type TerrainTool = "height" | "paint" | "fill" | "smooth";

interface Props {
  tool: TerrainTool;
  brushMode: BrushMode;
  setBrushMode: (m: BrushMode) => void;
  radius: number;
  setRadius: (r: number) => void;
  strength: number;
  setStrength: (s: number) => void;
  levelCapKind: LevelCapKind;
  setLevelCapKind: (k: LevelCapKind) => void;
  levelCapValue: number;
  setLevelCapValue: (v: number) => void;
  waterScope: WaterScope;
  setWaterScope: (s: WaterScope) => void;
  staticWater: boolean;
  setStaticWater: (v: boolean) => void;
  paintTerrain: number;
  setPaintTerrain: (code: number) => void;
  forestFaces: number;
  totalFaces: number;
  fillCount: number | null;
  notice: string | null;
  hudStyle: CSSProperties;
}

const labelStyle: CSSProperties = {
  fontSize: "var(--fs-xs)",
  color: "var(--muted)",
  display: "inline-flex",
  alignItems: "center",
  gap: 4,
  whiteSpace: "nowrap",
};

const selectStyle: CSSProperties = {
  height: 22,
  fontSize: "var(--fs-sm)",
  background: "var(--bg)",
  color: "var(--text)",
  border: "1px solid var(--border-strong)",
  borderRadius: 4,
  padding: "0 4px",
};

export default function MapTerrainBar({
  tool,
  brushMode,
  setBrushMode,
  radius,
  setRadius,
  strength,
  setStrength,
  levelCapKind,
  setLevelCapKind,
  levelCapValue,
  setLevelCapValue,
  waterScope,
  setWaterScope,
  staticWater,
  setStaticWater,
  paintTerrain,
  setPaintTerrain,
  forestFaces,
  totalFaces,
  fillCount,
  notice,
  hudStyle,
}: Props) {
  const isHeightLike = tool === "height" || tool === "smooth";
  const isPaintLike = tool === "paint" || tool === "fill";
  const effectiveStrength = strength;
  return (
    <div
      style={{
        ...hudStyle,
        position: "absolute",
        left: "50%",
        bottom: 42,
        transform: "translateX(-50%)",
        width: "min(860px, calc(100% - 24px))",
        boxSizing: "border-box",
        padding: "6px 10px",
        display: "flex",
        flexWrap: "wrap",
        alignItems: "center",
        gap: "6px 10px",
        fontSize: "var(--fs-sm)",
        color: "var(--text)",
        boxShadow: "var(--shadow-menu)",
        zIndex: 6,
      }}
      aria-label="Arazi fırça çubuğu"
    >
      {isHeightLike && (
        <>
          <span style={{ fontWeight: 600, color: "var(--text-strong)" }}>
            {tool === "smooth" ? "Yumuşat (S)" : `Yükseklik (H) · ${brushMode === "raise" ? "Yükselt" : brushMode === "lower" ? "Alçalt" : "Düzle"}`}
          </span>
          {tool === "height" && (
            <label style={labelStyle}>
              Mod
              <select
                value={brushMode}
                onChange={(e) => setBrushMode(e.target.value as BrushMode)}
                style={selectStyle}
                aria-label="Yükseklik fırça modu"
              >
                <option value="raise">Yükselt</option>
                <option value="lower">Alçalt</option>
                <option value="flatten">Düzle</option>
              </select>
            </label>
          )}
          <label style={labelStyle}>
            Boyut
            <input
              type="range"
              min={1}
              max={120}
              step={1}
              value={radius}
              onChange={(e) => setRadius(Number.parseFloat(e.target.value))}
              style={{ width: 96 }}
              aria-label="Fırça boyutu"
            />
            <span className="mono" style={{ minWidth: 44 }}>
              {radius.toFixed(0)}
            </span>
          </label>
          <label style={labelStyle}>
            Hassasiyet
            <input
              type="range"
              min={0.02}
              max={1}
              step={0.01}
              value={effectiveStrength}
              onChange={(e) => setStrength(Number.parseFloat(e.target.value))}
              style={{ width: 80 }}
              aria-label="Fırça hassasiyeti"
            />
            <span className="mono" style={{ minWidth: 30 }}>
              {effectiveStrength.toFixed(2)}
            </span>
          </label>
          <label style={labelStyle}>
            Seviye tavanı
            <select
              value={levelCapKind}
              onChange={(e) => setLevelCapKind(e.target.value as LevelCapKind)}
              style={selectStyle}
              aria-label="Seviye tavanı"
            >
              <option value="none">Yok</option>
              <option value="upper">Üst (z ≤)</option>
              <option value="lower">Alt (z ≥)</option>
              <option value="fixed">Sabit (z =)</option>
            </select>
            {levelCapKind !== "none" && (
              <input
                type="number"
                step={0.5}
                value={levelCapValue}
                onChange={(e) => setLevelCapValue(Number.parseFloat(e.target.value) || 0)}
                className="uw-input mono"
                style={{ width: 64, height: 22, fontSize: "var(--fs-sm)" }}
                aria-label="Seviye tavanı değeri"
              />
            )}
          </label>
        </>
      )}

      {isPaintLike && (
        <>
          <span style={{ fontWeight: 600, color: "var(--text-strong)" }}>
            {tool === "paint" ? "Doku Boya (T)" : "Doku Doldur (F)"}
          </span>
          {tool === "paint" && (
            <label style={labelStyle}>
              Boyut
              <input
                type="range"
                min={1}
                max={120}
                step={1}
                value={radius}
                onChange={(e) => setRadius(Number.parseFloat(e.target.value))}
                style={{ width: 84 }}
                aria-label="Doku fırçası boyutu"
              />
              <span className="mono" style={{ minWidth: 36 }}>{radius.toFixed(0)}</span>
            </label>
          )}
          <span style={labelStyle}>
            Tür
            <select
              value={paintTerrain}
              onChange={(e) => setPaintTerrain(Number.parseInt(e.target.value, 10))}
              style={selectStyle}
              aria-label="Arazi türü"
            >
              {TERRAIN_LIST.map((t) => (
                <option key={t.code} value={t.code}>
                  {t.code} · {t.name}
                </option>
              ))}
            </select>
          </span>
          <span style={{ display: "inline-flex", gap: 2, alignItems: "center" }}>
            {QUICK_PALETTE.map((q) => (
              <button
                key={q.key}
                type="button"
                className={`uw-pill ${paintTerrain === q.code ? "active" : ""}`}
                title={`${q.key}: ${q.name}`}
                aria-label={`Hızlı tür ${q.key}: ${q.name}`}
                onClick={() => setPaintTerrain(q.code)}
                style={{ height: 20, minWidth: 20, padding: "0 4px", fontSize: "var(--fs-xs)" }}
              >
                {q.key}
              </button>
            ))}
          </span>
          {tool === "paint" && (
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
              Shift+tık: tek yüz rötuş · Seçili: {terrainName(paintTerrain)}
            </span>
          )}
          {tool === "fill" && (
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
              {fillCount !== null ? `${fillCount.toLocaleString("tr-TR")} yüz doldurulacak` : "İmleci bir yüzün üzerine getirin"}
            </span>
          )}
        </>
      )}

      <span style={{ flex: 1 }} />

      <label style={labelStyle} title="Su kapsamı: fırça/doldurma hangi yüzlerde çalışsın (F3)">
        Su kapsamı
        <select
          value={waterScope}
          onChange={(e) => setWaterScope(e.target.value as WaterScope)}
          style={selectStyle}
          aria-label="Su kapsamı"
        >
          <option value="land">Yalnız kara</option>
          <option value="water">Yalnız su</option>
          <option value="both">İkisi</option>
        </select>
      </label>

      <label style={{ ...labelStyle, cursor: "pointer" }} title="Statik su: su köşeleri ve su yüzleri korunur (F3)">
        <input
          type="checkbox"
          checked={staticWater}
          onChange={(e) => setStaticWater(e.target.checked)}
          aria-label="Statik su"
        />
        {staticWater && <Lock size={10} />}
        Statik su
      </label>

      <span
        className="mono"
        style={{ fontSize: "var(--fs-xs)", color: forestFaces > 4990 ? "#f59e0b" : "var(--muted)" }}
        title="Orman ailesi yüzleri (9, 10, 11, 12, 13). 4990 eşiği TME'nin karo sayımıdır, bizim üçgen sayımıyla doğrulanmadı."
      >
        Orman {forestFaces.toLocaleString("tr-TR")} / {totalFaces.toLocaleString("tr-TR")} yüz
      </span>

      {notice && (
        <span style={{ width: "100%", fontSize: "var(--fs-xs)", color: "#f59e0b" }} role="status">
          {notice}
        </span>
      )}
    </div>
  );
}
