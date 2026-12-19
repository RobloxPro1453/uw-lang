// "Doku" tab of the Asset Atelier:
//   left  - virtualized/paged texture gallery with lazy thumbnails + module audit strip
//   right - per-texture inspector: channel view (RGB / Alpha / both), mip
//           selector, 1:1 zoom, pixel probe, DDS header facts, warnings,
//           usage and the material-slot context (incl. missing texture paths).
// Writes: contextual "Doku > Düzenle" canvas (TextureEditor), DDS → PNG
// export (save dialog) and Görsel → DDS (RasterToDdsDialog) through the
// backup + atomic asset pipeline; the independent Photo bench opens via the
// existing app navigation only (S02/S23 decision).

import { useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, Download, ExternalLink, Image as ImageIcon, Layers, Pencil, Search } from "lucide-react";
import { api, dialogs } from "../../api";
import { useStudio } from "../../store";
import { formatBytes, invalidatePreviewCache, loadImagePreview } from "./imagePreview";
import { useAssetEdit } from "./AssetEditContext";
import { RasterToDdsDialog } from "./AssetDialogs";
import TextureEditor from "./TextureEditor";
import {
  Btn,
  LoadMore,
  Pill,
  StatusBadge,
  inputStyle,
  usePager,
} from "./uiBits";
import {
  KIND_LABELS,
  type AssetFilter,
  type AssetGraph,
  type AssetNode,
  type DdsInfo,
  type JumpTarget,
  type UsageStatus,
} from "./types";

const GALLERY_PAGE = 24;

const DDS_WARNINGS: Record<string, string> = {
  dx10_header: "DX10 uzantılı başlık: Warband klasik DX9 başlığı bekler.",
  non_power_of_two: "Boyut 2'nin kuvveti değil (NPOT).",
  single_mip_level: "Mip zinciri yok (tek seviye); uzakta titreme olabilir.",
  partial_mip_chain: "Mip zinciri tam değil.",
  trailing_data: "Son mip seviyesinden sonra fazla bayt var (yok sayılır).",
  mip_count_mismatch: "Başlıktaki mip sayısı veriyle uyuşmuyor.",
  not_2d_texture: "Küp haritası, dizi ya da hacim dokusu; burada önizlenemez.",
  non_classic_format: "Biçim klasik Warband DX9 kümesinin dışında.",
  unsupported_format: "Bu DDS başlığı/biçimi çözülemiyor.",
};

type ChannelMode = "rgb" | "alpha" | "both";

interface ProbeSample {
  x: number;
  y: number;
  r: number;
  g: number;
  b: number;
  a: number;
}

function absPathOf(node: AssetNode): string | null {
  return node.path ?? null;
}

function Thumb({
  node,
  selected,
  onPick,
}: {
  node: AssetNode;
  selected: boolean;
  onPick: (n: AssetNode) => void;
}) {
  const [url, setUrl] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const path = absPathOf(node);
  useEffect(() => {
    if (!path) return;
    let cancelled = false;
    setUrl(null);
    setFailed(false);
    loadImagePreview(path, 0)
      .then((u) => {
        if (!cancelled) setUrl(u);
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, [path]);
  const info = node.extra.ddsInfo;
  const sub = info ? `${info.width}×${info.height} · ${info.format}` : `${(node.extra.ext ?? "").toUpperCase()} · önizleme`;
  const dotColor =
    node.status === "broken"
      ? "var(--error)"
      : node.status === "duplicate"
        ? "var(--syn-control)"
        : node.status === "used"
          ? "var(--success)"
          : "var(--faint)";
  return (
    <button
      type="button"
      title={`${node.scope}${node.extra.ddsError ? ` — ${node.extra.ddsError}` : ""}`}
      onClick={() => onPick(node)}
      style={{
        display: "flex",
        flexDirection: "column",
        gap: 3,
        padding: 4,
        textAlign: "left",
        border: selected ? "1px solid var(--accent)" : "1px solid var(--border)",
        borderRadius: 2,
        background: selected ? "var(--list-selected)" : "var(--surface)",
        cursor: "pointer",
        minWidth: 0,
      }}
    >
      <div
        style={{
          height: 76,
          display: "grid",
          placeItems: "center",
          overflow: "hidden",
          borderRadius: 2,
          background: "repeating-conic-gradient(var(--surface) 0% 25%, var(--bg) 0% 50%) 50% / 12px 12px",
        }}
      >
        {failed ? (
          <span style={{ fontSize: "var(--fs-xs)", color: "var(--error)", padding: 4, textAlign: "center" }}>Önizleme yok</span>
        ) : url ? (
          <img src={url} alt={`${node.name} küçük resmi`} loading="lazy" style={{ maxWidth: "100%", maxHeight: 74, objectFit: "contain", imageRendering: "pixelated" }} />
        ) : (
          <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>…</span>
        )}
      </div>
      <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
        <span
          style={{ width: 6, height: 6, borderRadius: "50%", background: dotColor, flexShrink: 0 }}
          title={node.status}
        />
        <span className="mono" style={{ flex: 1, minWidth: 0, fontSize: "var(--fs-xs)", color: "var(--text)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
          {node.name}
        </span>
      </div>
      <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
        {sub}
      </span>
    </button>
  );
}

function ProbeCanvas({
  url,
  channel,
  oneToOne,
  onProbe,
}: {
  url: string;
  channel: ChannelMode;
  oneToOne: boolean;
  onProbe: (p: ProbeSample | null) => void;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const rawRef = useRef<ImageData | null>(null);
  const [dims, setDims] = useState<{ w: number; h: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const onProbeRef = useRef(onProbe);
  onProbeRef.current = onProbe;

  useEffect(() => {
    let cancelled = false;
    setError(null);
    setDims(null);
    rawRef.current = null;
    onProbeRef.current(null);
    const img = new Image();
    img.onload = () => {
      if (cancelled) return;
      const w = img.naturalWidth;
      const h = img.naturalHeight;
      const off = document.createElement("canvas");
      off.width = w;
      off.height = h;
      const octx = off.getContext("2d", { willReadFrequently: true });
      if (!octx) {
        setError("Tuval bağlamı açılamadı.");
        return;
      }
      octx.drawImage(img, 0, 0);
      let raw: ImageData;
      try {
        raw = octx.getImageData(0, 0, w, h);
      } catch {
        setError("Piksel verisi okunamadı.");
        return;
      }
      rawRef.current = raw;
      const out = new Uint8ClampedArray(raw.data);
      if (channel === "rgb") {
        for (let i = 0; i < out.length; i += 4) out[i + 3] = 255;
      } else if (channel === "alpha") {
        for (let i = 0; i < out.length; i += 4) {
          const a = out[i + 3];
          out[i] = a;
          out[i + 1] = a;
          out[i + 2] = a;
          out[i + 3] = 255;
        }
      } else {
        for (let y = 0; y < h; y++) {
          for (let x = 0; x < w; x++) {
            const i = (y * w + x) * 4;
            const a = out[i + 3];
            const bg = ((x >> 4) + (y >> 4)) % 2 === 0 ? 64 : 116;
            out[i] = Math.round((out[i] * a + bg * (255 - a)) / 255);
            out[i + 1] = Math.round((out[i + 1] * a + bg * (255 - a)) / 255);
            out[i + 2] = Math.round((out[i + 2] * a + bg * (255 - a)) / 255);
            out[i + 3] = 255;
          }
        }
      }
      const canvas = canvasRef.current;
      if (!canvas) return;
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext("2d");
      if (!ctx) {
        setError("Tuval bağlamı açılamadı.");
        return;
      }
      ctx.putImageData(new ImageData(out, w, h), 0, 0);
      setDims({ w, h });
    };
    img.onerror = () => {
      if (!cancelled) setError("Görsel çözülemedi.");
    };
    img.src = url;
    return () => {
      cancelled = true;
    };
  }, [url, channel]);

  if (error) {
    return (
      <div style={{ padding: 18, fontSize: "var(--fs-sm)", color: "var(--error)", textAlign: "center" }} role="alert">
        {error}
      </div>
    );
  }

  return (
    <div
      style={{
        maxHeight: 300,
        overflow: oneToOne ? "auto" : "hidden",
        border: "1px solid var(--border)",
        borderRadius: 2,
        background: "repeating-conic-gradient(var(--surface) 0% 25%, var(--bg) 0% 50%) 50% / 14px 14px",
        display: oneToOne ? "block" : "grid",
        placeItems: "center",
        minHeight: 120,
      }}
    >
      <canvas
        ref={canvasRef}
        aria-label="Doku önizlemesi (piksel probu için üzerinde gezinin)"
        onMouseMove={(ev) => {
          const raw = rawRef.current;
          const canvas = canvasRef.current;
          if (!raw || !canvas) return;
          const rect = canvas.getBoundingClientRect();
          if (rect.width <= 0 || rect.height <= 0) return;
          const x = Math.max(0, Math.min(raw.width - 1, Math.floor(((ev.clientX - rect.left) / rect.width) * raw.width)));
          const y = Math.max(0, Math.min(raw.height - 1, Math.floor(((ev.clientY - rect.top) / rect.height) * raw.height)));
          const i = (y * raw.width + x) * 4;
          onProbeRef.current({ x, y, r: raw.data[i], g: raw.data[i + 1], b: raw.data[i + 2], a: raw.data[i + 3] });
        }}
        onMouseLeave={() => onProbeRef.current(null)}
        style={{
          display: "block",
          width: oneToOne && dims ? dims.w : undefined,
          maxWidth: oneToOne ? "none" : "100%",
          maxHeight: oneToOne ? "none" : 298,
          height: oneToOne ? undefined : "auto",
          objectFit: "contain",
          imageRendering: "pixelated",
          cursor: "crosshair",
          opacity: dims ? 1 : 0.01,
        }}
      />
    </div>
  );
}

interface SlotContext {
  materialNode: AssetNode;
  slot: import("./types").SlotResolution;
  textureNode: AssetNode | null;
}

export default function TabTexture({
  graph,
  selectedNode,
  onSelectNode,
  onOpenPhoto,
  onOpenExternal,
  focus,
  cycleChannelSignal,
  refreshSignal = 0,
  onRescan,
  onNotice,
  onReturn3D,
}: {
  graph: AssetGraph;
  selectedNode: AssetNode | null;
  onSelectNode: (id: string) => void;
  onOpenPhoto: (path: string) => void;
  onOpenExternal: (path: string) => void;
  focus: JumpTarget | null;
  cycleChannelSignal: number;
  refreshSignal?: number;
  onRescan?: () => void;
  onNotice?: (msg: string) => void;
  onReturn3D?: () => void;
}) {
  const edit = useAssetEdit();
  const { pushConsole } = useStudio();
  const notice = onNotice ?? (() => {});
  const [editorOpen, setEditorOpen] = useState(false);
  const [rasterDialog, setRasterDialog] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [exportMessage, setExportMessage] = useState<string | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);
  const textureNodes = useMemo(
    () =>
      graph.nodes
        .filter((n) => n.kind === "textureFile")
        .slice()
        .sort((a, b) => a.scope.localeCompare(b.scope)),
    [graph],
  );

  // Material/texture-section context derived from the selected node (+ jump focus).
  const slotContext = useMemo<SlotContext | null>(() => {
    if (!selectedNode) return null;
    if (selectedNode.kind === "material") {
      const slots = selectedNode.extra.slots ?? [];
      const focused =
        focus && focus.material === selectedNode.name && focus.slot
          ? slots.find((s) => s.slot === focus.slot)
          : undefined;
      const slot = focused ?? slots.find((s) => s.filled && !s.resolvedRel) ?? slots.find((s) => s.filled) ?? null;
      if (!slot) return null;
      const textureNode = slot.resolvedRel
        ? graph.nodes.find((n) => n.kind === "textureFile" && n.scope === slot.resolvedRel) ?? null
        : null;
      return { materialNode: selectedNode, slot, textureNode };
    }
    if (selectedNode.kind === "textureRef") {
      const edge = (graph.uses.get(selectedNode.id) ?? []).find((e) => e.kind === "texture_ref_file" && e.resolved);
      const textureNode = edge ? graph.nodeById.get(edge.to) ?? null : null;
      return {
        materialNode: selectedNode,
        slot: {
          slot: "diffuseA",
          rawValue: selectedNode.name,
          filled: true,
          resolvedRel: textureNode?.scope ?? null,
          resolvedPath: textureNode?.path ?? null,
          tried: [],
        },
        textureNode,
      };
    }
    return null;
  }, [selectedNode, focus, graph]);

  const derivedSelectedNode = useMemo<AssetNode | null>(() => {
    if (selectedNode?.kind === "textureFile") return selectedNode;
    if (slotContext?.textureNode) return slotContext.textureNode;
    return null;
  }, [selectedNode, slotContext]);

  const [internalRel, setInternalRel] = useState<string | null>(null);
  const selectedTexture =
    derivedSelectedNode ??
    (internalRel ? graph.nodes.find((n) => n.kind === "textureFile" && n.scope === internalRel) ?? null : null) ??
    textureNodes[0] ??
    null;

  // --- Gallery filters + pager ---------------------------------------------
  const [gallerySearch, setGallerySearch] = useState("");
  const [statusFilter, setStatusFilter] = useState<AssetFilter>("all");
  const [extFilter, setExtFilter] = useState("all");
  const extChoices = useMemo(() => {
    const s = new Set<string>();
    for (const n of textureNodes) s.add((n.extra.ext ?? "").toLowerCase());
    return [...s].sort();
  }, [textureNodes]);
  const filtered = useMemo(() => {
    const q = gallerySearch.trim().toLocaleLowerCase("tr");
    return textureNodes.filter((n) => {
      if (statusFilter !== "all" && n.status !== statusFilter) return false;
      if (extFilter !== "all" && (n.extra.ext ?? "").toLowerCase() !== extFilter) return false;
      if (!q) return true;
      return `${n.scope} ${n.name} ${n.detail}`.toLocaleLowerCase("tr").includes(q);
    });
  }, [textureNodes, gallerySearch, statusFilter, extFilter]);
  const pager = usePager(filtered, GALLERY_PAGE, `${gallerySearch}|${statusFilter}|${extFilter}`);

  const pickTexture = (n: AssetNode): void => {
    setInternalRel(n.scope);
    onSelectNode(n.id);
  };

  // --- Selected texture preview state --------------------------------------
  const path = selectedTexture ? absPathOf(selectedTexture) : null;
  const info: DdsInfo | null = selectedTexture?.extra.ddsInfo ?? null;
  const canPreview = !info || info.canPreview;
  const [channel, setChannel] = useState<ChannelMode>("rgb");
  const [mip, setMip] = useState(0);
  const [oneToOne, setOneToOne] = useState(false);
  const [probe, setProbe] = useState<ProbeSample | null>(null);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [previewError, setPreviewError] = useState<string | null>(null);

  const lastCycleSignalRef = useRef(cycleChannelSignal);
  useEffect(() => {
    if (cycleChannelSignal === lastCycleSignalRef.current) return;
    lastCycleSignalRef.current = cycleChannelSignal;
    setChannel((c) => (c === "rgb" ? "alpha" : c === "alpha" ? "both" : "rgb"));
  }, [cycleChannelSignal]);

  const selectedKey = selectedTexture?.id ?? "";
  useEffect(() => {
    setMip(0);
    setOneToOne(false);
    setProbe(null);
  }, [selectedKey]);

  const mipLevels = useMemo(() => {
    if (!info) return [{ level: 0, width: 0, height: 0, bytes: 0 }];
    if (info.levels && info.levels.length > 0) return info.levels.filter((l) => l.level < Math.max(1, info.mipCount));
    const count = Math.max(1, Math.min(info.mipCount, 32));
    return Array.from({ length: count }, (_, i) => ({
      level: i,
      width: Math.max(1, info.width >> i),
      height: Math.max(1, info.height >> i),
      bytes: 0,
    }));
  }, [info]);

  useEffect(() => {
    if (mipLevels.every((l) => l.level !== mip)) setMip(0);
  }, [mipLevels, mip]);

  useEffect(() => {
    if (!path || !canPreview) {
      setPreviewUrl(null);
      setPreviewError(null);
      setPreviewLoading(false);
      return;
    }
    let cancelled = false;
    setPreviewUrl(null);
    setPreviewError(null);
    setPreviewLoading(true);
    loadImagePreview(path, mip)
      .then((u) => {
        if (!cancelled) setPreviewUrl(u);
      })
      .catch((e: unknown) => {
        if (!cancelled) setPreviewError(String(e));
      })
      .finally(() => {
        if (!cancelled) setPreviewLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [path, mip, canPreview, refreshSignal]);

  const exportPng = async () => {
    if (!path) return;
    setExporting(true);
    setExportError(null);
    setExportMessage(null);
    try {
      const pngDataUrl = await api.imageToPngDataUrl(path, mip);
      const base = selectedTexture?.name.replace(/\.dds$/i, "") ?? "doku";
      const chosen = await dialogs.saveFile("PNG olarak kaydet", `${base}${mip > 0 ? `_mip${mip}` : ""}.png`);
      if (!chosen) return;
      const dest = /\.png$/i.test(chosen) ? chosen : `${chosen}.png`;
      await api.writeImageFile(dest, pngDataUrl, "png");
      setExportMessage(`PNG kaydedildi (mip ${mip}): ${dest}`);
      pushConsole(`DDS → PNG kaydedildi (mip ${mip}): ${dest}`);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setExportError(msg);
      pushConsole(`DDS → PNG başarısız: ${msg}`);
    } finally {
      setExporting(false);
    }
  };

  // --- Module-wide audit counters ------------------------------------------
  const audit = useMemo(() => {
    let missing = 0;
    let incompatible = 0;
    let unusedDds = 0;
    let duplicateFiles = 0;
    for (const d of graph.diagnostics) {
      if (d.code === "brf.missing_texture_file") missing += 1;
      else if (d.code === "dds.compat") incompatible += 1;
      else if (d.code === "graph.unused_dds") unusedDds += 1;
      else if (d.code === "graph.duplicate_texture_file") duplicateFiles += 1;
    }
    return { missing, incompatible, unusedDds, duplicateFiles };
  }, [graph]);

  const referencedBy = selectedTexture?.extra.referencedBy ?? [];

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, minWidth: 0, position: "relative" }}>
      {editorOpen && selectedTexture?.path && (
        <TextureEditor
          workspace={graph.workspace}
          textureName={selectedTexture.name}
          texturePath={selectedTexture.path}
          textureRel={selectedTexture.scope}
          contextLine={
            slotContext
              ? `· ${slotContext.materialNode.kind === "material" ? `malzeme ${slotContext.materialNode.name}` : `${KIND_LABELS[slotContext.materialNode.kind]} ${slotContext.materialNode.name}`} · yuva ${slotContext.materialNode.kind === "textureRef" ? "doku bölümü" : slotContext.slot.slot}`
              : "· bağımsız doku (malzeme bağlamı yok)"
          }
          onClose={() => setEditorOpen(false)}
          onReturn3D={() => {
            setEditorOpen(false);
            onReturn3D?.();
          }}
          onOpenPhoto={(p) => onOpenPhoto(p)}
          onSaved={(rep) => {
            invalidatePreviewCache(selectedTexture.path ?? undefined);
            edit.bumpRefresh();
            pushConsole(
              `Doku düzenleme kaydedildi: ${rep.relPath} (${rep.format}, ${rep.width}×${rep.height}, ${rep.mipCount} mip, yedek ${rep.backupId ?? "-"})`,
            );
            onRescan?.();
          }}
          onNotice={notice}
          pushConsole={pushConsole}
        />
      )}
      {rasterDialog && (
        <RasterToDdsDialog
          workspace={graph.workspace}
          defaultDir={selectedTexture?.scope.includes("/") ? selectedTexture.scope.replace(/\/[^/]+$/, "") : "Textures"}
          onSave={async (targetPath, pngDataUrl, format) => {
            const rep = await edit.saveTexture(targetPath, pngDataUrl, format, null);
            if (!rep) return false;
            invalidatePreviewCache();
            edit.bumpRefresh();
            onRescan?.();
            pushConsole(`Görsel → DDS kaydedildi: ${rep.relPath} (${rep.format}, ${rep.width}×${rep.height}, yedek ${rep.backupId ?? "-"})`);
            return true;
          }}
          onClose={() => setRasterDialog(false)}
        />
      )}
      {/* Audit strip */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          flexWrap: "wrap",
          padding: "4px 10px",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface-subtle)",
          fontSize: "var(--fs-sm)",
          color: "var(--muted)",
        }}
      >
        <span style={{ fontWeight: 600, color: "var(--text-strong)" }}>Doku denetimi</span>
        <span title="convert_image_to_png_data_url info=true ile taranan DDS başlıkları">
          DDS {graph.stats.ddsInspected}/{graph.stats.ddsFiles} tarandı{graph.stats.ddsFailed > 0 ? ` · ${graph.stats.ddsFailed} bozuk` : ""}
        </span>
        <span style={{ color: audit.missing > 0 ? "var(--error)" : "var(--faint)" }}>Eksik doku: {audit.missing}</span>
        <span style={{ color: audit.unusedDds > 0 ? "var(--warning)" : "var(--faint)" }}>Kullanılmayan DDS: {audit.unusedDds}</span>
        <span style={{ color: audit.duplicateFiles > 0 ? "var(--warning)" : "var(--faint)" }}>Çift dosya: {audit.duplicateFiles}</span>
        <span style={{ color: audit.incompatible > 0 ? "var(--warning)" : "var(--faint)" }}>Başlık notu: {audit.incompatible}</span>
        <span style={{ flex: 1 }} />
        <span style={{ color: "var(--faint)", fontSize: "var(--fs-xs)" }}>Ctrl+T kanal · bağımsız Photo kısayolu açık</span>
      </div>

      <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
        {/* Gallery */}
        <div style={{ flex: "1 1 42%", minWidth: 220, minHeight: 0, display: "flex", flexDirection: "column", borderRight: "1px solid var(--border)" }}>
          <div style={{ flexShrink: 0, padding: "5px 8px", display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap", borderBottom: "1px solid var(--border)" }}>
            <div className="uw-search" style={{ flex: "1 1 140px", minWidth: 120, height: 24 }}>
              <Search size={12} color="var(--muted)" style={{ flexShrink: 0 }} />
              <input value={gallerySearch} onChange={(e) => setGallerySearch(e.target.value)} placeholder="Doku ara…" />
            </div>
            <select aria-label="Doku durum filtresi" value={statusFilter} onChange={(e) => setStatusFilter(e.target.value as AssetFilter)} style={{ ...inputStyle, width: "auto" }} title="Durum filtresi">
              <option value="all">Tümü</option>
              <option value="used">Kullanılıyor</option>
              <option value="unused">Kullanılmıyor</option>
              <option value="duplicate">Çift</option>
              <option value="broken">Bozuk</option>
            </select>
            <select aria-label="Doku biçim filtresi" value={extFilter} onChange={(e) => setExtFilter(e.target.value)} style={{ ...inputStyle, width: "auto" }} title="Uzantı filtresi">
              <option value="all">Biçim: tümü</option>
              {extChoices.map((x) => (
                <option key={x} value={x}>{x.toUpperCase()}</option>
              ))}
            </select>
          </div>
          <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: "6px 8px 8px" }}>
            {filtered.length === 0 ? (
              <div style={{ padding: 16, fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.6 }}>
                {textureNodes.length === 0
                  ? "Çalışma alanında doku ya da görsel dosyası yok (Textures/, CommonRes/, Resource/ vb.)."
                  : "Filtreye uyan doku yok."}
              </div>
            ) : (
              <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(118px, 1fr))", gap: 5 }}>
                {pager.visible.map((n) => (
                  <Thumb key={n.id} node={n} selected={selectedTexture?.id === n.id} onPick={pickTexture} />
                ))}
              </div>
            )}
            <LoadMore remaining={pager.remaining} onMore={pager.loadMore} label="Devamı" />
            <div style={{ marginTop: 6, fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
              {filtered.length} / {textureNodes.length} doku · sayfa {GALLERY_PAGE} öğe
            </div>
          </div>
        </div>

        {/* Detail / inspector */}
        <div style={{ flex: "1 1 58%", minWidth: 260, minHeight: 0, overflow: "auto", padding: "8px 10px 14px", background: "var(--surface-subtle)" }}>
          {/* Material slot context banner (material / textureRef selection) */}
          {slotContext && (
            <div
              style={{
                marginBottom: 8,
                padding: "6px 8px",
                border: "1px solid var(--border)",
                borderRadius: 2,
                background: "var(--surface)",
                fontSize: "var(--fs-sm)",
                lineHeight: 1.55,
              }}
            >
              <div style={{ color: "var(--muted)" }}>
                Bağlam:{" "}
                <span className="mono" style={{ color: "var(--text)" }}>
                  {slotContext.materialNode.kind === "material"
                    ? `malzeme ${slotContext.materialNode.name}`
                    : `${KIND_LABELS[slotContext.materialNode.kind]} ${slotContext.materialNode.name}`}
                </span>
                {" · "}yuva <span className="mono" style={{ color: "var(--text)" }}>{slotContext.materialNode.kind === "textureRef" ? "doku bölümü" : slotContext.slot.slot}</span>
                {" · "}<span className="mono" style={{ color: slotContext.slot.filled && !slotContext.textureNode ? "var(--error)" : "var(--text)" }}>{slotContext.slot.rawValue}</span>
              </div>
              {!slotContext.textureNode && (
                <div style={{ marginTop: 5 }}>
                  <div style={{ display: "flex", alignItems: "center", gap: 5, color: "var(--error)", fontWeight: 600 }}>
                    <AlertTriangle size={13} /> Eksik doku dosyası — aranan yollar ({slotContext.slot.tried.length})
                  </div>
                  <div style={{ maxHeight: 120, overflow: "auto", marginTop: 3, fontFamily: "var(--font-mono, monospace)", fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                    {slotContext.slot.tried.map((t, i) => (
                      <div key={i}>{t}</div>
                    ))}
                  </div>
                  <div style={{ marginTop: 4, color: "var(--muted)" }}>
                    Doku çözümleme sırası bilinen yollardır; oyunun kesin arama sırası doğrulanmadı. Dosyayı ekleyip F5 ile yenileyince yeşile döner.
                  </div>
                </div>
              )}
            </div>
          )}

          {!selectedTexture || (!derivedSelectedNode && slotContext && !slotContext.textureNode) ? (
            <div style={{ padding: "18px 6px", fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.65 }}>
              {slotContext && !slotContext.textureNode
                ? "Bu yuva için önizlenecek doku dosyası yok; soldaki galeriden başka bir doku seçebilirsiniz."
                : "Galeriden bir doku seçin."}
            </div>
          ) : (
            <>
              <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", marginBottom: 4 }}>
                <ImageIcon size={14} style={{ color: "var(--syn-string)", flexShrink: 0 }} />
                <span className="mono" style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)", wordBreak: "break-word" }}>
                  {selectedTexture.name}
                </span>
                <StatusBadge status={selectedTexture.status as UsageStatus} />
                <span style={{ flex: 1 }} />
                <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", wordBreak: "break-all" }}>{selectedTexture.scope}</span>
              </div>

              {/* Channel / mip / zoom controls */}
              <div style={{ display: "flex", alignItems: "center", gap: 4, flexWrap: "wrap", marginBottom: 5 }}>
                <Pill active={channel === "rgb"} onClick={() => setChannel("rgb")} title="Ham RGB renkleri (alfa yok sayılır)">RGB</Pill>
                <Pill active={channel === "alpha"} onClick={() => setChannel("alpha")} title="Alfa kanalı gri tonlama">Alfa</Pill>
                <Pill active={channel === "both"} onClick={() => setChannel("both")} title="RGB + saydamlık (damalı zemin; Ctrl+T döngüsü)">İkisi</Pill>
                <span style={{ width: 6 }} />
                <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  <Layers size={12} />
                  Mip
                  <select
                    aria-label="Mip seviyesi"
                    value={mip}
                    disabled={!info || !info.canPreview}
                    onChange={(e) => setMip(Number(e.target.value))}
                    style={{ ...inputStyle, width: "auto", height: 22 }}
                    title="Seçili mip seviyesi (S24 mip okuması)"
                  >
                    {mipLevels.map((l) => (
                      <option key={l.level} value={l.level}>
                        {l.level}{l.width > 0 ? ` · ${l.width}×${l.height}` : ""}
                      </option>
                    ))}
                  </select>
                </label>
                <Pill active={oneToOne} onClick={() => setOneToOne((v) => !v)} title="1:1 piksel ölçeği / sığdır">1:1</Pill>
                <span style={{ flex: 1 }} />
                <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                  {channel === "rgb" ? "RGB (ham)" : channel === "alpha" ? "Alfa (gri)" : "İkisi (damalı)"}
                </span>
              </div>

              {/* Preview + probe */}
              {selectedTexture.extra.ddsError && (
                <div role="alert" style={{ padding: "6px 8px", borderRadius: 2, border: "1px solid var(--error)", background: "var(--error-soft)", color: "var(--error)", fontSize: "var(--fs-sm)", marginBottom: 6 }}>
                  DDS başlığı okunamadı: {selectedTexture.extra.ddsError}
                </div>
              )}
              {info && !info.canPreview && (
                <div style={{ padding: "14px 10px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", fontSize: "var(--fs-sm)", color: "var(--muted)", textAlign: "center", lineHeight: 1.6 }}>
                  Bu DDS türü burada önizlenemiyor ({info.format}). Başlık bilgileri aşağıda.
                </div>
              )}
              {canPreview && !selectedTexture.extra.ddsError && (
                <div style={{ border: "1px solid var(--border)", borderRadius: 2, overflow: "hidden", background: "var(--bg)", minHeight: 120 }}>
                  {previewLoading && (
                    <div style={{ padding: 18, fontSize: "var(--fs-sm)", color: "var(--muted)", textAlign: "center" }}>Doku yükleniyor…</div>
                  )}
                  {previewError && (
                    <div role="alert" style={{ padding: 14, fontSize: "var(--fs-sm)", color: "var(--error)", textAlign: "center", wordBreak: "break-word" }}>
                      Önizleme açılamadı: {previewError}
                    </div>
                  )}
                  {!previewLoading && !previewError && previewUrl && (
                    <ProbeCanvas url={previewUrl} channel={channel} oneToOne={oneToOne} onProbe={setProbe} />
                  )}
                </div>
              )}

              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 6,
                  flexWrap: "wrap",
                  padding: "4px 6px",
                  margin: "4px 0 6px",
                  border: "1px solid var(--border)",
                  borderRadius: 2,
                  background: "var(--surface)",
                  fontSize: "var(--fs-sm)",
                  color: "var(--muted)",
                }}
              >
                {probe ? (
                  <>
                    <span className="mono" style={{ color: "var(--text)" }}>
                      ({probe.x}, {probe.y})
                    </span>
                    <span
                      style={{
                        width: 12,
                        height: 12,
                        borderRadius: 2,
                        border: "1px solid var(--border-strong)",
                        background: `rgba(${probe.r}, ${probe.g}, ${probe.b}, ${(probe.a / 255).toFixed(3)})`,
                        flexShrink: 0,
                      }}
                    />
                    <span className="mono" style={{ color: "var(--text)" }}>
                      RGBA({probe.r}, {probe.g}, {probe.b}, {probe.a})
                    </span>
                    <span className="mono">
                      #{probe.r.toString(16).padStart(2, "0")}{probe.g.toString(16).padStart(2, "0")}{probe.b.toString(16).padStart(2, "0")}
                    </span>
                  </>
                ) : (
                  <span>Piksel probu: imleci önizlemenin üzerinde gezdirin.</span>
                )}
                {mip > 0 && <span>· mip {mip}</span>}
              </div>

              {/* DDS facts */}
              {info && (
                <div style={{ display: "flex", flexWrap: "wrap", gap: 5, alignItems: "center", fontSize: "var(--fs-sm)", color: "var(--muted)", marginBottom: 4 }}>
                  <span className="uw-badge uw-badge-accent" title={info.fourcc ?? "maske tabanlı"}>{info.format}</span>
                  <span className="mono" style={{ color: "var(--text)" }}>{info.width}×{info.height}</span>
                  <span>Mip <span className="mono" style={{ color: "var(--text)" }}>{info.mipCount}</span>/{info.expectedMaxMips}</span>
                  <span>Disk <span className="mono" style={{ color: "var(--text)" }}>{formatBytes(info.fileBytes)}</span></span>
                  <span>DX10: <span className="mono" style={{ color: info.dx10 ? "var(--warning)" : "var(--text)" }}>{info.dx10 ? "evet" : "hayır"}</span></span>
                  {info.warbandCompatible ? (
                    <span className="uw-badge uw-badge-success">Warband DX9 uyumlu</span>
                  ) : (
                    <span className="uw-badge uw-badge-warning">Klasik DX9 uyumlu değil</span>
                  )}
                </div>
              )}
              {info && info.warnings.length > 0 && (
                <div style={{ display: "flex", flexDirection: "column", gap: 2, padding: "5px 7px", border: "1px solid var(--widget-border)", borderRadius: 2, background: "var(--warning-soft)", marginBottom: 6 }}>
                  {info.warnings.map((w, i) => (
                    <div key={`${w.code}-${i}`} style={{ display: "flex", gap: 5, fontSize: "var(--fs-sm)", lineHeight: 1.45, color: "var(--text)" }}>
                      <AlertTriangle size={12} style={{ color: "var(--warning)", flexShrink: 0, marginTop: 1 }} />
                      <span>
                        {DDS_WARNINGS[w.code] ?? "DDS uyarısı"}
                        {w.detail ? <span style={{ color: "var(--muted)" }}> ({w.detail})</span> : null}
                      </span>
                    </div>
                  ))}
                </div>
              )}

              {/* Usage */}
              <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", margin: "6px 0" }}>
                Kullanan:{" "}
                {referencedBy.length === 0 ? (
                  <span style={{ color: "var(--faint)" }}>hiçbir malzeme yuvası / doku bölümü yok (UI/script kullanabilir)</span>
                ) : (
                  <span style={{ display: "inline-flex", flexWrap: "wrap", gap: 4, verticalAlign: "middle" }}>
                    {referencedBy.slice(0, 8).map((u, i) => (
                      <button
                        key={`${u.materialNodeId}-${u.slot}-${i}`}
                        type="button"
                        className="mono"
                        title={`${u.brfRel} · ${u.materialName || "doku bölümü"} / ${u.slot}`}
                        onClick={() => onSelectNode(u.materialNodeId)}
                        style={{ fontSize: "var(--fs-xs)", padding: "1px 5px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", color: "var(--link)", cursor: "pointer" }}
                      >
                        {u.slot === "textureRef" ? `${KIND_LABELS.textureRef} (${u.brfRel})` : `${u.materialName} · ${u.slot}`}
                      </button>
                    ))}
                    {referencedBy.length > 8 && <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>+{referencedBy.length - 8}</span>}
                  </span>
                )}
              </div>

              {/* Contextual editing + export actions */}
              <div style={{ display: "flex", gap: 5, flexWrap: "wrap", marginTop: 6 }}>
                {selectedTexture.path && (
                  <Btn
                    primary
                    onClick={() => setEditorOpen(true)}
                    title="Doku > Düzenle: bağlamlı DDS düzenleyici (fırça/silgi/doldur/döndür/çevir/filtre; biçim seçimi, yedekli atomik kayıt, 3B tazeleme, orijinalle karşılaştırma)"
                  >
                    <Pencil size={11} /> Doku &gt; Düzenle
                  </Btn>
                )}
                {selectedTexture.path && (
                  <Btn
                    onClick={() => onOpenPhoto(selectedTexture.path!)}
                    title="Bağımsız Photo tezgâhını bu dosyayla açar (S02/S23 kararı: bağımsız kısayol korunur)."
                  >
                    Photo'da aç (bağımsız)
                  </Btn>
                )}
                {selectedTexture.path && (
                  <Btn onClick={() => onOpenExternal(selectedTexture.path!)} title={selectedTexture.path}>
                    <ExternalLink size={11} /> Dışarıda aç
                  </Btn>
                )}
                <Btn
                  disabled={!info || !info.canPreview || exporting || mip >= info.mipCount || !selectedTexture.path}
                  onClick={() => void exportPng()}
                  title="Seçili mip seviyesini PNG olarak dışa aktar (kayıpsız PNG; hedef seçici)"
                >
                  <Download size={11} /> {exporting ? "Dönüştürülüyor…" : `DDS → PNG (mip ${mip})`}
                </Btn>
                <Btn onClick={() => setRasterDialog(true)} title="PNG/JPG/BMP/TGA/DDS görseli klasik D3D9 DDS'ye dönüştür (biçim + mip seçimi, yedekli atomik kayıt; WebP/GIF okuma P1'de kapalı)">
                  Görsel → DDS
                </Btn>
              </div>
              {exportMessage && <div style={{ marginTop: 4, fontSize: "var(--fs-xs)", color: "var(--success)", wordBreak: "break-word" }}>{exportMessage}</div>}
              {exportError && <div role="alert" style={{ marginTop: 4, fontSize: "var(--fs-xs)", color: "var(--error)", wordBreak: "break-word" }}>{exportError}</div>}
              <div style={{ marginTop: 6, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.5 }}>
                Bağlamlı <b>Doku &gt; Düzenle</b> açık Photo tezgâhından bağımsız yerleşik tuvaldir (katman/Photocraft paritesi Photo panelinde kalır). Kaydetme S25b hattından geçer: SHA-256 parmak izi, zorunlu yedek (<span className="mono">.uw-studio/backups/varlik/</span>), atomik yazım + geri okuma; DXT1 1-bit alfa, BC5 iki kanal uyarıları gösterilir; kayıt sonrası 3B tazelenir ve önceki hâl yedekten geri yüklenebilir.
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
