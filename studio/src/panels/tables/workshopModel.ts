// Pure Record Workshop model helpers (S06): schema-driven field decoding,
// draft diffing, kit-layout serialisation and troop-parity warnings.
// No React or Tauri imports so the module is unit-testable in Node.

import type { TableField, TableRecord, TableSchemaField } from "../../api";
import { quoteKitText, unquoteKitText } from "../../lib/kitText";
import { getTableMeta, metaLabel, type TableMeta } from "./tableForms";

export interface FlagConstant {
  name: string;
  value: number | null;
  bit: number | null;
}

export interface WorkshopSchemaEnum {
  mask: number | null;
  maskText: string;
  prefix: string;
  /** Kit constants selectable for this masked group (S07 backend DTO). */
  options?: FlagConstant[];
}

export interface WorkshopSchemaField extends TableSchemaField {
  required: boolean;
  source: string;
  default: unknown;
  none: unknown;
  zero: string | null;
  enums: WorkshopSchemaEnum[];
  flagConstants: FlagConstant[];
}

export interface WorkshopSchema {
  table: string;
  kind: string;
  idPrefix: string;
  list: boolean;
  fields: WorkshopSchemaField[];
}

export interface NewDraft {
  key: string;
  id: string;
  kind: string;
  table: string;
  /** `new` (like base or like none) or `override`. */
  mode: "new" | "override";
  like: string | null;
  file: string;
  /** Fields of the base record (Native base / like base); empty for like none. */
  baseFields: TableField[];
  /** Fields explicitly seeded as written (duplicate of a record). */
  seed: Record<string, true>;
}

export interface EditorState {
  /** recordKey -> draft key -> raw display text */
  values: Record<string, Record<string, string>>;
  /** recordKey -> field name -> true (pending return-to-inheritance) */
  cleared: Record<string, Record<string, true>>;
  created: Record<string, NewDraft>;
}

export const EMPTY_EDITOR_STATE: EditorState = { values: {}, cleared: {}, created: {} };

export function recordKey(r: TableRecord): string {
  return `${r.file}::${r.line}::${r.kind}::${r.id}::${r.mode}`;
}

export function cloneEditorState(s: EditorState): EditorState {
  const values: Record<string, Record<string, string>> = {};
  for (const [k, v] of Object.entries(s.values)) values[k] = { ...v };
  const cleared: Record<string, Record<string, true>> = {};
  for (const [k, v] of Object.entries(s.cleared)) cleared[k] = { ...v };
  const created: Record<string, NewDraft> = {};
  for (const [k, v] of Object.entries(s.created)) created[k] = { ...v, seed: { ...v.seed } };
  return { values, cleared, created };
}

/** Engine thousandths -> display decimal ("1500" -> "1.5"). */
export function fmtMilli(value: number): string {
  const sign = value < 0 ? "-" : "";
  const abs = Math.abs(Math.trunc(value));
  const whole = Math.trunc(abs / 1000);
  const frac = String(abs % 1000).padStart(3, "0").replace(/0+$/, "");
  return frac ? `${sign}${whole}.${frac}` : `${sign}${whole}`;
}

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
      continue;
    }
    if (ch === "{" || ch === "[" || ch === "(") depth += 1;
    else if (ch === "}" || ch === "]" || ch === ")") depth -= 1;
    if (ch === "," && depth === 0) {
      parts.push(cur);
      cur = "";
      continue;
    }
    cur += ch;
  }
  if (cur.trim()) parts.push(cur);
  return parts;
}

// --- S08 generic schema-driven field helpers -------------------------------

/** Structured view of a schema field type (`tuple:`, `list:`, `ref:`, `flags:`). */
export type FieldTypeDesc =
  | { kind: "raw" | "text" | "bool" | "number_raw" | "number_milli" | "bits" | "unknown"; ty: string }
  | { kind: "flags"; prefixes: string[]; ty: string }
  | { kind: "ref"; table: string; ty: string }
  | { kind: "list"; inner: FieldTypeDesc; ty: string }
  | { kind: "tuple"; elems: FieldTypeDesc[]; ty: string };

export function parseFieldType(ty: string): FieldTypeDesc {
  const t = ty.trim();
  if (t.startsWith("flags:")) {
    const prefixes = t
      .slice("flags:".length)
      .split(",")
      .map((p) => p.trim())
      .filter(Boolean);
    return { kind: "flags", prefixes, ty };
  }
  if (t.startsWith("ref:")) return { kind: "ref", table: t.slice("ref:".length).trim(), ty };
  if (t.startsWith("list:")) {
    return { kind: "list", inner: parseFieldType(t.slice("list:".length)), ty };
  }
  if (t.startsWith("tuple:")) {
    const elems = t
      .slice("tuple:".length)
      .split(",")
      .map((e) => parseFieldType(e.trim()));
    return { kind: "tuple", elems, ty };
  }
  if (
    t === "raw" ||
    t === "text" ||
    t === "bool" ||
    t === "number_raw" ||
    t === "number_milli" ||
    t === "bits"
  ) {
    return { kind: t, ty };
  }
  return { kind: "unknown", ty };
}

/** Lists every `ref:<table>` target mentioned in a type string (nested included). */
export function refTablesInType(ty: string): string[] {
  const out: string[] = [];
  let rest = ty;
  while (true) {
    const pos = rest.indexOf("ref:");
    if (pos < 0) break;
    const after = rest.slice(pos + 4);
    const match = /^[A-Za-z0-9_]+/.exec(after);
    if (match && !out.includes(match[0])) out.push(match[0]);
    rest = after.slice(match ? match[0].length : 1);
  }
  return out;
}

export function fmtDecimal(value: number): string {
  if (!Number.isFinite(value)) return "";
  const rounded = Number.parseFloat(value.toPrecision(12));
  if (rounded === 0) return "0";
  return String(rounded);
}

/** Normalises a decimal input (comma accepted) to record-text decimal form. */
export function normalizeDecimalInput(raw: string): string | null {
  const t = raw.trim().replace(",", ".");
  if (!/^[+-]?(?:\d+(?:\.\d+)?|\.\d+)$/.test(t)) return null;
  let s = t.startsWith("+") ? t.slice(1) : t;
  if (s.startsWith(".")) s = `0${s}`;
  if (s.startsWith("-.")) s = `-0${s.slice(1)}`;
  const dot = s.indexOf(".");
  const intRaw = dot >= 0 ? s.slice(0, dot) : s;
  const frac = dot >= 0 ? s.slice(dot + 1) : null;
  let intPart = intRaw.replace(/^(-?)0+(?=\d)/, "$1");
  if (intPart === "" || intPart === "-") intPart += "0";
  if (frac === null) return intPart;
  return `${intPart}.${frac}`;
}

export function parseTextList(text: string): string[] {
  const t = text.trim();
  if (!t.startsWith("[") || !t.endsWith("]")) return [];
  const inner = t.slice(1, -1).trim();
  if (!inner) return [];
  return splitTopLevel(inner).map((part) => unquoteKitText(part.trim()));
}

export function serializeTextList(items: string[]): string {
  return `[${items.map((item) => quoteKitText(item)).join(", ")}]`;
}

export function parseMilliList(text: string): string[] {
  const t = text.trim();
  if (!t.startsWith("[") || !t.endsWith("]")) return [];
  const inner = t.slice(1, -1).trim();
  if (!inner) return [];
  return splitTopLevel(inner).map((part) => {
    const token = part.trim();
    return normalizeDecimalInput(token) ?? token;
  });
}

export function serializeMilliList(items: string[]): string {
  const tokens = items.map((item) => {
    const normalized = normalizeDecimalInput(item);
    return normalized ?? item.trim();
  });
  return `[${tokens.join(", ")}]`;
}

export function serializeDecimalListFromNumbers(values: number[]): string {
  return `[${values.map((v) => fmtDecimal(v)).join(", ")}]`;
}

export function parseTupleElements(text: string): string[] {
  let t = text.trim();
  if (t.startsWith("(") && t.endsWith(")")) t = t.slice(1, -1);
  if (!t.trim()) return [];
  return splitTopLevel(t).map((part) => part.trim());
}

export function serializeTupleElements(elems: string[]): string {
  return `(${elems.map((e) => e.trim()).join(", ")})`;
}

/** Generic `list:tuple:…` rows: each row keeps its element raw kit texts. */
export function parseTypedTupleList(text: string): string[][] {
  const t = text.trim();
  if (!t.startsWith("[") || !t.endsWith("]")) return [];
  const inner = t.slice(1, -1).trim();
  if (!inner) return [];
  const rows: string[][] = [];
  for (const part of splitTopLevel(inner)) {
    let s = part.trim();
    if (!s) continue;
    if (s.startsWith("(") && s.endsWith(")")) s = s.slice(1, -1);
    else if (s.startsWith("[") && s.endsWith("]")) s = s.slice(1, -1);
    const elems = s.trim() ? splitTopLevel(s).map((e) => e.trim()) : [];
    rows.push(elems);
  }
  return rows;
}

export function serializeTypedTupleList(rows: string[][]): string {
  const parts = rows.map((row) => `(${row.map((e) => e.trim()).join(", ")})`);
  return `[${parts.join(", ")}]`;
}

export function normalizeTupleListText(text: string): string {
  return serializeTypedTupleList(parseTypedTupleList(text));
}

/** Display text of one typed tuple element (text is unquoted, numbers trimmed). */
export function elementDisplay(desc: FieldTypeDesc, rawToken: string): string {
  const token = rawToken.trim();
  if (desc.kind === "text") return unquoteKitText(token);
  if (desc.kind === "bool") return token === "true" || token === "1" ? "true" : "false";
  if (desc.kind === "number_milli") {
    return token.replace(",", ".");
  }
  return token;
}

/** Raw kit text of one typed tuple element from its display text. */
export function elementRawFromDisplay(desc: FieldTypeDesc, display: string): string {
  switch (desc.kind) {
    case "text":
      return quoteKitText(display);
    case "bool":
      return display.trim() === "true" ? "true" : "false";
    case "number_milli":
      // Keep exactly what the user is typing; save-time normalisation and
      // validation handle the final decimal form.
      return display.trim().replace(",", ".");
    case "number_raw":
    case "ref":
    case "raw":
    default:
      return display.trim();
  }
}

export interface TemplateStackRow {
  troop: string;
  min: string;
  max: string;
  flagsMask: string;
}

const DEFAULT_PMF_VALUES: Record<string, number> = { pmf_is_prisoner: 1 };

export function parseTemplateStacks(text: string): TemplateStackRow[] {
  return parseTypedTupleList(text).map((row) => {
    let flagsMask = "0";
    const rawFlags = (row[3] ?? "").trim();
    if (rawFlags.startsWith("[") && rawFlags.endsWith("]")) {
      let sum = 0;
      for (const item of splitTopLevel(rawFlags.slice(1, -1))) {
        const name = item.trim();
        if (!name) continue;
        sum |= DEFAULT_PMF_VALUES[name] ?? 0;
      }
      flagsMask = String(sum);
    } else if (/^\d+$/.test(rawFlags)) {
      flagsMask = rawFlags;
    }
    return {
      troop: (row[0] ?? "").trim(),
      min: (row[1] ?? "0").trim() || "0",
      max: (row[2] ?? "0").trim() || "0",
      flagsMask,
    };
  });
}

export function serializeTemplateStacks(rows: TemplateStackRow[]): string {
  const parts = rows.map((row) => {
    const base = [row.troop.trim(), row.min.trim() || "0", row.max.trim() || "0"];
    const mask = row.flagsMask.trim();
    if (mask !== "" && mask !== "0") base.push(mask);
    return `(${base.join(", ")})`;
  });
  return `[${parts.join(", ")}]`;
}

export function parseStructText(text: string): Map<string, string> {
  const out = new Map<string, string>();
  const t = text.trim();
  if (!t.startsWith("{") || !t.endsWith("}")) return out;
  for (const item of splitTopLevel(t.slice(1, -1))) {
    const trimmed = item.trim();
    const sp = trimmed.search(/[\s=]/);
    if (sp > 0) {
      const value = trimmed.slice(sp + 1).trim().replace(/^=\s*/, "");
      out.set(trimmed.slice(0, sp), value);
    }
  }
  return out;
}

function asRecordObject(value: unknown): Record<string, unknown> | null {
  if (value && typeof value === "object" && !Array.isArray(value)) {
    return value as Record<string, unknown>;
  }
  return null;
}

/** Packed-part raw display values of a `bits` field. */
export function partValues(field: TableField, schemaField: WorkshopSchemaField): Map<string, string> {
  const out = new Map<string, string>();
  const obj = asRecordObject(field.value);
  if (obj && !Array.isArray(field.value)) {
    // Decoded record JSON may hold a named struct or `{"list": [...]}`.
    const list = obj.list;
    if (!Array.isArray(list) && schemaField.parts.some((p) => p.name in obj)) {
      for (const part of schemaField.parts) {
        const v = obj[part.name];
        if (typeof v === "number" || typeof v === "string") out.set(part.name, String(v));
        else if (typeof v === "boolean") out.set(part.name, v ? "1" : "0");
      }
      for (const part of schemaField.parts) {
        if (!out.has(part.name)) {
          const textValues = parseStructText(field.text);
          out.set(part.name, textValues.get(part.name) ?? "0");
        }
      }
      return out;
    }
  }
  if (typeof field.value === "number" && Number.isSafeInteger(field.value)) {
    const v = BigInt(field.value);
    for (const part of schemaField.parts) {
      const mask = (1n << BigInt(part.width)) - 1n;
      out.set(part.name, ((v >> BigInt(part.shift)) & mask).toString());
    }
    return out;
  }
  const parsed = parseStructText(field.text);
  for (const part of schemaField.parts) {
    out.set(part.name, parsed.get(part.name) ?? "0");
  }
  return out;
}

/** Names of a `flags:` field's current set (from decoded JSON or kit text). */
export function parseFlagNames(field: TableField | undefined): string[] {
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
          // Decoded flags arrive as `{ list: [...] }` through the record DTO.
          if (Array.isArray(obj.list)) {
            names.push(...(fromUnknown(obj.list) ?? []));
            continue;
          }
          const keys = Object.keys(obj);
          if (keys.length === 1 && keys[0] === "rest") {
            const rest = obj.rest;
            if (typeof rest === "number" || typeof rest === "string") names.push(`{rest ${rest}}`);
          } else if (keys.length === 1) {
            names.push(keys[0] as string);
          }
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
  if (typeof field.value === "number" && field.value === 0) return [];
  const text = field.text.trim();
  if (text.startsWith("[") && text.endsWith("]")) {
    const names: string[] = [];
    for (const item of splitTopLevel(text.slice(1, -1))) {
      const name = item.trim();
      if (!name) continue;
      const rest = /^\{?\s*rest\s+([^\s}]+)\s*\}?$/.exec(name);
      if (rest) names.push(`{rest ${rest[1]}}`);
      else if (!name.startsWith("{")) names.push(name);
    }
    return names;
  }
  if (/^\d+$/.test(text)) return [];
  return direct ?? [];
}

export function serializeFlags(names: string[], schemaField?: WorkshopSchemaField): string {
  const unique = Array.from(new Set(names.filter(Boolean)));
  if (schemaField) {
    const order = new Map(schemaField.flagConstants.map((c, i) => [c.name, i]));
    unique.sort((a, b) => (order.get(a) ?? 900) - (order.get(b) ?? 900));
    if (unique.length === 0 && schemaField.zero) return `[${schemaField.zero}]`;
  }
  return `[${unique.join(", ")}]`;
}

/** Toggles one flag in the kit-layout text; `femaleZero` enforces the
 *  Erkek/Kadın radio semantics of `tf_female`. */
export function toggleFlagText(
  currentText: string,
  flagName: string,
  schemaField: WorkshopSchemaField,
  femaleZero = false,
): string {
  const names = parseFlagNamesFromText(currentText);
  const set = new Set(names.filter((n) => n !== schemaField.zero));
  if (femaleZero && flagName === "tf_female") {
    if (set.has("tf_female")) set.delete("tf_female");
    else set.add("tf_female");
  } else if (set.has(flagName)) {
    set.delete(flagName);
  } else {
    set.add(flagName);
  }
  return serializeFlags(Array.from(set), schemaField);
}

export function parseFlagNamesFromText(text: string): string[] {
  return parseFlagNames({ name: "", ty: "flags", written: false, value: null, text });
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
      .map((part) => part.trim().replace(/^[("'\[]+/, "").replace(/["')\]]+$/, ""))
      .filter((s) => s.length > 0);
  }
  return [];
}

export function serializeRefList(ids: string[]): string {
  const cleaned = ids.map((s) => s.trim()).filter(Boolean);
  return `[${cleaned.join(", ")}]`;
}

/** Initial display text of one scalar/packed field (or part of a bits pack). */
export function initialDisplay(
  field: TableField | undefined,
  schemaField: WorkshopSchemaField | undefined,
  partName?: string,
): string {
  if (!field) return "";
  if (field.ty === "bits" || (schemaField && schemaField.ty === "bits")) {
    if (!schemaField) return field.text;
    const parts = partValues(field, schemaField);
    if (partName) {
      const raw = parts.get(partName) ?? "";
      const part = schemaField.parts.find((p) => p.name === partName);
      if (part?.ty?.startsWith("flags:") || part?.ty?.startsWith("ref:")) {
        // Packed typed parts decode to a bare number in `value`; the readable
        // names/refs live in the printed struct text (`field.text`).
        const textMap = parseStructText(field.text);
        const fromText = textMap.get(partName);
        if (part.ty.startsWith("flags:")) {
          if (fromText !== undefined && fromText.trim() !== "" && fromText.trim() !== "0") return fromText.trim();
          if (raw === "" || raw === "0") return "[]";
          return fromText?.trim() || "[]";
        }
        if (fromText !== undefined && fromText.trim() !== "" && fromText.trim() !== "0") return fromText.trim();
        if (raw === "" || raw === "0") return "";
        return fromText?.trim() ?? raw;
      }
      return raw === "" ? "0" : raw;
    }
    return "";
  }
  if (field.ty === "text") {
    return typeof field.value === "string" ? field.value : unquoteKitText(field.text);
  }
  if (field.ty === "number_milli") {
    // The backend DTO carries the record-text / atlas number itself (0.9),
    // not thousandths; thousandths are only the language's internal unit.
    if (typeof field.value === "number") return fmtDecimal(field.value);
    return field.text.trim();
  }
  if (field.ty === "bool") {
    return field.value === true || field.value === 1 || field.text === "true" ? "true" : "false";
  }
  if (field.ty.startsWith("list:tuple:")) {
    const text = field.text.trim();
    if (text) return normalizeTupleListText(text);
    const obj = asRecordObject(field.value);
    if (obj && Array.isArray(obj.list) && obj.list.length === 0) return "[]";
    const legacy = parseTupleRows(field);
    if (legacy.length > 0) return serializeTupleRows(legacy);
    return "[]";
  }
  if (field.ty === "list:text") {
    if (field.text.trim()) return serializeTextList(parseTextList(field.text));
    const obj = asRecordObject(field.value);
    if (obj && Array.isArray(obj.list)) {
      return serializeTextList(obj.list.map((item) => (typeof item === "string" ? item : String(item ?? ""))));
    }
    return "[]";
  }
  if (field.ty === "list:number_milli") {
    if (field.text.trim()) return serializeMilliList(parseMilliList(field.text));
    const obj = asRecordObject(field.value);
    if (obj && Array.isArray(obj.list)) {
      const nums = obj.list.filter((v): v is number => typeof v === "number");
      return serializeDecimalListFromNumbers(nums);
    }
    return "[]";
  }
  if (field.ty.startsWith("tuple:")) {
    const text = field.text.trim();
    if (text) return serializeTupleElements(parseTupleElements(text));
    return "";
  }
  if (field.ty.startsWith("flags:")) {
    const names = parseFlagNames(field);
    return serializeFlags(names, schemaField);
  }
  if (field.ty.startsWith("list:ref:") || field.ty === "list:ref") {
    return serializeRefList(parseRefList(field));
  }
  if (field.ty.startsWith("ref:")) {
    if (typeof field.value === "string") return field.value;
    const text = field.text.trim();
    if (text) return text;
    if (schemaField?.zero) return schemaField.zero;
    if (schemaField?.none !== null && schemaField?.none !== undefined) return "none";
    return "";
  }
  if (field.ty === "raw") {
    if (field.text.trim()) return field.text.trim();
    if (typeof field.value === "string") return field.value;
    return "";
  }
  if (typeof field.value === "number") return String(field.value);
  if (typeof field.value === "string" && field.ty === "number_raw") {
    return field.value;
  }
  return field.text;
}

/** Synthetic base field list for a `like none` new draft. */
export function emptyBaseFields(schema: WorkshopSchema): TableField[] {
  return schema.fields.map((f) => ({
    name: f.name,
    ty: f.ty,
    written: false,
    value: null,
    text: "",
  }));
}

/** Synthetic record view for an unsaved draft. */
export function draftRecord(draft: NewDraft, schema: WorkshopSchema): TableRecord {
  const fields = draft.baseFields.length > 0 ? draft.baseFields : emptyBaseFields(schema);
  return {
    kind: draft.kind,
    id: draft.id,
    mode: draft.mode,
    like: draft.like,
    file: draft.file,
    line: 0,
    error: null,
    fields: fields.map((f) => ({ ...f })),
  };
}

export function scalarKitText(schemaField: WorkshopSchemaField, raw: string): string {
  const ty = schemaField.ty;
  if (ty === "text") return quoteKitText(raw);
  if (ty === "number_milli") {
    const parsed = Number.parseFloat(raw.replace(",", "."));
    return Number.isFinite(parsed) ? String(Math.round(parsed * 1000)) : raw.trim();
  }
  if (ty === "bool") return raw === "true" ? "true" : "false";
  return raw.trim();
}

export function bitsStructText(
  schemaField: WorkshopSchemaField,
  valueOf: (partName: string) => string,
): string {
  const pairs = schemaField.parts.map((p) => `${p.name} ${valueOf(p.name).trim() || "0"}`);
  return `{${pairs.join(", ")}}`;
}

export interface FieldEdit {
  name: string;
  text: string;
}

export interface ComputedEdits {
  edits: FieldEdit[];
  clears: string[];
  /** For like-none drafts: required fields that are still empty. */
  missingRequired: string[];
  /** Aggregated changed part count for the form's dirty badge. */
  dirtyParts: number;
}

function initialForPart(record: TableRecord, schemaField: WorkshopSchemaField, partName: string): string {
  const field = record.fields.find((f) => f.name === schemaField.name);
  return initialDisplay(field, schemaField, partName);
}

/** Compares drafts against the record/base and produces kit-layout edits. */
export function computeEdits(
  record: TableRecord,
  schema: WorkshopSchema,
  key: string,
  state: EditorState,
  draft: NewDraft | null,
): ComputedEdits {
  const edits: FieldEdit[] = [];
  const clears: string[] = [];
  const missingRequired: string[] = [];
  let dirtyParts = 0;
  const values = state.values[key] ?? {};
  const cleared = state.cleared[key] ?? {};
  const isNew = draft !== null;

  for (const sf of schema.fields) {
    if (sf.name === "id") continue;
    const field = record.fields.find((f) => f.name === sf.name);
    if (isNew) {
      // New draft: write the fields changed relative to the base (or, for
      // like none, every populated field). Required empty fields are listed.
      if (sf.ty === "bits") {
        let changedParts: string[] = [];
        let hasAny = false;
        const partText: Record<string, string> = {};
        for (const part of sf.parts) {
          const draftKey = `${sf.name}.${part.name}`;
          const init = initialForPart(record, sf, part.name);
          const cur = values[draftKey] ?? init;
          partText[part.name] = cur;
          if (cur.trim() !== "") hasAny = true;
          const differs = cur.trim() !== init.trim();
          const seeded = draft?.seed[sf.name] === true;
          if (differs || (seeded && cur.trim() !== "")) changedParts.push(part.name);
        }
        if (draft && draft.like === null && draft.mode === "new") {
          // like none: write the whole required pack with whatever is filled.
          if (sf.required && !hasAny) missingRequired.push(sf.name);
          if (hasAny) {
            edits.push({ name: sf.name, text: bitsStructText(sf, (p) => partText[p] ?? "0") });
            dirtyParts += Math.max(1, changedParts.length);
          }
        } else if (changedParts.length > 0) {
          edits.push({ name: sf.name, text: bitsStructText(sf, (p) => partText[p] ?? "0") });
          dirtyParts += changedParts.length;
        }
        continue;
      }
      const init = initialDisplay(field, sf);
      const cur = values[sf.name] ?? init;
      const seeded = draft?.seed[sf.name] === true;
      const likeNone = draft ? draft.like === null && draft.mode === "new" : false;
      const populated = cur.trim() !== "";
      if (likeNone) {
        if (sf.required && !populated && !(sf.ty.startsWith("flags:") && sf.default !== null)) {
          missingRequired.push(sf.name);
        }
        if (populated || seedHas(sf.name, sf)) {
          if (cur.trim() !== init.trim() || populated) {
            edits.push({ name: sf.name, text: kitTextForNonBits(sf, cur) });
            if (cur.trim() !== init.trim()) dirtyParts += 1;
          }
        }
        continue;
      }
      if (cur !== init || seeded) {
        if (cur !== init) dirtyParts += partCount(sf);
        // Seeded duplicate fields are written even when equal to the base.
        if (cur !== init || seeded) {
          edits.push({ name: sf.name, text: kitTextForNonBits(sf, cur) });
          if (seeded && cur === init) dirtyParts += 1;
        }
      }
      continue;
    }

    // Existing project record.
    if (cleared[sf.name]) {
      clears.push(sf.name);
      dirtyParts += 1;
      continue;
    }
    if (sf.ty === "bits") {
      const changedParts: string[] = [];
      const currentParts: Record<string, string> = {};
      for (const part of sf.parts) {
        const draftKey = `${sf.name}.${part.name}`;
        const init = initialForPart(record, sf, part.name);
        const cur = values[draftKey] ?? init;
        currentParts[part.name] = cur;
        if (cur.trim() !== init.trim()) changedParts.push(part.name);
      }
      if (changedParts.length > 0) {
        edits.push({ name: sf.name, text: bitsStructText(sf, (p) => currentParts[p] ?? "0") });
        dirtyParts += changedParts.length;
      }
      continue;
    }
    const init = initialDisplay(field, sf);
    const cur = values[sf.name] ?? init;
    if (cur !== init) {
      edits.push({ name: sf.name, text: kitTextForNonBits(sf, cur) });
      dirtyParts += partCount(sf);
    }
  }
  return { edits, clears, missingRequired, dirtyParts };
}

function seedHas(fieldName: string, sf: WorkshopSchemaField): boolean {
  // For like none there is no base record to seed from; kept for symmetry.
  void fieldName;
  void sf;
  return false;
}

function partCount(sf: WorkshopSchemaField): number {
  return sf.ty === "bits" ? Math.max(1, sf.parts.length) : 1;
}

export function kitTextForNonBits(sf: WorkshopSchemaField, raw: string): string {
  const ty = sf.ty;
  if (ty === "text") return quoteKitText(raw);
  if (ty === "number_milli") {
    // Record text stores the decimal value (0.5), not thousandths (500).
    return normalizeDecimalInput(raw) ?? raw.trim();
  }
  if (ty === "bool") return raw === "true" ? "true" : "false";
  if (ty.startsWith("flags:")) return serializeFlags(parseFlagNamesFromText(raw), sf);
  if (ty.startsWith("list:ref:")) return serializeRefList(parseRefListFromText(raw));
  if (ty === "list:text") return serializeTextList(parseTextList(raw));
  if (ty === "list:number_milli") return serializeMilliList(parseMilliList(raw));
  if (ty.startsWith("tuple:")) return serializeTupleElements(parseTupleElements(raw));
  if (ty.startsWith("list:tuple:")) return normalizeTupleListText(raw);
  return raw.trim();
}

// --- Tuple-list rows (item mesh list: `("mesh_name", modifier_bits)`) ------

export interface TupleRow {
  name: string;
  value: string;
}

export function parseTupleRowsFromText(text: string): TupleRow[] {
  const t = text.trim();
  if (!t.startsWith("[") || !t.endsWith("]")) return [];
  const inner = t.slice(1, -1).trim();
  if (!inner) return [];
  const rows: TupleRow[] = [];
  for (const part of splitTopLevel(inner)) {
    let s = part.trim();
    if (!s) continue;
    if (s.startsWith("(") && s.endsWith(")")) s = s.slice(1, -1);
    const fields = splitTopLevel(s);
    const rawName = (fields[0] ?? "").trim();
    if (!rawName) continue;
    const name = unquoteKitText(rawName);
    const value = (fields[1] ?? "0").trim() || "0";
    rows.push({ name, value });
  }
  return rows;
}

/** Rows decoded from the DTO value (`{list: [[name, value], ...]}`) or kit text. */
export function parseTupleRows(field: TableField | undefined): TupleRow[] {
  if (!field) return [];
  const out: TupleRow[] = [];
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
  if (out.length > 0) return out;
  const text = field.text.trim();
  return text ? parseTupleRowsFromText(text) : [];
}

export function serializeTupleRows(rows: TupleRow[]): string {
  const parts = rows.map(
    (row) => `(${quoteKitText(row.name.trim())}, ${row.value.trim() || "0"})`,
  );
  return `[${parts.join(", ")}]`;
}

export function addTupleRowText(currentText: string, name: string, value = "0"): string {
  const rows = parseTupleRowsFromText(currentText);
  rows.push({ name: name.trim(), value: value.trim() || "0" });
  return serializeTupleRows(rows);
}

export function updateTupleRowText(
  currentText: string,
  index: number,
  patch: Partial<TupleRow>,
): string {
  const rows = parseTupleRowsFromText(currentText);
  const row = rows[index];
  if (!row) return currentText;
  if (patch.name !== undefined) row.name = patch.name;
  if (patch.value !== undefined) row.value = patch.value;
  return serializeTupleRows(rows);
}

export function removeTupleRowText(currentText: string, index: number): string {
  const rows = parseTupleRowsFromText(currentText);
  rows.splice(index, 1);
  return serializeTupleRows(rows);
}

export function moveTupleRowText(currentText: string, index: number, delta: number): string {
  const rows = parseTupleRowsFromText(currentText);
  const target = index + delta;
  if (index < 0 || index >= rows.length || target < 0 || target >= rows.length) return currentText;
  const tmp = rows[index] as TupleRow;
  rows[index] = rows[target] as TupleRow;
  rows[target] = tmp;
  return serializeTupleRows(rows);
}

export function parseRefListFromText(text: string): string[] {
  return parseRefList({ name: "", ty: "list:ref", written: false, value: null, text });
}

/** Insert an item id at the end of an inventory kit text (no duplicates enforced). */
export function addToListText(currentText: string, id: string): string {
  const ids = parseRefListFromText(currentText);
  if (!ids.includes(id)) ids.push(id);
  return serializeRefList(ids);
}

export function removeFromListText(currentText: string, index: number): string {
  const ids = parseRefListFromText(currentText);
  ids.splice(index, 1);
  return serializeRefList(ids);
}

export function moveInListText(currentText: string, index: number, delta: number): string {
  const ids = parseRefListFromText(currentText);
  const target = index + delta;
  if (index < 0 || index >= ids.length || target < 0 || target >= ids.length) return currentText;
  const tmp = ids[index] as string;
  ids[index] = ids[target] as string;
  ids[target] = tmp;
  return serializeRefList(ids);
}

export const TROOP_SKILL_LABELS: Record<string, string> = {
  trade: "Ticaret",
  leadership: "Liderlik",
  prisoner_management: "Esir Yönetimi",
  persuasion: "İkna",
  engineer: "Mühendislik",
  first_aid: "İlk Yardım",
  surgery: "Cerrahi",
  wound_treatment: "Yara Tedavisi",
  inventory_management: "Envanter Yönetimi",
  spotting: "Gözcülük",
  pathfinding: "Yol Bulma",
  tactics: "Taktik",
  tracking: "İz Sürme",
  trainer: "Eğitmen",
  looting: "Talan",
  horse_archery: "Atlı Okçuluk",
  riding: "Binicilik",
  athletics: "Atletizm",
  shield: "Kalkan",
  weapon_master: "Silah Ustası",
  power_draw: "Güçlü Çekiş",
  power_throw: "Güçlü Atış",
  power_strike: "Güçlü Vuruş",
  ironflesh: "Demir Beden",
};

export const TROOP_ATTRIBUTE_LABELS: Record<string, string> = {
  strength: "Güç",
  agility: "Çeviklik",
  intelligence: "Zekâ",
  charisma: "Karizma",
  level: "Seviye",
};

export const TROOP_PROFICIENCY_LABELS: Record<string, string> = {
  one_handed: "Tek El",
  two_handed: "İki El",
  polearm: "Mızrak",
  archery: "Okçuluk",
  crossbow: "Arbalet",
  throwing: "Atma",
  firearm: "Ateşli",
};

export const TROOP_FLAG_LABELS: Record<string, string> = {
  tf_female: "Kadın",
  tf_undead: "Ölümsüz",
  tf_hero: "Kahraman",
  tf_inactive: "Pasif",
  tf_unkillable: "Öldürülemez",
  tf_allways_fall_dead: "Daima Ölür",
  tf_no_capture_alive: "Canlı Esir Alınamaz",
  tf_mounted: "Ata Biner",
  tf_is_merchant: "Tüccar",
  tf_randomize_face: "Yüzü Rastgele",
  tf_unmoveable_in_party_window: "Parti Penceresinde Taşınamaz",
};

export const TROOP_GUARANTEE_LABELS: Array<[string, string]> = [
  ["tf_guarantee_armor", "Zırh"],
  ["tf_guarantee_helmet", "Kask"],
  ["tf_guarantee_gloves", "Eldiven"],
  ["tf_guarantee_boots", "Çizme"],
  ["tf_guarantee_horse", "At"],
  ["tf_guarantee_shield", "Kalkan"],
  ["tf_guarantee_ranged", "Menzilli"],
  ["tf_guarantee_polearm", "Mızrak"],
];

/** Clamps/validates an integer display value against a part width. */
export function parsePartInt(raw: string, width?: number): { ok: boolean; value: number; max?: number } {
  const text = raw.trim();
  if (!/^-?\d+$/.test(text)) return { ok: false, value: NaN, max: width ? 2 ** width - 1 : undefined };
  const value = Number.parseInt(text, 10);
  const max = width ? 2 ** width - 1 : undefined;
  const ok = Number.isFinite(value) && value >= 0 && (max === undefined || value <= max);
  return { ok, value, max };
}

/** Two records sharing (kind, id) in different files are a duplicate definition. */
export function duplicateKeys(records: TableRecord[]): Set<string> {
  const counts = new Map<string, number>();
  for (const r of records) {
    if ((r.mode as string) === "native") continue;
    const k = `${r.kind}.${r.id}`;
    counts.set(k, (counts.get(k) ?? 0) + 1);
  }
  const out = new Set<string>();
  for (const r of records) {
    if ((r.mode as string) === "native") continue;
    const k = `${r.kind}.${r.id}`;
    if ((counts.get(k) ?? 0) > 1) out.add(recordKey(r));
  }
  return out;
}

export function effectiveId(field: TableField | undefined): string {
  if (!field) return "none";
  const raw = initialDisplay(field, undefined).trim();
  return raw === "" ? "none" : raw;
}

/** Terfi grafiğinde seçili kayda döngüyle dönüş var mı? */
export function upgradeCycle(selectedId: string, upgrades: Map<string, string[]>): string[] | null {
  if (!upgrades.has(selectedId)) return null;
  const stack: Array<{ id: string; path: string[] }> = [{ id: selectedId, path: [selectedId] }];
  const seen = new Set<string>();
  while (stack.length > 0) {
    const { id, path } = stack.pop()!;
    for (const next of upgrades.get(id) ?? []) {
      if (next === "none" || next === "" || next === "0") continue;
      if (next === selectedId) return [...path, next];
      if (path.includes(next)) return [...path, next];
      if (seen.has(next)) continue;
      seen.add(next);
      stack.push({ id: next, path: [...path, next] });
    }
  }
  return null;
}

export function itemTypeOfNames(flagsText: string): string {
  const names = parseFlagNamesFromText(flagsText);
  return names.find((n) => n.startsWith("itp_type_")) ?? "";
}

export function itemTypeOf(item: TableRecord): string {
  const flags = item.fields.find((f) => f.name === "item_flags");
  if (!flags) return "";
  const names = parseFlagNames(flags);
  const fromNames = names.find((n) => n.startsWith("itp_type_"));
  if (fromNames) return fromNames;
  const match = /itp_type_[a-z_]+/.exec(flags.text);
  if (match) return match[0];
  return "";
}

/** Kit item type names (`header_items.py:13-32`) plus legacy S06 aliases. */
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
  // Legacy S06 spellings kept so older saved fixtures and tests stay readable.
  itp_type_one_handed_weapon: "Tek El Silah",
  itp_type_two_handed_weapon: "İki El Silah",
  itp_type_thrown_weapon: "Atma Silahı",
  itp_type_books: "Kitap",
};

export function itemTypeLabel(typeName: string): string {
  if (!typeName) return "Tür seçilmedi";
  return ITEM_TYPE_LABELS[typeName] ?? typeName.replace("itp_type_", "Tür: ");
}

export const ITEM_STAT_LABELS: Record<string, string> = {
  head_armor: "Baş Zırhı",
  body_armor: "Gövde Zırhı",
  leg_armor: "Bacak Zırhı",
  weight: "Ağırlık",
  difficulty: "Güçlük",
  hit_points: "Dayanıklılık",
  swing_damage: "Kesme Hasarı",
  swing_damage_type: "Kesme Hasar Türü",
  thrust_damage: "Dürtme Hasarı",
  thrust_damage_type: "Dürtme Hasar Türü",
  weapon_length: "Uzunluk",
  speed_rating: "Hız",
  shoot_speed: "Atış Hızı",
  max_ammo: "Mermi Kapasitesi",
  abundance: "Bolluk",
};

export const ITEM_DAMAGE_TYPE_LABELS: Record<string, string> = {
  "0": "Kesme (cut)",
  "1": "Delme (pierce)",
  "2": "Ezme (blunt)",
};

const ITEM_STAT_PROMINENT: Record<string, string[]> = {
  itp_type_one_handed_wpn: ["weight", "difficulty", "speed_rating", "weapon_length", "swing_damage", "swing_damage_type", "thrust_damage", "thrust_damage_type"],
  itp_type_two_handed_wpn: ["weight", "difficulty", "speed_rating", "weapon_length", "swing_damage", "swing_damage_type", "thrust_damage", "thrust_damage_type"],
  itp_type_polearm: ["weight", "difficulty", "speed_rating", "weapon_length", "swing_damage", "swing_damage_type", "thrust_damage", "thrust_damage_type"],
  itp_type_bow: ["weight", "difficulty", "speed_rating", "shoot_speed", "thrust_damage", "thrust_damage_type", "max_ammo", "weapon_length"],
  itp_type_crossbow: ["weight", "difficulty", "speed_rating", "shoot_speed", "thrust_damage", "thrust_damage_type", "max_ammo", "weapon_length"],
  itp_type_thrown: ["weight", "difficulty", "speed_rating", "shoot_speed", "thrust_damage", "thrust_damage_type", "max_ammo", "weapon_length"],
  itp_type_pistol: ["weight", "difficulty", "speed_rating", "shoot_speed", "thrust_damage", "thrust_damage_type", "max_ammo", "weapon_length"],
  itp_type_musket: ["weight", "difficulty", "speed_rating", "shoot_speed", "thrust_damage", "thrust_damage_type", "max_ammo", "weapon_length"],
  itp_type_arrows: ["weight", "abundance", "weapon_length", "thrust_damage", "thrust_damage_type", "max_ammo"],
  itp_type_bolts: ["weight", "abundance", "weapon_length", "thrust_damage", "thrust_damage_type", "max_ammo"],
  itp_type_bullets: ["weight", "abundance", "weapon_length", "thrust_damage", "thrust_damage_type", "max_ammo"],
  itp_type_head_armor: ["weight", "head_armor", "body_armor", "leg_armor", "abundance", "difficulty"],
  itp_type_body_armor: ["weight", "head_armor", "body_armor", "leg_armor", "abundance", "difficulty"],
  itp_type_foot_armor: ["weight", "head_armor", "body_armor", "leg_armor", "abundance", "difficulty"],
  itp_type_hand_armor: ["weight", "head_armor", "body_armor", "leg_armor", "abundance", "difficulty"],
  itp_type_shield: ["weight", "hit_points", "body_armor", "difficulty", "speed_rating", "weapon_length", "abundance"],
  itp_type_horse: ["weight", "body_armor", "difficulty", "speed_rating", "abundance"],
  itp_type_animal: ["weight", "body_armor", "difficulty", "speed_rating", "abundance"],
  itp_type_goods: ["weight", "abundance"],
  itp_type_book: ["weight", "abundance"],
};

/** Splits schema stat parts into prominent-by-type and the rest (never hidden). */
export function prominentItemStats(
  typeName: string,
  allParts: string[],
): { prominent: string[]; others: string[] } {
  const desired = ITEM_STAT_PROMINENT[typeName];
  if (!desired) return { prominent: [...allParts], others: [] };
  const known = new Set(allParts);
  const prominent = desired.filter((p) => known.has(p));
  const rest = allParts.filter((p) => !prominent.includes(p));
  return { prominent: prominent.length > 0 ? prominent : [...allParts], others: rest };
}

/** Kit `get_weight`: the 8-bit weight part is 4 × the game's kg value. */
export function itemWeightKg(rawWeight: string): string | null {
  const text = rawWeight.trim();
  if (!/^\d+$/.test(text)) return null;
  const kg = (Number.parseInt(text, 10) * 0.25).toLocaleString("tr-TR", {
    maximumFractionDigits: 2,
  });
  return kg;
}

export const ITEM_FLAG_LABELS: Record<string, string> = {
  itp_unique: "Tekil (Unique)",
  itp_always_loot: "Her Zaman Yağmalanır",
  itp_no_parry: "Savuşturulamaz",
  itp_default_ammo: "Varsayılan Mermi",
  itp_merchandise: "Dükkânda Satılır",
  itp_wooden_attack: "Ahşap Saldırı",
  itp_wooden_parry: "Ahşap Savuşturma",
  itp_food: "Yiyecek",
  itp_cant_reload_on_horseback: "Atta Yenilenemez",
  itp_two_handed: "İki Elde Kullanılır",
  itp_primary: "Birincil Silah",
  itp_secondary: "İkincil Silah",
  itp_covers_legs: "Bacakları Örter",
  itp_consumable: "Tüketilebilir",
  itp_bonus_against_shield: "Kalkana Karşı Bonus",
  itp_penalty_with_shield: "Kalkanla Ceza",
  itp_cant_use_on_horseback: "Atta Kullanılamaz",
  itp_civilian: "Sivil",
  itp_fit_to_head: "Başa Oturur",
  itp_covers_head: "Başı Örter",
  itp_crush_through: "Savunmayı Kırar",
  itp_remove_item_on_use: "Kullanımda Tükenir",
  itp_unbalanced: "Dengesiz",
  itp_covers_beard: "Sakalı Gizler",
  itp_no_pick_up_from_ground: "Yerden Alınamaz",
  itp_can_knock_down: "Devirebilir",
  itp_covers_hair: "Saçı Gizler",
  itp_force_show_body: "Gövdeyi Göster",
  itp_force_show_left_hand: "Sol Eli Göster",
  itp_force_show_right_hand: "Sağ Eli Göster",
  itp_covers_hair_partially: "Saçı Kısmen Gizler",
  itp_extra_penetration: "Ek Delme",
  itp_has_bayonet: "Süngülü",
  itp_cant_reload_while_moving: "Hareket Halinde Yenilenemez",
  itp_ignore_gravity: "Yer Çekimini Yok Sayar",
  itp_ignore_friction: "Sürtünmeyi Yok Sayar",
  itp_is_pike: "Mızrak (Pike)",
  itp_offset_musket: "Tüfek Konumu",
  itp_no_blur: "Bulanıklaşmaz",
  itp_cant_reload_while_moving_mounted: "At Üstünde Hareketle Yenilenemez",
  itp_has_upper_stab: "Üstten Saplama",
  itp_disable_agent_sounds: "Ajan Seslerini Kapat",
  itp_kill_info_bits: "Öldürme Bilgisi (bit)",
  itp_kill_info_mask: "Öldürme Bilgisi Maskesi",
  itp_attachment_mask: "Bağlantı Maskesi",
};

export const ITEM_ATTACHMENT_LABELS: Record<string, string> = {
  itp_force_attach_left_hand: "Zorla: Sol El",
  itp_force_attach_right_hand: "Zorla: Sağ El",
  itp_force_attach_left_forearm: "Zorla: Sol Ön Kol",
  itp_attach_armature: "İskelete Bağla (armature)",
};

export const ITEM_CAPABILITY_LABELS: Record<string, string> = {
  itcf_thrust_onehanded: "Tek El: Saplama",
  itcf_overswing_onehanded: "Tek El: Üstten Savurma",
  itcf_slashright_onehanded: "Tek El: Sağa Kesme",
  itcf_slashleft_onehanded: "Tek El: Sola Kesme",
  itcf_thrust_twohanded: "İki El: Saplama",
  itcf_overswing_twohanded: "İki El: Üstten Savurma",
  itcf_slashright_twohanded: "İki El: Sağa Kesme",
  itcf_slashleft_twohanded: "İki El: Sola Kesme",
  itcf_thrust_polearm: "Mızrak: Saplama",
  itcf_overswing_polearm: "Mızrak: Üstten Savurma",
  itcf_slashright_polearm: "Mızrak: Sağa Kesme",
  itcf_slashleft_polearm: "Mızrak: Sola Kesme",
  itcf_shoot_bow: "Yayla Atış",
  itcf_shoot_javelin: "Cirit Fırlatma",
  itcf_shoot_crossbow: "Arbaletle Atış",
  itcf_throw_stone: "Taş Fırlatma",
  itcf_throw_knife: "Bıçak Fırlatma",
  itcf_throw_axe: "Balta Fırlatma",
  itcf_throw_javelin: "Cirit Atma",
  itcf_shoot_pistol: "Tabancayla Atış",
  itcf_shoot_musket: "Tüfekle Atış",
  itcf_horseback_thrust_onehanded: "At Üstü: Tek El Saplama",
  itcf_horseback_overswing_right_onehanded: "At Üstü: Sağ Savurma",
  itcf_horseback_overswing_left_onehanded: "At Üstü: Sol Savurma",
  itcf_horseback_slashright_onehanded: "At Üstü: Sağa Kesme",
  itcf_horseback_slashleft_onehanded: "At Üstü: Sola Kesme",
  itcf_thrust_onehanded_lance: "Mızrak Dürtüşü",
  itcf_thrust_onehanded_lance_horseback: "At Üstü Mızrak Dürtüşü",
  itcf_show_holster_when_drawn: "Çekince Kılıfı Göster",
  itcf_carry_sword_left_hip: "Taşıma: Sol Kalça Kılıcı",
  itcf_carry_axe_left_hip: "Taşıma: Sol Kalça Baltası",
  itcf_carry_dagger_front_left: "Taşıma: Ön Sol Hançer",
  itcf_carry_dagger_front_right: "Taşıma: Ön Sağ Hançer",
  itcf_carry_quiver_front_right: "Taşıma: Ön Sağ Sadağı",
  itcf_carry_quiver_back_right: "Taşıma: Sağ Arka Sadağı",
  itcf_carry_quiver_right_vertical: "Taşıma: Dik Sağ Sadağı",
  itcf_carry_quiver_back: "Taşıma: Sırtta Sadağı",
  itcf_carry_revolver_right: "Taşıma: Sağ Tabanca",
  itcf_carry_pistol_front_left: "Taşıma: Ön Sol Tabanca",
  itcf_carry_bowcase_left: "Taşıma: Sol Yay Kılıfı",
  itcf_carry_mace_left_hip: "Taşıma: Sol Kalça Topuzu",
  itcf_carry_axe_back: "Taşıma: Sırtta Balta",
  itcf_carry_sword_back: "Taşıma: Sırtta Kılıç",
  itcf_carry_kite_shield: "Taşıma: Uçurtma Kalkan",
  itcf_carry_round_shield: "Taşıma: Yuvarlak Kalkan",
  itcf_carry_buckler_left: "Taşıma: Sol Buckler",
  itcf_carry_crossbow_back: "Taşıma: Sırtta Arbalet",
  itcf_carry_bow_back: "Taşıma: Sırtta Yay",
  itcf_carry_spear: "Taşıma: Mızrak",
  itcf_carry_board_shield: "Taşıma: Pano Kalkan",
  itcf_carry_katana: "Taşıma: Katana",
  itcf_carry_wakizashi: "Taşıma: Wakizashi",
  itcf_reload_pistol: "Yenileme: Tabanca",
  itcf_reload_musket: "Yenileme: Tüfek",
  itcf_parry_forward_onehanded: "Tek El: İleri Savuşturma",
  itcf_parry_up_onehanded: "Tek El: Yukarı Savuşturma",
  itcf_parry_right_onehanded: "Tek El: Sağ Savuşturma",
  itcf_parry_left_onehanded: "Tek El: Sol Savuşturma",
  itcf_parry_forward_twohanded: "İki El: İleri Savuşturma",
  itcf_parry_up_twohanded: "İki El: Yukarı Savuşturma",
  itcf_parry_right_twohanded: "İki El: Sağ Savuşturma",
  itcf_parry_left_twohanded: "İki El: Sol Savuşturma",
  itcf_parry_forward_polearm: "Mızrak: İleri Savuşturma",
  itcf_parry_up_polearm: "Mızrak: Yukarı Savuşturma",
  itcf_parry_right_polearm: "Mızrak: Sağ Savuşturma",
  itcf_parry_left_polearm: "Mızrak: Sol Savuşturma",
  itcf_horseback_slash_polearm: "At Üstü: Mızrak Kesme",
  itcf_overswing_spear: "Mızrak: Üstten Savurma",
  itcf_overswing_musket: "Tüfek: Üstten Savurma",
  itcf_thrust_musket: "Tüfek: Saplama",
  itcf_force_64_bits: "64-bit Zorla (force_64_bits)",
};

export const ITEM_MODIFIER_LABELS: Record<string, string> = {
  imodbit_plain: "Sade",
  imodbit_cracked: "Çatlak",
  imodbit_rusty: "Paslı",
  imodbit_bent: "Eğri",
  imodbit_chipped: "Çentikli",
  imodbit_battered: "Hırpalanmış",
  imodbit_poor: "Kötü",
  imodbit_crude: "Kaba",
  imodbit_old: "Eski",
  imodbit_cheap: "Ucuz",
  imodbit_fine: "İnce",
  imodbit_well_made: "İyi İşçilik",
  imodbit_sharp: "Keskin",
  imodbit_balanced: "Dengeli",
  imodbit_tempered: "Su Verilmiş",
  imodbit_deadly: "Ölümcül",
  imodbit_exquisite: "Zarif",
  imodbit_masterwork: "Usta İşi",
  imodbit_heavy: "Ağır",
  imodbit_strong: "Güçlü",
  imodbit_powerful: "Kudretli",
  imodbit_tattered: "Yıpranmış",
  imodbit_ragged: "Perişan",
  imodbit_rough: "Pürüzlü",
  imodbit_sturdy: "Dayanıklı",
  imodbit_thick: "Kalın",
  imodbit_hardened: "Sertleştirilmiş",
  imodbit_reinforced: "Takviyeli",
  imodbit_superb: "Şahane",
  imodbit_lordly: "Lord İşi",
  imodbit_lame: "Topal",
  imodbit_swaybacked: "Çökük Sırtlı",
  imodbit_stubborn: "İnatçı",
  imodbit_timid: "Ürkek",
  imodbit_meek: "Uysal",
  imodbit_spirited: "Canlı",
  imodbit_champion: "Şampiyon",
  imodbit_fresh: "Taze",
  imodbit_day_old: "Bir Günlük",
  imodbit_two_day_old: "İki Günlük",
  imodbit_smelling: "Kokmuş",
  imodbit_rotten: "Çürük",
  imodbit_large_bag: "Büyük Kese",
};

export function itemFlagLabel(name: string): string {
  return ITEM_FLAG_LABELS[name] ?? ITEM_ATTACHMENT_LABELS[name] ?? name;
}

export function itemCapabilityLabel(name: string): string {
  return ITEM_CAPABILITY_LABELS[name] ?? name;
}

export function itemModifierLabel(name: string): string {
  return ITEM_MODIFIER_LABELS[name] ?? name;
}

export function itemStatLabel(name: string): string {
  return ITEM_STAT_LABELS[name] ?? name;
}

/** Names selectable in one masked enum group (backend options + safe fallback). */
export function enumOptionNames(schemaField: WorkshopSchemaField, enumIndex: number): string[] {
  const group = schemaField.enums[enumIndex];
  if (!group) return [];
  const names =
    group.options && group.options.length > 0
      ? group.options.map((o) => o.name)
      : schemaField.flagConstants
          .filter((c) => c.name.startsWith(group.prefix))
          .map((c) => c.name);
  const out = [...names];
  // The backend skips value 0 when collecting enum options; the schema's
  // `zero` constant is that option (skills: sf_base_att_str = 0).
  if (
    schemaField.zero &&
    schemaField.zero.startsWith(group.prefix) &&
    !out.includes(schemaField.zero)
  ) {
    out.unshift(schemaField.zero);
  }
  return out;
}

/** True for single-bit flag checkboxes already owned by an enum selector. */
export function isEnumManagedFlag(schemaField: WorkshopSchemaField, name: string): boolean {
  for (let i = 0; i < schemaField.enums.length; i += 1) {
    const group = schemaField.enums[i]!;
    if (name.startsWith(group.prefix)) return true;
    if ((group.options ?? []).some((o) => o.name === name)) return true;
  }
  return false;
}

/** Current option of one enum group, or null when zero/unset/unknown. */
export function selectedEnumOption(
  names: string[],
  schemaField: WorkshopSchemaField,
  enumIndex: number,
): string | null {
  const group = schemaField.enums[enumIndex];
  if (!group) return null;
  const options = new Set(enumOptionNames(schemaField, enumIndex));
  const found = names.find((n) => options.has(n));
  if (found) return found;
  return names.find((n) => n.startsWith(group.prefix)) ?? null;
}

/** Exclusive single-select update for one masked enum group in a flags field. */
export function setEnumFlagText(
  currentText: string,
  schemaField: WorkshopSchemaField,
  enumIndex: number,
  optionName: string | null,
): string {
  const group = schemaField.enums[enumIndex];
  if (!group) return currentText;
  const owned = new Set(enumOptionNames(schemaField, enumIndex));
  const names = parseFlagNamesFromText(currentText).filter(
    (n) => !n.startsWith(group.prefix) && !owned.has(n),
  );
  if (optionName) names.push(optionName);
  return serializeFlags(names, schemaField);
}

/** Single-bit checkbox candidates for a flags field (enum-managed bits excluded). */
export function checkableFlagConstants(schemaField: WorkshopSchemaField): FlagConstant[] {
  return schemaField.flagConstants.filter(
    (c) => c.bit !== null && !isEnumManagedFlag(schemaField, c.name),
  );
}

export function itemSummary(item: TableRecord): string {
  const type = itemTypeOf(item);
  const parts: string[] = [];
  if (type) parts.push(itemTypeLabel(type));
  const get = (name: string) => item.fields.find((f) => f.name === name);
  const value = get("value");
  if (value) {
    const v = initialDisplay(value, undefined);
    if (v) parts.push(`Değer ${v}`);
  }
  const stats = get("item_stats");
  if (stats) {
    const partsMap = parseStructText(stats.text);
    const dmg = partsMap.get("swing_damage") ?? partsMap.get("thrust_damage");
    const armor = partsMap.get("head_armor") ?? partsMap.get("body_armor") ?? partsMap.get("leg_armor");
    if (armor) parts.push(`Zırh ${armor}`);
    if (dmg) parts.push(`Hasar ${dmg}`);
    const weight = partsMap.get("weight");
    if (weight) parts.push(`Ağırlık ${weight}`);
  }
  return parts.join(" · ");
}

export interface WarningItem {
  field?: string;
  text: string;
  blocking?: boolean;
}

export const ITEM_CAPABILITY_GROUP_LABELS: Record<string, string> = {
  itcf_shoot_: "Atış / fırlatma grubu",
  itcf_carry_: "Taşıma grubu",
  itcf_reload_: "Yenileme grubu",
};

/** Blocking form validation for the item fields that are free-form numbers. */
export function validateItemInputs(params: {
  value: string;
  stats: Array<{ name: string; raw: string; width?: number }>;
  meshes: TupleRow[];
}): string[] {
  const out: string[] = [];
  const value = params.value.trim();
  if (value === "" || !/^\d+$/.test(value)) {
    out.push("Değer 0 veya pozitif bir tam sayı olmalı.");
  }
  for (const stat of params.stats) {
    const raw = stat.raw.trim();
    if (raw === "") continue;
    const parsed = parsePartInt(raw, stat.width);
    if (!parsed.ok) {
      const max = stat.width ? `0–${2 ** stat.width - 1}` : "0 veya pozitif";
      out.push(`${itemStatLabel(stat.name)} (${stat.name}): ${max} aralığında tam sayı olmalı.`);
    }
  }
  params.meshes.forEach((row, i) => {
    if (row.name.trim() === "") out.push(`Mesh listesi satır ${i + 1}: mesh adı boş olamaz.`);
    if (!/^\d+$/.test(row.value.trim())) {
      out.push(`Mesh listesi satır ${i + 1}: değer 0 veya pozitif tam sayı olmalı.`);
    }
  });
  return out;
}

/** Item form's non-blocking hints: type, shop flag, broken factions, empty meshes. */
export function itemWarnings(params: {
  flagsText: string;
  soldIn: string[];
  meshes: TupleRow[];
  knownFactions: Set<string>;
}): WarningItem[] {
  const out: WarningItem[] = [];
  const names = parseFlagNamesFromText(params.flagsText);
  const typeName = names.find((n) => n.startsWith("itp_type_")) ?? "";
  if (!typeName) {
    out.push({ field: "item_flags", text: "Tür seçilmedi (itp_type_* = 0); oyun eşyayı tanımayabilir (engellemez)." });
  }
  if (!names.includes("itp_merchandise")) {
    out.push({
      field: "item_flags",
      text: "itp_merchandise kapalı: eşya dükkânlarda satılmaz (engellemez).",
    });
  }
  for (const factionId of params.soldIn) {
    if (!params.knownFactions.has(factionId)) {
      out.push({
        field: "sold_in",
        text: `Satıldığı fraksiyon bulunamadı: ${factionId} (kırık referans olabilir).`,
      });
    }
  }
  if (params.meshes.length === 0) {
    out.push({ field: "meshes", text: "Mesh listesi boş: eşya dünyada görünmeyebilir (engellemez)." });
  }
  params.meshes.forEach((row, i) => {
    if (row.name.trim() !== "" && row.value.trim() !== "0" && !/^\d+$/.test(row.value.trim())) {
      out.push({ field: "meshes", text: `Mesh satır ${i + 1} değeri sayı değil (engellemez; kayıt katmanı reddedebilir).` });
    }
  });
  return out;
}

/** Troop form's non-blocking hints (guarantee/inventory, attributes, cycle, refs). */
export function troopWarnings(params: {
  recordId: string;
  flagsText: string;
  inventoryIds: string[];
  attributes: Record<string, string>;
  upgrades: Map<string, string[]>;
  itemsById: Map<string, TableRecord>;
  knownTroops: Set<string>;
  knownFactions: Set<string>;
  factionId: string;
  itemTypeLabel: (typeName: string) => string;
  flagNames: string[];
}): WarningItem[] {
  const out: WarningItem[] = [];
  const {
    recordId,
    flagsText,
    inventoryIds,
    attributes,
    upgrades,
    itemsById,
    knownTroops,
    knownFactions,
    factionId,
  } = params;
  const flags = new Set(parseFlagNamesFromText(flagsText));

  const itemTypes: string[] = [];
  for (const id of inventoryIds) {
    const item = itemsById.get(id);
    if (!item) {
      out.push({ field: "inventory", text: `Envanterde tanınmayan eşya: ${id}` });
      continue;
    }
    itemTypes.push(itemTypeOf(item));
  }
  const hasType = (pred: (t: string) => boolean) => itemTypes.some((t) => t !== "" && pred(t));
  const guaranteeChecks: Array<[string, string, (t: string) => boolean]> = [
    ["tf_guarantee_armor", "Zırh", (t) => t.includes("armor")],
    ["tf_guarantee_helmet", "Kask", (t) => t === "itp_type_head_armor"],
    ["tf_guarantee_gloves", "Eldiven", (t) => t === "itp_type_hand_armor"],
    ["tf_guarantee_boots", "Çizme", (t) => t === "itp_type_foot_armor"],
    ["tf_guarantee_horse", "At", (t) => t === "itp_type_horse"],
    ["tf_guarantee_shield", "Kalkan", (t) => t === "itp_type_shield"],
    [
      "tf_guarantee_ranged",
      "Menzilli",
      (t) =>
        t === "itp_type_bow" ||
        t === "itp_type_crossbow" ||
        t === "itp_type_arrows" ||
        t === "itp_type_bolts" ||
        t === "itp_type_thrown_weapon" ||
        t === "itp_type_pistol" ||
        t === "itp_type_musket",
    ],
    ["tf_guarantee_polearm", "Mızrak", (t) => t === "itp_type_polearm"],
  ];
  for (const [flag, label, pred] of guaranteeChecks) {
    if (flags.has(flag) && !hasType(pred)) {
      out.push({
        field: "troop_flags",
        text: `${label} garantisi açık ama envanterde bu sınıftan eşya yok (engellemez).`,
      });
    }
  }
  if (inventoryIds.length > 64) {
    out.push({
      field: "inventory",
      text: `Envanter 64 yuvayı aşıyor (${inventoryIds.length}); oyun yalnız ilk yuvaları kullanabilir (engellemez).`,
    });
  }
  for (const [part, label] of Object.entries(TROOP_ATTRIBUTE_LABELS)) {
    if (part === "level") continue;
    const raw = attributes[part];
    if (raw === undefined || raw.trim() === "") continue;
    const n = Number.parseInt(raw, 10);
    if (Number.isFinite(n) && n > 0 && n % 3 !== 0) {
      out.push({
        field: `attributes.${part}`,
        text: `${label} değeri 3'ün katı önerilir (${n}) — engellemez.`,
      });
    }
  }
  const cycle = upgradeCycle(recordId, upgrades);
  if (cycle) {
    out.push({
      field: "upgrade_1",
      text: `Terfi zinciri döngüye giriyor: ${cycle.join(" → ")} (engellemez; derleme/kayıt katmanı inceleyebilir).`,
    });
  }
  for (const [field, id] of [
    ["upgrade_1", "upgrade_1"],
    ["upgrade_2", "upgrade_2"],
  ] as const) {
    void field;
    void id;
  }
  if (factionId && factionId !== "none" && knownFactions.size > 0 && !knownFactions.has(factionId)) {
    out.push({ field: "faction", text: `Fraksiyon bulunamadı: ${factionId} (kırık referans olabilir).` });
  }
  void knownTroops;
  return out;
}

// --- S08 generic validation, warnings and reference helpers ---------------

export function cleanRefToken(raw: string): string {
  return raw
    .trim()
    .replace(/^["']|["']$/g, "")
    .replace(/^.*\./, "");
}

export function refVariants(token: string, idPrefix: string): string[] {
  const trimmed = token.trim().replace(/^["']|["']$/g, "");
  const base = cleanRefToken(trimmed);
  const out = new Set<string>();
  if (trimmed) out.add(trimmed);
  if (base) out.add(base);
  if (idPrefix) {
    if (base.startsWith(idPrefix)) out.add(base.slice(idPrefix.length));
    else out.add(`${idPrefix}${base}`);
  }
  return Array.from(out).filter(Boolean);
}

export function refInKnown(token: string, known: Set<string>, idPrefix = ""): boolean {
  return refVariants(token, idPrefix).some((v) => known.has(v));
}

/** Two reference tokens name the same record, tolerating table prefixes/dots. */
export function refsEqual(a: string, b: string, idPrefix = ""): boolean {
  const left = new Set(refVariants(a, idPrefix).map((v) => v.toLocaleLowerCase("tr")));
  if (left.size === 0) return false;
  return refVariants(b, idPrefix).some((v) => left.has(v.toLocaleLowerCase("tr")));
}

/** Typed reference tokens inside a field value, with their target tables. */
export function extractRefValues(
  desc: FieldTypeDesc,
  raw: string,
): Array<{ table: string; token: string }> {
  const out: Array<{ table: string; token: string }> = [];
  const walk = (d: FieldTypeDesc, text: string) => {
    if (d.kind === "ref") {
      const token = elementDisplay(d, text);
      if (token && token !== "none" && token !== "0") out.push({ table: d.table, token });
      return;
    }
    if (d.kind === "tuple") {
      const elems = parseTupleElements(text);
      d.elems.forEach((elem, i) => walk(elem, elems[i] ?? ""));
      return;
    }
    if (d.kind === "list") {
      if (d.inner.kind === "ref") {
        for (const id of parseRefListFromText(text)) {
          if (id && id !== "none" && id !== "0") out.push({ table: d.inner.table, token: id });
        }
        return;
      }
      if (d.inner.kind === "tuple") {
        for (const row of parseTypedTupleList(text)) {
          d.inner.elems.forEach((elem, i) => {
            if (elem.kind === "ref") walk(elem, row[i] ?? "");
          });
        }
      }
    }
  };
  walk(desc, raw);
  return out;
}

function validateFlagsToken(raw: string): string[] {
  const t = raw.trim();
  if (!t) return [];
  if (t.startsWith("[") && t.endsWith("]")) return [];
  if (/^-?\d+$/.test(t)) return [];
  // Flags inside a tuple are a single kit constant identifier in `.uw`
  // source (`(trp_player, 1, pmf_is_prisoner)`); list literals are not valid
  // inside a tuple expression in the core language.
  if (/^[A-Za-z_][A-Za-z0-9_.]*$/.test(t)) return [];
  return ["Bayrak değeri [ad, …] listesi, sabit adı ya da tam sayı olmalı."];
}

/** Kit constant used for a zero flag word inside a tuple: `[]` is not a
 *  valid expression inside `(...)` in `.uw` source, so a zero-valued kit
 *  constant (`pf_label_small = 0`, header_parties.py) keeps the source
 *  valid; the record layer encodes it back to the number 0. */
export const TUPLE_ZERO_FLAG_CONSTANT = "pf_label_small";

/** Names held in a tuple flags element (accepts `[names]` and source ident). */
export function tupleFlagNames(token: string): string[] {
  const t = token.trim();
  if (!t) return [];
  if (t.startsWith("[") && t.endsWith("]")) {
    return parseFlagNamesFromText(t).filter((n) => !n.startsWith("{rest"));
  }
  if (/^[A-Za-z_][A-Za-z0-9_.]*$/.test(t)) {
    if (t === TUPLE_ZERO_FLAG_CONSTANT || t === "tf_male" || t === "aggressiveness_0") return [];
    return [t];
  }
  return [];
}

/** Source-valid tuple flags element for the given names. */
export function flagsElementSource(names: string[]): string {
  const clean = Array.from(new Set(names.filter(Boolean)));
  if (clean.length === 0) return TUPLE_ZERO_FLAG_CONSTANT;
  return clean[0] as string;
}

function validateDescValue(
  desc: FieldTypeDesc,
  raw: string,
  label: string,
  required: boolean,
): string[] {
  const t = raw.trim();
  switch (desc.kind) {
    case "text":
      return required && t === "" ? [`${label}: zorunlu alan boş olamaz.`] : [];
    case "raw":
      return required && t === "" ? [`${label}: zorunlu ham alan boş olamaz.`] : [];
    case "bool":
      return t === "true" || t === "false" ? [] : [`${label}: true ya da false olmalı.`];
    case "number_raw": {
      if (t === "") return required ? [`${label}: zorunlu sayı boş olamaz.`] : [];
      return /^-?\d+$/.test(t) ? [] : [`${label}: tam sayı olmalı.`];
    }
    case "number_milli": {
      if (t === "") return required ? [`${label}: zorunlu ondalık değer boş olamaz.`] : [];
      return normalizeDecimalInput(t) !== null
        ? []
        : [`${label}: ondalıklı sayı olmalı (ör. 0.5).`];
    }
    case "ref": {
      if (t === "") return required ? [`${label}: zorunlu referans boş olamaz.`] : [];
      if (/\s/.test(t)) return [`${label}: referans boşluk içeremez (ör. fac_kingdom_1).`];
      return [];
    }
    case "flags":
      return validateFlagsToken(raw);
    case "list": {
      if (t !== "" && (!t.startsWith("[") || !t.endsWith("]"))) {
        return [`${label}: liste [ … ] biçiminde olmalı.`];
      }
      const inner = desc.inner;
      if (inner.kind === "ref") {
        for (const id of parseRefListFromText(t)) {
          if (/\s/.test(id)) return [`${label}: referans boşluk içeremez (${id}).`];
        }
        return [];
      }
      if (inner.kind === "text") return [];
      if (inner.kind === "number_milli") {
        const out: string[] = [];
        for (const token of parseMilliList(t)) {
          if (normalizeDecimalInput(token) === null) {
            out.push(`${label}: ondalıklı liste değeri geçersiz (${token}).`);
          }
        }
        return out;
      }
      if (inner.kind === "tuple") {
        const out: string[] = [];
        const rows = parseTypedTupleList(t);
        rows.forEach((row, rowIndex) => {
          if (row.length !== inner.elems.length) {
            out.push(`${label} satır ${rowIndex + 1}: ${inner.elems.length} değer beklenir (${row.length} yazıldı).`);
            return;
          }
          inner.elems.forEach((elem, elemIndex) => {
            const elemLabel = `${label} satır ${rowIndex + 1} sütun ${elemIndex + 1}`;
            if (elem.kind === "flags") {
              out.push(...validateFlagsToken(row[elemIndex] ?? "").map((m) => `${elemLabel}: ${m}`));
            } else if (elem.kind === "list") {
              out.push(...validateDescValue(elem, row[elemIndex] ?? "", elemLabel, false));
            } else {
              out.push(...validateDescValue(elem, elementDisplay(elem, row[elemIndex] ?? ""), elemLabel, false));
            }
          });
        });
        return out;
      }
      return [];
    }
    case "tuple": {
      if (t === "") return required ? [`${label}: zorunlu demet boş olamaz.`] : [];
      if (!t.startsWith("(") || !t.endsWith(")")) {
        return [`${label}: demet (a, b) biçiminde olmalı.`];
      }
      const elems = parseTupleElements(t);
      if (elems.length !== desc.elems.length) {
        return [`${label}: ${desc.elems.length} değer beklenir (${elems.length} yazıldı).`];
      }
      const out: string[] = [];
      desc.elems.forEach((elem, index) => {
        out.push(...validateDescValue(elem, elementDisplay(elem, elems[index] ?? ""), `${label} [${index + 1}]`, false));
      });
      return out;
    }
    default:
      return [];
  }
}

export function validateFieldInput(sf: WorkshopSchemaField, raw: string): string[] {
  if (sf.ty === "bits") return [];
  return validateDescValue(parseFieldType(sf.ty), raw, sf.name, sf.required);
}

/** Blocking form validation for one record (schema fields + per-part bits). */
export function validateRecordInputs(
  schema: WorkshopSchema,
  table: string,
  getDisplay: (sf: WorkshopSchemaField, partName?: string) => string,
): Array<{ field: string; text: string }> {
  const out: Array<{ field: string; text: string }> = [];
  const meta = getTableMeta(table);
  for (const sf of schema.fields) {
    if (sf.name === "id") continue;
    const label = metaLabel(meta, sf.name);
    if (sf.ty === "bits") {
      for (const part of sf.parts) {
        const raw = getDisplay(sf, part.name);
        const partLabel = `${label} › ${part.name}`;
        if (part.ty) {
          const partDesc = parseFieldType(part.ty);
          if (partDesc.kind === "flags") {
            for (const msg of validateFlagsToken(raw)) out.push({ field: `${sf.name}.${part.name}`, text: `${partLabel}: ${msg}` });
            continue;
          }
          if (partDesc.kind === "ref") {
            for (const msg of validateDescValue(partDesc, raw, partLabel, true)) out.push({ field: `${sf.name}.${part.name}`, text: msg });
            continue;
          }
        }
        if (raw.trim() !== "") {
          const parsed = parsePartInt(raw, part.width);
          if (!parsed.ok) {
            out.push({
              field: `${sf.name}.${part.name}`,
              text: `${partLabel}: 0–${2 ** part.width - 1} aralığında tam sayı olmalı.`,
            });
          }
        }
      }
      continue;
    }
    const raw = getDisplay(sf);
    for (const msg of validateDescValue(parseFieldType(sf.ty), raw, label, sf.required)) {
      out.push({ field: sf.name, text: msg });
    }
    if (table === "party_templates" && sf.name === "stacks") {
      const t = raw.trim();
      if (!t.startsWith("[") || !t.endsWith("]")) {
        out.push({ field: "stacks", text: `${label}: [ (birlik, en az, en çok[, bayrak]) … ] listesi olmalı.` });
      } else {
        parseTypedTupleList(t).forEach((row, index) => {
          if (row.length < 3 || row.length > 4) {
            out.push({ field: "stacks", text: `${label} satır ${index + 1}: 3 ya da 4 değer beklenir.` });
            return;
          }
          if (!row[0] || /\s/.test(row[0])) {
            out.push({ field: "stacks", text: `${label} satır ${index + 1}: birlik değeri boş olamaz.` });
          }
          for (const col of [1, 2]) {
            if (!/^\d+$/.test(row[col] ?? "")) {
              out.push({ field: "stacks", text: `${label} satır ${index + 1}: en az/en çok tam sayı olmalı.` });
            }
          }
          if (row[3] !== undefined && !/^\d+$/.test(row[3])) {
            out.push({ field: "stacks", text: `${label} satır ${index + 1}: bayrak değeri tam sayı olmalı.` });
          }
        });
      }
    }
  }
  return out;
}

export interface SchemaWarningContext {
  table: string;
  schema: WorkshopSchema;
  meta: TableMeta;
  recordId: string;
  draftLike: string | null;
  isOverride: boolean;
  display: (sf: WorkshopSchemaField, partName?: string) => string;
  known: (table: string) => Set<string>;
  idPrefixOf?: (table: string) => string;
  meshKnown?: (mesh: string) => boolean | null;
  knownTroopIndexes?: Set<number>;
}

export function schemaRecordWarnings(ctx: SchemaWarningContext): WarningItem[] {
  const out: WarningItem[] = [];
  const { table, schema, meta, display, known } = ctx;
  const sfOf = (name: string) => schema.fields.find((f) => f.name === name);
  const checkRef = (targetTable: string, token: string, field: string, label: string) => {
    const t = token.trim();
    if (!t || t === "none" || t === "0") return;
    const prefix = ctx.idPrefixOf?.(targetTable) ?? "";
    if (!refInKnown(t, known(targetTable), prefix)) {
      out.push({ field, text: `${label}: hedef bulunamadı (${t}) — kırık referans olabilir.` });
    }
  };
  const checkDescRefs = (desc: FieldTypeDesc, raw: string, field: string, label: string) => {
    switch (desc.kind) {
      case "ref":
        checkRef(desc.table, elementDisplay(desc, raw), field, label);
        return;
      case "list":
        if (desc.inner.kind === "ref") {
          for (const id of parseRefListFromText(raw)) checkRef(desc.inner.table, id, field, label);
          return;
        }
        if (desc.inner.kind === "tuple") {
          for (const row of parseTypedTupleList(raw)) {
            desc.inner.elems.forEach((elem, i) => {
              if (elem.kind === "ref") checkRef(elem.table, row[i] ?? "", field, label);
            });
          }
        }
        return;
      case "tuple":
        parseTupleElements(raw).forEach((token, i) => {
          const elem = desc.elems[i];
          if (elem?.kind === "ref") checkRef(elem.table, token, field, label);
        });
        return;
      default:
        return;
    }
  };

  for (const sf of schema.fields) {
    if (sf.name === "id") continue;
    if (sf.ty === "bits") {
      for (const part of sf.parts) {
        if (part.ty && part.ty.startsWith("ref:")) {
          const desc = parseFieldType(part.ty);
          if (desc.kind === "ref") checkRef(desc.table, display(sf, part.name), `${sf.name}.${part.name}`, `${metaLabel(meta, sf.name)} › ${part.name}`);
        }
      }
      continue;
    }
    const desc = parseFieldType(sf.ty);
    checkDescRefs(desc, display(sf), sf.name, metaLabel(meta, sf.name));
  }

  if (table === "party_templates") {
    const sf = sfOf("stacks");
    if (sf) {
      const text = display(sf);
      const rows = parseTemplateStacks(text);
      if (rows.length > 6) {
        out.push({ field: "stacks", text: `Parti şablonu en fazla 6 yığın taşır (kit notu); şu an ${rows.length} (engellemez).` });
      }
      const troops = known("troops");
      const troopPrefix = ctx.idPrefixOf?.("troops") ?? "trp_";
      rows.forEach((row, i) => {
        if (/^\d+$/.test(row.troop)) {
          if (ctx.knownTroopIndexes && ctx.knownTroopIndexes.size > 0 && !ctx.knownTroopIndexes.has(Number(row.troop))) {
            out.push({ field: "stacks", text: `stacks satır ${i + 1}: birlik indeksi bu atlasta yok (#${row.troop}).` });
          }
        } else if (row.troop && !refInKnown(row.troop, troops, troopPrefix)) {
          out.push({ field: "stacks", text: `stacks satır ${i + 1}: birlik bulunamadı (${row.troop}).` });
        }
        const min = Number.parseInt(row.min, 10);
        const max = Number.parseInt(row.max, 10);
        if (Number.isFinite(min) && Number.isFinite(max) && min > max) {
          out.push({ field: "stacks", text: `stacks satır ${i + 1}: en az (${min}) en çoktan (${max}) büyük (engellemez).` });
        }
        if ((Number.parseInt(row.flagsMask || "0", 10) & ~1) !== 0) {
          out.push({ field: "stacks", text: `stacks satır ${i + 1}: bilinmeyen üye bayrak biti var (${row.flagsMask}); korunur.` });
        }
      });
    }
  }
  if (table === "parties") {
    const targetSf = sfOf("ai_target");
    if (targetSf) {
      const val = cleanRefToken(display(targetSf));
      if (val && val !== "none" && val !== "0" && refInKnown(val, new Set([ctx.recordId]), ctx.idPrefixOf?.("parties") ?? "p_")) {
        out.push({ field: "ai_target", text: "ai_target bu partinin kendisini gösteriyor (bilgi)." });
      }
    }
  }
  if (table === "factions") {
    const relSf = sfOf("relations");
    if (relSf) {
      const rows = parseTypedTupleList(display(relSf));
      rows.forEach((row, i) => {
        const target = cleanRefToken(elementDisplay(parseFieldType("text"), row[0] ?? ""));
        if (target) checkRef("factions", target, "relations", `İlişki satır ${i + 1}`);
      });
    }
  }
  if (table === "skills") {
    const maxSf = sfOf("maximum_level");
    if (maxSf && display(maxSf).trim() === "0") {
      out.push({ field: "maximum_level", text: "Azami seviye 0 (bilgi): beceri oyunda ilerlemeyebilir." });
    }
    for (const name of ["name", "description"]) {
      const sf = sfOf(name);
      if (sf && display(sf).trim() === "") {
        out.push({ field: name, text: `${metaLabel(meta, name)} boş (bilgi).` });
      }
    }
  }
  if (table === "scene_props") {
    const meshSf = sfOf("mesh_name");
    if (meshSf && ctx.meshKnown) {
      const mesh = display(meshSf).trim();
      if (mesh) {
        const knownMesh = ctx.meshKnown(mesh);
        if (knownMesh === false) {
          out.push({ field: "mesh_name", text: `Mesh BRF'de bulunamadı: ${mesh} (engellemez).` });
        }
      }
    }
  }
  if (table === "mission_templates") {
    const spawnSf = sfOf("spawn_records");
    if (spawnSf) {
      const text = display(spawnSf).trim();
      if (text && text !== "[]" && text !== "()") {
        out.push({
          field: "spawn_records",
          text: "İç içe eşya listeli spawn_records: .uw ayrıştırıcısı tuple içinde [ ] kabul etmez, struct biçimini kayıt katmanı reddedebilir (E0218) — doğrulanmadı.",
        });
      }
    }
  }
  if (table === "skins") {
    const faceTexSf = sfOf("face_textures");
    if (faceTexSf) {
      const text = display(faceTexSf).trim();
      if (text && text !== "[]" && text !== "()") {
        out.push({
          field: "face_textures",
          text: "İç içe listeli face_textures satırı: tuple içinde [ ] .uw ayrıştırıcısında reddedilebilir — doğrulanmadı.",
        });
      }
    }
  }
  return out;
}

/** Number of rows in a list-valued field text (for shape-change warnings). */
export function listItemCount(ty: string, text: string): number {
  if (ty.startsWith("list:tuple:")) return parseTypedTupleList(text).length;
  if (ty.startsWith("list:ref:")) return parseRefListFromText(text).length;
  if (ty === "list:text") return parseTextList(text).length;
  if (ty === "list:number_milli") return parseMilliList(text).length;
  if (ty === "raw") return parseTypedTupleList(text).length;
  return 0;
}

/** Type chips for the item palette (distinct item types with counts). */
export function itemTypeChips(items: TableRecord[]): Array<{ type: string; label: string }> {
  const seen = new Map<string, string>();
  for (const item of items) {
    const type = itemTypeOf(item);
    if (type && !seen.has(type)) seen.set(type, itemTypeLabel(type));
  }
  return Array.from(seen.entries())
    .map(([type, label]) => ({ type, label }))
    .sort((a, b) => a.label.localeCompare(b.label, "tr"));
}
