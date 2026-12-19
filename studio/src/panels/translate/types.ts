// Shared types for the translation workshop (mirrors crates/uw_cli/src/tr.rs).

export type LineKind = "active" | "disabled" | "comment" | "blank" | "malformed";

export interface CsvLine {
  kind: LineKind;
  key: string | null;
  value: string | null;
  raw: string;
  ending: string;
  lineNo: number;
}

export interface CsvDoc {
  bom: boolean;
  utf8Valid: boolean;
  lines: CsvLine[];
  originalText: string;
}

export type UnitState = "untranslated" | "translated" | "reviewed" | "disabled" | "n/a";

export interface Unit {
  lang: string;
  file: string;
  key: string;
  source: string | null;
  target: string | null;
  state: UnitState;
  outdated: boolean;
  baseline: boolean;
  currentHash: string | null;
  storedHash: string | null;
  origin: "csv" | "name_line" | "both" | "none";
  line: number | null;
  sourceFile: string | null;
  sourceLine: number | null;
  warnings: string[];
  note: string | null;
}

export interface Finding {
  code: string;
  severity: "error" | "warning" | "info";
  file: string;
  line: number;
  key: string | null;
  message: string;
  help?: string | null;
  lang?: string;
}

export interface Counts {
  total: number;
  translated: number;
  reviewed: number;
  missing: number;
  outdated: number;
  disabled: number;
  orphan: number;
  na: number;
  warnings: number;
  percent: number;
}

export interface FileScan {
  file: string;
  relPath: string;
  fingerprint: string;
  utf8Valid: boolean;
  bom: boolean;
  lineEnding: string;
  hasFinalNewline: boolean;
  mixedEndings: boolean;
  hasSourceCatalog: boolean;
  units: Unit[];
  findings: Finding[];
  counts: Counts;
  rawText: string;
}

export interface LangScan {
  lang: string;
  sourceLanguage: string;
  files: Record<string, FileScan>;
  counts: Counts;
  baselineAt: string | null;
  findings: Finding[];
}

export interface UnitMeta {
  state?: string;
  sourceHash?: string;
  sourceAt?: string;
  updatedAt?: string;
  by?: string;
  note?: string;
  sourcePreview?: string;
}

export interface LangState {
  baselineAt?: string;
  units: Record<string, UnitMeta>;
  dialogOrder: Record<string, string[]>;
}

export interface TrState {
  version: number;
  sourceLanguage: string;
  languages: Record<string, LangState>;
}

export interface SourceEntry {
  source: string;
  origin: string;
  file: string;
  line: number;
}

export interface SourceCatalog {
  byFile: Record<string, Record<string, SourceEntry>>;
  names: Record<string, Record<string, Record<string, string>>>;
}

export interface GlossaryTerm {
  id: string;
  source: string;
  language: string;
  translation: string;
  match: "word" | "substring";
  case_sensitive: boolean;
  forbidden: string[];
  do_not_translate: boolean;
  note: string;
}

export interface Glossary {
  version: number;
  terms: GlossaryTerm[];
}

export interface TextCheckOptions {
  includeInfo: boolean;
  includeTr012: boolean;
  codes: Set<string> | null;
}

export interface BilingualRowLike {
  key: string;
  source: string | null;
  target: string;
  file: string | null;
  status: string | null;
  note: string | null;
}

export interface TmEntry {
  source: string;
  target: string;
  language: string;
  context: string;
  origin: string;
  state: string;
  at: string;
}

export interface HistoryEntry {
  at: string;
  op: string;
  unit: string;
  from: string;
  to: string;
  oldHash?: string;
  newHash?: string;
}

export interface ImportEntry {
  file: string;
  key: string;
  target: string;
  source?: string | null;
  status?: string | null;
  note?: string | null;
}

export interface ImportPreviewItem {
  file: string;
  key: string;
  action: string;
  old: string | null;
  new: string | null;
}

export interface ImportCounts {
  new: number;
  updated: number;
  same: number;
  skipped: number;
  conflicts: number;
  corrupt: number;
  commentsPreserved: number;
  disabledPreserved: number;
  files: number;
}

export interface ImportPlan {
  mode: string;
  format: string;
  language: string;
  counts: ImportCounts;
  warnings: string[];
  preview: ImportPreviewItem[];
  staged: Array<{ file: string; newText: string; changed: boolean }>;
}
