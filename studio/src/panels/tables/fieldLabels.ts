// Turkish field/part labels shared by the S09 bulk-edit and compare panels.
// Troops and items use their Morgh-parity form labels; other tables fall back
// to the S08 table metadata labels. Schema names stay available as tooltips.

import type { WorkshopSchemaField } from "./workshopModel";
import {
  ITEM_CAPABILITY_LABELS,
  ITEM_FLAG_LABELS,
  ITEM_MODIFIER_LABELS,
  TROOP_ATTRIBUTE_LABELS,
  TROOP_FLAG_LABELS,
  TROOP_GUARANTEE_LABELS,
  TROOP_PROFICIENCY_LABELS,
  TROOP_SKILL_LABELS,
} from "./workshopModel";
import { metaFlagLabel, metaLabel, metaPartLabel, type TableMeta } from "./tableForms";

const TROOP_FIELD_LABELS: Record<string, string> = {
  name: "Tekil Ad",
  plural_name: "Çoğul Ad",
  troop_flags: "Bayraklar & Garanti",
  scene: "Sahne",
  reserved: "Ayrılmış (kit)",
  faction: "Fraksiyon",
  inventory: "Envanter",
  attributes: "Öznitelikler",
  weapon_proficiencies: "Silah yetkinlikleri",
  skills: "Beceriler",
  face_code: "Yüz 1",
  face_code_2: "Yüz 2",
  troop_image: "Birlik görseli",
  upgrade_1: "Terfi 1",
  upgrade_2: "Terfi 2",
};

const ITEM_FIELD_LABELS: Record<string, string> = {
  name: "Ad",
  meshes: "Mesh listesi",
  item_flags: "Tür & bayraklar",
  item_capabilities: "Yetenekler",
  value: "Değer",
  item_stats: "Eşya istatistikleri",
  modifier_bits: "Modifikatörler",
  triggers: "Tetikler",
  sold_in: "Satıldığı fraksiyonlar",
};

export function fieldLabel(meta: TableMeta, fieldName: string): string {
  if (meta.table === "troops" && TROOP_FIELD_LABELS[fieldName]) return TROOP_FIELD_LABELS[fieldName]!;
  if (meta.table === "items" && ITEM_FIELD_LABELS[fieldName]) return ITEM_FIELD_LABELS[fieldName]!;
  return metaLabel(meta, fieldName);
}

export function partLabel(
  meta: TableMeta,
  sf: WorkshopSchemaField,
  partName: string,
): string {
  if (meta.table === "troops") {
    if (sf.name === "attributes" && TROOP_ATTRIBUTE_LABELS[partName]) {
      return TROOP_ATTRIBUTE_LABELS[partName]!;
    }
    if (sf.name === "skills" && TROOP_SKILL_LABELS[partName]) return TROOP_SKILL_LABELS[partName]!;
    if (sf.name === "weapon_proficiencies" && TROOP_PROFICIENCY_LABELS[partName]) {
      return TROOP_PROFICIENCY_LABELS[partName]!;
    }
  }
  return metaPartLabel(meta, sf.name, partName);
}

export function flagLabel(meta: TableMeta, flagName: string): string {
  if (meta.table === "troops") {
    if (TROOP_FLAG_LABELS[flagName]) return TROOP_FLAG_LABELS[flagName]!;
    const guarantee = TROOP_GUARANTEE_LABELS.find(([name]) => name === flagName);
    if (guarantee) return guarantee[1];
  }
  if (meta.table === "items") {
    if (ITEM_FLAG_LABELS[flagName]) return ITEM_FLAG_LABELS[flagName]!;
    if (ITEM_CAPABILITY_LABELS[flagName]) return ITEM_CAPABILITY_LABELS[flagName]!;
    if (ITEM_MODIFIER_LABELS[flagName]) return ITEM_MODIFIER_LABELS[flagName]!;
  }
  return metaFlagLabel(meta, flagName);
}
