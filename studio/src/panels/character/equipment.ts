// Pure equipment-plan logic for the S27 character preview.
//
// Reads the kit/record schema shapes (`TableRecord` fields: items.toml,
// troops.toml, skins.toml) and produces a deterministic dressing plan:
// which inventory items fill which equipment slot, which skin / armor layers
// stay visible, and which mesh is bound to which skeleton bone. No DOM and no
// runtime Tauri imports here, so `equipment.test.ts` runs under plain Node.
//
// Slot order and item types come from the kit headers (header_items.py:
// `ek_head`, `ek_body`, `ek_foot`, `ek_gloves`, `ek_item_0..3`, `ek_horse`;
// `itp_type_*` = low byte 0x1..0x14). Native names (man/woman, skel_human,
// bone names) are never invented here: skins records and BRF skeletons are
// data, and missing data produces a plain Turkish message instead of a guess.

import type { TableField, TableRecord } from "../../api";

export type EquipSlotId =
  | "head"
  | "body"
  | "foot"
  | "gloves"
  | "item0"
  | "item1"
  | "item2"
  | "item3"
  | "horse";

export const EQUIP_SLOT_ORDER: EquipSlotId[] = [
  "head",
  "body",
  "foot",
  "gloves",
  "item0",
  "item1",
  "item2",
  "item3",
  "horse",
];

export const EQUIP_SLOT_LABELS: Record<EquipSlotId, string> = {
  head: "Baş (Kask)",
  body: "Gövde (Zırh)",
  foot: "Ayak (Çizme)",
  gloves: "Eller (Eldiven)",
  item0: "Silah 1",
  item1: "Silah 2",
  item2: "Silah 3",
  item3: "Silah 4",
  horse: "At",
};

const ARMOR_SLOT_FOR_TYPE: Record<string, EquipSlotId> = {
  itp_type_head_armor: "head",
  itp_type_body_armor: "body",
  itp_type_foot_armor: "foot",
  itp_type_hand_armor: "gloves",
  itp_type_horse: "horse",
  itp_type_animal: "horse",
};

export const WEAPON_TYPES: ReadonlySet<string> = new Set([
  "itp_type_one_handed_wpn",
  "itp_type_two_handed_wpn",
  "itp_type_polearm",
  "itp_type_shield",
  "itp_type_bow",
  "itp_type_crossbow",
  "itp_type_thrown",
  "itp_type_pistol",
  "itp_type_musket",
  "itp_type_arrows",
  "itp_type_bolts",
  "itp_type_bullets",
]);

const MELEE_TYPES: ReadonlySet<string> = new Set([
  "itp_type_one_handed_wpn",
  "itp_type_two_handed_wpn",
  "itp_type_polearm",
]);

const RANGED_TYPES: ReadonlySet<string> = new Set([
  "itp_type_bow",
  "itp_type_crossbow",
  "itp_type_thrown",
  "itp_type_pistol",
  "itp_type_musket",
]);

const AMMO_TYPES: ReadonlySet<string> = new Set([
  "itp_type_arrows",
  "itp_type_bolts",
  "itp_type_bullets",
]);

/** Kit item type names (header_items.py:13-32) with Turkish UI labels. */
export const ITEM_TYPE_LABELS: Record<string, string> = {
  itp_type_horse: "At",
  itp_type_one_handed_wpn: "Tek El Silah",
  itp_type_two_handed_wpn: "İki El Silah",
  itp_type_polearm: "Mızrak",
  itp_type_arrows: "Ok",
  itp_type_bolts: "Cıvata",
  itp_type_shield: "Kalkan",
  itp_type_bow: "Yay",
  itp_type_crossbow: "Arbalet",
  itp_type_thrown: "Atma Silahı",
  itp_type_goods: "Ticari Mal",
  itp_type_head_armor: "Baş Zırhı",
  itp_type_body_armor: "Gövde Zırhı",
  itp_type_foot_armor: "Ayak Zırhı",
  itp_type_hand_armor: "El Zırhı",
  itp_type_pistol: "Tabanca",
  itp_type_musket: "Tüfek",
  itp_type_bullets: "Mermi",
  itp_type_animal: "Hayvan",
  itp_type_book: "Kitap",
};

/** `itp_type_*` numeric values from header_items.py:13-32 (fallback when a
 * record only carries a numeric flag word). */
const TYPE_BY_CODE: Record<number, string> = {
  0x01: "itp_type_horse",
  0x02: "itp_type_one_handed_wpn",
  0x03: "itp_type_two_handed_wpn",
  0x04: "itp_type_polearm",
  0x05: "itp_type_arrows",
  0x06: "itp_type_bolts",
  0x07: "itp_type_shield",
  0x08: "itp_type_bow",
  0x09: "itp_type_crossbow",
  0x0a: "itp_type_thrown",
  0x0b: "itp_type_goods",
  0x0c: "itp_type_head_armor",
  0x0d: "itp_type_body_armor",
  0x0e: "itp_type_foot_armor",
  0x0f: "itp_type_hand_armor",
  0x10: "itp_type_pistol",
  0x11: "itp_type_musket",
  0x12: "itp_type_bullets",
  0x13: "itp_type_animal",
  0x14: "itp_type_book",
};

export function itemTypeLabel(typeName: string): string {
  if (!typeName) return "Tür seçilmedi";
  return ITEM_TYPE_LABELS[typeName] ?? typeName.replace("itp_type_", "Tür: ");
}

// --- small record/kit-text helpers ----------------------------------------

function asRecordObject(value: unknown): Record<string, unknown> | null {
  if (value && typeof value === "object" && !Array.isArray(value)) {
    return value as Record<string, unknown>;
  }
  return null;
}

export function fieldOf(record: TableRecord | null | undefined, name: string): TableField | undefined {
  return record?.fields.find((f) => f.name === name);
}

/** Split a kit text list on top-level commas (keeps nested brackets/strings). */
export function splitTopLevel(s: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let inStr = false;
  let esc = false;
  let cur = "";
  for (const ch of s) {
    if (inStr) {
      cur += ch;
      if (esc) esc = false;
      else if (ch === "\\") esc = true;
      else if (ch === '"') inStr = false;
      continue;
    }
    if (ch === '"') {
      inStr = true;
      cur += ch;
    } else if (ch === "(" || ch === "[" || ch === "{") {
      depth += 1;
      cur += ch;
    } else if (ch === ")" || ch === "]" || ch === "}") {
      depth = Math.max(0, depth - 1);
      cur += ch;
    } else if (ch === "," && depth === 0) {
      parts.push(cur);
      cur = "";
    } else {
      cur += ch;
    }
  }
  if (cur.trim() !== "") parts.push(cur);
  return parts;
}

function unquote(s: string): string {
  const t = s.trim();
  if (t.length >= 2 && t.startsWith('"') && t.endsWith('"')) {
    return t.slice(1, -1);
  }
  return t;
}

/** Names of a `flags:` field's set, from decoded JSON or kit text. */
export function flagNamesOf(field: TableField | undefined): string[] {
  if (!field) return [];
  const fromUnknown = (value: unknown): string[] | null => {
    if (typeof value === "string") return [value];
    if (Array.isArray(value)) {
      const names: string[] = [];
      for (const item of value) {
        if (typeof item === "string") names.push(item);
        else if (Array.isArray(item)) names.push(...(fromUnknown(item) ?? []));
        else if (item && typeof item === "object") {
          const obj = item as Record<string, unknown>;
          if (Array.isArray(obj.list)) {
            names.push(...(fromUnknown(obj.list) ?? []));
            continue;
          }
          const keys = Object.keys(obj);
          if (keys.length === 1 && keys[0] !== "rest") names.push(keys[0] as string);
        }
      }
      return names;
    }
    const obj = asRecordObject(value);
    if (obj && Array.isArray(obj.list)) return fromUnknown(obj.list);
    return null;
  };
  const direct = fromUnknown(field.value);
  if (direct && direct.length > 0) return direct;
  const text = field.text.trim();
  if (text.startsWith("[") && text.endsWith("]")) {
    const names: string[] = [];
    for (const item of splitTopLevel(text.slice(1, -1))) {
      const name = item.trim();
      if (!name || name.startsWith("{")) continue;
      names.push(name);
    }
    return names;
  }
  return [];
}

/** Numeric flag word for `flags:` fields when the record only carries text
 * or a decoded number; `null` when only names are available. */
function flagsNumeric(field: TableField | undefined): bigint | null {
  if (!field) return null;
  if (typeof field.value === "number" && Number.isSafeInteger(field.value)) {
    return BigInt(field.value);
  }
  if (typeof field.value === "string" && /^\d+$/.test(field.value.trim())) {
    return BigInt(field.value.trim());
  }
  const text = field.text.trim();
  if (/^\d+$/.test(text)) return BigInt(text);
  return null;
}

export function itemFlagNames(item: TableRecord): Set<string> {
  const flags = fieldOf(item, "item_flags");
  const set = new Set(flagNamesOf(flags));
  const text = flags?.text ?? "";
  const re = /itp_[a-z_]+/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text)) !== null) set.add(m[0]);
  return set;
}

export function itemTypeOfRecord(item: TableRecord): string {
  const flags = fieldOf(item, "item_flags");
  const names = flagNamesOf(flags);
  const fromNames = names.find((n) => n.startsWith("itp_type_"));
  if (fromNames) return fromNames;
  const numeric = flagsNumeric(flags);
  if (numeric !== null) {
    const code = Number(numeric & 0xffn);
    return TYPE_BY_CODE[code] ?? "";
  }
  const match = /itp_type_[a-z_]+/.exec(flags?.text ?? "");
  return match ? match[0] : "";
}

export function itemNameOf(item: TableRecord): string {
  const f = fieldOf(item, "name");
  if (typeof f?.value === "string" && f.value.trim()) return f.value.trim();
  if (f?.text) {
    const t = unquote(f.text.replace(/^.*?:\s*/, ""));
    if (t) return t;
  }
  return item.id;
}

export function troopNameOf(record: TableRecord): string {
  const f = fieldOf(record, "name");
  if (typeof f?.value === "string" && f.value.trim()) return f.value.trim();
  if (f?.text) return unquote(f.text);
  return record.id;
}

export function troopIsFemale(record: TableRecord | null): boolean {
  if (!record) return false;
  const flags = fieldOf(record, "troop_flags");
  if (flagNamesOf(flags).includes("tf_female")) return true;
  const num = flagsNumeric(flags);
  if (num !== null) return (num & 1n) === 1n;
  return /\btf_female\b/.test(flags?.text ?? "");
}

/** Refs of a `list:ref:*` field (ids), from decoded JSON or kit text. */
export function parseRefList(field: TableField | undefined): string[] {
  if (!field) return [];
  const collect = (v: unknown, out: string[]): void => {
    if (typeof v === "string") out.push(v);
    else if (Array.isArray(v)) for (const item of v) collect(item, out);
    else {
      const obj = asRecordObject(v);
      if (obj && Array.isArray(obj.list)) collect(obj.list, out);
      else if (obj) {
        for (const [key, inner] of Object.entries(obj)) {
          if (key === "rest") continue;
          if (typeof inner === "number" || typeof inner === "string" || typeof inner === "boolean") {
            out.push(key);
          }
        }
      }
    }
  };
  const out: string[] = [];
  collect(field.value, out);
  if (out.length > 0) return out;
  const text = field.text.trim();
  if (text.startsWith("[") && text.endsWith("]")) {
    return splitTopLevel(text.slice(1, -1))
      .map((part) => unquote(part.trim().replace(/^[("'\[]+/, "").replace(/["')\]]+$/, "")))
      .filter((s) => s.length > 0);
  }
  return [];
}

export function troopInventoryIds(record: TableRecord | null): string[] {
  return parseRefList(fieldOf(record, "inventory"));
}

/** List of plain strings (`skins.hair_meshes`, `beard_meshes`, ...). */
export function stringListOf(field: TableField | undefined): string[] {
  if (!field) return [];
  const out: string[] = [];
  const walk = (v: unknown): void => {
    if (typeof v === "string") out.push(v);
    else if (Array.isArray(v)) for (const item of v) walk(item);
    else {
      const obj = asRecordObject(v);
      if (obj && Array.isArray(obj.list)) walk(obj.list);
    }
  };
  walk(field.value);
  if (out.length > 0) return out.filter((s) => s.trim() !== "");
  const text = field.text.trim();
  if (text.startsWith("[") && text.endsWith("]")) {
    return splitTopLevel(text.slice(1, -1))
      .map((p) => unquote(p.trim()))
      .filter((s) => s.length > 0);
  }
  return [];
}

export function stringFieldOf(record: TableRecord | null, name: string): string {
  const f = fieldOf(record, name);
  if (!f) return "";
  if (typeof f.value === "string" && f.value.trim() !== "") return f.value.trim();
  if (f.text.trim() !== "") {
    // Text may still be quoted kit text for a plain text field.
    return unquote(f.text.trim());
  }
  return "";
}

export interface MeshRow {
  name: string;
  value: string;
}

/** Rows decoded from the DTO value (`{list: [[name, value], ...]}`) or kit text. */
export function parseTupleRows(field: TableField | undefined): MeshRow[] {
  if (!field) return [];
  const out: MeshRow[] = [];
  const walk = (v: unknown): void => {
    if (Array.isArray(v)) {
      if (v.length >= 2 && typeof v[0] === "string") {
        const raw = v[1];
        const value = typeof raw === "number" || typeof raw === "string" ? String(raw) : "0";
        out.push({ name: v[0], value });
        return;
      }
      for (const item of v) walk(item);
      return;
    }
    const obj = asRecordObject(v);
    if (obj && Array.isArray(obj.list)) walk(obj.list);
  };
  walk(field.value);
  if (out.length > 0) return out.filter((r) => r.name.trim() !== "");
  const t = field.text.trim();
  if (!t.startsWith("[") || !t.endsWith("]")) return [];
  const inner = t.slice(1, -1).trim();
  if (!inner) return [];
  for (const part of splitTopLevel(inner)) {
    let s = part.trim();
    if (!s) continue;
    if (s.startsWith("(") && s.endsWith(")")) s = s.slice(1, -1);
    const fields = splitTopLevel(s);
    const rawName = (fields[0] ?? "").trim();
    if (!rawName) continue;
    out.push({ name: unquote(rawName), value: (fields[1] ?? "0").trim() || "0" });
  }
  return out;
}

/** First mesh row is the default item mesh (module_items.py:3.1-3.2 comment:
 * modifier-specific rows and carry/flying meshes follow it). */
export function defaultItemMesh(item: TableRecord): string | null {
  const rows = parseTupleRows(fieldOf(item, "meshes"));
  if (rows.length === 0) return null;
  const first = rows[0].name.trim();
  return first || null;
}

export function defaultItemMeshModifierBits(item: TableRecord): string {
  const rows = parseTupleRows(fieldOf(item, "meshes"));
  return rows[0]?.value ?? "0";
}

// --- skins -----------------------------------------------------------------

export interface SkinParts {
  id: string;
  bodyMesh: string;
  calfMesh: string;
  handMesh: string;
  headMesh: string;
  hairMeshes: string[];
  beardMeshes: string[];
  skeletonName: string;
  scale: number;
}

export function readSkinParts(skin: TableRecord): SkinParts {
  const scaleField = fieldOf(skin, "scale");
  let scale = 1;
  if (typeof scaleField?.value === "number" && Number.isFinite(scaleField.value)) {
    scale = scaleField.value > 100 ? scaleField.value / 1000 : scaleField.value;
  } else if (scaleField?.text && /^\d+$/.test(scaleField.text.trim())) {
    const n = Number(scaleField.text.trim());
    scale = n > 100 ? n / 1000 : n;
  }
  if (!(scale > 0.05) || scale > 20) scale = 1;
  return {
    id: skin.id,
    bodyMesh: stringFieldOf(skin, "body_mesh"),
    calfMesh: stringFieldOf(skin, "calf_mesh"),
    handMesh: stringFieldOf(skin, "hand_mesh"),
    headMesh: stringFieldOf(skin, "head_mesh"),
    hairMeshes: stringListOf(fieldOf(skin, "hair_meshes")),
    beardMeshes: stringListOf(fieldOf(skin, "beard_meshes")),
    skeletonName: stringFieldOf(skin, "skeleton_name"),
    scale,
  };
}

/** Pick the skin record: `woman` for tf_female troops, else `man`, falling
 * back to the first available skins record (ids are kit data: the Native
 * module_skins.py declares `man` and `woman`). */
export function skinRecordFor(skins: TableRecord[], female: boolean): TableRecord | null {
  if (skins.length === 0) return null;
  const wantedId = female ? "woman" : "man";
  const exact = skins.find((s) => s.id === wantedId);
  if (exact) return exact;
  const lower = skins.find((s) => s.id.toLowerCase() === wantedId);
  if (lower) return lower;
  return skins[0] ?? null;
}

// --- plan model ------------------------------------------------------------

export type SkeletonKind = "human" | "horse";

export type BindingSpec =
  | { kind: "skinned-or-static"; skeleton: SkeletonKind }
  | { kind: "skinned-or-local"; skeleton: SkeletonKind; bone: string }
  | { kind: "local"; skeleton: SkeletonKind; bone: string }
  | { kind: "mirror"; skeleton: SkeletonKind; bone: string; fromKey: string };

export interface MeshRequest {
  key: string;
  layer: "skin" | "equip";
  label: string;
  itemId: string | null;
  meshName: string;
  binding: BindingSpec;
  mirroredFrom?: string;
}

export interface EquipSlotState {
  slot: EquipSlotId;
  label: string;
  selectedIndex: number | null;
  selectedItemId: string | null;
  selectedName: string;
  selectedItemType: string;
  selectedTypeLabel: string;
  autoIndex: number | null;
  candidates: number[];
  overridden: boolean;
}

export interface EquipOverrideMap {
  [slot: string]: number | null | undefined;
}

export interface ResolvedEquipment {
  slots: EquipSlotState[];
  /** Inventory entries whose item record was not found (Turkish message). */
  unresolved: Array<{ index: number; itemId: string; message: string }>;
  ignoredCount: number;
}

export interface ResolveEquipmentArgs {
  inventoryIds: string[];
  itemsById: Map<string, TableRecord>;
  disabledIndices?: ReadonlySet<number>;
  overrides?: EquipOverrideMap;
}

function slotEntry(
  entries: Array<{ index: number; itemId: string; item: TableRecord; type: string }>,
  slot: EquipSlotId,
  candidates: number[],
  autoIndex: number | null,
  overrides: EquipOverrideMap | undefined,
): EquipSlotState {
  const byIndex = new Map(entries.map((e) => [e.index, e]));
  const hasOverride = overrides !== undefined && Object.prototype.hasOwnProperty.call(overrides, slot);
  let selectedIndex = autoIndex;
  let overridden = false;
  if (hasOverride) {
    const ov = overrides![slot];
    if (ov === null) {
      selectedIndex = null;
      overridden = true;
    } else if (typeof ov === "number" && candidates.includes(ov)) {
      selectedIndex = ov;
      overridden = ov !== autoIndex;
    }
  }
  const picked = selectedIndex !== null ? byIndex.get(selectedIndex) : undefined;
  return {
    slot,
    label: EQUIP_SLOT_LABELS[slot],
    selectedIndex: picked ? picked.index : null,
    selectedItemId: picked ? picked.itemId : null,
    selectedName: picked ? itemNameOf(picked.item) : "",
    selectedItemType: picked ? picked.type : "",
    selectedTypeLabel: picked ? itemTypeLabel(picked.type) : "",
    autoIndex,
    candidates,
    overridden,
  };
}

/** Deterministic auto-equipment from the inventory pool.
 *
 * WarBand troop inventories are pools of alternatives; the engine picks a
 * random compatible set at spawn. The preview picks deterministically:
 * armor slots take the first compatible item in inventory order; weapon
 * slots get (at most) the first shield, the first ranged weapon, its first
 * ammo type and then the first melee weapons in inventory order, so the
 * familiar loadout (bow + arrow + blade + shield) is visible without
 * randomness. The user can override any slot from that slot's candidates. */
export function resolveEquipmentSlots(args: ResolveEquipmentArgs): ResolvedEquipment {
  const { inventoryIds, itemsById, disabledIndices, overrides } = args;
  const entries: Array<{ index: number; itemId: string; item: TableRecord; type: string }> = [];
  const unresolved: ResolvedEquipment["unresolved"] = [];
  let ignoredCount = 0;

  for (let index = 0; index < inventoryIds.length; index++) {
    if (disabledIndices?.has(index)) continue;
    const itemId = inventoryIds[index];
    const item = itemsById.get(itemId);
    if (!item) {
      unresolved.push({
        index,
        itemId,
        message: `Envanter #${index + 1}: '${itemId}' eşya kaydı bulunamadı; bu yuva atlandı.`,
      });
      continue;
    }
    const type = itemTypeOfRecord(item);
    if (!type) {
      ignoredCount += 1;
      continue;
    }
    if (ARMOR_SLOT_FOR_TYPE[type] || WEAPON_TYPES.has(type)) {
      entries.push({ index, itemId, item, type });
    } else {
      ignoredCount += 1;
    }
  }

  const slots: EquipSlotState[] = [];
  for (const slot of EQUIP_SLOT_ORDER) {
    if (slot.startsWith("item")) continue;
    const wanted = slot;
    const matching = entries.filter((e) => ARMOR_SLOT_FOR_TYPE[e.type] === wanted);
    const candidates = matching.map((e) => e.index);
    slots.push(slotEntry(entries, slot, candidates, candidates[0] ?? null, overrides));
  }

  const weaponIndices = entries.filter((e) => WEAPON_TYPES.has(e.type)).map((e) => e.index);
  const weapons = entries.filter((e) => WEAPON_TYPES.has(e.type));
  const chosen = new Set<number>();
  const firstOf = (types: ReadonlySet<string>) => weapons.find((e) => types.has(e.type));
  const shield = firstOf(new Set(["itp_type_shield"]));
  const ranged = firstOf(RANGED_TYPES);
  if (shield) chosen.add(shield.index);
  if (ranged) chosen.add(ranged.index);
  if (ranged) {
    const ammo = firstOf(AMMO_TYPES);
    if (ammo) chosen.add(ammo.index);
  }
  for (const e of weapons) {
    if (chosen.size >= 4) break;
    if (!chosen.has(e.index) && MELEE_TYPES.has(e.type)) chosen.add(e.index);
  }
  for (const e of weapons) {
    if (chosen.size >= 4) break;
    if (!chosen.has(e.index)) chosen.add(e.index);
  }
  const orderedWeapons = [...chosen].sort((a, b) => a - b);
  const autoWeapon = (n: number): number | null => orderedWeapons[n] ?? null;
  for (let n = 0; n < 4; n++) {
    const slot = `item${n}` as EquipSlotId;
    slots.push(slotEntry(entries, slot, weaponIndices, autoWeapon(n), overrides));
  }
  // Keep the documented display order (EQUIP_SLOT_ORDER) regardless of the
  // order above (weapon slots were appended after the armor loop).
  slots.sort((a, b) => EQUIP_SLOT_ORDER.indexOf(a.slot) - EQUIP_SLOT_ORDER.indexOf(b.slot));
  return { slots, unresolved, ignoredCount };
}

// --- bone / mirror helpers -------------------------------------------------

/** Derive the right-side variant of a local-space body mesh name:
 * `m_handL` -> `m_handR`, `leather_gloves_L` -> `leather_gloves_R`,
 * `man_calf_l` -> `man_calf_r`. Returns null when the name has no such
 * convention; callers then mirror the left mesh instead of guessing a name. */
export function deriveRightVariantName(meshName: string): string | null {
  if (meshName.length < 2) return null;
  if (/[a-z0-9_]L$/.test(meshName)) {
    return `${meshName.slice(0, -1)}R`;
  }
  if (meshName.endsWith("_l")) {
    return `${meshName.slice(0, -1)}r`;
  }
  return null;
}

export function attachBoneForItem(item: TableRecord, type: string): { bone: string; hint: string } {
  const flags = itemFlagNames(item);
  if (flags.has("itp_force_attach_left_hand")) {
    return { bone: "item.L", hint: "itp_force_attach_left_hand" };
  }
  if (flags.has("itp_force_attach_right_hand")) {
    return { bone: "item.R", hint: "itp_force_attach_right_hand" };
  }
  if (type === "itp_type_shield" || type === "itp_type_bow") {
    return { bone: "item.L", hint: "sol el (kalkan/yay)" };
  }
  return { bone: "item.R", hint: "sağ el" };
}

// --- full character plan ---------------------------------------------------

export interface CharacterPlanInput extends ResolveEquipmentArgs {
  record: TableRecord | null;
  skins: TableRecord[];
  /** Mesh names known to the resource index; decides whether the right-hand
   * variant mesh exists. `null`/undefined assumes it exists. */
  availableMeshes?: ReadonlySet<string> | null;
  hairIndex?: number;
  beardIndex?: number | null;
  /** Show the base skin body/calf/hand meshes even when armor covers them
   * (preview debugging aid, equivalent to itp_force_show_* for the body). */
  showBaseParts?: boolean;
}

export interface CharacterPlan {
  skinId: string | null;
  skeletonName: string | null;
  scale: number;
  female: boolean;
  requests: MeshRequest[];
  slots: EquipSlotState[];
  warnings: string[];
  errors: string[];
  hiddenLayers: string[];
  unresolved: Array<{ index: number; itemId: string; message: string }>;
  ignoredCount: number;
}

export function buildCharacterPlan(input: CharacterPlanInput): CharacterPlan {
  const warnings: string[] = [];
  const errors: string[] = [];
  const hiddenLayers: string[] = [];
  const requests: MeshRequest[] = [];
  const female = troopIsFemale(input.record);
  const skinRecord = skinRecordFor(input.skins, female);
  const equipment = resolveEquipmentSlots(input);
  const slotBySlot = new Map(equipment.slots.map((s) => [s.slot, s]));
  for (const u of equipment.unresolved) warnings.push(u.message);

  let skinId: string | null = null;
  let skeletonName: string | null = null;
  let scale = 1;
  let skin: SkinParts | null = null;
  if (!skinRecord) {
    errors.push(
      female
        ? "Cilt (skins) kaydı bulunamadı: kadın birliği için 'woman' kaydı yok ve hiç skins kaydı yüklenemedi."
        : "Cilt (skins) kaydı bulunamadı: 'man' kaydı yok ve hiç skins kaydı yüklenemedi.",
    );
  } else {
    skin = readSkinParts(skinRecord);
    skinId = skin.id;
    skeletonName = skin.skeletonName || null;
    scale = skin.scale;
    if (Math.abs(scale - 1) > 0.001) {
      warnings.push(
        `Cilt kaydı '${skin.id}' ölçeği ${scale} (kit: scale); 3B önizleme ölçek dönüşümünü uygulamaz, model 1× gösterilir.`,
      );
    }
    if (!skeletonName) {
      errors.push(`Cilt kaydı '${skin.id}' için skeleton_name boş; iskelet seçilemiyor.`);
    }
  }

  const hasMesh = (name: string): boolean =>
    !input.availableMeshes || input.availableMeshes.has(name);

  const itemOfSlot = (slot: EquipSlotId): TableRecord | null => {
    const st = slotBySlot.get(slot);
    if (!st?.selectedItemId) return null;
    return input.itemsById.get(st.selectedItemId) ?? null;
  };

  // Armor only hides substrate layers when it has a drawable default mesh; a
  // selected item with an empty mesh list produces a warning, not a naked
  // hole where the body/hair used to be.
  const drawableOfSlot = (slot: EquipSlotId): TableRecord | null => {
    const it = itemOfSlot(slot);
    return it && defaultItemMesh(it) ? it : null;
  };
  const bodyItem = drawableOfSlot("body");
  const footItem = drawableOfSlot("foot");
  const glovesItem = drawableOfSlot("gloves");
  const headItem = drawableOfSlot("head");
  const bodyFlags = bodyItem ? itemFlagNames(bodyItem) : new Set<string>();
  const gloveFlags = glovesItem ? itemFlagNames(glovesItem) : new Set<string>();
  const headFlags = headItem ? itemFlagNames(headItem) : new Set<string>();

  const forceShowBase = input.showBaseParts === true;
  const hideBody = !!bodyItem && !bodyFlags.has("itp_force_show_body") && !forceShowBase;
  const hideCalf = !!footItem && !forceShowBase;
  const hideHandL = !!glovesItem && !gloveFlags.has("itp_force_show_left_hand") && !forceShowBase;
  const hideHandR = !!glovesItem && !gloveFlags.has("itp_force_show_right_hand") && !forceShowBase;
  const coversHair =
    !!headItem && (headFlags.has("itp_covers_hair") || !headFlags.has("itp_doesnt_cover_hair"));
  const bodyCoversHair = !!bodyItem && bodyFlags.has("itp_covers_hair");
  const hideHair = !forceShowBase && (coversHair || bodyCoversHair);
  const hideBeard =
    !forceShowBase &&
    !!headItem &&
    (headFlags.has("itp_covers_beard") || !headFlags.has("itp_doesnt_cover_hair"));

  const addLocalPair = (
    baseKey: string,
    layer: "skin" | "equip",
    label: string,
    itemId: string | null,
    leftMesh: string,
    leftBone: string,
    rightBone: string,
  ): void => {
    if (!leftMesh) return;
    const leftKey = `${baseKey}:L`;
    requests.push({
      key: leftKey,
      layer,
      label,
      itemId,
      meshName: leftMesh,
      binding: { kind: "skinned-or-local", skeleton: "human", bone: leftBone },
    });
    const variant = deriveRightVariantName(leftMesh);
    if (variant && hasMesh(variant)) {
      requests.push({
        key: `${baseKey}:R`,
        layer,
        label,
        itemId,
        meshName: variant,
        binding: { kind: "skinned-or-local", skeleton: "human", bone: rightBone },
      });
    } else {
      requests.push({
        key: `${baseKey}:R`,
        layer,
        label,
        itemId,
        meshName: leftMesh,
        mirroredFrom: leftKey,
        binding: { kind: "mirror", skeleton: "human", bone: rightBone, fromKey: leftKey },
      });
    }
  };

  if (skin) {
    // --- base skin layers ---
    if (skin.bodyMesh) {
      if (hideBody) hiddenLayers.push("Gövde zırhı varken ten gövdesi gizlendi (itp_force_show_body yok).");
      else
        requests.push({
          key: "skin:body",
          layer: "skin",
          label: "Ten: gövde",
          itemId: null,
          meshName: skin.bodyMesh,
          binding: { kind: "skinned-or-static", skeleton: "human" },
        });
    } else warnings.push(`Cilt kaydı '${skin.id}': body_mesh boş; gövde mesh'i yok.`);
    if (skin.calfMesh) {
      if (hideCalf) hiddenLayers.push("Ayak zırhı varken ten bacakları gizlendi.");
      else addLocalPair("skin:calf", "skin", "Ten: bacak", null, skin.calfMesh, "calf.L", "calf.R");
    } else warnings.push(`Cilt kaydı '${skin.id}': calf_mesh boş; bacak mesh'i yok.`);
    if (skin.handMesh) {
      if (hideHandL && hideHandR) hiddenLayers.push("El zırhı varken ten elleri gizlendi.");
      if (!hideHandL)
        requests.push({
          key: "skin:hand:L",
          layer: "skin",
          label: "Ten: el (sol)",
          itemId: null,
          meshName: skin.handMesh,
          binding: { kind: "skinned-or-local", skeleton: "human", bone: "hand.L" },
        });
      if (!hideHandR) {
        const variant = deriveRightVariantName(skin.handMesh);
        if (variant && hasMesh(variant)) {
          requests.push({
            key: "skin:hand:R",
            layer: "skin",
            label: "Ten: el (sağ)",
            itemId: null,
            meshName: variant,
            binding: { kind: "skinned-or-local", skeleton: "human", bone: "hand.R" },
          });
        } else {
          requests.push({
            key: "skin:hand:R",
            layer: "skin",
            label: "Ten: el (sağ)",
            itemId: null,
            meshName: skin.handMesh,
            mirroredFrom: "skin:hand:L",
            binding: { kind: "mirror", skeleton: "human", bone: "hand.R", fromKey: "skin:hand:L" },
          });
        }
      }
    } else warnings.push(`Cilt kaydı '${skin.id}': hand_mesh boş; el mesh'i yok.`);
    if (skin.headMesh) {
      requests.push({
        key: "skin:head",
        layer: "skin",
        label: "Ten: kafa",
        itemId: null,
        meshName: skin.headMesh,
        binding: { kind: "skinned-or-local", skeleton: "human", bone: "head" },
      });
    } else warnings.push(`Cilt kaydı '${skin.id}': head_mesh boş; kafa mesh'i yok.`);

    // --- hair ---
    const hairChoices = skin.hairMeshes;
    if (hideHair) hiddenLayers.push("Baş zırhı saçı örtüyor (itp_doesnt_cover_hair yok).");
    else if (hairChoices.length > 0) {
      const hi = Math.min(Math.max(0, Math.trunc(input.hairIndex ?? 0)), hairChoices.length - 1);
      const hairMesh = hairChoices[hi];
      if (hairMesh) {
        requests.push({
          key: "skin:hair",
          layer: "skin",
          label: "Saç",
          itemId: null,
          meshName: hairMesh,
          binding: { kind: "skinned-or-local", skeleton: "human", bone: "head" },
        });
      }
    }
    // --- optional beard ---
    if (input.beardIndex !== null && input.beardIndex !== undefined) {
      const bi = Math.trunc(input.beardIndex);
      const beardMesh = skin.beardMeshes[bi];
      if (beardMesh && !hideBeard) {
        requests.push({
          key: "skin:beard",
          layer: "skin",
          label: "Sakal",
          itemId: null,
          meshName: beardMesh,
          binding: { kind: "skinned-or-local", skeleton: "human", bone: "head" },
        });
      }
    }
  }

  // --- equipment layers ---
  for (const st of equipment.slots) {
    if (!st.selectedItemId || st.selectedItemType === "") continue;
    const item = input.itemsById.get(st.selectedItemId);
    if (!item) continue;
    const meshName = defaultItemMesh(item);
    if (!meshName) {
      warnings.push(`${st.label}: '${st.selectedItemId}' için mesh listesi boş; bu yuva çizilemedi.`);
      continue;
    }
    const type = st.selectedItemType;
    if (st.slot === "head") {
      requests.push({
        key: "equip:head",
        layer: "equip",
        label: st.label,
        itemId: st.selectedItemId,
        meshName,
        binding: { kind: "skinned-or-local", skeleton: "human", bone: "head" },
      });
    } else if (st.slot === "body") {
      requests.push({
        key: "equip:body",
        layer: "equip",
        label: st.label,
        itemId: st.selectedItemId,
        meshName,
        binding: { kind: "skinned-or-static", skeleton: "human" },
      });
    } else if (st.slot === "foot") {
      requests.push({
        key: "equip:foot",
        layer: "equip",
        label: st.label,
        itemId: st.selectedItemId,
        meshName,
        binding: { kind: "skinned-or-static", skeleton: "human" },
      });
    } else if (st.slot === "gloves") {
      addLocalPair("equip:gloves", "equip", st.label, st.selectedItemId, meshName, "hand.L", "hand.R");
    } else if (st.slot === "horse") {
      requests.push({
        key: "equip:horse",
        layer: "equip",
        label: st.label,
        itemId: st.selectedItemId,
        meshName,
        binding: { kind: "skinned-or-static", skeleton: "horse" },
      });
    } else {
      const attach = attachBoneForItem(item, type);
      requests.push({
        key: `equip:${st.slot}`,
        layer: "equip",
        label: `${st.label} (${attach.hint})`,
        itemId: st.selectedItemId,
        meshName,
        binding: { kind: "local", skeleton: "human", bone: attach.bone },
      });
    }
  }

  return {
    skinId,
    skeletonName,
    scale,
    female,
    requests,
    slots: equipment.slots,
    warnings,
    errors,
    hiddenLayers,
    unresolved: equipment.unresolved,
    ignoredCount: equipment.ignoredCount,
  };
}

/** Pagination helper for menus that must never show more than 16 options at
 * once (equipment candidates, animations, inventory rows). */
export const MENU_PAGE_SIZE = 16;

export function pageSlice<T>(items: readonly T[], page: number, pageSize = MENU_PAGE_SIZE): {
  items: T[];
  page: number;
  pageCount: number;
  start: number;
  total: number;
} {
  const total = items.length;
  const pageCount = Math.max(1, Math.ceil(total / pageSize));
  const clamped = Math.min(Math.max(0, pageCount > 0 ? Math.trunc(page) : 0), pageCount - 1);
  const start = clamped * pageSize;
  return { items: items.slice(start, start + pageSize), page: clamped, pageCount, start, total };
}
