// Pure bulk-edit model for the S09 Record Workshop: selection-agnostic
// planners for Morgh/Butter-parity bulk operations (numeric change, flag
// on/off, set value, list add/remove, reference replace, copy from source),
// preview rows, clipping/error resolution and draft-state application.
// No React or Tauri imports so the module is unit-testable in Node.

import type {
  EditorState,
  FieldTypeDesc,
  FlagConstant,
  WorkshopSchema,
  WorkshopSchemaField,
} from "./workshopModel";
import {
  checkableFlagConstants,
  cleanRefToken,
  cloneEditorState,
  fmtMilli,
  isEnumManagedFlag,
  normalizeDecimalInput,
  normalizeTupleListText,
  parseFieldType,
  parseFlagNamesFromText,
  parseMilliList,
  parseRefListFromText,
  parseTextList,
  parseTupleElements,
  parseTypedTupleList,
  refTablesInType,
  refsEqual,
  serializeMilliList,
  serializeRefList,
  serializeTextList,
  serializeTupleElements,
  serializeTypedTupleList,
  validateFieldInput,
} from "./workshopModel";
import { getTableMeta, orderedGroups, type TableMeta } from "./tableForms";
import { fieldLabel, partLabel } from "./fieldLabels";

/** One editable record (project new/override or an unsaved draft). Native
 *  atlas records are read-only and never enter bulk targets. */
export interface BulkTarget {
  key: string;
  id: string;
  isDraft: boolean;
  display: (sf: WorkshopSchemaField, partName?: string) => string;
  /** False when a pending clear's base record could not be resolved. */
  canReadField?: (sf: WorkshopSchemaField) => boolean;
}

// --- field chooser metadata -------------------------------------------------
export interface NumericFieldChoice {
  key: string;
  field: string;
  part?: string;
  label: string;
  kind: "number_raw" | "number_milli" | "bits";
  width?: number;
  max?: number;
  source: string;
}

export function bulkNumericChoices(schema: WorkshopSchema, meta: TableMeta): NumericFieldChoice[] {
  const out: NumericFieldChoice[] = [];
  for (const sf of schema.fields) {
    if (sf.name === "id") continue;
    if (sf.ty === "number_raw" || sf.ty === "number_milli") {
      out.push({
        key: sf.name,
        field: sf.name,
        label: fieldLabel(meta, sf.name),
        kind: sf.ty,
        source: `${sf.name} (${sf.ty})`,
      });
      continue;
    }
    if (sf.ty === "bits") {
      for (const part of sf.parts) {
        if (part.ty && (part.ty.startsWith("flags:") || part.ty.startsWith("ref:"))) continue;
        if (part.ty && part.ty !== "number_raw" && part.ty !== "number_milli") continue;
        out.push({
          key: `${sf.name}.${part.name}`,
          field: sf.name,
          part: part.name,
          label: `${fieldLabel(meta, sf.name)} › ${partLabel(meta, sf, part.name)}`,
          kind: "bits",
          width: part.width,
          max: 2 ** part.width - 1,
          source: `${sf.name}.${part.name} (${part.width} bit)`,
        });
      }
    }
  }
  return out;
}

export interface FlagFieldChoice {
  key: string;
  field: string;
  part?: string;
  label: string;
  zero: string | null;
  flags: FlagConstant[];
}

function prefixesInFlagsTy(ty: string): string[] {
  if (!ty.startsWith("flags:")) return [];
  return ty
    .slice("flags:".length)
    .split(",")
    .map((p) => p.trim())
    .filter(Boolean);
}

export function bulkFlagChoices(schema: WorkshopSchema, meta: TableMeta): FlagFieldChoice[] {
  const out: FlagFieldChoice[] = [];
  for (const sf of schema.fields) {
    if (sf.name === "id") continue;
    if (sf.ty.startsWith("flags:")) {
      out.push({
        key: sf.name,
        field: sf.name,
        label: fieldLabel(meta, sf.name),
        zero: sf.zero,
        flags: checkableFlagConstants(sf),
      });
      continue;
    }
    if (sf.ty === "bits") {
      for (const part of sf.parts) {
        if (!part.ty || !part.ty.startsWith("flags:")) continue;
        const prefixes = prefixesInFlagsTy(part.ty);
        const flags = sf.flagConstants.filter(
          (c) =>
            c.bit !== null &&
            prefixes.some((p) => c.name.startsWith(p)) &&
            !isEnumManagedFlag(sf, c.name),
        );
        if (flags.length === 0) continue;
        out.push({
          key: `${sf.name}.${part.name}`,
          field: sf.name,
          part: part.name,
          label: `${fieldLabel(meta, sf.name)} › ${partLabel(meta, sf, part.name)}`,
          zero: null,
          flags,
        });
      }
    }
  }
  return out;
}

export interface ListFieldChoice {
  key: string;
  field: string;
  label: string;
  kind: "ref" | "text";
  refTable?: string;
}

export function bulkListChoices(schema: WorkshopSchema, meta: TableMeta): ListFieldChoice[] {
  const out: ListFieldChoice[] = [];
  for (const sf of schema.fields) {
    if (sf.name === "id") continue;
    const desc = parseFieldType(sf.ty);
    if (desc.kind !== "list") continue;
    if (desc.inner.kind === "ref") {
      out.push({
        key: sf.name,
        field: sf.name,
        label: fieldLabel(meta, sf.name),
        kind: "ref",
        refTable: desc.inner.table,
      });
    } else if (desc.inner.kind === "text") {
      out.push({ key: sf.name, field: sf.name, label: fieldLabel(meta, sf.name), kind: "text" });
    }
  }
  return out;
}

export interface RefFieldChoice {
  key: string;
  field: string;
  part?: string;
  label: string;
  tables: string[];
}

export function bulkRefChoices(schema: WorkshopSchema, meta: TableMeta): RefFieldChoice[] {
  const out: RefFieldChoice[] = [];
  for (const sf of schema.fields) {
    if (sf.name === "id" || sf.ty === "bits" || sf.ty === "raw") continue;
    const tables = refTablesInType(sf.ty);
    if (tables.length > 0) {
      out.push({ key: sf.name, field: sf.name, label: fieldLabel(meta, sf.name), tables });
    }
    if (sf.ty === "bits") {
      for (const part of sf.parts) {
        if (!part.ty) continue;
        const partTables = refTablesInType(part.ty);
        if (partTables.length > 0) {
          out.push({
            key: `${sf.name}.${part.name}`,
            field: sf.name,
            part: part.name,
            label: `${fieldLabel(meta, sf.name)} › ${partLabel(meta, sf, part.name)}`,
            tables: partTables,
          });
        }
      }
    }
  }
  return out;
}

export interface SetFieldChoice {
  key: string;
  field: string;
  label: string;
  ty: string;
  sf: WorkshopSchemaField;
}

export function bulkSetChoices(schema: WorkshopSchema, meta: TableMeta): SetFieldChoice[] {
  return schema.fields
    .filter((sf) => sf.name !== "id" && sf.ty !== "bits")
    .map((sf) => ({
      key: sf.name,
      field: sf.name,
      label: fieldLabel(meta, sf.name),
      ty: sf.ty,
      sf,
    }));
}

// --- copy groups (Morgh copy functions + generic per-table groups) ---------

export interface CopyGroup {
  id: string;
  label: string;
  fields: string[];
}

const TROOP_COPY_PRESETS: CopyGroup[] = [
  { id: "faction", label: "Fraksiyon", fields: ["faction"] },
  { id: "attributes", label: "Öznitelikler + Seviye", fields: ["attributes"] },
  { id: "proficiencies", label: "Silah yetkinlikleri", fields: ["weapon_proficiencies"] },
  { id: "skills", label: "Beceriler", fields: ["skills"] },
  { id: "inventory", label: "Envanter", fields: ["inventory"] },
  { id: "flags", label: "Bayraklar", fields: ["troop_flags"] },
  { id: "face", label: "Yüz kodları", fields: ["face_code", "face_code_2"] },
];

const ITEM_COPY_PRESETS: CopyGroup[] = [
  { id: "name", label: "Ad", fields: ["name"] },
  { id: "flags", label: "Tür & bayraklar", fields: ["item_flags"] },
  { id: "capabilities", label: "Yetenekler", fields: ["item_capabilities"] },
  { id: "value", label: "Değer & istatistikler", fields: ["value", "item_stats"] },
  { id: "meshes", label: "Mesh listesi", fields: ["meshes"] },
  { id: "modifiers", label: "Modifikatörler", fields: ["modifier_bits"] },
  { id: "sold_in", label: "Satıldığı fraksiyonlar", fields: ["sold_in"] },
  { id: "triggers", label: "Tetikler (ham)", fields: ["triggers"] },
];

export function copyGroupsFor(table: string, schema: WorkshopSchema, meta: TableMeta): CopyGroup[] {
  const available = new Set(schema.fields.filter((f) => f.name !== "id").map((f) => f.name));
  const keep = (groups: CopyGroup[]) =>
    groups
      .map((g) => ({ ...g, fields: g.fields.filter((f) => available.has(f)) }))
      .filter((g) => g.fields.length > 0);
  if (table === "troops") return keep(TROOP_COPY_PRESETS);
  if (table === "items") return keep(ITEM_COPY_PRESETS);
  const fieldNames = schema.fields.map((f) => f.name).filter((name) => name !== "id");
  const groups = orderedGroups(meta, fieldNames).map((g) => ({
    id: g.id,
    label: g.title,
    fields: g.fields.filter((f) => f !== "id"),
  }));
  const filtered = keep(groups);
  if (filtered.length > 0) return filtered;
  return fieldNames.length > 0 ? [{ id: "all", label: "Tüm alanlar", fields: fieldNames }] : [];
}

// --- bulk config / plan types ----------------------------------------------

export type BulkNumericMode = "set" | "add" | "sub" | "mul";

export interface BulkNumericConfig {
  op: "numeric";
  fieldKey: string;
  mode: BulkNumericMode;
  amount: string;
}
export interface BulkFlagsConfig {
  op: "flags";
  fieldKey: string;
  actions: Record<string, "on" | "off">;
}
export interface BulkSetConfig {
  op: "set";
  field: string;
  value: string;
}
export interface BulkListConfig {
  op: "list";
  field: string;
  action: "add" | "remove";
  value: string;
}
export interface BulkReplaceRefConfig {
  op: "replace_ref";
  fieldKey: string;
  oldId: string;
  newId: string;
}
export interface BulkCopyConfig {
  op: "copy";
  sourceKey: string;
  groups: string[];
}
export type BulkConfig =
  | BulkNumericConfig
  | BulkFlagsConfig
  | BulkSetConfig
  | BulkListConfig
  | BulkReplaceRefConfig
  | BulkCopyConfig;

export interface BulkChange {
  entryKey: string;
  recordId: string;
  field: string;
  part?: string;
  draftKey: string;
  packField: string;
  before: string;
  after: string;
  label: string;
  status: "ok" | "clipped";
  note?: string;
}

export interface BulkIssue {
  entryKey: string;
  recordId: string;
  field?: string;
  text: string;
}

export interface BulkPlan {
  changes: BulkChange[];
  issues: BulkIssue[];
  errors: string[];
  targetCount: number;
  changedRecordCount: number;
  unchangedCount: number;
  clippedKeys: string[];
  clippedCount: number;
}

export interface BulkPlanContext {
  schema: WorkshopSchema;
  meta: TableMeta;
  targets: BulkTarget[];
  source?: BulkTarget | null;
}

function emptyPlan(targetCount: number, errors: string[] = []): BulkPlan {
  return {
    changes: [],
    issues: [],
    errors,
    targetCount,
    changedRecordCount: 0,
    unchangedCount: errors.length > 0 ? 0 : targetCount,
    clippedKeys: [],
    clippedCount: 0,
  };
}

function finalizePlan(
  targetCount: number,
  changes: BulkChange[],
  issues: BulkIssue[],
  errors: string[],
): BulkPlan {
  const changedKeys = new Set(changes.map((c) => c.entryKey));
  const issueKeys = new Set(issues.map((i) => i.entryKey));
  const clippedKeys = Array.from(
    new Set(changes.filter((c) => c.status === "clipped").map((c) => c.entryKey)),
  );
  let unchanged = 0;
  const allKeys = new Set<string>([...changedKeys, ...issueKeys]);
  if (allKeys.size === 0) unchanged = targetCount;
  else {
    // Count records without changes/issues only when the caller supplies the
    // full target list via a marker on issues; approximate is handled by
    // subtracting known keys from targetCount in the caller summary.
    unchanged = Math.max(0, targetCount - allKeys.size);
  }
  return {
    changes,
    issues,
    errors,
    targetCount,
    changedRecordCount: changedKeys.size,
    unchangedCount: unchanged,
    clippedKeys,
    clippedCount: clippedKeys.length,
  };
}

function uniqueTargets(targets: BulkTarget[]): BulkTarget[] {
  const seen = new Set<string>();
  const out: BulkTarget[] = [];
  for (const t of targets) {
    if (seen.has(t.key)) continue;
    seen.add(t.key);
    out.push(t);
  }
  return out;
}

function canRead(target: BulkTarget, sf: WorkshopSchemaField): boolean {
  return target.canReadField ? target.canReadField(sf) : true;
}

// --- numeric planner --------------------------------------------------------

type NumericAmount =
  | { ok: true; kind: "milli"; setOrDeltaMilli: number; factor: number }
  | { ok: true; kind: "int"; value: number }
  | { ok: false; error: string };

function parseNumericAmount(choice: NumericFieldChoice, mode: BulkNumericMode, rawAmount: string): NumericAmount {
  const raw = rawAmount.trim().replace(",", ".");
  if (raw === "") return { ok: false, error: "Miktar boş olamaz." };
  if (choice.kind === "number_milli") {
    if (!/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)$/.test(raw)) {
      return { ok: false, error: "Miktar ondalıklı sayı olmalı (ör. 0.5)." };
    }
    const value = Number.parseFloat(raw);
    if (!Number.isFinite(value)) return { ok: false, error: "Miktar geçerli bir sayı değil." };
    return { ok: true, kind: "milli", setOrDeltaMilli: Math.round(value * 1000), factor: value };
  }
  if (mode === "mul") {
    if (!/^[+-]?\d+$/.test(raw)) {
      return { ok: false, error: "Bu alan için çarpan tam sayı olmalı." };
    }
  } else if (!/^[+-]?\d+$/.test(raw)) {
    return { ok: false, error: "Miktar tam sayı olmalı." };
  }
  const value = Number.parseInt(raw, 10);
  if (!Number.isSafeInteger(value)) return { ok: false, error: "Miktar güvenli tam sayı aralığında değil." };
  return { ok: true, kind: "int", value };
}

function planNumeric(
  ctx: BulkPlanContext,
  config: BulkNumericConfig,
  targets: BulkTarget[],
): BulkPlan {
  const choices = bulkNumericChoices(ctx.schema, ctx.meta);
  const choice = choices.find((c) => c.key === config.fieldKey);
  if (!choice) return emptyPlan(targets.length, ["Sayısal alan seçilmedi ya da bu tabloda sayısal değil."]);
  const sf = ctx.schema.fields.find((f) => f.name === choice.field);
  if (!sf) return emptyPlan(targets.length, [`Alan bulunamadı: ${choice.field}`]);
  const amount = parseNumericAmount(choice, config.mode, config.amount);
  if (!amount.ok) return emptyPlan(targets.length, [amount.error]);

  const changes: BulkChange[] = [];
  const issues: BulkIssue[] = [];
  for (const target of targets) {
    if (!canRead(target, sf)) {
      issues.push({ entryKey: target.key, recordId: target.id, field: sf.name, text: "Kalıtım tabanı yüklenmedi; bu kayıt okunamadı." });
      continue;
    }
    const before = target.display(sf, choice.part).trim();
    const draftKey = choice.part ? `${sf.name}.${choice.part}` : sf.name;
    if (choice.kind === "bits") {
      const max = choice.max ?? 2 ** (choice.width ?? 1) - 1;
      const baseText = before === "" ? "0" : before;
      if (!/^-?\d+$/.test(baseText)) {
        issues.push({ entryKey: target.key, recordId: target.id, field: draftKey, text: `Mevcut değer tam sayı değil (${before || "boş"}).` });
        continue;
      }
      const base = Number.parseInt(baseText, 10);
      const delta = amount.kind === "int" ? amount.value : 0;
      let next: number;
      if (config.mode === "set") next = delta;
      else if (config.mode === "add") next = base + delta;
      else if (config.mode === "sub") next = base - delta;
      else next = base * delta;
      if (!Number.isSafeInteger(next)) {
        issues.push({ entryKey: target.key, recordId: target.id, field: draftKey, text: "Hesaplanan değer güvenli tam sayı aralığında değil." });
        continue;
      }
      const clamped = Math.min(max, Math.max(0, next));
      const after = String(clamped);
      if (after === before) continue;
      const clipped = clamped !== next;
      changes.push({
        entryKey: target.key,
        recordId: target.id,
        field: sf.name,
        part: choice.part,
        draftKey,
        packField: sf.name,
        before,
        after,
        label: choice.label,
        status: clipped ? "clipped" : "ok",
        note: clipped ? `sınır! ${next} → ${clamped} (0–${max}) kırpılarak` : undefined,
      });
      continue;
    }
    if (choice.kind === "number_milli") {
      const normalizedBefore = normalizeDecimalInput(before) ?? before;
      const baseNumber = Number.parseFloat(normalizedBefore === "" ? "0" : normalizedBefore);
      if (!Number.isFinite(baseNumber)) {
        issues.push({ entryKey: target.key, recordId: target.id, field: draftKey, text: `Mevcut değer ondalıklı sayı değil (${before || "boş"}).` });
        continue;
      }
      const baseMilli = Math.round(baseNumber * 1000);
      if (amount.kind !== "milli") continue;
      let nextMilli: number;
      if (config.mode === "set") nextMilli = amount.setOrDeltaMilli;
      else if (config.mode === "add") nextMilli = baseMilli + amount.setOrDeltaMilli;
      else if (config.mode === "sub") nextMilli = baseMilli - amount.setOrDeltaMilli;
      else nextMilli = Math.round(baseMilli * amount.factor);
      const after = fmtMilli(nextMilli);
      if (after === before || (normalizeDecimalInput(after) ?? after) === normalizedBefore) continue;
      changes.push({
        entryKey: target.key,
        recordId: target.id,
        field: sf.name,
        draftKey,
        packField: sf.name,
        before,
        after,
        label: choice.label,
        status: "ok",
      });
      continue;
    }
    // number_raw
    const baseText = before === "" ? "0" : before;
    if (!/^-?\d+$/.test(baseText)) {
      issues.push({ entryKey: target.key, recordId: target.id, field: draftKey, text: `Mevcut değer tam sayı değil (${before || "boş"}).` });
      continue;
    }
    if (amount.kind !== "int") continue;
    const base = Number.parseInt(baseText, 10);
    let next: number;
    if (config.mode === "set") next = amount.value;
    else if (config.mode === "add") next = base + amount.value;
    else if (config.mode === "sub") next = base - amount.value;
    else next = base * amount.value;
    if (!Number.isSafeInteger(next)) {
      issues.push({ entryKey: target.key, recordId: target.id, field: draftKey, text: "Hesaplanan değer güvenli tam sayı aralığında değil." });
      continue;
    }
    const after = String(next);
    if (after === before) continue;
    changes.push({
      entryKey: target.key,
      recordId: target.id,
      field: sf.name,
      draftKey,
      packField: sf.name,
      before,
      after,
      label: choice.label,
      status: "ok",
    });
  }
  return finalizePlan(targets.length, changes, issues, []);
}

// --- flag planner -----------------------------------------------------------

function serializeBulkFlags(
  names: Set<string>,
  zero: string | null,
  order: FlagConstant[],
): string {
  const rank = new Map(order.map((c, i) => [c.name, i]));
  const sorted = Array.from(names).sort((a, b) => (rank.get(a) ?? 900) - (rank.get(b) ?? 900));
  if (sorted.length === 0 && zero) return `[${zero}]`;
  return `[${sorted.join(", ")}]`;
}

function planFlags(ctx: BulkPlanContext, config: BulkFlagsConfig, targets: BulkTarget[]): BulkPlan {
  const choices = bulkFlagChoices(ctx.schema, ctx.meta);
  const choice = choices.find((c) => c.key === config.fieldKey);
  if (!choice) return emptyPlan(targets.length, ["Bayrak alanı seçilmedi."]);
  const sf = ctx.schema.fields.find((f) => f.name === choice.field);
  if (!sf) return emptyPlan(targets.length, [`Alan bulunamadı: ${choice.field}`]);
  if (choice.flags.length === 0) {
    return emptyPlan(targets.length, ["Bu alan için bayrak sabitleri yok (atlas bağlı değil ya da şema bayrağı yok)."]);
  }
  const known = new Set(choice.flags.map((c) => c.name));
  const actions = Object.entries(config.actions).filter(
    (entry): entry is [string, "on" | "off"] => entry[1] === "on" || entry[1] === "off",
  );
  if (actions.length === 0) return emptyPlan(targets.length, ["En az bir bayrak için Aç ya da Kapat seçin."]);
  const unknown = actions.filter(([name]) => !known.has(name)).map(([name]) => name);
  if (unknown.length > 0) return emptyPlan(targets.length, [`Bilinmeyen bayrak: ${unknown.join(", ")}`]);

  const changes: BulkChange[] = [];
  const issues: BulkIssue[] = [];
  for (const target of targets) {
    if (!canRead(target, sf)) {
      issues.push({ entryKey: target.key, recordId: target.id, field: sf.name, text: "Kalıtım tabanı yüklenmedi; bu kayıt okunamadı." });
      continue;
    }
    const before = target.display(sf, choice.part).trim();
    const names = parseFlagNamesFromText(before === "" ? "[]" : before);
    const set = new Set(names.filter((n) => n !== choice.zero));
    let changed = false;
    for (const [name, action] of actions) {
      if (action === "on") {
        if (!set.has(name)) {
          set.add(name);
          changed = true;
        }
      } else if (set.has(name)) {
        set.delete(name);
        changed = true;
      }
    }
    if (!changed) continue;
    const after = serializeBulkFlags(set, choice.zero, choice.flags);
    if (after === before) continue;
    changes.push({
      entryKey: target.key,
      recordId: target.id,
      field: sf.name,
      part: choice.part,
      draftKey: choice.part ? `${sf.name}.${choice.part}` : sf.name,
      packField: sf.name,
      before,
      after,
      label: choice.label,
      status: "ok",
    });
  }
  return finalizePlan(targets.length, changes, issues, []);
}

// --- set planner ------------------------------------------------------------

function normalizeSetDisplay(sf: WorkshopSchemaField, raw: string): string {
  const ty = sf.ty;
  if (ty === "text") return raw;
  if (ty === "raw") return raw.trim();
  if (ty === "number_milli") return normalizeDecimalInput(raw) ?? raw.trim();
  if (ty === "bool") return raw.trim();
  if (ty === "number_raw" || ty.startsWith("ref:")) return raw.trim();
  if (ty.startsWith("flags:")) {
    const names = parseFlagNamesFromText(raw).filter((n) => n !== sf.zero);
    return serializeBulkFlags(new Set(names), sf.zero, sf.flagConstants);
  }
  if (ty.startsWith("list:ref:") || ty === "list:ref") return serializeRefList(parseRefListFromText(raw));
  if (ty === "list:text") return serializeTextList(parseTextList(raw));
  if (ty === "list:number_milli") return serializeMilliList(parseMilliList(raw));
  if (ty.startsWith("tuple:")) return serializeTupleElements(parseTupleElements(raw));
  if (ty.startsWith("list:tuple:")) return normalizeTupleListText(raw);
  return raw.trim();
}

function planSet(ctx: BulkPlanContext, config: BulkSetConfig, targets: BulkTarget[]): BulkPlan {
  const choices = bulkSetChoices(ctx.schema, ctx.meta);
  const choice = choices.find((c) => c.key === config.field);
  if (!choice) return emptyPlan(targets.length, ["Alan seçilmedi ya da bu alan sabit değerle ayarlanamaz."]);
  const sf = choice.sf;
  const validation = validateFieldInput(sf, config.value);
  if (validation.length > 0) return emptyPlan(targets.length, validation);
  const after = normalizeSetDisplay(sf, config.value);
  const changes: BulkChange[] = [];
  const issues: BulkIssue[] = [];
  for (const target of targets) {
    if (!canRead(target, sf)) {
      issues.push({ entryKey: target.key, recordId: target.id, field: sf.name, text: "Kalıtım tabanı yüklenmedi; bu kayıt okunamadı." });
      continue;
    }
    const before = target.display(sf);
    if (before === after) continue;
    changes.push({
      entryKey: target.key,
      recordId: target.id,
      field: sf.name,
      draftKey: sf.name,
      packField: sf.name,
      before,
      after,
      label: choice.label,
      status: "ok",
    });
  }
  return finalizePlan(targets.length, changes, issues, []);
}

// --- list planner -----------------------------------------------------------

function planList(ctx: BulkPlanContext, config: BulkListConfig, targets: BulkTarget[]): BulkPlan {
  const choices = bulkListChoices(ctx.schema, ctx.meta);
  const choice = choices.find((c) => c.key === config.field);
  if (!choice) return emptyPlan(targets.length, ["Liste alanı seçilmedi."]);
  const sf = ctx.schema.fields.find((f) => f.name === choice.field);
  if (!sf) return emptyPlan(targets.length, [`Alan bulunamadı: ${choice.field}`]);
  const value = config.value.trim().replace(choice.kind === "ref" ? /^["']|["']$/g : /^$/, "");
  if (value === "") return emptyPlan(targets.length, ["Eklenecek ya da çıkarılacak değer boş olamaz."]);
  const changes: BulkChange[] = [];
  const issues: BulkIssue[] = [];
  for (const target of targets) {
    if (!canRead(target, sf)) {
      issues.push({ entryKey: target.key, recordId: target.id, field: sf.name, text: "Kalıtım tabanı yüklenmedi; bu kayıt okunamadı." });
      continue;
    }
    const before = target.display(sf);
    let after = before;
    let note: string | undefined;
    if (choice.kind === "ref") {
      const items = parseRefListFromText(before);
      if (config.action === "add") {
        if (items.some((id) => refsEqual(id, value))) continue;
        const next = [...items, value];
        after = serializeRefList(next);
        if (choice.refTable === "items" && next.length > 64) {
          note = `Envanter 64 yuvayı aşıyor (${next.length}) — engellemez.`;
        }
      } else {
        const next = items.filter((id) => !refsEqual(id, value));
        if (next.length === items.length) continue;
        after = serializeRefList(next);
      }
    } else {
      const items = parseTextList(before);
      if (config.action === "add") {
        if (items.includes(value)) continue;
        after = serializeTextList([...items, value]);
      } else {
        const next = items.filter((item) => item !== value);
        if (next.length === items.length) continue;
        after = serializeTextList(next);
      }
    }
    if (after === before) continue;
    changes.push({
      entryKey: target.key,
      recordId: target.id,
      field: sf.name,
      draftKey: sf.name,
      packField: sf.name,
      before,
      after,
      label: choice.label,
      status: "ok",
      note,
    });
  }
  return finalizePlan(targets.length, changes, issues, []);
}

// --- reference replace planner ---------------------------------------------

/** Replaces matching typed references inside one field's display text. */
export function replaceRefInText(desc: FieldTypeDesc, text: string, oldId: string, newId: string): string {
  if (desc.kind === "ref") {
    const token = text.trim().replace(/^["']|["']$/g, "");
    return token && refsEqual(token, oldId) ? newId : text;
  }
  if (desc.kind === "tuple") {
    const elems = parseTupleElements(text);
    let changed = false;
    desc.elems.forEach((elem, index) => {
      if (elem.kind !== "ref") return;
      const token = (elems[index] ?? "").trim().replace(/^["']|["']$/g, "");
      if (token && refsEqual(token, oldId)) {
        elems[index] = newId;
        changed = true;
      }
    });
    return changed ? serializeTupleElements(elems) : text;
  }
  if (desc.kind === "list") {
    if (desc.inner.kind === "ref") {
      const ids = parseRefListFromText(text);
      let changed = false;
      const next = ids.map((id) => {
        if (refsEqual(id, oldId)) {
          changed = true;
          return newId;
        }
        return id;
      });
      return changed ? serializeRefList(next) : text;
    }
    if (desc.inner.kind === "tuple") {
      const rows = parseTypedTupleList(text);
      let changed = false;
      const tupleElems = (desc.inner as { kind: "tuple"; elems: FieldTypeDesc[] }).elems;
      const next = rows.map((row) => {
        const copy = row.slice();
        tupleElems.forEach((elem, index) => {
          if (elem.kind !== "ref") return;
          const token = (copy[index] ?? "").trim().replace(/^["']|["']$/g, "");
          if (token && refsEqual(token, oldId)) {
            copy[index] = newId;
            changed = true;
          }
        });
        return copy;
      });
      return changed ? serializeTypedTupleList(next) : text;
    }
  }
  return text;
}

function planReplaceRef(ctx: BulkPlanContext, config: BulkReplaceRefConfig, targets: BulkTarget[]): BulkPlan {
  const choices = bulkRefChoices(ctx.schema, ctx.meta);
  const choice = choices.find((c) => c.key === config.fieldKey);
  if (!choice) return emptyPlan(targets.length, ["Referans alanı seçilmedi."]);
  const sf = ctx.schema.fields.find((f) => f.name === choice.field);
  if (!sf) return emptyPlan(targets.length, [`Alan bulunamadı: ${choice.field}`]);
  const oldId = config.oldId.trim();
  const newId = config.newId.trim();
  if (oldId === "") return emptyPlan(targets.length, ["Eski hedef boş olamaz."]);
  if (newId === "") return emptyPlan(targets.length, ["Yeni hedef boş olamaz."]);
  if (/\s/.test(newId)) return emptyPlan(targets.length, ["Yeni hedef boşluk içeremez."]);
  if (refsEqual(oldId, newId)) return emptyPlan(targets.length, ["Eski ve yeni hedef aynı."]);
  const partDef = choice.part ? sf.parts.find((p) => p.name === choice.part) : undefined;
  if (choice.part && !partDef) return emptyPlan(targets.length, [`Parça bulunamadı: ${choice.part}`]);
  const desc: FieldTypeDesc = parseFieldType(choice.part ? (partDef?.ty ?? "raw") : sf.ty);

  const changes: BulkChange[] = [];
  const issues: BulkIssue[] = [];
  for (const target of targets) {
    if (!canRead(target, sf)) {
      issues.push({ entryKey: target.key, recordId: target.id, field: sf.name, text: "Kalıtım tabanı yüklenmedi; bu kayıt okunamadı." });
      continue;
    }
    const before = target.display(sf, choice.part);
    let after: string;
    if (choice.part && desc.kind === "ref") {
      const token = before.trim().replace(/^["']|["']$/g, "");
      after = token && refsEqual(token, oldId) ? newId : before;
    } else {
      after = replaceRefInText(desc, before, oldId, newId);
    }
    if (after === before) continue;
    changes.push({
      entryKey: target.key,
      recordId: target.id,
      field: sf.name,
      part: choice.part,
      draftKey: choice.part ? `${sf.name}.${choice.part}` : sf.name,
      packField: sf.name,
      before,
      after,
      label: choice.label,
      status: "ok",
    });
  }
  return finalizePlan(targets.length, changes, issues, []);
}

// --- copy planner -----------------------------------------------------------

function planCopy(ctx: BulkPlanContext, config: BulkCopyConfig, targets: BulkTarget[]): BulkPlan {
  const source = ctx.source;
  if (!source) return emptyPlan(targets.length, ["Kaynak kayıt seçilmedi."]);
  const groups = copyGroupsFor(ctx.schema.table, ctx.schema, ctx.meta);
  const selected = groups.filter((g) => config.groups.includes(g.id));
  if (selected.length === 0) return emptyPlan(targets.length, ["Kopyalanacak alan grubu seçilmedi."]);
  const fieldNames: string[] = [];
  for (const group of selected) {
    for (const name of group.fields) if (!fieldNames.includes(name)) fieldNames.push(name);
  }
  if (fieldNames.length === 0) return emptyPlan(targets.length, ["Seçilen gruplarda kopyalanacak alan yok."]);
  const changes: BulkChange[] = [];
  const issues: BulkIssue[] = [];
  for (const target of targets) {
    if (target.key === source.key) continue;
    let issueAdded = false;
    for (const fieldName of fieldNames) {
      const sf = ctx.schema.fields.find((f) => f.name === fieldName);
      if (!sf || sf.name === "id") continue;
      if (!canRead(target, sf) || !canRead(source, sf)) {
        if (!issueAdded) {
          issues.push({ entryKey: target.key, recordId: target.id, field: sf.name, text: "Kalıtım tabanı yüklenmedi; kayıt okunamadı." });
          issueAdded = true;
        }
        continue;
      }
      const label = fieldLabel(ctx.meta, sf.name);
      if (sf.ty === "bits") {
        for (const part of sf.parts) {
          const srcValue = source.display(sf, part.name);
          const tgtValue = target.display(sf, part.name);
          if (srcValue.trim() === tgtValue.trim()) continue;
          changes.push({
            entryKey: target.key,
            recordId: target.id,
            field: sf.name,
            part: part.name,
            draftKey: `${sf.name}.${part.name}`,
            packField: sf.name,
            before: tgtValue,
            after: srcValue,
            label: `${label} › ${partLabel(ctx.meta, sf, part.name)}`,
            status: "ok",
          });
        }
        continue;
      }
      const srcValue = source.display(sf);
      const tgtValue = target.display(sf);
      if (srcValue === tgtValue) continue;
      changes.push({
        entryKey: target.key,
        recordId: target.id,
        field: sf.name,
        draftKey: sf.name,
        packField: sf.name,
        before: tgtValue,
        after: srcValue,
        label,
        status: "ok",
      });
    }
  }
  return finalizePlan(targets.length, changes, issues, []);
}

/** Plans one bulk edit over the given targets; pure and side-effect free. */
export function planBulkEdit(ctx: BulkPlanContext, config: BulkConfig): BulkPlan {
  const targets = uniqueTargets(ctx.targets);
  if (targets.length === 0) return emptyPlan(0, ["Seçili düzenlenebilir kayıt yok (Native kayıtlar salt okunurdur)."]);
  switch (config.op) {
    case "numeric":
      return planNumeric(ctx, config, targets);
    case "flags":
      return planFlags(ctx, config, targets);
    case "set":
      return planSet(ctx, config, targets);
    case "list":
      return planList(ctx, config, targets);
    case "replace_ref":
      return planReplaceRef(ctx, config, targets);
    case "copy":
      return planCopy(ctx, config, targets);
    default:
      return emptyPlan(targets.length, ["Bilinmeyen toplu işlem."]);
  }
}

// --- resolving clip/skip options and applying to draft state ---------------

export interface BulkResolveOptions {
  /** Explicit confirmation that out-of-range values may be clipped. */
  approveClip: boolean;
  /** Skip records with errors and (unless approved) clipped values. */
  skipProblematic: boolean;
}

export interface BulkResolved {
  changes: BulkChange[];
  skippedRecords: number;
  blocked: boolean;
  reason: string | null;
}

export function resolveBulkPlan(plan: BulkPlan, options: BulkResolveOptions): BulkResolved {
  if (plan.errors.length > 0) {
    return { changes: [], skippedRecords: 0, blocked: true, reason: plan.errors[0] ?? "Toplu işlem geçersiz." };
  }
  if (plan.clippedCount > 0 && !options.approveClip && !options.skipProblematic) {
    return {
      changes: [],
      skippedRecords: 0,
      blocked: true,
      reason: `Sınırda kırpılacak ${plan.clippedCount} kayıt var (0–sınır dışı). Kırpmayı onaylayın ya da sorunlu kayıtları atlayın.`,
    };
  }
  if (options.skipProblematic) {
    const skip = new Set<string>();
    for (const issue of plan.issues) skip.add(issue.entryKey);
    if (!options.approveClip) {
      for (const change of plan.changes) {
        if (change.status === "clipped") skip.add(change.entryKey);
      }
    }
    const changes = plan.changes.filter((change) => !skip.has(change.entryKey));
    const blocked = changes.length === 0 && plan.changes.length > 0;
    return {
      changes,
      skippedRecords: skip.size,
      blocked,
      reason: blocked ? "Atlanan kayıtlardan sonra uygulanacak değişiklik kalmadı." : null,
    };
  }
  return { changes: plan.changes.slice(), skippedRecords: 0, blocked: false, reason: null };
}

/** Applies bulk changes to a cloned editor state (single undo-step payload). */
export function applyBulkChangesToState(state: EditorState, changes: BulkChange[]): EditorState {
  const next = cloneEditorState(state);
  for (const change of changes) {
    const values = { ...(next.values[change.entryKey] ?? {}) };
    values[change.draftKey] = change.after;
    next.values[change.entryKey] = values;
    const cleared = next.cleared[change.entryKey];
    if (cleared && cleared[change.packField]) {
      const copy = { ...cleared };
      delete copy[change.packField];
      if (Object.keys(copy).length > 0) next.cleared[change.entryKey] = copy;
      else delete next.cleared[change.entryKey];
    }
  }
  return next;
}

/** Chooses the value actually written for a convert-style replace: keeps the
 *  user's token as typed (trimmed). */
export function normalizeRefTarget(raw: string): string {
  return cleanRefToken(raw) ? raw.trim().replace(/^["']|["']$/g, "") : raw.trim();
}

/** Convenience: default meta for a table (keeps callers free of tableForms). */
export function bulkMetaFor(table: string): TableMeta {
  return getTableMeta(table);
}
