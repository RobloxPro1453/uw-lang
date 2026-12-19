// Contextual "Doku > Düzenle" surface (S25b, Photo embedding decision S02/S23).
// Opens from the Doku tab with the selected texture file and its material/slot
// context; edits pixels on an HTML canvas (brush, eraser, fill, rotate, flip,
// quick brightness/contrast/grayscale), then saves back through the S25b
// texture pipeline: format choice (DXT1/3/5, BC5, RGBA8 + mip chain), SHA-256
// TOCTOU check, mandatory backup under `.uw-studio/backups/varlik/`, atomic
// write + read-back verify, 3D refresh, original comparison and restore of the
// previous version from the backup. The independent Photo bench stays one
// click away (`Photo'da aç`).

import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import {
  AlertTriangle,
  ArrowLeft,
  Brush,
  Check,
  Eraser,
  ExternalLink,
  FlipHorizontal2,
  FlipVertical2,
  Image as ImageIcon,
  PaintBucket,
  RotateCw,
  Save,
  Undo2,
} from "lucide-react";
import { api, dialogs, type AssetTextureSaveReport } from "../../api";
import { useAssetEdit } from "./AssetEditContext";
import { TEXTURE_FORMATS, shortSha, textureFormatWithMips } from "./editModel";
import { Btn, Pill, inputStyle } from "./uiBits";

type Tool = "brush" | "eraser" | "fill";

export interface TextureEditorProps {
  workspace: string;
  textureName: string;
  texturePath: string;
  textureRel: string;
  contextLine: string;
  onClose: () => void;
  onReturn3D: () => void;
  onOpenPhoto: (path: string) => void;
  onSaved: (report: AssetTextureSaveReport) => void;
  onNotice: (msg: string) => void;
  pushConsole: (line: string) => void;
}

const canvasCheck: CSSProperties = {
  background: "repeating-conic-gradient(var(--surface) 0% 25%, var(--bg) 0% 50%) 50% / 14px 14px",
  border: "1px solid var(--border)",
  borderRadius: 2,
  overflow: "auto",
  display: "grid",
  placeItems: "center",
  minHeight: 180,
};

export default function TextureEditor({
  workspace,
  textureName,
  texturePath,
  textureRel,
  contextLine,
  onClose,
  onReturn3D,
  onOpenPhoto,
  onSaved,
  onNotice,
  pushConsole,
}: TextureEditorProps) {
  const { saveTexture, restoreBackup, refreshBackups, busy, refreshTick } = useAssetEdit();
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const drawingRef = useRef(false);
  const lastPosRef = useRef<{ x: number; y: number } | null>(null);
  const loadedRef = useRef(false);

  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [dims, setDims] = useState<{ w: number; h: number } | null>(null);
  const [originalUrl, setOriginalUrl] = useState<string | null>(null);
  const [expectedSha, setExpectedSha] = useState<string>("");
  const [dirty, setDirty] = useState(false);
  const [revision, setRevision] = useState(0);
  const [tool, setTool] = useState<Tool>("brush");
  const [color, setColor] = useState("#d94f3d");
  const [brushSize, setBrushSize] = useState(6);
  const [compare, setCompare] = useState(false);
  const [format, setFormat] = useState<(typeof TEXTURE_FORMATS)[number]["id"]>(TEXTURE_FORMATS[2]?.id ?? "dds:dxt5");
  const [mips, setMips] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [report, setReport] = useState<AssetTextureSaveReport | null>(null);
  const [restoring, setRestoring] = useState(false);

  const drawUrlToCanvas = useCallback(async (url: string): Promise<{ w: number; h: number }> => {
    const img = new Image();
    await new Promise<void>((resolve, reject) => {
      img.onload = () => resolve();
      img.onerror = () => reject(new Error("Görsel çözülemedi."));
      img.src = url;
    });
    const canvas = canvasRef.current;
    if (!canvas) throw new Error("Tuval hazır değil.");
    const w = img.naturalWidth || 1;
    const h = img.naturalHeight || 1;
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("Tuval bağlamı açılamadı.");
    ctx.clearRect(0, 0, w, h);
    ctx.drawImage(img, 0, 0);
    setDims({ w, h });
    return { w, h };
  }, []);

  const reloadFromDisk = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const url = await api.imageToPngDataUrl(texturePath, 0);
      // Draw before showing the original so the canvas ref exists.
      await new Promise<void>((resolve) => window.requestAnimationFrame(() => resolve()));
      await drawUrlToCanvas(url);
      setOriginalUrl(url);
      let sha = "";
      try {
        sha = (await api.assetFileFingerprint(texturePath)).sha256;
      } catch {
        sha = "";
      }
      setExpectedSha(sha);
      setDirty(false);
      setRevision((n) => n + 1);
      loadedRef.current = true;
    } catch (e) {
      setLoadError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, [drawUrlToCanvas, texturePath]);

  useEffect(() => {
    loadedRef.current = false;
    void reloadFromDisk();
  }, [reloadFromDisk]);

  const markDirty = useCallback(() => {
    setDirty(true);
    setReport(null);
    setRevision((n) => n + 1);
  }, []);

  const canvasPoint = (ev: React.PointerEvent<HTMLCanvasElement>): { x: number; y: number } | null => {
    const canvas = canvasRef.current;
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    return {
      x: Math.max(0, Math.min(canvas.width - 1, Math.round(((ev.clientX - rect.left) / rect.width) * canvas.width))),
      y: Math.max(0, Math.min(canvas.height - 1, Math.round(((ev.clientY - rect.top) / rect.height) * canvas.height))),
    };
  };

  const paintLine = (from: { x: number; y: number }, to: { x: number; y: number }) => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    const scale = Math.max(1, canvas.width / 512);
    const width = Math.max(1, Math.round(brushSize * scale));
    ctx.save();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.lineWidth = width;
    if (tool === "eraser") {
      ctx.globalCompositeOperation = "destination-out";
      ctx.strokeStyle = "rgba(0,0,0,1)";
    } else {
      ctx.globalCompositeOperation = "source-over";
      ctx.strokeStyle = color;
    }
    ctx.beginPath();
    ctx.moveTo(from.x + 0.5, from.y + 0.5);
    ctx.lineTo(to.x + 0.5, to.y + 0.5);
    ctx.stroke();
    ctx.restore();
  };

  const onPointerDown = (ev: React.PointerEvent<HTMLCanvasElement>) => {
    if (loading) return;
    const pt = canvasPoint(ev);
    if (!pt) return;
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    if (tool === "fill") {
      ctx.save();
      ctx.globalCompositeOperation = "source-over";
      ctx.fillStyle = color;
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.restore();
      markDirty();
      return;
    }
    ev.currentTarget.setPointerCapture(ev.pointerId);
    drawingRef.current = true;
    lastPosRef.current = pt;
    paintLine(pt, pt);
    markDirty();
  };

  const onPointerMove = (ev: React.PointerEvent<HTMLCanvasElement>) => {
    if (!drawingRef.current) return;
    const pt = canvasPoint(ev);
    const last = lastPosRef.current;
    if (!pt || !last) return;
    paintLine(last, pt);
    lastPosRef.current = pt;
    markDirty();
  };

  const endStroke = () => {
    drawingRef.current = false;
    lastPosRef.current = null;
  };

  const transformCanvas = (kind: "rotate" | "flipH" | "flipV") => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    const tmp = document.createElement("canvas");
    tmp.width = canvas.width;
    tmp.height = canvas.height;
    const tctx = tmp.getContext("2d");
    if (!tctx) return;
    tctx.drawImage(canvas, 0, 0);
    const w = canvas.width;
    const h = canvas.height;
    if (kind === "rotate") {
      canvas.width = h;
      canvas.height = w;
      const rctx = canvas.getContext("2d");
      if (!rctx) return;
      rctx.save();
      rctx.translate(canvas.width / 2, canvas.height / 2);
      rctx.rotate(Math.PI / 2);
      rctx.drawImage(tmp, -w / 2, -h / 2);
      rctx.restore();
      setDims({ w: h, h: w });
    } else {
      ctx.save();
      ctx.clearRect(0, 0, w, h);
      if (kind === "flipH") {
        ctx.translate(w, 0);
        ctx.scale(-1, 1);
      } else {
        ctx.translate(0, h);
        ctx.scale(1, -1);
      }
      ctx.drawImage(tmp, 0, 0);
      ctx.restore();
    }
    markDirty();
  };

  const applyPixels = (fn: (d: Uint8ClampedArray) => void) => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d", { willReadFrequently: true });
    if (!canvas || !ctx) return;
    const img = ctx.getImageData(0, 0, canvas.width, canvas.height);
    fn(img.data);
    ctx.putImageData(img, 0, 0);
    markDirty();
  };

  const brightness = (delta: number) =>
    applyPixels((d) => {
      for (let i = 0; i < d.length; i += 4) {
        d[i] = Math.max(0, Math.min(255, (d[i] ?? 0) + delta));
        d[i + 1] = Math.max(0, Math.min(255, (d[i + 1] ?? 0) + delta));
        d[i + 2] = Math.max(0, Math.min(255, (d[i + 2] ?? 0) + delta));
      }
    });

  const contrast = (factor: number) =>
    applyPixels((d) => {
      for (let i = 0; i < d.length; i += 4) {
        for (let c = 0; c < 3; c++) {
          d[i + c] = Math.max(0, Math.min(255, Math.round(((d[i + c] ?? 128) - 128) * factor + 128)));
        }
      }
    });

  const grayscale = () =>
    applyPixels((d) => {
      for (let i = 0; i < d.length; i += 4) {
        const g = Math.round(0.299 * (d[i] ?? 0) + 0.587 * (d[i + 1] ?? 0) + 0.114 * (d[i + 2] ?? 0));
        d[i] = g;
        d[i + 1] = g;
        d[i + 2] = g;
      }
    });

  const closeWithGuard = async () => {
    if (dirty) {
      const ok = await dialogs.confirm("Kaydedilmemiş doku düzenlemesi var. Kaydetmeden kapatılsın mı?", "Doku düzenlemesi");
      if (!ok) return;
    }
    onClose();
  };

  const save = async () => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    setSaving(true);
    setError(null);
    try {
      const dataUrl = canvas.toDataURL("image/png");
      const fmt = textureFormatWithMips(format, mips);
      const rep = await saveTexture(texturePath, dataUrl, fmt, expectedSha || null);
      if (!rep) {
        setError("Kayıt başarısız; dosya ve yedek durumu konsolda. Dosya dışarıda değiştiyse yeniden yükleyin.");
        return;
      }
      setExpectedSha(rep.sha256);
      setDirty(false);
      setReport(rep);
      void refreshBackups();
      onSaved(rep);
      onNotice(
        `Doku kaydedildi: ${rep.relPath} (${rep.width}×${rep.height}, ${rep.mipCount} mip, ${rep.bytesWritten} bayt${rep.backupId ? `, yedek ${rep.backupId}` : ""})`,
      );
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  const restoreLatest = async () => {
    setRestoring(true);
    setError(null);
    try {
      let list = await api.assetBackupsList(workspace, "varlik");
      const relNorm = textureRel.replace(/\\/g, "/").toLowerCase();
      const candidates = list.filter((b) => b.originalRel.replace(/\\/g, "/").toLowerCase() === relNorm && b.kind !== "brf");
      if (candidates.length === 0) {
        setError("Bu doku için kayıtlı yedek yok.");
        return;
      }
      const target = candidates[0]!;
      const ok = await dialogs.confirm(
        `${target.createdAt} tarihli yedek geri yüklenecek (${target.reason}, ${target.bytes} bayt).\nMevcut hâl önce "pre_restore" olarak yedeklenir.\n\nDevam edilsin mi?`,
        "Önceki hâli geri yükle",
      );
      if (!ok) return;
      const done = await restoreBackup(target.id);
      if (!done) {
        setError("Yedek geri yüklenemedi; ayrıntı konsolda.");
        return;
      }
      pushConsole(`Doku düzenleme: önceki hâl geri yüklendi ${textureRel} (yedek ${target.id})`);
      await reloadFromDisk();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setRestoring(false);
    }
  };

  // Keep a derived flag so React lint sees revision as a real dependency.
  void revision;
  // External saves (undo/redo/restore elsewhere) bump refreshTick; reload cleanly.
  const lastTickRef = useRef(refreshTick);
  useEffect(() => {
    if (lastTickRef.current === refreshTick) return;
    lastTickRef.current = refreshTick;
    if (!dirty && !saving) void reloadFromDisk();
  }, [refreshTick, dirty, saving, reloadFromDisk]);

  return (
    <div style={{ position: "absolute", inset: 0, zIndex: 30, display: "flex", flexDirection: "column", background: "var(--bg)", minHeight: 0, minWidth: 0 }}>
      {/* Context strip */}
      <div style={{ flexShrink: 0, display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", padding: "4px 9px", borderBottom: "1px solid var(--border)", background: "var(--surface-subtle)", fontSize: "var(--fs-sm)" }}>
        <ImageIcon size={13} style={{ color: "var(--syn-string)" }} />
        <span style={{ fontWeight: 600, color: "var(--text-strong)" }}>Doku &gt; Düzenle</span>
        <span className="mono" title={texturePath} style={{ color: "var(--text)" }}>{textureName}</span>
        <span style={{ color: "var(--muted)" }}>{contextLine}</span>
        <span className="uw-badge mono" title={texturePath}>{textureRel}</span>
        {dims && <span className="mono" style={{ color: "var(--muted)" }}>{dims.w}×{dims.h}</span>}
        {dirty && <span className="uw-badge uw-badge-warning">kaydedilmemiş</span>}
        <span style={{ flex: 1 }} />
        <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }} title={expectedSha}>parmak izi {shortSha(expectedSha)}</span>
        <Btn onClick={() => void closeWithGuard()} title="Düzenlemeyi kapat">Kapat</Btn>
        <Btn onClick={() => { void closeWithGuard().then(() => onReturn3D()); }} title="Doku düzenlemeden çıkıp 3B sekmesine dön">
          <ArrowLeft size={11} /> 3B'ye dön
        </Btn>
      </div>

      <div style={{ flex: 1, minHeight: 0, display: "flex", minWidth: 0 }}>
        {/* Canvas area (with original comparison) */}
        <div style={{ flex: 1, minWidth: 0, overflow: "auto", padding: 10, display: "flex", flexDirection: "column", gap: 8 }}>
          {loading && <div style={{ fontSize: "var(--fs-md)", color: "var(--muted)", padding: 18 }}>Doku yükleniyor…</div>}
          {loadError && (
            <div role="alert" style={{ fontSize: "var(--fs-md)", color: "var(--error)", padding: 10, border: "1px solid var(--error)", borderRadius: 2, background: "var(--error-soft)" }}>
              Doku açılamadı: {loadError}
            </div>
          )}
          <div style={{ display: "flex", gap: 10, alignItems: "flex-start", flexWrap: compare ? "nowrap" : "wrap", minWidth: 0 }}>
            <div style={{ flex: "1 1 320px", minWidth: 240, display: "flex", flexDirection: "column", gap: 4 }}>
              <span style={{ fontSize: "var(--fs-xs)", fontWeight: 700, letterSpacing: 0.4, textTransform: "uppercase", color: "var(--muted)" }}>Düzenleme tuvali</span>
              <div style={canvasCheck}>
                <canvas
                  ref={canvasRef}
                  aria-label="Doku düzenleme tuvali"
                  onPointerDown={onPointerDown}
                  onPointerMove={onPointerMove}
                  onPointerUp={endStroke}
                  onPointerCancel={endStroke}
                  onPointerLeave={endStroke}
                  style={{
                    display: "block",
                    maxWidth: "100%",
                    height: "auto",
                    imageRendering: "pixelated",
                    cursor: tool === "fill" ? "cell" : "crosshair",
                    touchAction: "none",
                    background: "transparent",
                  }}
                />
              </div>
              <div style={{ display: "flex", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
                <Pill active={tool === "brush"} onClick={() => setTool("brush")} title="Fırça: renk ve boyutla boya"><Brush size={11} /> Fırça</Pill>
                <Pill active={tool === "eraser"} onClick={() => setTool("eraser")} title="Silgi: pikseli saydamlaştır"><Eraser size={11} /> Silgi</Pill>
                <Pill active={tool === "fill"} onClick={() => setTool("fill")} title="Tüm tuvali renkle doldur"><PaintBucket size={11} /> Doldur</Pill>
                <input type="color" aria-label="Fırça rengi" value={color} onChange={(e) => setColor(e.target.value)} style={{ width: 28, height: 24, padding: 0, border: "1px solid var(--border)", background: "transparent" }} />
                <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  Boyut
                  <input type="range" min={1} max={48} value={brushSize} onChange={(e) => setBrushSize(Number(e.target.value))} style={{ width: 72 }} />
                  <span className="mono">{brushSize}</span>
                </label>
              </div>
              <div style={{ display: "flex", gap: 4, flexWrap: "wrap", alignItems: "center" }}>
                <Btn onClick={() => transformCanvas("rotate")} title="Tuvali 90° saat yönünde döndür"><RotateCw size={11} /> 90°</Btn>
                <Btn onClick={() => transformCanvas("flipH")} title="Yatay çevir"><FlipHorizontal2 size={11} /> Yatay</Btn>
                <Btn onClick={() => transformCanvas("flipV")} title="Dikey çevir"><FlipVertical2 size={11} /> Dikey</Btn>
                <span style={{ width: 6 }} />
                <Btn onClick={() => brightness(20)} title="Parlaklık +20">+ Parlaklık</Btn>
                <Btn onClick={() => brightness(-20)} title="Parlaklık -20">− Parlaklık</Btn>
                <Btn onClick={() => contrast(1.2)} title="Kontrast ×1.2">+ Kontrast</Btn>
                <Btn onClick={() => contrast(1 / 1.2)} title="Kontrast ÷1.2">− Kontrast</Btn>
                <Btn onClick={grayscale} title="Gri tonlama">Gri</Btn>
                <Btn onClick={() => void reloadFromDisk()} title="Diskteki hâli yeniden yükle (kaydedilmemiş düzenlemeyi atar)"><Undo2 size={11} /> Diskten yenile</Btn>
              </div>
            </div>
            {(compare || originalUrl) && (
              <div style={{ flex: compare ? "0 0 320px" : "1 1 240px", minWidth: compare ? 220 : 200, display: "flex", flexDirection: "column", gap: 4 }}>
                <span style={{ fontSize: "var(--fs-xs)", fontWeight: 700, letterSpacing: 0.4, textTransform: "uppercase", color: "var(--muted)" }}>
                  {compare ? "Orijinal (disk)" : "Orijinal önizleme"}
                </span>
                <div style={{ ...canvasCheck, opacity: compare ? 1 : 0.85 }}>
                  {originalUrl ? (
                    <img src={originalUrl} alt="Orijinal doku" style={{ display: "block", maxWidth: "100%", height: "auto", imageRendering: "pixelated" }} />
                  ) : (
                    <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", padding: 12 }}>Orijinal yükleniyor…</span>
                  )}
                </div>
                {compare && (
                  <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", lineHeight: 1.45 }}>
                    Soldaki orijinal, sağdaki düzenleme tuvali. Karşılaştırma yalnız görseldir; kaydetmeden dosya değişmez.
                  </div>
                )}
              </div>
            )}
          </div>
        </div>

        {/* Save panel */}
        <div style={{ width: 292, flexShrink: 0, borderLeft: "1px solid var(--border)", overflow: "auto", padding: "9px 10px 14px", background: "var(--surface-subtle)", display: "flex", flexDirection: "column", gap: 8 }}>
          <div style={{ fontSize: "var(--fs-xs)", fontWeight: 700, letterSpacing: 0.5, textTransform: "uppercase", color: "var(--muted)" }}>Kaydetme</div>
          <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
            Biçim
            <select value={format} onChange={(e) => setFormat(e.target.value as typeof format)} style={{ ...inputStyle, width: "100%" }}>
              {TEXTURE_FORMATS.map((f) => (
                <option key={f.id} value={f.id}>{f.label}</option>
              ))}
            </select>
          </label>
          <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", lineHeight: 1.5 }}>
            {TEXTURE_FORMATS.find((f) => f.id === format)?.note}
          </div>
          <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
            <input type="checkbox" checked={mips} onChange={(e) => setMips(e.target.checked)} /> Tam mip zinciri (1×1'e kadar)
          </label>
          <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
            <input type="checkbox" checked={compare} onChange={(e) => setCompare(e.target.checked)} /> Orijinalle karşılaştır (yan yana)
          </label>
          <div style={{ display: "flex", flexDirection: "column", gap: 5 }}>
            <Btn primary disabled={saving || busy || loading || !!loadError} onClick={() => void save()} title="Doku kaydet: önce yedek, sonra atomik yazım ve geri okuma doğrulaması">
              <Save size={11} /> {saving ? "Kaydediliyor…" : "Kaydet (yedekli + doğrulamalı)"}
            </Btn>
            <Btn disabled={saving || restoring || busy} onClick={() => void restoreLatest()} title="Bu doku için en son yedeği geri yükle (mevcut hâl önce yedeklenir)">
              <Undo2 size={11} /> {restoring ? "Geri yükleniyor…" : "Önceki hali geri yükle"}
            </Btn>
            <Btn onClick={() => onOpenPhoto(texturePath)} title="Bağımsız Photo tezgâhını bu dosyayla aç (S02/S23 kararı)">
              <ExternalLink size={11} /> Photo'da aç (bağımsız)
            </Btn>
          </div>
          <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.5 }}>
            Kaydetmeden önce hedef dosyanın SHA-256 parmak izi denetlenir (dışarıda değiştiyse kayıt reddedilir), eski hâl{" "}
            <span className="mono">.uw-studio/backups/varlik/</span> altına yedeklenir, yazım atomik + geri okuma doğrulamalıdır; kayıt 3B görünümünü tazeler.
            Geri al/yinele (Ctrl+Z / Ctrl+Y) kaydı ve önceki hâli geri yükler.
          </div>
          {report && (
            <div style={{ padding: "6px 7px", border: "1px solid var(--success)", borderRadius: 2, background: "var(--surface)", fontSize: "var(--fs-xs)", lineHeight: 1.5, color: "var(--text)" }}>
              <div style={{ display: "flex", alignItems: "center", gap: 4, color: "var(--success)", fontWeight: 600 }}><Check size={11} /> Kaydedildi ve doğrulandı</div>
              <div className="mono">{report.width}×{report.height} · {report.mipCount} mip · {report.bytesWritten} bayt</div>
              <div className="mono" style={{ wordBreak: "break-all" }}>biçim {report.format}</div>
              <div className="mono" title={report.backupId ?? ""}>yedek {report.backupId ?? "-"}</div>
              {report.warbandCompatible === false && (
                <div style={{ color: "var(--warning)", display: "flex", gap: 4, marginTop: 2 }}><AlertTriangle size={11} /> Warband DX9 uyumu doğrulanamadı</div>
              )}
            </div>
          )}
          {report && report.warnings.length > 0 && (
            <div style={{ padding: "5px 7px", border: "1px solid var(--widget-border)", borderRadius: 2, background: "var(--warning-soft)", fontSize: "var(--fs-xs)", lineHeight: 1.45 }}>
              {report.warnings.slice(0, 6).map((w, i) => (
                <div key={i}>{w}</div>
              ))}
            </div>
          )}
          {error && (
            <div role="alert" style={{ padding: "5px 7px", border: "1px solid var(--error)", borderRadius: 2, background: "var(--error-soft)", color: "var(--error)", fontSize: "var(--fs-xs)", lineHeight: 1.45, wordBreak: "break-word" }}>
              {error}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
