// Right rail of the Record Workshop troop form (S06): who uses this troop,
// promotion tree, 64-slot inventory editor with filtered item palette, and
// the full dressed CharacterPreview (S27).

import { useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { ChevronDown, ChevronUp, Plus, Search, Trash2 } from "lucide-react";
import type { TableRecord } from "../../api";
import CharacterPreview from "../character/CharacterPreview";
import {
  itemSummary,
  itemTypeChips,
  itemTypeLabel,
  itemTypeOf,
  upgradeCycle,
} from "./workshopModel";

const smallBtn: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  justifyContent: "center",
  width: 22,
  height: 22,
  padding: 0,
  borderRadius: 3,
  border: "1px solid var(--border)",
  background: "var(--surface)",
  color: "var(--text)",
  cursor: "pointer",
  flexShrink: 0,
};

const sectionTitle: CSSProperties = {
  fontSize: "var(--fs-lg)",
  fontWeight: 600,
  color: "var(--text-strong)",
  margin: "16px 0 10px",
};

function partyStacks(party: TableRecord): string[] {
  const field = party.fields.find((f) => f.name === "stacks");
  if (!field) return [];
  const out: string[] = [];
  const visit = (v: unknown): void => {
    if (Array.isArray(v)) {
      if (v.length > 0 && typeof v[0] === "string") out.push(v[0] as string);
      else for (const item of v) visit(item);
    } else if (v && typeof v === "object") {
      const obj = v as Record<string, unknown>;
      if (Array.isArray(obj.list)) visit(obj.list);
    }
  };
  visit(field.value);
  if (out.length > 0) return out;
  // Fallback: parse bracketed groups from kit text.
  const text = field.text.trim();
  if (text.startsWith("[") && text.endsWith("]")) {
    const inner = text.slice(1, -1);
    const matches = inner.match(/\b(?:trp_)?[a-z0-9_]+\b/g);
    if (matches) return matches.filter((m) => m !== "none");
  }
  return [];
}

export interface TroopRailProps {
  record: TableRecord;
  inventoryIds: string[];
  itemsById: Map<string, TableRecord>;
  allItems: TableRecord[];
  troopsById: Map<string, TableRecord>;
  projectTroops: TableRecord[];
  parties: TableRecord[];
  onAddItem: (id: string) => void;
  onRemoveItem: (index: number) => void;
  onMoveItem: (index: number, delta: number) => void;
  onSelectTroopId: (id: string) => void;
  /** Which page of the troop record to render: inventory + preview, or links. */
  section: "equipment" | "links";
}

export default function TroopRail(props: TroopRailProps) {
  const {
    record,
    inventoryIds,
    itemsById,
    allItems,
    troopsById,
    projectTroops,
    parties,
    onAddItem,
    onRemoveItem,
    onMoveItem,
    onSelectTroopId,
    section,
  } = props;
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [itemSearch, setItemSearch] = useState("");
  const [typeFilter, setTypeFilter] = useState("");
  const [selectedItemIdx, setSelectedItemIdx] = useState<number | null>(null);

  const upgrades = useMemo(() => {
    const map = new Map<string, string[]>();
    for (const r of projectTroops) {
      // For duplicate ids later entries override; project duplicates are flagged.
      const u1 = r.fields.find((f) => f.name === "upgrade_1");
      const u2 = r.fields.find((f) => f.name === "upgrade_2");
      const targets: string[] = [];
      for (const f of [u1, u2]) {
        const raw = f?.text?.trim() || f?.value;
        if (typeof f?.value === "string" && f.value && f.value !== "none") targets.push(f.value);
        else if (f?.value === "none") targets.push("none");
        else if (typeof raw === "string" && raw) targets.push(raw.replace(/^.*\./, ""));
      }
      map.set(r.id, targets);
    }
    // Native troops as well (their upgrades decoded as text/value).
    for (const [id, r] of troopsById) {
      if (!map.has(id)) {
        const targets: string[] = [];
        for (const name of ["upgrade_1", "upgrade_2"]) {
          const f = r.fields.find((x) => x.name === name);
          if (typeof f?.value === "string") targets.push(f.value);
          else if (f?.text) targets.push(f.text.replace(/^.*\./, ""));
        }
        map.set(id, targets);
      }
    }
    return map;
  }, [projectTroops, troopsById]);

  const roots = useMemo(() => {
    const out: Array<{ id: string; record?: TableRecord }> = [];
    for (const [id, targets] of upgrades) {
      if (targets.includes(record.id)) out.push({ id, record: projectTroops.find((r) => r.id === id) ?? troopsById.get(id) });
    }
    return out;
  }, [upgrades, record.id, projectTroops, troopsById]);

  const children = useMemo(() => {
    const out: string[] = [];
    for (const name of ["upgrade_1", "upgrade_2"]) {
      const f = record.fields.find((x) => x.name === name);
      const val = typeof f?.value === "string" ? f.value : f?.text?.trim().replace(/^.*\./, "") ?? "";
      if (val && val !== "none" && val !== "0" && !out.includes(val)) out.push(val);
    }
    return out;
  }, [record]);

  const partyUses = useMemo(() => {
    const out: Array<{ party: string; count: string }> = [];
    for (const p of parties) {
      const ids = partyStacks(p);
      const count = ids.filter((id) => id === record.id).length;
      if (count > 0) out.push({ party: p.id, count: String(count) });
    }
    return out;
  }, [parties, record.id]);

  const cycle = useMemo(() => upgradeCycle(record.id, upgrades), [record.id, upgrades]);

  const itemTypes = useMemo(() => itemTypeChips(allItems), [allItems]);
  const paletteItems = useMemo(() => {
    const needle = itemSearch.trim().toLocaleLowerCase("tr");
    return allItems
      .filter((item) => {
        if (itemTypes.length > 0 && itemSearch.trim() !== "" && !itemTypes.some((c) => c.type === typeFilter)) {
          // still allow free text search across all types
        }
        if (typeFilter && itemTypeOf(item) !== typeFilter) return false;
        if (!needle) return true;
        const nameField = item.fields.find((f) => f.name === "name");
        const name = typeof nameField?.value === "string" ? nameField.value : nameField?.text ?? "";
        return (
          item.id.toLocaleLowerCase("tr").includes(needle) ||
          name.toLocaleLowerCase("tr").includes(needle) ||
          itemTypeLabel(itemTypeOf(item)).toLocaleLowerCase("tr").includes(needle)
        );
      })
      .slice(0, 240);
  }, [allItems, itemSearch, typeFilter, itemTypes]);

  const addFromPalette = (id: string) => {
    onAddItem(id);
  };

  const selectedPaletteItem = selectedItemIdx !== null ? paletteItems[selectedItemIdx] : undefined;

  const renderTroopLink = (rawId: string) => {
    // Upgrade fields hold the kit name (trp_x); records are keyed by the bare id.
    const bare = rawId.replace(/^trp_/, "");
    const id = troopsById.has(rawId) || projectTroops.some((r) => r.id === rawId) ? rawId : bare;
    const exists = troopsById.has(id) || projectTroops.some((r) => r.id === id);
    return (
      <button
        key={id}
        type="button"
        className="uw-btn uw-btn-sm"
        style={{
          height: 22,
          fontSize: "var(--fs-sm)",
          padding: "0 6px",
          color: exists ? "var(--link)" : "var(--error)",
        }}
        title={exists ? "Bu birliği seç" : "Hedef birlik bulunamadı"}
        onClick={() => onSelectTroopId(id)}
        disabled={!exists}
      >
        <span className="mono">{id}</span>
      </button>
    );
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", minHeight: 0, padding: "0 12px 14px", maxWidth: 820 }}>
      {section === "links" ? (<>
      <div style={sectionTitle}>Bu birliği kim kullanıyor</div>
      <div style={{ fontSize: "var(--fs-md)", color: "var(--text)" }}>
        <div style={{ color: "var(--muted)", fontSize: "var(--fs-sm)" }}>Terfi ebeveyni</div>
        {roots.length === 0 ? (
          <div style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>Yok</div>
        ) : (
          roots.map((r) => <div key={r.id}>{renderTroopLink(r.id)}</div>)
        )}
        <div style={{ color: "var(--muted)", fontSize: "var(--fs-sm)", marginTop: 6 }}>
          Partiler (stacks)
        </div>
        {partyUses.length === 0 ? (
          <div style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>Yok</div>
        ) : (
          partyUses.map((u) => (
            <div key={u.party} className="mono" style={{ fontSize: "var(--fs-sm)" }}>
              {u.party} <span style={{ color: "var(--faint)" }}>(x{u.count})</span>
            </div>
          ))
        )}
        <div style={{ color: "var(--muted)", fontSize: "var(--fs-sm)", marginTop: 6 }}>
          Parti şablonları: stacks ham metin
        </div>
        <div className="uw-dev" style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>tipli ilişki üretilemez (!)</div>
      </div>

      <div style={sectionTitle}>Terfi ağacı</div>
      {cycle ? (
        <div className="uw-banner uw-banner-warn" style={{ fontSize: "var(--fs-sm)", padding: "4px 8px" }}>
          Döngü: {cycle.join(" → ")}
        </div>
      ) : null}
      <div style={{ display: "flex", flexWrap: "wrap", gap: 4, alignItems: "center", fontSize: "var(--fs-sm)" }}>
        {roots.length === 0 ? <span style={{ color: "var(--faint)" }}>Kök · </span> : null}
        <span className="uw-badge uw-badge-accent mono">{record.id}</span>
        {children.length > 0 ? <span style={{ color: "var(--muted)" }}>→</span> : null}
        {children.map((id) => (
          <span key={id}>{renderTroopLink(id)}</span>
        ))}
      </div>

      </>) : (<div style={{ display: "grid", gridTemplateColumns: "minmax(0, 1fr) 300px", gap: 24, alignItems: "start" }}><div>
      <div style={{ ...sectionTitle, display: "flex", alignItems: "center", gap: 6 }}>
        <span>Envanter ({inventoryIds.length}/64)</span>
        <span style={{ flex: 1 }} />
        <button
          type="button"
          className={paletteOpen ? "uw-btn uw-btn-primary uw-btn-sm" : "uw-btn uw-btn-sm"}
          style={{ height: 22, fontSize: "var(--fs-sm)", padding: "0 7px" }}
          onClick={() => setPaletteOpen((v) => !v)}
        >
          <Plus size={12} /> Eşya Ekle
        </button>
      </div>

      {paletteOpen ? (
        <div
          style={{
            border: "1px solid var(--border)",
            borderRadius: 4,
            background: "var(--surface-subtle)",
            padding: 8,
            marginBottom: 8,
            display: "flex",
            flexDirection: "column",
            gap: 6,
          }}
        >
          <div className="uw-search" style={{ height: 26 }}>
            <Search size={12} color="var(--faint)" />
            <input
              value={itemSearch}
              onChange={(e) => {
                setItemSearch(e.target.value);
                setSelectedItemIdx(null);
              }}
              placeholder="Eşya ara: ad / id / tür..."
              onKeyDown={(e) => {
                if (e.key === "Enter" && selectedPaletteItem) {
                  e.preventDefault();
                  addFromPalette(selectedPaletteItem.id);
                }
              }}
            />
          </div>
          <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
            <button
              type="button"
              className={`uw-pill ${typeFilter === "" ? "active" : ""}`}
              style={{ height: 21, fontSize: "var(--fs-xs)" }}
              onClick={() => {
                setTypeFilter("");
                setSelectedItemIdx(null);
              }}
            >
              Tümü
            </button>
            {itemTypes.map((c) => (
              <button
                key={c.type}
                type="button"
                className={`uw-pill ${typeFilter === c.type ? "active" : ""}`}
                style={{ height: 21, fontSize: "var(--fs-xs)" }}
                onClick={() => {
                  setTypeFilter(typeFilter === c.type ? "" : c.type);
                  setSelectedItemIdx(null);
                }}
              >
                {c.label}
              </button>
            ))}
          </div>
          <div style={{ maxHeight: 190, overflow: "auto", border: "1px solid var(--border)", borderRadius: 3 }}>
            {paletteItems.length === 0 ? (
              <div style={{ padding: 8, color: "var(--faint)", fontSize: "var(--fs-sm)" }}>Eşleşen eşya yok.</div>
            ) : (
              paletteItems.map((item, idx) => (
                <div
                  key={`${item.file}:${item.line}:${item.id}`}
                  role="button"
                  tabIndex={0}
                  className={`uw-list-row ${selectedItemIdx === idx ? "selected" : ""}`}
                  title={`${item.id} — çift tık veya Enter ile ekle`}
                  onClick={() => setSelectedItemIdx(idx)}
                  onDoubleClick={() => addFromPalette(item.id)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      if (e.ctrlKey || e.metaKey) addFromPalette(item.id);
                      else if (selectedItemIdx !== null) addFromPalette(paletteItems[selectedItemIdx]!.id);
                    }
                  }}
                >
                  <div style={{ display: "flex", flexDirection: "column", minWidth: 0, flex: 1 }}>
                    <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)" }}>{item.id}</span>
                    <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {itemSummary(item) || "—"}
                    </span>
                  </div>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    style={{ height: 21, fontSize: "var(--fs-xs)", padding: "0 6px" }}
                    onClick={(e) => {
                      e.stopPropagation();
                      addFromPalette(item.id);
                    }}
                  >
                    Ekle
                  </button>
                </div>
              ))
            )}
          </div>
          <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
            Çift tık / Enter / Ctrl+Enter: seçili eşyayı envanterin sonuna ekler.
          </div>
        </div>
      ) : null}

      <div style={{ border: "1px solid var(--border)", borderRadius: 3, overflow: "hidden" }}>
        {inventoryIds.length === 0 ? (
          <div style={{ padding: "8px 10px", fontSize: "var(--fs-sm)", color: "var(--faint)" }}>Envanter boş.</div>
        ) : (
          inventoryIds.map((id, idx) => {
            const item = itemsById.get(id);
            return (
              <div
                key={`${id}:${idx}`}
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 5,
                  padding: "4px 6px",
                  borderBottom: idx === inventoryIds.length - 1 ? "none" : "1px solid var(--border)",
                  background: selectedItemIdx === idx ? "var(--row-selected, rgba(80,140,255,0.12))" : "transparent",
                }}
                onClick={() => setSelectedItemIdx(idx)}
              >
                <span className="uw-num" style={{ width: 18, textAlign: "right", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                  {idx + 1}
                </span>
                <div style={{ display: "flex", flexDirection: "column", minWidth: 0, flex: 1 }} title={id}>
                  <span
                    style={{
                      fontSize: "var(--fs-md)",
                      fontWeight: 500,
                      color: item ? "var(--text-strong)" : "var(--error)",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {(() => {
                      const nf = item?.fields.find((f) => f.name === "name");
                      const name = typeof nf?.value === "string" ? nf.value : "";
                      return name || id;
                    })()}
                  </span>
                  <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {item ? itemSummary(item) || "—" : "eşya bulunamadı"}
                  </span>
                </div>
                <button
                  type="button"
                  aria-label="yukarı taşı"
                  title="Yukarı taşı (Alt+↑)"
                  style={smallBtn}
                  disabled={idx === 0}
                  onClick={(e) => {
                    e.stopPropagation();
                    onMoveItem(idx, -1);
                  }}
                >
                  <ChevronUp size={12} />
                </button>
                <button
                  type="button"
                  aria-label="aşağı taşı"
                  title="Aşağı taşı (Alt+↓)"
                  style={smallBtn}
                  disabled={idx === inventoryIds.length - 1}
                  onClick={(e) => {
                    e.stopPropagation();
                    onMoveItem(idx, 1);
                  }}
                >
                  <ChevronDown size={12} />
                </button>
                <button
                  type="button"
                  aria-label="envanterden çıkar"
                  title="Envanterden çıkar"
                  style={smallBtn}
                  onClick={(e) => {
                    e.stopPropagation();
                    onRemoveItem(idx);
                  }}
                >
                  <Trash2 size={12} />
                </button>
              </div>
            );
          })
        )}
      </div>

      </div>
      <div>
      <div style={sectionTitle}>Görünüm</div>
      <CharacterPreview record={record} inventoryIds={inventoryIds} itemsById={itemsById} compact />
      </div></div>)}
    </div>
  );
}
