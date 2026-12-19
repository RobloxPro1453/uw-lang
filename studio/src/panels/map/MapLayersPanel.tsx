// Photoshop-Style Layers & Properties Dock for UW Studio Map Editor:
// - `Katmanlar`: ultra-clean flat Photoshop layer stack with eye toggles, collapsible folders,
//   zero inline clutter, and a pinned Photoshop-style footer action strip.
// - `Özellikler`: 4-tab Location/Structure Inspector (Genel, İkon, Menü, İç Mekân) + Zone/Route editor.

import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import {
  ChevronDown,
  ChevronRight,
  Circle,
  Copy,
  Eye,
  EyeOff,
  FileCode2,
  Folder,
  FolderOpen,
  Grid3X3,
  Layers,
  Map as MapIcon,
  MapPin,
  MapPinPlus,
  Pentagon,
  Route,
  SlidersHorizontal,
  Trash2,
} from "lucide-react";
import type {
  MapTerrainResult,
  MapZone,
  NativeParty,
  TableRecord,
  TableSaveFieldInput,
} from "../../api";
import { copyToClipboard } from "../../components/ContextMenu";
import SearchSelect from "../../components/SearchSelect";
import PartyInspectorCard from "./PartyInspectorCard";
import { ICON_CATALOG, iconInfo } from "./partyIcons";
import { normalizeDegrees } from "./mapHistory";

export interface NativeOverrideEdits {
  name?: string;
  direction?: number;
  x?: number;
  y?: number;
  icon?: string;
  faction?: string;
  menu?: string;
}

export type RightPanelTab = "layers" | "inspector";

export interface ZoneAnalytics {
  kind: "polygon" | "circle" | "route";
  length: number;
  segments: number;
  area: number;
  inside: Array<{ id: string; name: string; x: number; y: number; source: "native" | "project" }>;
}

const ZONE_COLORS = [
  "#ef4444",
  "#f59e0b",
  "#22c55e",
  "#3b82f6",
  "#a855f7",
  "#14b8a6",
];

function isValidUwIdent(id: string): boolean {
  return /^[a-z][a-z0-9_]{0,63}$/.test(id);
}

function round2(n: number): number {
  return Math.round(n * 100) / 100;
}

function displayName(record: TableRecord): string {
  const name = record.fields.find((f) => f.name === "name");
  if (name && typeof name.value === "string" && name.value.trim()) return name.value;
  return record.id;
}

function kindColor(kind: string): string {
  switch (kind) {
    case "town":
      return "#eab308";
    case "castle":
      return "#4f9a6d";
    case "village":
      return "#60a5fa";
    default:
      return "var(--link)";
  }
}

function usageSnippetFor(z: MapZone): string {
  if (z.kind === "route") {
    return [
      "import lib.map_zones",
      "",
      `let i = map_zones.${z.id}_nearest(p.x, p.y)`,
      `let next_i = map_zones.${z.id}_next(i)`,
      `let (tx, ty) = map_zones.${z.id}_point(next_i)`,
    ].join("\n");
  }
  return [
    "import lib.map_zones",
    "",
    "let p = party.main_party.position",
    `if map_zones.in_${z.id}(p.x, p.y) {`,
    "    // Bölge içi özel kuralın (spawn, devriye, pusu...)",
    "}",
  ].join("\n");
}

function EyeToggle({
  visible,
  disabled,
  title,
  onToggle,
}: {
  visible: boolean;
  disabled?: boolean;
  title: string;
  onToggle: () => void;
}) {
  return (
    <button
      type="button"
      disabled={disabled}
      title={title}
      aria-label={title}
      aria-pressed={visible}
      onClick={(e) => {
        e.stopPropagation();
        onToggle();
      }}
      style={{
        width: 22,
        height: 22,
        padding: 0,
        border: "none",
        borderRadius: 3,
        background: "transparent",
        color: visible ? "var(--text)" : "var(--faint)",
        opacity: disabled ? 0.3 : visible ? 0.85 : 0.45,
        display: "inline-flex",
        alignItems: "center",
        justifyContent: "center",
        cursor: disabled ? "default" : "pointer",
        flexShrink: 0,
      }}
    >
      {visible ? <Eye size={13} /> : <EyeOff size={13} />}
    </button>
  );
}

function LayerFolder({
  title,
  count,
  open,
  visible,
  disabled,
  onToggleOpen,
  onToggleVisible,
  children,
}: {
  title: string;
  count?: number;
  open: boolean;
  visible: boolean;
  disabled?: boolean;
  onToggleOpen: () => void;
  onToggleVisible?: () => void;
  children: ReactNode;
}) {
  return (
    <div style={{ borderBottom: "1px solid var(--border)" }}>
      <div
        role="button"
        tabIndex={0}
        onClick={onToggleOpen}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onToggleOpen();
          }
        }}
        style={{
          display: "flex",
          alignItems: "center",
          gap: 5,
          height: 29,
          padding: "0 8px 0 6px",
          background: "var(--surface)",
          cursor: "pointer",
          userSelect: "none",
        }}
      >
        {onToggleVisible ? (
          <EyeToggle
            visible={visible}
            disabled={disabled}
            title={visible ? `${title} gizle` : `${title} göster`}
            onToggle={onToggleVisible}
          />
        ) : (
          <span style={{ width: 22, flexShrink: 0 }} />
        )}
        <span style={{ color: "var(--faint)", display: "inline-flex", flexShrink: 0 }}>
          {open ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
        </span>
        <span style={{ color: "var(--muted)", display: "inline-flex", flexShrink: 0 }}>
          {open ? <FolderOpen size={12} /> : <Folder size={12} />}
        </span>
        <span
          style={{
            fontSize: "var(--fs-sm)",
            fontWeight: 600,
            color: visible ? "var(--text-strong)" : "var(--muted)",
            flex: 1,
            minWidth: 0,
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
          }}
        >
          {title}
        </span>
        {count !== undefined && (
          <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
            {count}
          </span>
        )}
      </div>
      {open && <div>{children}</div>}
    </div>
  );
}

export interface MapLayersPanelProps {
  workspace: string;
  rightTab: RightPanelTab;
  setRightTab: (tab: RightPanelTab) => void;
  isDecompileProject: boolean;
  // Layer visibility toggles
  showZones: boolean;
  setShowZones: (fn: (v: boolean) => boolean) => void;
  hiddenZoneIds: Set<string>;
  toggleZoneVisible: (id: string) => void;
  showProjectParties: boolean;
  setShowProjectParties: (fn: (v: boolean) => boolean) => void;
  showBase: boolean;
  setShowBase: (fn: (v: boolean) => boolean) => void;
  showNativeTowns: boolean;
  setShowNativeTowns: (fn: (v: boolean) => boolean) => void;
  showNativeCastles: boolean;
  setShowNativeCastles: (fn: (v: boolean) => boolean) => void;
  showNativeVillages: boolean;
  setShowNativeVillages: (fn: (v: boolean) => boolean) => void;
  showSystem: boolean;
  setShowSystem: (fn: (v: boolean) => boolean) => void;
  showTerrain: boolean;
  setShowTerrain: (fn: (v: boolean) => boolean) => void;
  showGrid: boolean;
  setShowGrid: (fn: (v: boolean) => boolean) => void;
  terrain: MapTerrainResult | null;
  hasTerrainImg: boolean;
  nativeCounts: { towns: number; castles: number; villages: number; system: number };
  // Data lists
  listedParties: TableRecord[];
  totalPartiesCount: number;
  unplacedCount: number;
  dirtyPartyKeys: Set<string>;
  listedZones: MapZone[];
  allZones: MapZone[];
  effectiveCoords: (party: TableRecord) => [number, number] | null;
  partyKey: (r: TableRecord) => string;
  // Selections
  selectedParty: TableRecord | null;
  selectedPartyCoords: [number, number] | null;
  baseSelectedParty: NativeParty | null;
  selectedZone: MapZone | null;
  zoneAnalytics: ZoneAnalytics | null;
  // Actions
  onSelectParty: (party: TableRecord) => void;
  onSelectZone: (zone: MapZone) => void;
  onDeleteZoneById: (id: string) => void;
  onUpdateSelectedZone: (patch: Partial<MapZone>) => void;
  onStartDrawTool: (tool: "polygon" | "circle" | "route" | "place") => void;
  onFocusWorld: (x: number, y: number) => void;
  onUpdatePartyCoordsDraft: (party: TableRecord, x: number, y: number) => void;
  onPartySaved: () => Promise<void>;
  onDeleteParty?: (party: TableRecord) => Promise<void>;
  onOpenPartyCode: (party: TableRecord) => void;
  onOpenFile?: (relPath: string, line?: number) => void;
  onOverrideNativeParty: (np: NativeParty, edits?: NativeOverrideEdits) => Promise<void>;
  /** Draft-aware presentation + editing hooks for party tools. */
  effectiveName?: (party: TableRecord) => string;
  effectiveDirection?: (party: TableRecord) => number;
  effectiveIcon?: (party: TableRecord) => string;
  onUpdatePartyDirectionDraft?: (party: TableRecord, deg: number) => void;
  onRotatePartyStep?: (party: TableRecord, delta: number) => void;
  onSavePartyFields?: (party: TableRecord, fields: TableSaveFieldInput[]) => Promise<void>;
  onExportZones: () => Promise<void>;
  onLog: (msg: string) => void;
  authoringBusy: boolean;
  exporting: boolean;
  saving: boolean;
}

function NativePartyEditor({
  np,
  busy,
  readOnly,
  onOverride,
}: {
  np: NativeParty;
  busy: boolean;
  readOnly: boolean;
  onOverride: (np: NativeParty, edits?: NativeOverrideEdits) => Promise<void>;
}) {
  const [nameVal, setNameVal] = useState(np.name);
  const [dirStr, setDirStr] = useState("0");
  const [xStr, setXStr] = useState(np.x.toFixed(2));
  const [yStr, setYStr] = useState(np.y.toFixed(2));
  const [iconVal, setIconVal] = useState("");
  const [factionVal, setFactionVal] = useState("");
  const [menuVal, setMenuVal] = useState("");
  useEffect(() => {
    setNameVal(np.name);
    setDirStr("0");
    setXStr(np.x.toFixed(2));
    setYStr(np.y.toFixed(2));
    setIconVal("");
    setFactionVal("");
    setMenuVal("");
  }, [np.id, np.name, np.x, np.y]);

  const iconPreview = iconInfo(iconVal, np.kind);
  const buildEdits = (): NativeOverrideEdits => {
    const edits: NativeOverrideEdits = {};
    const trimmedName = nameVal.trim();
    if (trimmedName && trimmedName !== np.name) edits.name = trimmedName;
    const dir = Number.parseFloat(dirStr);
    if (dirStr.trim() !== "" && Number.isFinite(dir) && Math.abs(dir) > 0.0005) {
      edits.direction = normalizeDegrees(dir);
    }
    const nx = Number.parseFloat(xStr);
    const ny = Number.parseFloat(yStr);
    if (Number.isFinite(nx) && Math.abs(nx - np.x) > 0.005) edits.x = round2(nx);
    if (Number.isFinite(ny) && Math.abs(ny - np.y) > 0.005) edits.y = round2(ny);
    if (iconVal.trim()) edits.icon = iconVal.trim();
    if (factionVal.trim()) edits.faction = factionVal.trim();
    if (menuVal.trim()) edits.menu = menuVal.trim();
    return edits;
  };
  const edits = buildEdits();
  const changedCount = Object.keys(edits).length;

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
      <div>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <span className="uw-heading" style={{ fontSize: "var(--fs-lg)" }}>{np.name}</span>
          <span className="uw-badge">{np.system ? "Sistem" : "Native"}</span>
        </div>
        <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", marginTop: 3 }}>
          party.{np.id} · ({np.x.toFixed(1)}, {np.y.toFixed(1)})
        </div>
      </div>
      <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.5 }}>
        Native Kalradya yerleşimi salt okunurdur. Değiştirmek istediğin alanları düzenle ve
        “Projede Ez ve Düzenle” ile onayla; yalnız değişen alanlar projendeki
        <span className="mono"> override party.{np.id}</span> bloğuna yazılır.
      </div>

      <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
        Görünen Ad (değiştirmek için)
        <input
          value={nameVal}
          onChange={(e) => setNameVal(e.target.value)}
          className="uw-input"
          style={{ height: 27, fontSize: "var(--fs-md)" }}
          disabled={readOnly}
        />
      </label>

      <div style={{ display: "grid", gridTemplateColumns: "minmax(0, 1fr) minmax(0, 1fr)", gap: 6 }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)", minWidth: 0 }}>
          Konum X
          <input
            value={xStr}
            onChange={(e) => setXStr(e.target.value)}
            className="uw-input mono"
            style={{ width: "100%", height: 27, fontSize: "var(--fs-sm)" }}
            disabled={readOnly}
          />
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)", minWidth: 0 }}>
          Konum Y
          <input
            value={yStr}
            onChange={(e) => setYStr(e.target.value)}
            className="uw-input mono"
            style={{ width: "100%", height: 27, fontSize: "var(--fs-sm)" }}
            disabled={readOnly}
          />
        </label>
      </div>

      <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
        Yön (derece · 0° = kuzey, saat yönü)
        <input
          type="number"
          min={0}
          max={360}
          step={1}
          value={dirStr}
          onChange={(e) => setDirStr(e.target.value)}
          className="uw-input mono"
          style={{ height: 27, fontSize: "var(--fs-sm)", width: 96 }}
          disabled={readOnly}
        />
      </label>

      <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
        <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Harita İkonu</span>
        <SearchSelect
          value={iconVal}
          options={[
            { value: "", label: "Devralınan (değiştirme)", group: "Varsayılan" },
            ...ICON_CATALOG.map((entry) => ({
              value: entry.value,
              label: entry.label,
              sublabel: entry.id,
              group: "Harita İkonları",
            })),
          ]}
          onChange={setIconVal}
          allowCustom
          placeholder="İkon seç veya map_icon.x yaz…"
          searchPlaceholder="İkon ara…"
        />
        {iconVal.trim() && (
          <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
            Önizleme: {iconPreview.label}
          </span>
        )}
      </div>

      <div style={{ display: "grid", gridTemplateColumns: "minmax(0, 1fr) minmax(0, 1fr)", gap: 6 }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)", minWidth: 0 }}>
          Krallık (isteğe bağlı)
          <input
            value={factionVal}
            onChange={(e) => setFactionVal(e.target.value)}
            placeholder="faction.kingdom_1"
            className="uw-input mono"
            style={{ width: "100%", height: 27, fontSize: "var(--fs-sm)" }}
            disabled={readOnly}
          />
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)", minWidth: 0 }}>
          Menü (isteğe bağlı)
          <input
            value={menuVal}
            onChange={(e) => setMenuVal(e.target.value)}
            placeholder="menu.town"
            className="uw-input mono"
            style={{ width: "100%", height: 27, fontSize: "var(--fs-sm)" }}
            disabled={readOnly}
          />
        </label>
      </div>

      <div style={{ display: "flex", gap: 6 }}>
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          style={{ flex: 1, justifyContent: "center" }}
          onClick={() =>
            void copyToClipboard(`(${np.x.toFixed(1)}, ${np.y.toFixed(1)})`)
          }
        >
          <Copy size={12} /> Koordinat
        </button>
        {!readOnly && (
          <button
            type="button"
            className="uw-btn uw-btn-primary uw-btn-sm"
            style={{ flex: 1, justifyContent: "center" }}
            disabled={busy || changedCount === 0}
            title={
              changedCount === 0
                ? "Önce değiştirmek istediğin alanı düzenle"
                : `Projede ezilecek alanlar: ${Object.keys(edits).join(", ")}`
            }
            onClick={() => void onOverride(np, edits)}
          >
            <MapPinPlus size={12} /> Projede Ez ve Düzenle
          </button>
        )}
      </div>
    </div>
  );
}

export default function MapLayersPanel(props: MapLayersPanelProps) {
  const {
    workspace,
    rightTab,
    setRightTab,
    isDecompileProject,
    showZones,
    setShowZones,
    hiddenZoneIds,
    toggleZoneVisible,
    showProjectParties,
    setShowProjectParties,
    showBase,
    setShowBase,
    showNativeTowns,
    setShowNativeTowns,
    showNativeCastles,
    setShowNativeCastles,
    showNativeVillages,
    setShowNativeVillages,
    showSystem,
    setShowSystem,
    showTerrain,
    setShowTerrain,
    showGrid,
    setShowGrid,
    terrain,
    hasTerrainImg,
    nativeCounts,
    listedParties,
    totalPartiesCount,
    unplacedCount,
    dirtyPartyKeys,
    listedZones,
    allZones,
    effectiveCoords,
    partyKey,
    selectedParty,
    selectedPartyCoords,
    baseSelectedParty,
    selectedZone,
    zoneAnalytics,
    onSelectParty,
    onSelectZone,
    onDeleteZoneById,
    onUpdateSelectedZone,
    onStartDrawTool,
    onFocusWorld,
    onUpdatePartyCoordsDraft,
    onPartySaved,
    onDeleteParty,
    onOpenPartyCode,
    onOpenFile,
    onOverrideNativeParty,
    effectiveName,
    effectiveDirection,
    effectiveIcon,
    onUpdatePartyDirectionDraft,
    onRotatePartyStep,
    onSavePartyFields,
    onExportZones,
    onLog,
    authoringBusy,
    exporting,
    saving,
  } = props;

  // Clean Photoshop default: user's own project locations & zones open; Native & Base folded cleanly.
  const [openGroups, setOpenGroups] = useState({
    project: true,
    zones: true,
    native: false,
    base: false,
  });
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const hasSelection = Boolean(selectedParty || baseSelectedParty || selectedZone);
  const nativeTotalVisible =
    (showNativeTowns ? nativeCounts.towns : 0) +
    (showNativeCastles ? nativeCounts.castles : 0) +
    (showNativeVillages ? nativeCounts.villages : 0) +
    (showSystem ? nativeCounts.system : 0);

  return (
    <div className="uw-pane-inspector" style={{ width: 312, display: "flex", flexDirection: "column" }}>
      {/* Clean 2-tab Photoshop Dock Switcher */}
      <div
        style={{
          display: "grid",
          gridTemplateColumns: "1fr 1fr",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface)",
          flexShrink: 0,
        }}
      >
        {(
          [
            { id: "layers" as const, label: "Katmanlar", Icon: Layers, badge: allZones.length + totalPartiesCount },
            { id: "inspector" as const, label: "Özellikler", Icon: SlidersHorizontal, dot: hasSelection },
          ] as const
        ).map((tab) => {
          const active = rightTab === tab.id;
          const Icon = tab.Icon;
          return (
            <button
              key={tab.id}
              type="button"
              onClick={() => setRightTab(tab.id)}
              style={{
                height: 33,
                border: "none",
                borderBottom: active ? "2px solid var(--accent)" : "2px solid transparent",
                background: active ? "var(--bg)" : "transparent",
                color: active ? "var(--text-strong)" : "var(--muted)",
                fontSize: "var(--fs-md)",
                fontWeight: active ? 600 : 500,
                display: "inline-flex",
                alignItems: "center",
                justifyContent: "center",
                gap: 6,
                cursor: "pointer",
              }}
            >
              <Icon size={13} />
              <span>{tab.label}</span>
              {"badge" in tab && tab.badge > 0 && (
                <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                  {tab.badge}
                </span>
              )}
              {"dot" in tab && tab.dot && (
                <span
                  style={{
                    width: 6,
                    height: 6,
                    borderRadius: "50%",
                    background: "var(--accent)",
                  }}
                />
              )}
            </button>
          );
        })}
      </div>

      {rightTab === "layers" ? (
        <>
          <div className="uw-scroll" style={{ flex: 1, minHeight: 0 }}>
            {/* Group 1: Project Locations (Towns, Castles, Villages, Zendar, Labyrinths, Custom Structures) */}
            <LayerFolder
              title="Proje Mekânları"
              count={listedParties.length}
              open={openGroups.project}
              visible={showProjectParties}
              onToggleOpen={() => setOpenGroups((g) => ({ ...g, project: !g.project }))}
              onToggleVisible={() => setShowProjectParties((v) => !v)}
            >
              {listedParties.map((p) => {
                const key = partyKey(p);
                const isSelected = selectedParty !== null && partyKey(selectedParty) === key;
                const c = effectiveCoords(p);
                const dirty = dirtyPartyKeys.has(key);
                return (
                  <div
                    key={key}
                    role="button"
                    tabIndex={0}
                    title={`${p.file}:${p.line} — Çift tıkla: Özellikleri aç`}
                    className={`uw-ps-layer-row ${isSelected ? "selected" : ""}`}
                    style={{ paddingLeft: 26 }}
                    onClick={() => onSelectParty(p)}
                    onDoubleClick={() => {
                      onSelectParty(p);
                      setRightTab("inspector");
                    }}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        onSelectParty(p);
                      }
                    }}
                  >
                    <MapPin size={12} color={kindColor(p.kind)} style={{ flexShrink: 0 }} />
                    <span
                      style={{
                        fontSize: "var(--fs-md)",
                        whiteSpace: "nowrap",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        flex: 1,
                        minWidth: 0,
                        color: isSelected ? "var(--text-strong)" : "var(--text)",
                      }}
                    >
                      {effectiveName ? effectiveName(p) : displayName(p)}
                    </span>
                    {dirty && <span style={{ color: "var(--warning)", fontSize: "var(--fs-xs)" }}>●</span>}
                    <span className="mono uw-num" style={{ color: "var(--faint)", fontSize: "var(--fs-xs)", flexShrink: 0 }}>
                      {c ? `${c[0].toFixed(0)}, ${c[1].toFixed(0)}` : "—"}
                    </span>
                    {!isDecompileProject && onDeleteParty && p.mode !== "decompile" && (
                      <button
                        type="button"
                        className="uw-ps-row-del"
                        title={`party.${p.id} kaydını sil`}
                        onClick={(e) => {
                          e.stopPropagation();
                          void onDeleteParty(p);
                        }}
                        style={{
                          width: 20,
                          height: 20,
                          padding: 0,
                          border: "none",
                          borderRadius: 3,
                          background: "transparent",
                          color: "var(--muted)",
                          cursor: "pointer",
                          display: "inline-flex",
                          alignItems: "center",
                          justifyContent: "center",
                        }}
                      >
                        <Trash2 size={11} />
                      </button>
                    )}
                  </div>
                );
              })}
              {listedParties.length === 0 && (
                <div style={{ color: "var(--faint)", fontSize: "var(--fs-sm)", padding: "6px 28px" }}>
                  {totalPartiesCount === 0 ? "Henüz proje mekânı yok" : "Eşleşen mekân yok"}
                </div>
              )}
              {unplacedCount > 0 && (
                <div style={{ color: "var(--faint)", fontSize: "var(--fs-xs)", padding: "3px 28px" }}>
                  {unplacedCount} kayıt konumsuz
                </div>
              )}
            </LayerFolder>

            {/* Group 2: Spatial Zones & Patrol Routes */}
            <LayerFolder
              title="Bölgeler ve Rotalar"
              count={listedZones.length}
              open={openGroups.zones}
              visible={showZones}
              onToggleOpen={() => setOpenGroups((g) => ({ ...g, zones: !g.zones }))}
              onToggleVisible={() => setShowZones((v) => !v)}
            >
              {listedZones.map((z) => {
                const isSel = selectedZone?.id === z.id;
                const zVis = !hiddenZoneIds.has(z.id);
                return (
                  <div
                    key={z.id}
                    role="button"
                    tabIndex={0}
                    className={`uw-ps-layer-row ${isSel ? "selected" : ""}`}
                    style={{ paddingLeft: 14 }}
                    onClick={() => onSelectZone(z)}
                    onDoubleClick={() => {
                      onSelectZone(z);
                      setRightTab("inspector");
                    }}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        onSelectZone(z);
                      }
                    }}
                  >
                    <EyeToggle
                      visible={showZones && zVis}
                      title={zVis ? "Gizle" : "Göster"}
                      onToggle={() => toggleZoneVisible(z.id)}
                    />
                    <span
                      aria-hidden
                      style={{
                        width: 9,
                        height: 9,
                        borderRadius: z.kind === "circle" ? "50%" : 2,
                        background: z.color,
                        opacity: zVis ? 1 : 0.35,
                        flexShrink: 0,
                      }}
                    />
                    <span
                      style={{
                        fontSize: "var(--fs-md)",
                        whiteSpace: "nowrap",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        flex: 1,
                        minWidth: 0,
                        opacity: zVis ? 1 : 0.5,
                      }}
                    >
                      {z.label || z.id}
                    </span>
                    <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", flexShrink: 0 }}>
                      {z.kind === "polygon"
                        ? `${z.points.length}k`
                        : z.kind === "circle"
                          ? `r${z.radius}`
                          : `${z.points.length}d`}
                    </span>
                    <button
                      type="button"
                      className="uw-ps-row-del"
                      title="Katmanı sil"
                      onClick={(e) => {
                        e.stopPropagation();
                        onDeleteZoneById(z.id);
                      }}
                      style={{
                        width: 20,
                        height: 20,
                        padding: 0,
                        border: "none",
                        borderRadius: 3,
                        background: "transparent",
                        color: "var(--muted)",
                        cursor: "pointer",
                        display: "inline-flex",
                        alignItems: "center",
                        justifyContent: "center",
                      }}
                    >
                      <Trash2 size={11} />
                    </button>
                  </div>
                );
              })}
              {listedZones.length === 0 && (
                <div style={{ color: "var(--faint)", fontSize: "var(--fs-sm)", padding: "6px 28px" }}>
                  Katman yok
                </div>
              )}
            </LayerFolder>

            {/* Group 3: Kalradya (Native) — Collapsed cleanly by default */}
            <LayerFolder
              title="Kalradya (Native)"
              count={nativeTotalVisible}
              open={openGroups.native}
              visible={showBase}
              onToggleOpen={() => setOpenGroups((g) => ({ ...g, native: !g.native }))}
              onToggleVisible={() => setShowBase((v) => !v)}
            >
              {[
                { label: "Şehirler", count: nativeCounts.towns, color: "#eab308", vis: showNativeTowns, toggle: () => setShowNativeTowns((v) => !v) },
                { label: "Kaleler", count: nativeCounts.castles, color: "#94a3b8", vis: showNativeCastles, toggle: () => setShowNativeCastles((v) => !v) },
                { label: "Köyler", count: nativeCounts.villages, color: "#64748b", vis: showNativeVillages, toggle: () => setShowNativeVillages((v) => !v) },
                ...(nativeCounts.system > 0
                  ? [{ label: "Sistem Noktaları", count: nativeCounts.system, color: "var(--faint)", vis: showSystem, toggle: () => setShowSystem((v) => !v) }]
                  : []),
              ].map((sub) => (
                <div
                  key={sub.label}
                  className="uw-ps-layer-row"
                  style={{ paddingLeft: 14 }}
                  onClick={sub.toggle}
                >
                  <EyeToggle
                    visible={showBase && sub.vis}
                    title={`${sub.label} aç/kapat`}
                    onToggle={sub.toggle}
                  />
                  <span style={{ width: 8, height: 8, borderRadius: "50%", background: sub.color, flexShrink: 0 }} />
                  <span style={{ fontSize: "var(--fs-md)", flex: 1, color: showBase && sub.vis ? "var(--text)" : "var(--muted)" }}>
                    {sub.label}
                  </span>
                  <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                    {sub.count}
                  </span>
                </div>
              ))}
            </LayerFolder>

            {/* Group 4: Map Base (Terrain & Grid) */}
            <LayerFolder
              title="Harita Tabanı"
              open={openGroups.base}
              visible={showTerrain || showGrid}
              onToggleOpen={() => setOpenGroups((g) => ({ ...g, base: !g.base }))}
            >
              <div
                className="uw-ps-layer-row"
                style={{ paddingLeft: 14 }}
                onClick={() => hasTerrainImg && setShowTerrain((v) => !v)}
              >
                <EyeToggle
                  visible={showTerrain && hasTerrainImg}
                  disabled={!hasTerrainImg}
                  title="Arazi katmanı"
                  onToggle={() => setShowTerrain((v) => !v)}
                />
                <MapIcon size={12} color="var(--muted)" />
                <span style={{ fontSize: "var(--fs-md)", flex: 1 }}>Arazi (map.txt)</span>
                {terrain && (
                  <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                    {(terrain.faces / 1000).toFixed(0)}k
                  </span>
                )}
              </div>
              <div
                className="uw-ps-layer-row"
                style={{ paddingLeft: 14 }}
                onClick={() => setShowGrid((v) => !v)}
              >
                <EyeToggle
                  visible={showGrid}
                  title="Koordinat ızgarası"
                  onToggle={() => setShowGrid((v) => !v)}
                />
                <Grid3X3 size={12} color="var(--muted)" />
                <span style={{ fontSize: "var(--fs-md)", flex: 1 }}>Koordinat Izgarası</span>
              </div>
            </LayerFolder>
          </div>

          {/* Pinned Photoshop-style Layers Panel Footer Bar */}
          <div
            style={{
              height: 32,
              padding: "0 6px",
              borderTop: "1px solid var(--border)",
              background: "var(--surface)",
              display: "flex",
              alignItems: "center",
              gap: 3,
              flexShrink: 0,
            }}
          >
            {!isDecompileProject && (
              <button
                type="button"
                className="uw-btn uw-btn-ghost uw-btn-sm"
                title="Haritaya Yeni Mekân Ekle (N)"
                onClick={() => onStartDrawTool("place")}
                style={{ gap: 4, fontSize: "var(--fs-sm)" }}
              >
                <MapPinPlus size={13} /> Mekân
              </button>
            )}
            <button
              type="button"
              className="uw-btn uw-btn-ghost uw-btn-sm"
              title="Yeni Poligon Bölgesi Çiz (P)"
              onClick={() => onStartDrawTool("polygon")}
              style={{ padding: "0 6px" }}
            >
              <Pentagon size={13} />
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-ghost uw-btn-sm"
              title="Yeni Daire Bölgesi Çiz (C)"
              onClick={() => onStartDrawTool("circle")}
              style={{ padding: "0 6px" }}
            >
              <Circle size={13} />
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-ghost uw-btn-sm"
              title="Yeni Devriye Rotası Çiz (R)"
              onClick={() => onStartDrawTool("route")}
              style={{ padding: "0 6px" }}
            >
              <Route size={13} />
            </button>
            <div style={{ flex: 1 }} />
            <button
              type="button"
              className="uw-btn uw-btn-ghost uw-btn-sm"
              title={
                selectedZone
                  ? `“${selectedZone.label || selectedZone.id}” katmanını sil`
                  : selectedParty && !isDecompileProject && selectedParty.mode !== "decompile" && onDeleteParty
                    ? `“${displayName(selectedParty)}” yerleşimini sil`
                    : "Silmek için bir bölge veya proje yerleşimi seçin"
              }
              disabled={!selectedZone && !(selectedParty && !isDecompileProject && selectedParty.mode !== "decompile" && onDeleteParty)}
              onClick={() => {
                if (selectedZone) {
                  onDeleteZoneById(selectedZone.id);
                } else if (selectedParty && !isDecompileProject && selectedParty.mode !== "decompile" && onDeleteParty) {
                  void onDeleteParty(selectedParty);
                }
              }}
              style={{
                padding: "0 6px",
                color:
                  selectedZone || (selectedParty && !isDecompileProject && selectedParty.mode !== "decompile" && onDeleteParty)
                    ? "var(--error)"
                    : undefined,
              }}
            >
              <Trash2 size={13} />
            </button>
          </div>
        </>
      ) : (
        <div className="uw-scroll" style={{ flex: 1, minHeight: 0, padding: 12 }}>
          {selectedParty ? (
            <PartyInspectorCard
              workspace={workspace}
              record={selectedParty}
              coords={selectedPartyCoords}
              onUpdateCoordsDraft={(x, y) => onUpdatePartyCoordsDraft(selectedParty, x, y)}
              onSaved={onPartySaved}
              onDelete={
                !isDecompileProject && selectedParty.mode !== "decompile" && onDeleteParty
                  ? () => onDeleteParty(selectedParty)
                  : undefined
              }
              onOpenCode={() => onOpenPartyCode(selectedParty)}
              onOpenFile={onOpenFile}
              onLog={onLog}
              effectiveDirection={effectiveDirection ? effectiveDirection(selectedParty) : undefined}
              effectiveIcon={effectiveIcon ? effectiveIcon(selectedParty) : undefined}
              onUpdateDirectionDraft={
                onUpdatePartyDirectionDraft
                  ? (deg) => onUpdatePartyDirectionDraft(selectedParty, deg)
                  : undefined
              }
              onRotateStep={
                onRotatePartyStep ? (delta) => onRotatePartyStep(selectedParty, delta) : undefined
              }
              onSaveFields={
                onSavePartyFields
                  ? (fields) => onSavePartyFields(selectedParty, fields)
                  : undefined
              }
            />
          ) : baseSelectedParty ? (
            <NativePartyEditor
              key={baseSelectedParty.id}
              np={baseSelectedParty}
              busy={authoringBusy}
              readOnly={isDecompileProject || Boolean(baseSelectedParty.system)}
              onOverride={onOverrideNativeParty}
            />
          ) : selectedZone ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
                <span className="uw-heading" style={{ fontSize: "var(--fs-md)" }}>
                  {selectedZone.kind === "polygon"
                    ? "Poligon Bölge"
                    : selectedZone.kind === "circle"
                      ? "Daire Bölge"
                      : "Devriye Rotası"}
                </span>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  title="Bu katmanı sil"
                  onClick={() => onDeleteZoneById(selectedZone.id)}
                  style={{ color: "var(--error)" }}
                >
                  <Trash2 size={12} /> Sil
                </button>
              </div>

              <div style={{ display: "grid", gridTemplateColumns: "minmax(0, 1fr) minmax(0, 1fr)", gap: 6 }}>
                <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)", minWidth: 0 }}>
                  UW Kimliği
                  <input
                    value={selectedZone.id}
                    onChange={(e) => {
                      const cleaned = e.target.value.toLowerCase().replace(/[^a-z0-9_]/g, "");
                      if (cleaned && !allZones.some((z) => z.id === cleaned && z.id !== selectedZone.id)) {
                        onUpdateSelectedZone({ id: cleaned });
                      }
                    }}
                    className="uw-input mono"
                    style={{
                      width: "100%",
                      height: 26,
                      fontSize: "var(--fs-sm)",
                      borderColor: isValidUwIdent(selectedZone.id) ? undefined : "var(--error)",
                    }}
                  />
                </label>
                <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)", minWidth: 0 }}>
                  Etiket
                  <input
                    value={selectedZone.label}
                    onChange={(e) => onUpdateSelectedZone({ label: e.target.value })}
                    className="uw-input"
                    style={{ width: "100%", height: 26, fontSize: "var(--fs-sm)" }}
                  />
                </label>
              </div>

              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
                <div style={{ display: "flex", gap: 5 }}>
                  {ZONE_COLORS.map((c) => (
                    <button
                      key={c}
                      type="button"
                      aria-label={`Renk ${c}`}
                      onClick={() => onUpdateSelectedZone({ color: c })}
                      style={{
                        width: 17,
                        height: 17,
                        borderRadius: 3,
                        background: c,
                        border: selectedZone.color === c ? "2px solid var(--text-strong)" : "1px solid rgba(0,0,0,0.3)",
                        padding: 0,
                        cursor: "pointer",
                      }}
                    />
                  ))}
                </div>
                {selectedZone.kind === "circle" && (
                  <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                    r=
                    <input
                      type="number"
                      min={0.5}
                      step={0.5}
                      value={selectedZone.radius}
                      onChange={(e) => {
                        const r = Number.parseFloat(e.target.value);
                        if (Number.isFinite(r) && r > 0) onUpdateSelectedZone({ radius: round2(r) });
                      }}
                      className="uw-input mono"
                      style={{ width: 62, height: 24, fontSize: "var(--fs-sm)" }}
                    />
                  </label>
                )}
                {selectedZone.kind === "route" && (
                  <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)", color: "var(--text)" }}>
                    <input
                      type="checkbox"
                      checked={selectedZone.looping}
                      onChange={(e) => onUpdateSelectedZone({ looping: e.target.checked })}
                    />
                    Döngüsel
                  </label>
                )}
              </div>

              {zoneAnalytics && (
                <div
                  style={{
                    padding: "7px 8px",
                    background: "var(--bg)",
                    border: "1px solid var(--border)",
                    borderRadius: "var(--radius-control)",
                    fontSize: "var(--fs-sm)",
                    display: "flex",
                    flexDirection: "column",
                    gap: 5,
                  }}
                >
                  {zoneAnalytics.kind === "route" ? (
                    <div style={{ display: "flex", justifyContent: "space-between", color: "var(--muted)" }}>
                      <span>Uzunluk ({zoneAnalytics.segments} segment)</span>
                      <span className="mono" style={{ color: "var(--text)" }}>
                        {zoneAnalytics.length.toFixed(1)} br
                      </span>
                    </div>
                  ) : (
                    <>
                      <div style={{ display: "flex", justifyContent: "space-between", color: "var(--muted)" }}>
                        <span>Alan · İçindeki yerleşimler</span>
                        <span className="mono" style={{ color: "var(--text)" }}>
                          {zoneAnalytics.area.toFixed(0)} br² · {zoneAnalytics.inside.length}
                        </span>
                      </div>
                      {zoneAnalytics.inside.length > 0 && (
                        <div style={{ display: "flex", flexWrap: "wrap", gap: 4, maxHeight: 68, overflowY: "auto" }}>
                          {zoneAnalytics.inside.slice(0, 16).map((item) => (
                            <button
                              key={`${item.source}:${item.id}`}
                              type="button"
                              className="uw-badge"
                              style={{ cursor: "pointer", fontSize: "var(--fs-xs)", border: "1px solid var(--border-strong)" }}
                              title={`${item.name} (${item.x.toFixed(1)}, ${item.y.toFixed(1)})`}
                              onClick={() => onFocusWorld(item.x, item.y)}
                            >
                              {item.name}
                            </button>
                          ))}
                        </div>
                      )}
                    </>
                  )}
                </div>
              )}

              <pre
                className="mono"
                style={{
                  margin: 0,
                  padding: "7px 8px",
                  fontSize: "var(--fs-xs)",
                  lineHeight: 1.45,
                  background: "var(--bg)",
                  border: "1px solid var(--border)",
                  borderRadius: "var(--radius-control)",
                  overflowX: "auto",
                  color: "var(--text)",
                }}
              >
                {usageSnippetFor(selectedZone)}
              </pre>

              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  style={{ flex: 1, justifyContent: "center" }}
                  onClick={() => {
                    void copyToClipboard(usageSnippetFor(selectedZone));
                    setCopiedId(selectedZone.id);
                    window.setTimeout(() => setCopiedId((cur) => (cur === selectedZone.id ? null : cur)), 1400);
                  }}
                >
                  <Copy size={12} />
                  {copiedId === selectedZone.id ? "Kopyalandı" : "Örneği Kopyala"}
                </button>
                <button
                  type="button"
                  className="uw-btn uw-btn-primary uw-btn-sm"
                  style={{ flex: 1, justifyContent: "center" }}
                  disabled={exporting || saving}
                  onClick={() => void onExportZones()}
                >
                  <FileCode2 size={12} />
                  UW Yaz
                </button>
              </div>
            </div>
          ) : (
            <div style={{ color: "var(--muted)", fontSize: "var(--fs-md)", lineHeight: 1.6, padding: "8px 2px" }}>
              <div className="uw-heading" style={{ fontSize: "var(--fs-md)", marginBottom: 6 }}>
                Seçili öğe yok
              </div>
              Haritadan veya <strong>Katmanlar</strong> sekmesinden bir mekân veya bölge seçin.
            </div>
          )}
        </div>
      )}
    </div>
  );
}
