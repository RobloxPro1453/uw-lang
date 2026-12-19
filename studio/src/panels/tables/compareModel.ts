// Pure record-comparison model for the S09 Record Workshop: field-by-field
// and bits-part diffs, list row and raw text line diffs (own LCS helper),
// cross-table compatibility (same field name + type only), filtering and
// single-record copy planning into drafts. No React or Tauri imports.

import type { TableRecord } from "../../api";
import type { FieldTypeDesc, WorkshopSchema, WorkshopSchemaField } from "./workshopModel";
import {
  normalizeDecimalInput,
  normalizeTupleListText,
  parseFieldType,
  parseFlagNamesFromText,
  parseMilliList,
  parseRefListFromText,
  parseTextList,
  parseTupleElements,
  parseTypedTupleList,
  serializeTupleElements,
  serializeTypedTupleList,
} from "./workshopModel";
import { type TableMeta } from "./tableForms";
import { fieldLabel, partLabel } from "./fieldLabels";
import type { BulkChange } from "./bulkModel";

// --- side description -------------------------------------------------------

export interface CompareSide {
  entryKey: string;
  table: string;
  schema: WorkshopSchema;
  meta: TableMeta;
  recordId: string;
  recordKind: string;
  mode: string;
  like: string | null;
  isNative: boolean;
  isDraft: boolean;
  display: (sf: WorkshopSchemaField, partName?: string) => string;
  badge: (sf: WorkshopSchemaField) => string;
  /** True when this side writes or drafts a change for the field. */
  touched: (sf: WorkshopSchemaField) => boolean;
  /** Project source location for the "Kodu Aç" button (null for Native/drafts). */
  sourceFile: string | null;
  sourceLine: number | null;
}

export interface CompareSideInput {
  entryKey: string;
  table: string;
  schema: WorkshopSchema;
  meta: TableMeta;
  record: TableRecord;
  isNative: boolean;
  isDraft: boolean;
  display: (sf: WorkshopSchemaField, partName?: string) => string;
  fieldWritten?: (sf: WorkshopSchemaField) => boolean;
  fieldCleared?: (sf: WorkshopSchemaField) => boolean;
  fieldDirty?: (sf: WorkshopSchemaField) => boolean;
}

export function buildCompareSide(input: CompareSideInput): CompareSide {
  const { record, isNative, isDraft } = input;
  const badge = (sf: WorkshopSchemaField): string => {
    if (isDraft) return "Taslak";
    if (isNative) return "Native";
    if (record.mode === "decompile") return "Salt okur";
    if (input.fieldDirty?.(sf)) return "Taslak";
    if (input.fieldCleared?.(sf)) return "Kalıtıma dönecek";
    const written =
      input.fieldWritten?.(sf) ?? record.fields.find((f) => f.name === sf.name)?.written === true;
    if (written) return "Yazılan";
    if (record.mode === "override") return "Native (değişmemiş)";
    if (record.mode === "new" && record.like) return `Kalıtım: ${record.like}`;
    return "Kalıtım";
  };
  const touched = (sf: WorkshopSchemaField): boolean => {
    if (isNative || record.mode === "decompile") return false;
    if (isDraft) {
      if (input.fieldDirty) return input.fieldDirty(sf);
      return true;
    }
    if (input.fieldDirty?.(sf)) return true;
    if (input.fieldCleared?.(sf)) return true;
    const written =
      input.fieldWritten?.(sf) ?? record.fields.find((f) => f.name === sf.name)?.written === true;
    return written;
  };
  return {
    entryKey: input.entryKey,
    table: input.table,
    schema: input.schema,
    meta: input.meta,
    recordId: record.id,
    recordKind: record.kind,
    mode: isDraft ? record.mode : isNative ? "native" : record.mode,
    like: record.like ?? null,
    isNative,
    isDraft,
    display: input.display,
    badge,
    touched,
    sourceFile: !isNative && !isDraft && record.mode !== "decompile" ? record.file : null,
    sourceLine: !isNative && !isDraft && record.mode !== "decompile" ? record.line : null,
  };
}

// --- rows and diff lines ----------------------------------------------------

export type CompareDiffOp = "same" | "add" | "remove" | "change";

export interface CompareDiffLine {
  op: CompareDiffOp;
  a: string;
  b: string;
  aIndex?: number;
  bIndex?: number;
}

export type CompareRowKind = "field" | "bits" | "list" | "raw";

export interface CompareRow {
  id: string;
  kind: CompareRowKind;
  field: string;
  part?: string;
  label: string;
  a: string;
  b: string;
  equal: boolean;
  aBadge: string;
  bBadge: string;
  aTouched: boolean;
  bTouched: boolean;
  draftKey: string;
  lines?: CompareDiffLine[];
  orderShift?: boolean;
}

export interface CompareResult {
  rows: CompareRow[];
  sameTable: boolean;
  comparedFieldCount: number;
  note: string;
}

export interface CompareFilter {
  onlyDifferent: boolean;
  hideInherited: boolean;
  expandParts: boolean;
}

function arraysEqual(a: string[], b: string[]): boolean {
  return a.length === b.length && a.every((item, i) => item === b[i]);
}

function sameMultiset(a: string[], b: string[]): boolean {
  if (a.length !== b.length) return false;
  const sa = a.slice().sort();
  const sb = b.slice().sort();
  return arraysEqual(sa, sb);
}

/** LCS-based sequence diff with adjacent remove/add blocks paired as `change`. */
export function diffSequences(a: string[], b: string[]): CompareDiffLine[] {
  const n = a.length;
  const m = b.length;
  const dp: number[][] = Array.from({ length: n + 1 }, () => new Array<number>(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i -= 1) {
    for (let j = m - 1; j >= 0; j -= 1) {
      dp[i]![j] = a[i] === b[j] ? (dp[i + 1]![j + 1] ?? 0) + 1 : Math.max(dp[i + 1]![j] ?? 0, dp[i]![j + 1] ?? 0);
    }
  }
  const raw: CompareDiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (a[i] === b[j]) {
      raw.push({ op: "same", a: a[i] ?? "", b: b[j] ?? "", aIndex: i + 1, bIndex: j + 1 });
      i += 1;
      j += 1;
    } else if ((dp[i + 1]![j] ?? 0) >= (dp[i]![j + 1] ?? 0)) {
      raw.push({ op: "remove", a: a[i] ?? "", b: "", aIndex: i + 1 });
      i += 1;
    } else {
      raw.push({ op: "add", a: "", b: b[j] ?? "", bIndex: j + 1 });
      j += 1;
    }
  }
  while (i < n) {
    raw.push({ op: "remove", a: a[i] ?? "", b: "", aIndex: i + 1 });
    i += 1;
  }
  while (j < m) {
    raw.push({ op: "add", a: "", b: b[j] ?? "", bIndex: j + 1 });
    j += 1;
  }
  // Pair removes/adds inside each contiguous non-same block as `change`.
  const out: CompareDiffLine[] = [];
  let k = 0;
  while (k < raw.length) {
    const item = raw[k]!;
    if (item.op === "same") {
      out.push(item);
      k += 1;
      continue;
    }
    const block: CompareDiffLine[] = [];
    while (k < raw.length && raw[k]!.op !== "same") {
      block.push(raw[k]!);
      k += 1;
    }
    const removes = block.filter((line) => line.op === "remove");
    const adds = block.filter((line) => line.op === "add");
    const pairs = Math.min(removes.length, adds.length);
    for (let p = 0; p < pairs; p += 1) {
      const r = removes[p]!;
      const ad = adds[p]!;
      out.push({ op: "change", a: r.a, b: ad.b, aIndex: r.aIndex, bIndex: ad.bIndex });
    }
    for (let p = pairs; p < removes.length; p += 1) out.push(removes[p]!);
    for (let p = pairs; p < adds.length; p += 1) out.push(adds[p]!);
  }
  return out;
}

function parseMilliListNormalized(text: string): string[] {
  return parseMilliList(text).map((token) => {
    const normalized = normalizeDecimalInput(token);
    return normalized ?? token.trim();
  });
}

/** Semantic equality of two display texts for a schema field. */
export function valuesEqual(sf: WorkshopSchemaField, a: string, b: string): boolean {
  const desc = parseFieldType(sf.ty);
  switch (desc.kind) {
    case "text":
      return a === b;
    case "raw":
      return a.replace(/\r\n/g, "\n").trim() === b.replace(/\r\n/g, "\n").trim();
    case "bool":
      return a.trim().toLowerCase() === b.trim().toLowerCase();
    case "number_raw": {
      if (a.trim() === b.trim()) return true;
      if (a.trim() === "" || b.trim() === "") return false;
      const na = Number(a.trim());
      const nb = Number(b.trim());
      return Number.isFinite(na) && Number.isFinite(nb) && na === nb;
    }
    case "number_milli": {
      const ca = normalizeDecimalInput(a);
      const cb = normalizeDecimalInput(b);
      if (ca !== null && cb !== null) return Number.parseFloat(ca) === Number.parseFloat(cb);
      return a.trim() === b.trim();
    }
    case "ref": {
      const clean = (s: string) => s.trim().replace(/^["']|["']$/g, "");
      return clean(a) === clean(b);
    }
    case "flags": {
      const na = parseFlagNamesFromText(a).slice().sort();
      const nb = parseFlagNamesFromText(b).slice().sort();
      return arraysEqual(na, nb);
    }
    case "list": {
      if (desc.inner.kind === "ref") {
        return arraysEqual(parseRefListFromText(a), parseRefListFromText(b));
      }
      if (desc.inner.kind === "text") {
        return arraysEqual(parseTextList(a), parseTextList(b));
      }
      if (desc.inner.kind === "number_milli") {
        return arraysEqual(parseMilliListNormalized(a), parseMilliListNormalized(b));
      }
      if (desc.inner.kind === "tuple") {
        return normalizeTupleListText(a) === normalizeTupleListText(b);
      }
      return a.trim() === b.trim();
    }
    case "tuple":
      return (
        serializeTupleElements(parseTupleElements(a)) === serializeTupleElements(parseTupleElements(b))
      );
    case "bits":
      return a.trim() === b.trim();
    default:
      return a === b;
  }
}

function diffTokensForField(desc: FieldTypeDesc, text: string): string[] {
  if (desc.kind === "list") {
    if (desc.inner.kind === "ref") return parseRefListFromText(text);
    if (desc.inner.kind === "text") return parseTextList(text);
    if (desc.inner.kind === "number_milli") return parseMilliList(text);
    if (desc.inner.kind === "tuple") {
      return parseTypedTupleList(text).map((row) => `(${row.join(", ")})`);
    }
  }
  if (desc.kind === "tuple") return parseTupleElements(text);
  return [text.trim()];
}

function rawLines(text: string): string[] {
  return text.replace(/\r\n/g, "\n").split("\n");
}

function makeRow(
  a: CompareSide,
  b: CompareSide,
  sfA: WorkshopSchemaField,
  sfB: WorkshopSchemaField,
  base: {
    id: string;
    kind: CompareRowKind;
    part?: string;
    label: string;
    aText: string;
    bText: string;
    equal: boolean;
    draftKey: string;
    lines?: CompareDiffLine[];
    orderShift?: boolean;
  },
): CompareRow {
  const aBadge = a.badge(sfA);
  const bBadge = b.badge(sfB);
  return {
    id: base.id,
    kind: base.kind,
    field: sfA.name,
    part: base.part,
    label: base.label,
    a: base.aText,
    b: base.bText,
    equal: base.equal,
    aBadge,
    bBadge,
    aTouched: a.touched(sfA) || aBadge === "Yazılan",
    bTouched: b.touched(sfB) || bBadge === "Yazılan",
    draftKey: base.draftKey,
    lines: base.lines,
    orderShift: base.orderShift,
  };
}

function compareFieldPair(
  a: CompareSide,
  b: CompareSide,
  sfA: WorkshopSchemaField,
  sfB: WorkshopSchemaField,
  rows: CompareRow[],
): void {
  const label = fieldLabel(a.meta, sfA.name);
  if (sfA.ty === "bits" && sfB.ty === "bits") {
    const partNames: string[] = [];
    for (const part of sfA.parts) if (!partNames.includes(part.name)) partNames.push(part.name);
    for (const part of sfB.parts) if (!partNames.includes(part.name)) partNames.push(part.name);
    for (const partName of partNames) {
      const partText = partLabel(a.meta, sfA, partName);
      const aVal = a.display(sfA, partName).trim();
      const bVal = b.display(sfB, partName).trim();
      const equal = aVal === bVal;
      rows.push(
        makeRow(a, b, sfA, sfB, {
          id: `${sfA.name}.${partName}`,
          kind: "bits",
          part: partName,
          label: `${label} › ${partText}`,
          aText: aVal,
          bText: bVal,
          equal,
          draftKey: `${sfA.name}.${partName}`,
        }),
      );
    }
    return;
  }
  const desc = parseFieldType(sfA.ty);
  const aText = a.display(sfA);
  const bText = b.display(sfB);
  const equal = valuesEqual(sfA, aText, bText);
  if (desc.kind === "list") {
    const tokensA = diffTokensForField(desc, aText);
    const tokensB = diffTokensForField(desc, bText);
    const lines = equal ? undefined : diffSequences(tokensA, tokensB);
    const orderShift =
      !equal &&
      !arraysEqual(tokensA, tokensB) &&
      sameMultiset(tokensA, tokensB);
    rows.push(
      makeRow(a, b, sfA, sfB, {
        id: sfA.name,
        kind: "list",
        label,
        aText,
        bText,
        equal,
        draftKey: sfA.name,
        lines,
        orderShift,
      }),
    );
    return;
  }
  if (desc.kind === "raw") {
    const lines = equal ? undefined : diffSequences(rawLines(aText), rawLines(bText));
    rows.push(
      makeRow(a, b, sfA, sfB, {
        id: sfA.name,
        kind: "raw",
        label,
        aText,
        bText,
        equal,
        draftKey: sfA.name,
        lines,
      }),
    );
    return;
  }
  rows.push(
    makeRow(a, b, sfA, sfB, {
      id: sfA.name,
      kind: "field",
      label,
      aText,
      bText,
      equal,
      draftKey: sfA.name,
    }),
  );
}

/** Compares two records side by side; fields follow schema order. */
export function compareRecords(a: CompareSide, b: CompareSide): CompareResult {
  const sameTable = a.table === b.table;
  const rows: CompareRow[] = [];
  let comparedFieldCount = 0;
  if (sameTable) {
    for (const sfA of a.schema.fields) {
      if (sfA.name === "id") continue;
      const sfB = b.schema.fields.find((f) => f.name === sfA.name);
      if (!sfB) continue;
      compareFieldPair(a, b, sfA, sfB, rows);
      comparedFieldCount += 1;
    }
    return { rows, sameTable, comparedFieldCount, note: "" };
  }
  for (const sfA of a.schema.fields) {
    if (sfA.name === "id") continue;
    const sfB = b.schema.fields.find((f) => f.name === sfA.name && f.ty === sfA.ty);
    if (!sfB) continue;
    compareFieldPair(a, b, sfA, sfB, rows);
    comparedFieldCount += 1;
  }
  const note =
    comparedFieldCount === 0
      ? `Farklı tablolar (${a.table} ↔ ${b.table}): ortak ad + tür taşıyan alan yok — karşılaştırılabilir alan bulunamadı.`
      : `Farklı tablolar (${a.table} ↔ ${b.table}): yalnız ortak ad + tür taşıyan ${comparedFieldCount} alan karşılaştırılıyor; diğer alanlar karşılaştırılamaz.`;
  return { rows, sameTable, comparedFieldCount, note };
}

/** Filter for the compare view: only differences, hide inheritance, expand bits. */
export function filterCompareRows(rows: CompareRow[], filter: CompareFilter): CompareRow[] {
  return rows.filter((row) => {
    if (row.kind === "bits" && row.equal && !filter.expandParts) return false;
    if (filter.onlyDifferent && row.equal) return false;
    if (filter.hideInherited && !row.aTouched && !row.bTouched) return false;
    return true;
  });
}

export function countCompareDiffs(rows: CompareRow[]): number {
  return rows.filter((row) => !row.equal).length;
}

// --- applying differences to one record's draft ----------------------------

export type CompareDirection = "a-to-b" | "b-to-a";

export interface CompareApplyPlan {
  targetEntryKey: string;
  targetRecordId: string;
  targetIsNative: boolean;
  targetReadOnly: boolean;
  changes: BulkChange[];
  skippedEqual: number;
  blockedReason: string | null;
}

/** Plans copying differing rows from source to target as draft changes. */
export function planCompareApply(
  rows: CompareRow[],
  sides: { a: CompareSide; b: CompareSide },
  direction: CompareDirection,
): CompareApplyPlan {
  const target = direction === "a-to-b" ? sides.b : sides.a;
  const readOnly = target.isNative || target.mode === "decompile";
  const changes: BulkChange[] = [];
  let skippedEqual = 0;
  for (const row of rows) {
    if (row.equal) {
      skippedEqual += 1;
      continue;
    }
    const before = direction === "a-to-b" ? row.b : row.a;
    const after = direction === "a-to-b" ? row.a : row.b;
    if (before === after) {
      skippedEqual += 1;
      continue;
    }
    changes.push({
      entryKey: target.entryKey,
      recordId: target.recordId,
      field: row.field,
      part: row.part,
      draftKey: row.draftKey,
      packField: row.field,
      before,
      after,
      label: row.label,
      status: "ok",
    });
  }
  return {
    targetEntryKey: target.entryKey,
    targetRecordId: target.recordId,
    targetIsNative: target.isNative,
    targetReadOnly: readOnly,
    changes,
    skippedEqual,
    blockedReason: readOnly
      ? target.isNative
        ? "Hedef Native kayıt salt okunurdur; önce override taslağı oluşturun."
        : "Hedef salt okunur (decompile)."
      : null,
  };
}

/** Serializes list rows back to display when a line-level copy is wanted by
 *  a future UI; exposed for tests and completeness. */
export function serializeListTokens(desc: FieldTypeDesc, tokens: string[]): string {
  if (desc.kind === "tuple") return serializeTupleElements(tokens);
  if (desc.kind === "list" && desc.inner.kind === "tuple") {
    return serializeTypedTupleList(tokens.map((token) => parseTypedTupleList(token)[0] ?? [token]));
  }
  return tokens.join(", ");
}
