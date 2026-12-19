// Troops page, "Terfi ağacı" view: a faction's troop lines on a blueprint
// sheet (parchment in the UWLANG theme). Click a troop to open it.

import { useMemo, type ReactNode } from "react";
import { Sword } from "lucide-react";
import SearchSelect from "../../components/SearchSelect";
import { layoutUpgradeTree, type TreeTroop, type TroopRole } from "./upgradeTree";

const COL = 220;
const ROW = 104;
const NODE_W = 150;
const MEDAL = 60;
const PAD_X = 48;
const PAD_Y = 40;

function RoleGlyph({ role, size = 26 }: { role: TroopRole; size?: number }) {
  if (role === "infantry") return <Sword size={size} strokeWidth={1.6} />;
  const common = {
    width: size,
    height: size,
    viewBox: "0 0 24 24",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.6,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
  };
  if (role === "archer") {
    return (
      <svg {...common} aria-hidden>
        <path d="M7 3c8 3 8 15 0 18" />
        <path d="M7 3v18" />
        <path d="M3 12h16" />
        <path d="M16 9l3 3-3 3" />
      </svg>
    );
  }
  return (
    <svg {...common} aria-hidden>
      <path d="M8 21l1.5-7L6 11l2-5 4-3 4 1 3 4-1 2.5-3-1-1 4.5 2 7" />
      <path d="M12 3l1-2" />
      <circle cx="14.5" cy="6.5" r="0.6" fill="currentColor" />
    </svg>
  );
}

const ROLE_LABEL: Record<TroopRole, string> = { infantry: "Piyade", archer: "Okçu", cavalry: "Atlı" };

export interface UpgradeTreeViewProps {
  troops: TreeTroop[];
  faction: string;
  factionOptions: Array<{ value: string; label: string; sublabel?: string }>;
  selectedKey: string | null;
  onFaction: (faction: string) => void;
  /** Click: show the troop in the side viewport. */
  onSelect: (key: string) => void;
  /** Double click or "Aç": open the troop's page. */
  onOpen: (key: string) => void;
  /** Live 3D view of the selected troop, shown beside the tree. */
  preview?: ReactNode;
  /** Portrait images (data URLs) by troop key. */
  portraits?: Record<string, string>;
  /** Draw portraits for every troop in the tree, one after another. */
  onDrawPortraits?: (keys: string[]) => void;
  /** Troops still waiting for a portrait while drawing runs. */
  drawingLeft?: number;
}

export default function UpgradeTreeView({ troops, faction, factionOptions, selectedKey, onFaction, onSelect, onOpen, preview, portraits = {}, onDrawPortraits, drawingLeft = 0 }: UpgradeTreeViewProps) {
  const layout = useMemo(() => layoutUpgradeTree(troops, faction), [troops, faction]);
  const pos = useMemo(() => {
    const m = new Map<string, { x: number; y: number }>();
    for (const n of layout.nodes) m.set(n.troop.id, { x: PAD_X + n.depth * COL, y: PAD_Y + n.row * ROW });
    return m;
  }, [layout]);
  const width = PAD_X * 2 + Math.max(0, layout.depth - 1) * COL + NODE_W;
  const height = PAD_Y * 2 + Math.max(0, layout.rows - 1) * ROW + MEDAL + 48;
  const factionsWithTrees = useMemo(() => {
    const has = new Set(troops.filter((t) => t.upgrades.some((u) => u && u !== "none")).map((t) => t.faction));
    return factionOptions.filter((o) => has.has(o.value));
  }, [troops, factionOptions]);

  return (
    <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
      <div className="uw-tree-bar">
        <div style={{ width: 260 }}>
          <SearchSelect value={faction} onChange={onFaction} height={28} searchPlaceholder="Fraksiyon ara..." options={factionsWithTrees} />
        </div>
        {onDrawPortraits && layout.nodes.length > 0 ? (
          drawingLeft > 0 ? (
            <button type="button" className="uw-btn" onClick={() => onDrawPortraits([])} title="Portre çizmeyi durdur">
              Portreler çiziliyor… {drawingLeft} kaldı · Durdur
            </button>
          ) : (
            <button
              type="button"
              className="uw-btn"
              title="Her birliği sağdaki 3B görünümde sırayla çizip resmini madalyonuna koyar"
              onClick={() => onDrawPortraits(layout.nodes.map((n) => n.troop.key).filter((k) => !portraits[k]))}
            >
              Portreleri çiz
            </button>
          )
        ) : null}
        <span style={{ flex: 1 }} />
        {(Object.keys(ROLE_LABEL) as TroopRole[]).map((r) => (
          <span key={r} className="uw-tree-legend">
            <RoleGlyph role={r} size={15} /> {ROLE_LABEL[r]}
          </span>
        ))}
      </div>
      <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
      <div className="uw-blueprint" style={{ flex: 1, minWidth: 0, overflow: "auto", position: "relative" }}>
        {layout.nodes.length === 0 ? (
          <div className="uw-tree-empty">Bu fraksiyonda terfi eden birlik yok.</div>
        ) : (
          <div style={{ position: "relative", width, height, minWidth: "100%" }}>
            <svg width={width} height={height} style={{ position: "absolute", inset: 0 }} aria-hidden>
              {layout.edges.map((e) => {
                const a = pos.get(e.from);
                const b = pos.get(e.to);
                if (!a || !b) return null;
                const y1 = a.y + MEDAL / 2;
                const y2 = b.y + MEDAL / 2;
                const x1 = a.x + NODE_W / 2 + MEDAL / 2 + 6;
                const x2 = b.x + NODE_W / 2 - MEDAL / 2 - 6;
                const mx = (x1 + x2) / 2;
                return <path key={`${e.from}>${e.to}`} className="uw-tree-edge" d={`M${x1} ${y1}H${mx}V${y2}H${x2}`} />;
              })}
            </svg>
            {layout.nodes.map((n) => {
              const p = pos.get(n.troop.id)!;
              const t = n.troop;
              return (
                <button
                  key={t.id}
                  type="button"
                  className={`uw-tree-node${t.isNative ? "" : " mine"}${selectedKey === t.key ? " selected" : ""}`}
                  style={{ left: p.x, top: p.y, width: NODE_W }}
                  title={`${t.name} · ${t.id} · ${ROLE_LABEL[t.role]}${t.isNative ? "" : " · projende"}`}
                  onClick={() => onSelect(t.key)}
                  onDoubleClick={() => onOpen(t.key)}
                >
                  <span className={portraits[t.key] ? "uw-tree-medal has-portrait" : "uw-tree-medal"} style={{ width: MEDAL, height: MEDAL }}>
                    {portraits[t.key] ? (
                      <>
                        <img src={portraits[t.key]} alt="" draggable={false} />
                        <span className="uw-tree-role-pip">
                          <RoleGlyph role={t.role} size={11} />
                        </span>
                      </>
                    ) : (
                      <RoleGlyph role={t.role} />
                    )}
                  </span>
                  <span className="uw-tree-name">{t.name}</span>
                  {t.level !== null ? <span className="uw-tree-level">Seviye {t.level}</span> : null}
                </button>
              );
            })}
          </div>
        )}
      </div>
      {preview ? <aside className="uw-tree-preview">{preview}</aside> : null}
      </div>
    </div>
  );
}
