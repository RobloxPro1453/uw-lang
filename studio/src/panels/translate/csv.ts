// Warband language CSV format (mirrors crates/uw_cli/src/tr.rs):
// untouched lines stay byte-for-byte identical; invalid UTF-8 files are read-only.

import type { BilingualRowLike, Unit, UnitMeta, TrState } from "./types";
import type { CsvDoc, CsvLine, LineKind } from "./types";

function parseLineParts(content: string): { kind: LineKind; key: string | null; value: string | null } {
  if (content.length === 0) return { kind: "blank", key: null, value: null };
  if (content.startsWith(";")) {
    const rest = content.slice(1);
    const r = rest.startsWith(" ") ? rest.slice(1) : rest;
    const bar = r.indexOf("|");
    if (bar > 0) {
      return { kind: "disabled", key: r.slice(0, bar), value: r.slice(bar + 1) };
    }
    return { kind: "comment", key: null, value: null };
  }
  const bar = content.indexOf("|");
  if (bar > 0 && !content.slice(0, bar).includes("\0")) {
    return { kind: "active", key: content.slice(0, bar), value: content.slice(bar + 1) };
  }
  return { kind: "malformed", key: null, value: null };
}

export function parseCsv(text: string): CsvDoc {
  const bom = text.startsWith("\uFEFF");
  const body = bom ? text.slice(1) : text;
  // read_text_file decodes lossily; U+FFFD signals invalid UTF-8 (read-only, never converted).
  const utf8Valid = !body.includes("\uFFFD");
  let originalText = text;
  // A valid UTF-8 file that literally contains U+FFFD would be treated as read-only; safe side.
  const lines: CsvLine[] = [];
  let start = 0;
  let lineNo = 1;
  while (start < body.length) {
    const nl = body.indexOf("\n", start);
    let seg: string;
    let ending: string;
    if (nl === -1) {
      seg = body.slice(start);
      ending = "";
      start = body.length;
    } else {
      ending = nl > start && body[nl - 1] === "\r" ? "\r\n" : "\n";
      seg = ending === "\r\n" ? body.slice(start, nl - 1) : body.slice(start, nl);
      start = nl + 1;
    }
    const { kind, key, value } = parseLineParts(seg);
    lines.push({ kind, key, value, raw: seg, ending, lineNo });
    lineNo += 1;
  }
  if (!utf8Valid) originalText = text;
  return { bom, utf8Valid, lines, originalText };
}

export function docToText(doc: CsvDoc): string {
  if (!doc.utf8Valid) return doc.originalText;
  let out = doc.bom ? "\uFEFF" : "";
  for (const line of doc.lines) out += line.raw + line.ending;
  return out;
}

export function dominantEnding(doc: CsvDoc): "\r\n" | "\n" {
  let crlf = 0;
  let lf = 0;
  for (const l of doc.lines) {
    if (l.ending === "\r\n") crlf += 1;
    else if (l.ending === "\n") lf += 1;
  }
  if (crlf > lf) return "\r\n";
  if (lf > 0) return "\n";
  return "\r\n";
}

export function hasFinalNewline(doc: CsvDoc): boolean {
  const last = doc.lines[doc.lines.length - 1];
  return !!last && last.ending.length > 0;
}

export function mixedEndings(doc: CsvDoc): boolean {
  let crlf = false;
  let lf = false;
  for (const l of doc.lines) {
    if (l.ending === "\r\n") crlf = true;
    else if (l.ending === "\n") lf = true;
  }
  return crlf && lf;
}

export function activeValue(doc: CsvDoc, key: string): string | null {
  const line = doc.lines.find((l) => l.kind === "active" && l.key === key);
  return line ? (line.value ?? "") : null;
}

export function hasActive(doc: CsvDoc, key: string): boolean {
  return doc.lines.some((l) => l.kind === "active" && l.key === key);
}

export function hasDisabled(doc: CsvDoc, key: string): boolean {
  return doc.lines.some((l) => l.kind === "disabled" && l.key === key);
}

export function commentCount(doc: CsvDoc): number {
  return doc.lines.filter((l) => l.kind === "comment" || l.kind === "disabled").length;
}

export function disabledCount(doc: CsvDoc): number {
  return doc.lines.filter((l) => l.kind === "disabled").length;
}

export function malformedCount(doc: CsvDoc): number {
  return doc.lines.filter((l) => l.kind === "malformed").length;
}

export function setValue(
  doc: CsvDoc,
  key: string,
  text: string,
): { doc: CsvDoc; outcome: "updated" | "added"; lineNo: number } {
  if (!doc.utf8Valid) throw new Error("file is not valid UTF-8; read-only");
  if (!key || /[\r\n\0]/.test(key)) throw new Error(`invalid key: ${key}`);
  if (/[\r\n\0]/.test(text)) throw new Error("value cannot contain a newline or NUL byte");
  const lines = doc.lines.map((l) => ({ ...l }));
  const idx = lines.findIndex((l) => l.kind === "active" && l.key === key);
  if (idx >= 0) {
    lines[idx].raw = `${key}|${text}`;
    lines[idx].value = text;
    return { doc: { ...doc, lines }, outcome: "updated", lineNo: lines[idx].lineNo };
  }
  if (hasDisabled(doc, key)) throw new Error(`key \`${key}\` is disabled; enable it first`);
  const ending = dominantEnding(doc);
  if (lines.length > 0 && lines[lines.length - 1].ending.length === 0) {
    lines[lines.length - 1].ending = ending;
  }
  const lineNo = (lines[lines.length - 1]?.lineNo ?? 0) + 1;
  lines.push({
    kind: "active",
    key,
    value: text,
    raw: `${key}|${text}`,
    ending,
    lineNo,
  });
  return { doc: { ...doc, lines }, outcome: "added", lineNo };
}

export function disableRow(doc: CsvDoc, key: string): { doc: CsvDoc; changed: boolean } {
  if (!doc.utf8Valid) throw new Error("file is not valid UTF-8; read-only");
  const lines = doc.lines.map((l) => ({ ...l }));
  const idx = lines.findIndex((l) => l.kind === "active" && l.key === key);
  if (idx < 0) return { doc, changed: false };
  lines[idx].raw = `;${lines[idx].raw}`;
  lines[idx].kind = "disabled";
  return { doc: { ...doc, lines }, changed: true };
}

export function enableRow(doc: CsvDoc, key: string): { doc: CsvDoc; changed: boolean } {
  if (!doc.utf8Valid) throw new Error("file is not valid UTF-8; read-only");
  const lines = doc.lines.map((l) => ({ ...l }));
  const idx = lines.findIndex((l) => l.kind === "disabled" && l.key === key);
  if (idx < 0) return { doc, changed: false };
  let raw = lines[idx].raw.startsWith(";") ? lines[idx].raw.slice(1) : lines[idx].raw;
  if (raw.startsWith(" ")) raw = raw.slice(1);
  const parsed = parseLineParts(raw);
  if (parsed.kind !== "active") throw new Error(`line cannot be enabled as an active row`);
  lines[idx] = { ...lines[idx], raw, kind: parsed.kind, key: parsed.key, value: parsed.value };
  return { doc: { ...doc, lines }, changed: true };
}

// --- Bilingual CSV (RFC 4180) + uw-tr/1 JSON ---

export function csvEscapeField(s: string, delim: string): string {
  if (s.includes(delim) || s.includes('"') || s.includes("\n") || s.includes("\r")) {
    return `"${s.replace(/"/g, '""')}"`;
  }
  return s;
}

export function parseCsvRecords(text: string, delim: string): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = "";
  let inQuote = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (inQuote) {
      if (c === '"') {
        if (text[i + 1] === '"') {
          field += '"';
          i += 1;
        } else {
          inQuote = false;
        }
      } else {
        field += c;
      }
    } else if (c === '"' && field.length === 0) {
      inQuote = true;
    } else if (c === delim) {
      row.push(field);
      field = "";
    } else if (c === "\n") {
      if (field.endsWith("\r")) field = field.slice(0, -1);
      row.push(field);
      rows.push(row);
      row = [];
      field = "";
    } else {
      field += c;
    }
  }
  if (field.length > 0 || row.length > 0) {
    row.push(field);
    rows.push(row);
  }
  return rows;
}

export function statusForUnit(unit: Unit): string {
  return unit.outdated ? "outdated" : unit.state;
}

export function unitsToBilingual(units: Unit[], state: TrState, lang: string, delim = ","): string {
  let out = "\uFEFF";
  const cols = ["key", "source", "target", "context", "status", "note"];
  out += cols.join(delim) + "\r\n";
  const ls = state.languages[lang];
  for (const u of units) {
    const note = ls?.units[`${u.file}:${u.key}`]?.note ?? "";
    const row = [u.key, u.source ?? "", u.target ?? "", u.file, statusForUnit(u), note];
    out += row.map((f) => csvEscapeField(f, delim)).join(delim) + "\r\n";
  }
  return out;
}

export function parseBilingual(text: string, delim = ","): { rows: BilingualRowLike[]; warnings: string[] } {
  const clean = text.startsWith("\uFEFF") ? text.slice(1) : text;
  const rows = parseCsvRecords(clean, delim);
  if (rows.length === 0) return { rows: [], warnings: ["empty bilingual file"] };
  const header = rows[0].map((h) => h.trim().replace(/^"|"$/g, "").toLowerCase());
  const idx = (name: string) => header.indexOf(name);
  const keyI = idx("key");
  if (keyI < 0) throw new Error("bilingual CSV header has no `key` column");
  const warnings: string[] = [];
  if (header.some((h) => !["key", "source", "target", "context", "status", "note"].includes(h))) {
    warnings.push("unknown columns were ignored");
  }
  const out: BilingualRowLike[] = [];
  for (const row of rows.slice(1)) {
    if (row.length === 1 && row[0].trim() === "") continue;
    const get = (i: number) => (i >= 0 && i < row.length ? row[i] : null);
    const context = get(idx("context"));
    const file =
      context && context.trim().endsWith(".csv") && !/[\\/]/.test(context.trim())
        ? context.trim()
        : null;
    out.push({
      key: get(keyI) ?? "",
      source: get(idx("source")),
      target: get(idx("target")) ?? "",
      file,
      status: get(idx("status")),
      note: get(idx("note")),
    });
  }
  return { rows: out, warnings };
}

export function unitsToJson(units: Unit[], state: TrState, lang: string): unknown {
  const ls = state.languages[lang];
  return {
    format: "uw-tr/1",
    language: lang,
    units: units.map((u) => {
      const meta: UnitMeta | undefined = ls?.units[`${u.file}:${u.key}`];
      return {
        file: u.file,
        key: u.key,
        source: u.source,
        target: u.target ?? "",
        state: statusForUnit(u),
        sourceHash: meta?.sourceHash ?? u.storedHash,
        note: meta?.note,
      };
    }),
  };
}

export function parseUwTrJson(text: string): {
  language: string;
  units: Array<{ file: string; key: string; source?: string | null; target: string; state?: string | null; sourceHash?: string | null; note?: string | null }>;
} {
  const v = JSON.parse(text) as Record<string, unknown>;
  if (v.format !== "uw-tr/1") throw new Error(`unsupported JSON format: ${String(v.format)} (expected uw-tr/1)`);
  const units = Array.isArray(v.units) ? (v.units as Array<Record<string, unknown>>) : [];
  return {
    language: typeof v.language === "string" ? v.language : "",
    units: units.map((u) => ({
      file: String(u.file ?? ""),
      key: String(u.key ?? ""),
      source: typeof u.source === "string" ? u.source : null,
      target: String(u.target ?? ""),
      state: typeof u.state === "string" ? u.state : null,
      sourceHash: typeof u.sourceHash === "string" ? u.sourceHash : null,
      note: typeof u.note === "string" ? u.note : null,
    })),
  };
}
