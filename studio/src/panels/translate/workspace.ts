// Project I/O for the translation workshop. Uses the existing generic Tauri file
// commands (read_text_file / write_text_file are atomic on the backend) and puts all
// Studio metadata under `.uw-studio/ceviri/` and backups under `.uw-studio/backups/ceviri/`.
// Nothing is ever written under `languages/` except the canonical CSV files themselves.

import { api } from "../../api";
import { checkUnit, computeCounts, defaultCheckOptions, placeholders, sumCounts } from "./checks";
import { activeValue, commentCount, disableRow, disabledCount, docToText, dominantEnding, enableRow, hasActive, hasDisabled, mixedEndings, parseBilingual, parseCsv, parseUwTrJson, setValue, unitsToBilingual, unitsToJson, malformedCount, hasFinalNewline } from "./csv";
import { defaultGlossary, parseGlossaryToml, termsMatching, writeGlossaryToml } from "./glossary";
import { hashSource, sha256Hex } from "./sha256";
import type {
  Counts, CsvDoc, FileScan, Finding, Glossary, HistoryEntry, ImportCounts, ImportEntry, ImportPlan, ImportPreviewItem,
  LangScan, LangState, SourceCatalog, TextCheckOptions, TmEntry, TrState, Unit, UnitMeta,
} from "./types";

export const KNOWN_FILES = [
  "dialogs", "factions", "game_menus", "game_strings", "info_pages", "item_kinds", "item_modifiers",
  "parties", "party_templates", "quests", "quick_strings", "skills", "skins", "troops",
  "ui", "uimain", "hints",
];

export const MODULE_FILES = KNOWN_FILES.slice(0, 14);
export const META_DIR = ".uw-studio/ceviri";
export const BACKUP_DIR = ".uw-studio/backups/ceviri";

export function joinPath(root: string, ...parts: string[]): string {
  const base = root.replace(/[\\/]+$/, "");
  const rest = parts.map((p) => p.replace(/^[\\/]+|[\\/]+$/g, "")).filter(Boolean);
  return [base, ...rest].join("/");
}

export function ensureTrailingSlash(root: string): string {
  return root.replace(/[\\/]+$/, "") + "/";
}

export function relativeTo(root: string, path: string): string {
  const r = ensureTrailingSlash(root).replace(/\\/g, "/").toLowerCase();
  const p = path.replace(/\\/g, "/");
  if (p.toLowerCase().startsWith(r)) return p.slice(r.length);
  return p;
}

export function nowIso(): string {
  return new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
}

function backupStamp(): string {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getUTCFullYear()}${pad(d.getUTCMonth() + 1)}${pad(d.getUTCDate())}-${pad(d.getUTCHours())}${pad(d.getUTCMinutes())}${pad(d.getUTCSeconds())}`;
}

export async function readOptionalText(path: string): Promise<string | null> {
  try {
    return await api.readTextFile(path);
  } catch {
    return null;
  }
}

export async function writeText(path: string, text: string): Promise<void> {
  await api.writeTextFile(path, text);
}

// ---------------------------------------------------------------------------
// Languages / file discovery
// ---------------------------------------------------------------------------

export interface LangFileEntry {
  lang: string;
  file: string;
  path: string;
  rel: string;
}

export interface ProjectFiles {
  languages: Record<string, LangFileEntry[]>;
  allEntries: Array<{ path: string; rel: string; name: string; kind: string; ext: string }>;
  truncated: boolean;
}

export async function listProjectFiles(root: string): Promise<ProjectFiles> {
  const res = await api.listFiles(root);
  const entries = Array.isArray(res?.entries) ? res.entries : [];
  const languages: Record<string, LangFileEntry[]> = {};
  for (const e of entries) {
    if (e.kind !== "file") continue;
    const rel = (e.rel || "").replace(/\\/g, "/");
    const m = /^languages\/([^/]+)\/([^/]+\.csv)$/.exec(rel);
    if (!m) continue;
    const lang = m[1];
    const file = m[2];
    if (lang.startsWith("_") || lang.startsWith(".")) continue;
    (languages[lang] ??= []).push({ lang, file, path: e.path, rel });
  }
  for (const lang of Object.keys(languages)) {
    languages[lang].sort((a, b) => a.file.localeCompare(b.file));
  }
  return {
    languages,
    allEntries: entries.map((e) => ({ path: e.path, rel: e.rel, name: e.name, kind: e.kind, ext: e.ext })),
    truncated: !!res?.truncated,
  };
}

export async function discoverLanguages(root: string): Promise<string[]> {
  const files = await listProjectFiles(root);
  const langs = new Set(Object.keys(files.languages).filter((l) => (files.languages[l] ?? []).length > 0));
  const toml = await readOptionalText(joinPath(root, "uw.toml"));
  if (toml) {
    for (const line of toml.split(/\r?\n/)) {
      const m = /^\s*\[languages\.([^\]]+)\]\s*$/.exec(line);
      if (m) langs.add(m[1].trim().replace(/^"|"$/g, ""));
    }
  }
  return Array.from(langs).sort();
}

// ---------------------------------------------------------------------------
// Meta: state.json, glossary.toml, history/tm jsonl
// ---------------------------------------------------------------------------

export async function loadState(root: string): Promise<TrState> {
  const path = joinPath(root, META_DIR, "state.json");
  const text = await readOptionalText(path);
  if (text === null) return { version: 1, sourceLanguage: "en", languages: {} };
  let parsed: Partial<TrState>;
  try {
    parsed = JSON.parse(text) as Partial<TrState>;
  } catch (e) {
    throw new Error(`meta okunamadı (${String(e)}); CSV dosyaları güvenli, son geçerli yedekten dönün`);
  }
  const languages: Record<string, LangState> = {};
  const rawLangs = (parsed.languages ?? {}) as Record<string, Partial<LangState>>;
  for (const [lang, ls] of Object.entries(rawLangs)) {
    languages[lang] = {
      baselineAt: typeof ls?.baselineAt === "string" ? ls.baselineAt : undefined,
      units: (ls?.units ?? {}) as Record<string, UnitMeta>,
      dialogOrder: (ls?.dialogOrder ?? {}) as Record<string, string[]>,
    };
  }
  return {
    version: typeof parsed.version === "number" ? parsed.version : 1,
    sourceLanguage: typeof parsed.sourceLanguage === "string" ? parsed.sourceLanguage : "en",
    languages,
  };
}

export async function saveState(root: string, state: TrState): Promise<void> {
  await writeText(joinPath(root, META_DIR, "state.json"), JSON.stringify(state, null, 2) + "\n");
}

export function emptyLangState(state: TrState, lang: string): LangState {
  if (!state.languages[lang]) {
    state.languages[lang] = { units: {}, dialogOrder: {} };
  }
  return state.languages[lang];
}

export async function loadGlossary(root: string): Promise<Glossary> {
  const text = await readOptionalText(joinPath(root, META_DIR, "glossary.toml"));
  if (!text) return defaultGlossary();
  try {
    return parseGlossaryToml(text);
  } catch {
    return defaultGlossary();
  }
}

export async function saveGlossary(root: string, glossary: Glossary): Promise<void> {
  await writeText(joinPath(root, META_DIR, "glossary.toml"), writeGlossaryToml(glossary));
}

export async function readJsonl<T>(root: string, rel: string): Promise<T[]> {
  const text = await readOptionalText(joinPath(root, rel));
  if (!text) return [];
  const out: T[] = [];
  for (const line of text.split(/\r?\n/)) {
    const t = line.trim();
    if (!t) continue;
    try {
      out.push(JSON.parse(t) as T);
    } catch {
      /* corrupt trailing line is ignored, like the Rust loader */
    }
  }
  return out;
}

async function appendJsonl(root: string, rel: string, value: unknown): Promise<void> {
  const path = joinPath(root, rel);
  let text = (await readOptionalText(path)) ?? "";
  if (text && !text.endsWith("\n")) text += "\n";
  text += JSON.stringify(value) + "\n";
  await writeText(path, text);
}

export async function readHistory(root: string, limit = 5): Promise<HistoryEntry[]> {
  const all = await readJsonl<HistoryEntry>(root, `${META_DIR}/history.jsonl`);
  return all.slice(-limit).reverse();
}

export async function appendHistory(root: string, op: string, unit: string, from: string, to: string): Promise<void> {
  await appendJsonl(root, `${META_DIR}/history.jsonl`, {
    at: nowIso(),
    op,
    unit,
    from,
    to,
    oldHash: sha256Hex(from),
    newHash: sha256Hex(to),
  });
}

export async function readTm(root: string): Promise<TmEntry[]> {
  return readJsonl<TmEntry>(root, `${META_DIR}/tm.jsonl`);
}

export async function recordTm(root: string, entry: TmEntry): Promise<void> {
  const path = joinPath(root, META_DIR, "tm.jsonl");
  const entries = await readTm(root);
  const existing = entries.find((e) => e.language === entry.language && e.source === entry.source && e.target === entry.target);
  if (existing) {
    existing.at = entry.at;
    existing.context = entry.context;
    existing.origin = entry.origin;
    existing.state = entry.state;
  } else {
    entries.push(entry);
  }
  await writeText(path, entries.map((e) => JSON.stringify(e)).join("\n") + (entries.length ? "\n" : ""));
}

// ---------------------------------------------------------------------------
// Backups: .uw-studio/backups/ceviri/manifest.json, last 20 per file,
// global 128 entries / 128 MB (shared restore budget; S28 shared history later).
// ---------------------------------------------------------------------------

export interface BackupEntry {
  at: string;
  original: string;
  backup: string;
  sha256: string;
  size: number;
}

interface BackupManifest {
  tool: string;
  updatedAt?: string;
  entries: BackupEntry[];
}

export async function loadBackupManifest(root: string): Promise<BackupManifest> {
  const text = await readOptionalText(joinPath(root, BACKUP_DIR, "manifest.json"));
  if (!text) return { tool: "ceviri", entries: [] };
  try {
    const parsed = JSON.parse(text) as Partial<BackupManifest>;
    return { tool: "ceviri", updatedAt: parsed.updatedAt, entries: Array.isArray(parsed.entries) ? parsed.entries : [] };
  } catch {
    return { tool: "ceviri", entries: [] };
  }
}

export async function backupFile(root: string, relPath: string): Promise<string | null> {
  const source = joinPath(root, relPath);
  const text = await readOptionalText(source);
  if (text === null) return null;
  const hash = sha256Hex(text);
  const manifest = await loadBackupManifest(root);
  const last = [...manifest.entries].reverse().find((e) => e.original === relPath);
  if (last && last.sha256 === hash) return null;
  let stamp = backupStamp();
  let backupRel = `${BACKUP_DIR}/${stamp}/${relPath}`;
  let suffix = 0;
  while ((await readOptionalText(joinPath(root, backupRel))) !== null) {
    suffix += 1;
    stamp = `${backupStamp()}-${suffix}`;
    backupRel = `${BACKUP_DIR}/${stamp}/${relPath}`;
  }
  await writeText(joinPath(root, backupRel), text);
  manifest.entries.push({ at: nowIso(), original: relPath, backup: backupRel, sha256: hash, size: new Blob([text]).size });
  // Per-file cap: last 20 backups.
  const keptRev: BackupEntry[] = [];
  for (const e of [...manifest.entries].reverse()) {
    const same = keptRev.filter((k) => k.original === e.original).length;
    if (same < 20) keptRev.push(e);
  }
  keptRev.reverse();
  // Global cap: 128 entries / 128 MB, oldest trimmed first.
  const kept: BackupEntry[] = [];
  let total = 0;
  for (const e of [...keptRev].reverse()) {
    if (kept.length >= 128 || total + e.size > 128 * 1024 * 1024) continue;
    total += e.size;
    kept.push(e);
  }
  kept.reverse();
  manifest.entries = kept;
  manifest.updatedAt = nowIso();
  await writeText(joinPath(root, BACKUP_DIR, "manifest.json"), JSON.stringify(manifest, null, 2) + "\n");
  return backupRel;
}

// ---------------------------------------------------------------------------
// Source extraction from project_records (.uw tokens) + English CSVs
// ---------------------------------------------------------------------------

interface TableMap {
  file: string;
  prefix: string;
  fullPrefix: string;
}

const TABLE_MAP: Record<string, TableMap> = {
  troops: { file: "troops.csv", prefix: "trp_", fullPrefix: "trp_" },
  items: { file: "item_kinds.csv", prefix: "itm_", fullPrefix: "itm_" },
  parties: { file: "parties.csv", prefix: "p_", fullPrefix: "p_" },
  factions: { file: "factions.csv", prefix: "fac_", fullPrefix: "fac_" },
  quests: { file: "quests.csv", prefix: "qst_", fullPrefix: "qst_" },
  skills: { file: "skills.csv", prefix: "skl_", fullPrefix: "skl_" },
  info_pages: { file: "info_pages.csv", prefix: "ip_", fullPrefix: "ip_" },
  party_templates: { file: "party_templates.csv", prefix: "pt_", fullPrefix: "pt_" },
  item_modifiers: { file: "item_modifiers.csv", prefix: "imod_", fullPrefix: "imod_" },
  skins: { file: "skins.csv", prefix: "skinkey_", fullPrefix: "skinkey_" },
  strings: { file: "game_strings.csv", prefix: "str_", fullPrefix: "str_" },
  quick_strings: { file: "quick_strings.csv", prefix: "qstr_", fullPrefix: "qstr_" },
  menus: { file: "game_menus.csv", prefix: "menu_", fullPrefix: "menu_" },
  dialogs: { file: "dialogs.csv", prefix: "", fullPrefix: "" },
};

function decodeUwLiteral(raw: string): string {
  const t = raw.trim();
  if (t.length >= 2 && t.startsWith('"') && t.endsWith('"')) {
    return t.slice(1, -1).replace(/\\(.)/g, (_m, c: string) => {
      if (c === "n") return "\n";
      if (c === "t") return "\t";
      return c;
    });
  }
  return t;
}

function tokensToFields(tokens: string[]): Record<string, string> {
  const fields: Record<string, string> = {};
  for (let i = 0; i < tokens.length; i++) {
    const tok = tokens[i];
    const m = /^[A-Za-z_][A-Za-z0-9_]*$/.exec(tok);
    if (!m) continue;
    // Do not treat the value side of a quoted string as a field name.
    if (i > 0 && tokens[i - 1] === "=") continue;
    let j = i + 1;
    if (tokens[j] === "=") j += 1;
    const val = tokens[j];
    if (val === undefined) continue;
    if (tok in fields) continue;
    if (val.startsWith('"')) {
      fields[tok] = decodeUwLiteral(val);
    } else if (/^[A-Za-z0-9_.:\-]+$/.test(val)) {
      fields[tok] = val;
    }
  }
  return fields;
}

function extractMenuOptions(tokens: string[], out: (key: string, text: string) => void): void {
  // Core syntax: `option <id> "<text>"`.
  for (let i = 0; i < tokens.length; i++) {
    if (tokens[i] !== "option") continue;
    const id = tokens[i + 1];
    const textTok = tokens[i + 2];
    if (id && /^[A-Za-z_][A-Za-z0-9_]*$/.test(id) && textTok && textTok.startsWith('"')) {
      out(`mno_${id}`, decodeUwLiteral(textTok));
    }
  }
  // Legacy options tuple list: flattened tokens still carry `[(option_id,` and the quoted text.
  let inOptions = false;
  let current: string | null = null;
  for (const t of tokens) {
    if (t === "options") {
      inOptions = true;
      continue;
    }
    if (!inOptions) continue;
    const open = /^\[?\(+:?([A-Za-z_][A-Za-z0-9_]*)/.exec(t);
    if (open) {
      current = open[1];
      continue;
    }
    if (current && t.startsWith('"')) {
      out(`mno_${current}`, decodeUwLiteral(t.replace(/[),]+$/, "")));
      current = null;
      continue;
    }
    if (t.startsWith(")]")) inOptions = false;
  }
}

export async function extractSources(root: string, sourceLang: string): Promise<SourceCatalog> {
  const catalog: SourceCatalog = { byFile: {}, names: {} };
  const insert = (file: string, key: string, source: string, origin: string, rel: string, line: number) => {
    if (!key) return;
    const bucket = (catalog.byFile[file] ??= {});
    if (!(key in bucket)) bucket[key] = { source, origin, file: rel, line };
  };
  try {
    const records = await api.projectRecords(root);
    const tables = records?.tables ?? {};
    for (const [tableName, rows] of Object.entries(tables)) {
      const map = TABLE_MAP[tableName];
      if (!map || !Array.isArray(rows)) continue;
      for (const row of rows) {
        const tokens = Array.isArray(row.value) ? row.value.filter((t): t is string => typeof t === "string") : [];
        if (tokens.length === 0) continue;
        const fields = tokensToFields(tokens);
        const id = row.id;
        const fullId = `${map.fullPrefix}${id}`;
        const rel = `records:${tableName}`;
        const get = (name: string) => fields[name];
        const emit = (key: string, value: string | undefined) => {
          if (value !== undefined) insert(map.file, key, value, "uw", rel, 0);
        };
        if (tableName === "troops" || tableName === "items") {
          emit(`${map.prefix}${id}`, get("name"));
          emit(`${map.prefix}${id}_pl`, get("plural_name"));
        } else if (tableName === "parties" || tableName === "factions" || tableName === "party_templates" || tableName === "item_modifiers") {
          emit(`${map.prefix}${id}`, get("name"));
        } else if (tableName === "quests") {
          emit(`${map.prefix}${id}`, get("quest_name") ?? get("name"));
        } else if (tableName === "skills") {
          emit(`${map.prefix}${id}`, get("name"));
          emit(`${map.prefix}${id}_desc`, get("description"));
        } else if (tableName === "info_pages") {
          emit(`${map.prefix}${id}`, get("name"));
          emit(`${map.prefix}${id}_text`, get("field_3"));
        } else if (tableName === "strings" || tableName === "quick_strings") {
          emit(`${map.prefix}${id}`, get("field_2") ?? get("text"));
        } else if (tableName === "menus") {
          emit(`menu_${id}`, get("text"));
          extractMenuOptions(tokens, (key, text) => insert("game_menus.csv", key, text, "uw", rel, 0));
        } else if (tableName === "dialogs") {
          if (id.startsWith("dlga_")) emit(id, get("dialog_text") ?? get("text"));
        }
        if (map.fullPrefix) {
          for (const [field, value] of Object.entries(fields)) {
            const lm = /^name_([A-Za-z]+)$/.exec(field);
            if (!lm) continue;
            const lang = lm[1];
            ((catalog.names[lang] ??= {})[map.file] ??= {})[fullId] = value;
          }
        }
      }
    }
  } catch {
    /* no project_records (old mod/decompile failure): English CSVs still give sources */
  }
  // English (source language) CSVs fill keys not extracted from .uw records.
  try {
    const files = await listProjectFiles(root);
    for (const entry of files.languages[sourceLang] ?? []) {
      const text = await readOptionalText(entry.path);
      if (text === null) continue;
      const doc = parseCsv(text);
      if (!doc.utf8Valid) continue;
      for (const line of doc.lines) {
        if (line.kind !== "active" || !line.key) continue;
        insert(entry.file, line.key, line.value ?? "", "csv", `languages/${sourceLang}/${entry.file}`, line.lineNo);
      }
    }
  } catch {
    /* ignore */
  }
  return catalog;
}

// ---------------------------------------------------------------------------
// Language scan (mirrors tr::scan_language)
// ---------------------------------------------------------------------------

export interface ScanOptions {
  check?: TextCheckOptions;
}

export async function scanLanguage(
  root: string,
  lang: string,
  sourceLang: string,
  glossary: Glossary,
  state: TrState,
  catalog: SourceCatalog,
  options: ScanOptions = {},
): Promise<LangScan> {
  const checkOpts = options.check ?? defaultCheckOptions();
  const projectFiles = await listProjectFiles(root);
  const entries = (projectFiles.languages[lang] ?? []).slice();
  // Source-catalog files without a CSV yet are still shown (missing rows; saving creates them).
  for (const file of Object.keys(catalog.byFile)) {
    if (/^[^\\/:.]+\.csv$/i.test(file) && !entries.some((e) => e.file === file)) {
      entries.push({ lang, file, path: joinPath(root, "languages", lang, file), rel: `languages/${lang}/${file}` });
    }
  }
  entries.sort((a, b) => a.file.localeCompare(b.file));
  const langState: LangState = state.languages[lang] ?? { units: {}, dialogOrder: {} };
  const namesForLang = catalog.names[lang] ?? {};
  const files: Record<string, FileScan> = {};
  const allFindings: Finding[] = [];
  const allUnits: Unit[] = [];

  for (const entry of entries) {
    const file = entry.file;
    const rawText = (await readOptionalText(entry.path)) ?? "";
    const doc = parseCsv(rawText);
    const fingerprint = sha256Hex(rawText);
    const relPath = `languages/${lang}/${file}`;
    const fileFindings: Finding[] = [];
    if (!doc.utf8Valid) {
      fileFindings.push({
        code: "TR010", severity: "error", file, line: 1, key: null,
        message: "file is not valid UTF-8 (read-only; it is never converted silently)",
        help: "convert explicitly with a backup and game test (P1)",
      });
    }
    if (mixedEndings(doc)) {
      fileFindings.push({
        code: "TR010", severity: "info", file, line: 1, key: null,
        message: `mixed line endings (CRLF: ${doc.lines.filter((l) => l.ending === "\r\n").length}, LF: ${doc.lines.filter((l) => l.ending === "\n").length})`,
      });
    }
    if (doc.lines.length > 0 && !hasFinalNewline(doc)) {
      fileFindings.push({
        code: "TR010", severity: "info", file, line: doc.lines[doc.lines.length - 1].lineNo, key: null,
        message: "file has no final newline (preserved)",
      });
    }
    doc.lines.forEach((line, idx) => {
      if (line.raw.includes("\0")) {
        fileFindings.push({ code: "TR009", severity: "error", file, line: line.lineNo, key: line.key, message: "NUL byte in line" });
      }
      if (line.kind === "malformed") {
        fileFindings.push({
          code: "TR009", severity: "error", file, line: line.lineNo, key: null,
          message: "malformed row: expected key|text", help: "disable a bad row with ; or fix its key|text shape",
        });
      }
      if (line.kind === "active" && line.key) {
        const first = doc.lines.slice(0, idx).some((l) => l.kind === "active" && l.key === line.key);
        if (first) {
          fileFindings.push({
            code: "TR006", severity: "warning", file, line: line.lineNo, key: line.key,
            message: `duplicate key \`${line.key}\` (first active row wins)`,
          });
        }
      }
    });

    const sourceMap = catalog.byFile[file] ?? {};
    const hasSourceCatalog = Object.keys(sourceMap).length > 0;
    const namesMap = namesForLang[file] ?? {};

    const keys: string[] = [];
    const seen = new Set<string>();
    const firstLine = new Map<string, number>();
    const firstActive = new Map<string, string>();
    const firstDisabled = new Map<string, { value: string; line: number }>();
    const activeDups = new Set<string>();
    for (const line of doc.lines) {
      if (line.kind === "active" && line.key) {
        if (firstActive.has(line.key)) activeDups.add(line.key);
        else {
          firstActive.set(line.key, line.value ?? "");
          if (!firstLine.has(line.key)) firstLine.set(line.key, line.lineNo);
        }
        if (!seen.has(line.key)) {
          seen.add(line.key);
          keys.push(line.key);
        }
      } else if (line.kind === "disabled" && line.key) {
        if (!firstDisabled.has(line.key)) firstDisabled.set(line.key, { value: line.value ?? "", line: line.lineNo });
        if (!seen.has(line.key)) {
          seen.add(line.key);
          keys.push(line.key);
        }
      }
    }
    for (const k of Object.keys(sourceMap)) {
      if (!seen.has(k)) {
        seen.add(k);
        keys.push(k);
      }
    }
    for (const k of Object.keys(namesMap)) {
      if (!seen.has(k)) {
        seen.add(k);
        keys.push(k);
      }
    }

    const units: Unit[] = [];
    for (const key of keys) {
      const active = firstActive.get(key) ?? null;
      const disabled = firstDisabled.get(key) ?? null;
      const nameOverride = namesMap[key] ?? null;
      const srcEntry = sourceMap[key] ?? null;
      const source = srcEntry ? srcEntry.source : null;
      const sourceHasText = source !== null && source !== "";
      const meta: UnitMeta = langState.units[`${file}:${key}`] ?? {};
      const currentHash = sourceHasText ? hashSource(source!) : null;
      const storedHash = meta.sourceHash ?? null;
      const baseline = storedHash !== null;
      const outdated = baseline && sourceHasText && storedHash !== currentHash;
      let target: string | null;
      let origin: Unit["origin"] = "none";
      let stateStr: Unit["state"];
      if (nameOverride !== null) {
        target = nameOverride;
        origin = active !== null ? "both" : "name_line";
        stateStr = meta.state === "reviewed" ? "reviewed" : nameOverride === "" ? "untranslated" : "translated";
      } else if (active !== null) {
        target = active;
        origin = "csv";
        stateStr =
          meta.state === "reviewed" ? "reviewed"
            : active === "" && sourceHasText ? "untranslated"
              : active === "" && !sourceHasText ? "n/a"
                : "translated";
      } else if (disabled !== null) {
        target = disabled.value;
        origin = "csv";
        stateStr = "disabled";
      } else {
        target = null;
        stateStr = sourceHasText ? "untranslated" : "n/a";
      }
      if (!sourceHasText && stateStr !== "disabled") {
        if (target !== null && target !== "") {
          if (stateStr !== "reviewed") stateStr = "translated";
        } else {
          stateStr = "n/a";
        }
      }
      const line =
        firstLine.get(key) ??
        disabled?.line ??
        (srcEntry && srcEntry.origin === "uw" ? srcEntry.line : null);
      const warnings: string[] = [];
      if (hasSourceCatalog && !srcEntry && (active !== null || disabled !== null || nameOverride !== null)) {
        warnings.push("TR007");
        fileFindings.push({
          code: "TR007", severity: "warning", file, line: line ?? 0, key,
          message: `orphan key \`${key}\`: not in the source catalog`, help: "keep it; optionally disable/archive it",
        });
      }
      if (active !== null && nameOverride !== null && active !== nameOverride) warnings.push("TR015");
      if (activeDups.has(key)) warnings.push("TR006");
      const unit: Unit = {
        lang, file, key, source, target, state: stateStr, outdated, baseline, currentHash, storedHash,
        origin, line,
        sourceFile: srcEntry ? (srcEntry.origin === "csv" ? srcEntry.file : `records:${file.replace(".csv", "")}`) : null,
        sourceLine: srcEntry ? srcEntry.line : null,
        warnings,
        note: meta.note ?? null,
      };
      const unitFindings = checkUnit(unit, glossary, lang, checkOpts);
      if (active !== null && nameOverride !== null && active !== nameOverride) {
        unitFindings.push({
          code: "TR015", severity: "info", file, line: line ?? 0, key,
          message: "CSV text differs from the .uw name_<code> line, which wins", help: "edit the record name in .uw",
        });
      }
      for (const f of unitFindings) {
        if (!unit.warnings.includes(f.code)) unit.warnings.push(f.code);
        fileFindings.push(f);
      }
      units.push(unit);
    }

    if (file === "dialogs.csv") {
      const keyList = units.map((u) => u.key);
      const keySet = new Set(keyList);
      const snapshot = langState.dialogOrder?.[file];
      if (snapshot && JSON.stringify(snapshot) !== JSON.stringify(keyList) && keyList.some((k) => k.includes(".1"))) {
        fileFindings.push({
          code: "TR008", severity: "warning", file, line: 1, key: null,
          message: "dialog key order differs from the baseline snapshot (ORDER-SHIFT); nothing is remapped automatically",
          help: "compare .N texts side by side and baseline again",
        });
      }
      for (const u of units) {
        const m = /^(.*)\.(\d+)$/.exec(u.key);
        if (m && !keySet.has(m[1])) {
          u.warnings.push("TR008");
          fileFindings.push({
            code: "TR008", severity: "warning", file, line: u.line ?? 0, key: u.key,
            message: `numbered dialog key \`${u.key}\` has no base key \`${m[1]}\``,
          });
        }
      }
    }

    const counts = computeCounts(units);
    const fileScan: FileScan = {
      file, relPath, fingerprint, utf8Valid: doc.utf8Valid, bom: doc.bom,
      lineEnding: dominantEnding(doc), hasFinalNewline: hasFinalNewline(doc), mixedEndings: mixedEndings(doc),
      hasSourceCatalog, units, findings: fileFindings, counts, rawText,
    };
    files[file] = fileScan;
    allFindings.push(...fileFindings);
    allUnits.push(...units);
  }
  const counts: Counts = allUnits.length > 0 ? computeCounts(allUnits) : sumCounts([]);
  return {
    lang, sourceLanguage: sourceLang, files, counts,
    baselineAt: langState.baselineAt ?? null,
    findings: allFindings,
  };
}

// ---------------------------------------------------------------------------
// Mutations
// ---------------------------------------------------------------------------

function validateComponent(value: string, what: string): void {
  if (!value || value === "." || value === ".." || /[\\/:\0]/.test(value)) {
    throw new Error(`invalid ${what}: ${value}`);
  }
}

async function templateBom(root: string, lang: string, sourceLang: string, file: string): Promise<boolean> {
  for (const other of [sourceLang, lang]) {
    const text = await readOptionalText(joinPath(root, "languages", other, file));
    if (text !== null) return text.startsWith("\uFEFF");
  }
  try {
    const files = await listProjectFiles(root);
    for (const l of Object.keys(files.languages).sort()) {
      const entry = (files.languages[l] ?? []).find((e) => e.file === file);
      if (entry) {
        const text = await readOptionalText(entry.path);
        if (text !== null) return text.startsWith("\uFEFF");
      }
    }
  } catch {
    /* ignore */
  }
  return false;
}

export interface SaveResult {
  newRaw: string;
  newFingerprint: string;
  backup: string | null;
  outcome: "updated" | "added";
}

export async function saveUnit(
  root: string,
  lang: string,
  file: string,
  key: string,
  text: string,
  expectedRaw: string | null,
  expectedOld: string | null,
  sourceText: string | null,
): Promise<SaveResult> {
  validateComponent(lang, "language code");
  validateComponent(file, "file name");
  const relPath = `languages/${lang}/${file}`;
  const path = joinPath(root, relPath);
  const current = await readOptionalText(path);
  if (expectedRaw !== null && current !== expectedRaw) {
    throw new Error("Dosya dıştan değişti — yeniden yükleyin (hiçbir şey yazılmadı).");
  }
  if (expectedRaw === null && current !== null) {
    throw new Error("Dosya artık diskte var — yeniden yükleyin (hiçbir şey yazılmadı).");
  }
  if (/[\r\n\0]/.test(text)) throw new Error("Değer satır sonu veya NUL içeremez.");
  let doc: CsvDoc;
  if (current !== null) {
    doc = parseCsv(current);
  } else {
    doc = { bom: await templateBom(root, lang, "en", file), utf8Valid: true, lines: [], originalText: "" };
  }
  if (!doc.utf8Valid) throw new Error("Dosya geçerli UTF-8 değil — salt okunur, dönüştürülmeden düzenlenemez.");
  const existingActive = hasActive(doc, key);
  const oldValue = activeValue(doc, key);
  if (expectedOld !== null) {
    if (!existingActive || oldValue !== expectedOld) {
      throw new Error(`Çakışma: \`${key}\` için beklenen eski metin dosyadakiyle uyuşmuyor (dıştan değişmiş olabilir).`);
    }
  } else if (existingActive) {
    throw new Error(`Çakışma: \`${key}\` satırı zaten var.`);
  }
  const backup = current !== null ? await backupFile(root, relPath) : null;
  const { doc: nextDoc, outcome } = setValue(doc, key, text);
  const newRaw = docToText(nextDoc);
  await writeText(path, newRaw);
  const state = await loadState(root);
  const ls = emptyLangState(state, lang);
  const meta = (ls.units[`${file}:${key}`] ??= {});
  meta.state = "translated";
  meta.updatedAt = nowIso();
  meta.by = "yerel";
  await saveState(root, state);
  await appendHistory(root, "edit", `${lang}/${file}:${key}`, oldValue ?? "", text);
  if (text && sourceText) {
    await recordTm(root, {
      source: sourceText, target: text, language: lang, context: file,
      origin: `${file}:${key}`, state: "translated", at: nowIso(),
    });
  }
  return { newRaw, newFingerprint: sha256Hex(newRaw), backup, outcome };
}

export async function toggleUnitDisabled(
  root: string, lang: string, file: string, key: string, disable: boolean,
): Promise<{ newRaw: string; changed: boolean }> {
  validateComponent(lang, "language code");
  validateComponent(file, "file name");
  const relPath = `languages/${lang}/${file}`;
  const path = joinPath(root, relPath);
  const current = await readOptionalText(path);
  if (current === null) throw new Error("Dosya bulunamadı.");
  const doc = parseCsv(current);
  if (!doc.utf8Valid) throw new Error("Dosya geçerli UTF-8 değil — salt okunur.");
  const result = disable ? disableRow(doc, key) : enableRow(doc, key);
  if (!result.changed) return { newRaw: current, changed: false };
  await backupFile(root, relPath);
  const newRaw = docToText(result.doc);
  await writeText(path, newRaw);
  const state = await loadState(root);
  const ls = emptyLangState(state, lang);
  const meta = (ls.units[`${file}:${key}`] ??= {});
  meta.updatedAt = nowIso();
  meta.by = "yerel";
  await saveState(root, state);
  await appendHistory(root, disable ? "disable" : "enable", `${lang}/${file}:${key}`, "", "");
  return { newRaw, changed: true };
}

export async function setUnitsState(
  root: string, lang: string, units: Array<{ file: string; key: string }>, newState: "reviewed" | "translated",
  scan: LangScan | null, note?: string,
): Promise<number> {
  const state = await loadState(root);
  const ls = emptyLangState(state, lang);
  const now = nowIso();
  let count = 0;
  for (const u of units) {
    const meta = (ls.units[`${u.file}:${u.key}`] ??= {});
    meta.state = newState;
    meta.updatedAt = now;
    meta.by = "yerel";
    if (note !== undefined) meta.note = note;
    if (newState === "reviewed" && scan) {
      const unit = scan.files[u.file]?.units.find((x) => x.key === u.key);
      if (unit?.currentHash) {
        meta.sourceHash = unit.currentHash;
        meta.sourceAt = now;
      }
    }
    count += 1;
  }
  await saveState(root, state);
  await appendHistory(
    root, `state:${newState}`,
    units.map((u) => `${lang}/${u.file}:${u.key}`).join(","), "", note ?? "",
  );
  return count;
}

export async function saveUnitNote(
  root: string, lang: string, file: string, key: string, note: string,
): Promise<void> {
  const state = await loadState(root);
  const ls = emptyLangState(state, lang);
  const meta = (ls.units[`${file}:${key}`] ??= {});
  meta.note = note;
  meta.updatedAt = nowIso();
  meta.by = "yerel";
  await saveState(root, state);
  await appendHistory(root, "note", `${lang}/${file}:${key}`, "", note);
}

export async function bulkSetDisabled(
  root: string, lang: string, units: Array<{ file: string; key: string }>, disable: boolean,
): Promise<number> {
  const byFile = new Map<string, string[]>();
  for (const u of units) {
    const list = byFile.get(u.file) ?? [];
    list.push(u.key);
    byFile.set(u.file, list);
  }
  let changed = 0;
  const state = await loadState(root);
  const ls = emptyLangState(state, lang);
  for (const [file, keys] of byFile) {
    const relPath = `languages/${lang}/${file}`;
    const path = joinPath(root, relPath);
    const raw = await readOptionalText(path);
    if (raw === null) continue;
    let doc = parseCsv(raw);
    if (!doc.utf8Valid) continue;
    let fileChanged = false;
    for (const key of keys) {
      const res = disable ? disableRow(doc, key) : enableRow(doc, key);
      doc = res.doc;
      if (res.changed) {
        fileChanged = true;
        changed += 1;
        const meta = (ls.units[`${file}:${key}`] ??= {});
        meta.updatedAt = nowIso();
        meta.by = "yerel";
      }
    }
    if (fileChanged) {
      await backupFile(root, relPath);
      await writeText(path, docToText(doc));
    }
  }
  if (changed > 0) {
    await saveState(root, state);
    await appendHistory(root, disable ? "bulk-disable" : "bulk-enable", `${lang}:${changed}`, "", "");
  }
  return changed;
}

export async function applyBaseline(root: string, lang: string, scan: LangScan, fileFilter: string | null): Promise<number> {
  const state = await loadState(root);
  const ls = emptyLangState(state, lang);
  const now = nowIso();
  let count = 0;
  for (const [fname, fscan] of Object.entries(scan.files)) {
    if (fileFilter && fname !== fileFilter) continue;
    for (const unit of fscan.units) {
      if (!unit.currentHash) continue;
      const meta = (ls.units[`${fname}:${unit.key}`] ??= {});
      meta.sourceHash = unit.currentHash;
      meta.sourceAt = now;
      meta.sourcePreview = (unit.source ?? "").slice(0, 80);
      count += 1;
    }
    if (fname === "dialogs.csv") {
      ls.dialogOrder[fname] = fscan.units.map((u) => u.key);
    }
  }
  ls.baselineAt = now;
  await saveState(root, state);
  return count;
}

export async function addLanguageFolder(
  root: string, code: string, mode: "empty" | "copy", fromLang: string,
): Promise<string[]> {
  if (!/^[A-Za-z0-9_]+$/.test(code)) throw new Error("Dil kodu yalnız harf, rakam ve alt çizgi içerebilir (ör. tr, pt_BR).");
  const project = await listProjectFiles(root);
  if (Object.prototype.hasOwnProperty.call(project.languages, code)) {
    throw new Error(`languages/${code} klasörü zaten var; üstüne yazılmaz.`);
  }
  // listFiles may omit empty folders; check direct existence through a harmless read of a known file.
  const created: string[] = [];
  if (mode === "empty") {
    for (const file of MODULE_FILES) {
      const rel = `languages/${code}/${file}.csv`;
      await writeText(joinPath(root, rel), "\uFEFF");
      created.push(`${file}.csv`);
    }
    return created;
  }
  const srcFiles = project.languages[fromLang] ?? [];
  if (srcFiles.length === 0) throw new Error(`Kaynak dil klasörü bulunamadı: languages/${fromLang}`);
  for (const entry of srcFiles) {
    const text = (await readOptionalText(entry.path)) ?? "";
    const doc = parseCsv(text);
    if (!doc.utf8Valid) throw new Error(`Kaynak dosya UTF-8 değil: ${entry.rel}`);
    let out = "\uFEFF";
    for (const line of doc.lines) {
      if (line.kind === "active") out += `${line.key ?? ""}|\r\n`;
      else if (line.kind === "blank") out += "\r\n";
      else out += `${line.raw}\r\n`;
    }
    await writeText(joinPath(root, "languages", code, entry.file), out);
    created.push(entry.file);
  }
  return created;
}

// ---------------------------------------------------------------------------
// Usage analytics: TM similarity + UI list statistics
// ---------------------------------------------------------------------------

function normalizeSimilarity(text: string): string {
  return text
    .toLocaleLowerCase("tr")
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
}

export function similarity(a: string, b: string): number {
  const na = normalizeSimilarity(a);
  const nb = normalizeSimilarity(b);
  if (!na || !nb) return 0;
  if (na === nb) return 1;
  const wa = new Set(na.split(/\s+/));
  const wb = new Set(nb.split(/\s+/));
  let wi = 0;
  for (const w of wa) if (wb.has(w)) wi += 1;
  const wordScore = (2 * wi) / (wa.size + wb.size);
  const grams = (s: string) => {
    const chars = Array.from(s);
    if (chars.length < 2) return new Set([s]);
    const set = new Set<string>();
    for (let i = 0; i + 1 < chars.length; i++) set.add(chars[i] + chars[i + 1]);
    return set;
  };
  const ga = grams(na);
  const gb = grams(nb);
  let gi = 0;
  for (const g of ga) if (gb.has(g)) gi += 1;
  const gramScore = (2 * gi) / (ga.size + gb.size);
  return Math.max(0, Math.min(1, wordScore * 0.5 + gramScore * 0.5));
}

export interface TmSuggestion {
  score: number;
  source: string;
  target: string;
  context: string;
  origin: string;
}

export function tmSearchLocal(entries: TmEntry[], query: string, lang: string, minScore = 0.5, limit = 3): TmSuggestion[] {
  return entries
    .filter((e) => e.language === lang)
    .map((e) => {
      const s1 = similarity(query, e.source);
      const s2 = similarity(query, e.target);
      return { score: Math.max(s1, s2), e };
    })
    .filter((x) => x.score >= minScore)
    .sort((a, b) => b.score - a.score)
    .slice(0, limit)
    .map((x) => ({
      score: Math.round(x.score * 1000) / 1000,
      source: x.e.source,
      target: x.e.target,
      context: x.e.context,
      origin: x.e.origin,
    }));
}

export interface UnitContext {
  placeholders: { ok: boolean; tokens: string[] };
  dialog: { entry: string; exit: string; suffix: string | null } | null;
  previous: Unit | null;
  next: Unit | null;
  siblings: string[];
  glossary: ReturnType<typeof termsMatching>;
  sourceFile: string | null;
}

export function buildContext(unit: Unit, scan: LangScan, glossary: Glossary): UnitContext {
  const source = unit.source ?? "";
  const target = unit.target ?? "";
  const check = target && source ? (placeholders(source).ok && placeholders(target).ok ? placeholders(target) : { ok: false, tokens: [] }) : { ok: true, tokens: [] };
  let dialog: UnitContext["dialog"] = null;
  if (unit.file === "dialogs.csv" && unit.key.startsWith("dlga_")) {
    let rest = unit.key.slice("dlga_".length);
    let suffix: string | null = null;
    const m = /^(.*)\.(\d+)$/.exec(rest);
    if (m) {
      rest = m[1];
      suffix = m[2];
    }
    const colon = rest.indexOf(":");
    if (colon > 0) dialog = { entry: rest.slice(0, colon), exit: rest.slice(colon + 1), suffix };
  }
  const fileScan = scan.files[unit.file];
  let previous: Unit | null = null;
  let next: Unit | null = null;
  if (fileScan) {
    const idx = fileScan.units.findIndex((u) => u.key === unit.key);
    if (idx > 0) previous = fileScan.units[idx - 1];
    if (idx >= 0 && idx + 1 < fileScan.units.length) next = fileScan.units[idx + 1];
  }
  const siblings: string[] = [];
  if (fileScan) {
    if (unit.key.endsWith("_pl")) siblings.push(unit.key.slice(0, -3));
    else if (fileScan.units.some((u) => u.key === `${unit.key}_pl`)) siblings.push(`${unit.key}_pl`);
    if (unit.key.endsWith("_desc")) siblings.push(unit.key.slice(0, -5));
    if (unit.key.endsWith("_text")) siblings.push(unit.key.slice(0, -5));
    for (const suffix of ["_desc", "_text"]) {
      const sib = `${unit.key}${suffix}`;
      if (fileScan.units.some((u) => u.key === sib)) siblings.push(sib);
    }
  }
  return {
    placeholders: check,
    dialog,
    previous,
    next,
    siblings: Array.from(new Set(siblings)),
    glossary: termsMatching(source, glossary, unit.lang),
    sourceFile: unit.sourceFile,
  };
}

// ---------------------------------------------------------------------------
// Import / export
// ---------------------------------------------------------------------------

export interface ReadImportResult {
  format: string;
  entries: ImportEntry[];
  warnings: string[];
  corrupt: number;
}

export function detectImportFormat(sourcePath: string, firstLine: string): "warband-csv" | "bilingual-csv" | "json" | null {
  if (/\.json$/i.test(sourcePath)) return "json";
  const clean = firstLine.replace(/^\uFEFF/, "").toLowerCase();
  if (clean.startsWith("key,") || clean.startsWith("key\t") || clean.startsWith("key;")) return "bilingual-csv";
  if (clean.includes("|")) return "warband-csv";
  if (/\.(csv|tsv)$/i.test(sourcePath)) return "warband-csv";
  return null;
}

export async function readImportSource(
  sourcePath: string, lang: string, format: string, defaultFile: string | null,
  delimiter: "," | "\t" = ",",
): Promise<ReadImportResult> {
  const warnings: string[] = [];
  let corrupt = 0;
  const entries: ImportEntry[] = [];
  let detected = format;
  let isDir = false;
  // Folder detection: listFiles succeeds and returns entries.
  let dirEntries: Array<{ path: string; rel: string; name: string; kind: string }> = [];
  try {
    const res = await api.listFiles(sourcePath);
    if (res && Array.isArray(res.entries) && res.entries.some((e) => e.kind === "file" && /\.csv$/i.test(e.name))) {
      isDir = true;
      dirEntries = res.entries;
    }
  } catch {
    isDir = false;
  }
  if (isDir) {
    detected = "warband-csv";
    const norm = dirEntries.map((e) => ({ ...e, rel: (e.rel || "").replace(/\\/g, "/") }));
    const escapedLang = lang.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const langPattern = new RegExp(`(^|/)${escapedLang}/[^/]+\\.csv$`, "i");
    const inLang = norm.filter((e) => e.kind === "file" && langPattern.test(e.rel));
    const chosen = inLang.length > 0 ? inLang : norm.filter((e) => e.kind === "file" && !e.rel.includes("/") && /\.csv$/i.test(e.name));
    for (const entry of chosen) {
      const file = entry.name;
      const text = await readOptionalText(entry.path);
      if (text === null) continue;
      const doc = parseCsv(text);
      if (!doc.utf8Valid) throw new Error(`İçe aktarma kaynağı UTF-8 değil: ${entry.rel}`);
      for (const line of doc.lines) {
        if (line.kind !== "active") continue;
        const key = line.key ?? "";
        const target = line.value ?? "";
        if (!key || /[\r\n\0]/.test(key) || /[\r\n\0]/.test(target)) {
          corrupt += 1;
          continue;
        }
        entries.push({ file, key, target });
      }
    }
    return { format: detected, entries, warnings, corrupt };
  }
  const text = await readOptionalText(sourcePath);
  if (text === null) throw new Error("İçe aktarma kaynağı okunamadı.");
  if (detected === "auto") {
    const firstLine = text.split(/\r?\n/)[0] ?? "";
    detected = detectImportFormat(sourcePath, firstLine) ?? "";
    if (!detected) throw new Error("Biçim sezilemedi; biçimi açıkça seçin.");
  }
  if (detected === "warband-csv") {
    const doc = parseCsv(text);
    if (!doc.utf8Valid) throw new Error("İçe aktarma kaynağı UTF-8 değil.");
    const name = sourcePath.replace(/\\/g, "/").split("/").pop() ?? "import.csv";
    const file = defaultFile ? (defaultFile.endsWith(".csv") ? defaultFile : `${defaultFile}.csv`) : name;
    for (const line of doc.lines) {
      if (line.kind !== "active") continue;
      const key = line.key ?? "";
      const target = line.value ?? "";
      if (!key || /[\r\n\0]/.test(key) || /[\r\n\0]/.test(target)) {
        corrupt += 1;
        continue;
      }
      entries.push({ file, key, target });
    }
  } else if (detected === "bilingual-csv") {
    const parsed = parseBilingual(text, delimiter);
    warnings.push(...parsed.warnings);
    const fallback = defaultFile ? (defaultFile.endsWith(".csv") ? defaultFile : `${defaultFile}.csv`) : null;
    for (const row of parsed.rows) {
      const file = row.file ?? fallback;
      if (!file) throw new Error("İki dilli CSV'de bağlam sütununda dosya yok; hedef dosyayı seçin.");
      if (!row.key || /[\r\n]/.test(row.key)) {
        corrupt += 1;
        continue;
      }
      entries.push({ file, key: row.key, target: row.target, source: row.source, status: row.status, note: row.note });
    }
  } else if (detected === "json") {
    const parsed = parseUwTrJson(text);
    const fallback = defaultFile ? (defaultFile.endsWith(".csv") ? defaultFile : `${defaultFile}.csv`) : null;
    for (const u of parsed.units) {
      const file = u.file || fallback;
      if (!file) throw new Error("JSON biriminde dosya adı yok; hedef dosyayı seçin.");
      if (!u.key || /[\r\n]/.test(u.key) || /[\r\n]/.test(u.target)) {
        corrupt += 1;
        continue;
      }
      entries.push({ file, key: u.key, target: u.target, source: u.source, status: u.state, note: u.note });
    }
  } else {
    throw new Error(`Bilinmeyen içe aktarma biçimi: ${detected}`);
  }
  return { format: detected, entries, warnings, corrupt };
}

export async function planImport(
  root: string, lang: string, entries: ImportEntry[], mode: "merge" | "update" | "overwrite",
  clearEmpty: boolean, sourceLang: string, format: string, warningsIn: string[], corrupt: number,
): Promise<ImportPlan> {
  const byFile = new Map<string, ImportEntry[]>();
  for (const e of entries) {
    validateComponent(e.file, "file name");
    const list = byFile.get(e.file) ?? [];
    list.push(e);
    byFile.set(e.file, list);
  }
  const counts: ImportCounts = {
    new: 0, updated: 0, same: 0, skipped: 0, conflicts: 0, corrupt,
    commentsPreserved: 0, disabledPreserved: 0, files: 0,
  };
  const warnings = [...warningsIn];
  const preview: ImportPreviewItem[] = [];
  const staged: ImportPlan["staged"] = [];

  for (const [file, list] of Array.from(byFile.entries()).sort((a, b) => a[0].localeCompare(b[0]))) {
    const relPath = `languages/${lang}/${file}`;
    const currentRaw = await readOptionalText(joinPath(root, relPath));
    let doc: CsvDoc;
    if (currentRaw !== null) {
      doc = parseCsv(currentRaw);
      if (!doc.utf8Valid) {
        warnings.push(`${file}: geçerli UTF-8 değil; atlandı (salt okunur)`);
        continue;
      }
    } else {
      doc = { bom: await templateBom(root, lang, sourceLang, file), utf8Valid: true, lines: [], originalText: "" };
    }
    let changed = false;
    for (const e of list) {
      const active = hasActive(doc, e.key);
      const disabledOnly = hasDisabled(doc, e.key) && !active;
      if (disabledOnly) {
        counts.skipped += 1;
        preview.push({ file, key: e.key, action: "skipped-disabled", old: null, new: e.target });
        continue;
      }
      const cur = active ? (activeValue(doc, e.key) ?? "") : null;
      let action = "same";
      let write: string | null = null;
      if (active) {
        if (cur === e.target) {
          action = "same";
          counts.same += 1;
        } else if (cur === "") {
          if (e.target === "" && !(mode === "overwrite" && clearEmpty)) {
            action = "same";
            counts.same += 1;
          } else {
            action = "updated";
            counts.updated += 1;
            write = e.target;
          }
        } else if (e.target === "") {
          if (mode === "overwrite" && clearEmpty) {
            action = "updated";
            counts.updated += 1;
            write = "";
          } else {
            action = "skipped-empty";
            counts.skipped += 1;
            counts.conflicts += 1;
          }
        } else {
          counts.conflicts += 1;
          if (mode === "merge") {
            action = "skipped-conflict";
            counts.skipped += 1;
          } else {
            action = "updated";
            counts.updated += 1;
            write = e.target;
          }
        }
      } else if (e.target === "") {
        action = "skipped-empty";
        counts.skipped += 1;
      } else {
        action = "new";
        counts.new += 1;
        write = e.target;
      }
      if (write !== null) {
        doc = setValue(doc, e.key, write).doc;
        changed = true;
      }
      if (action !== "same") {
        preview.push({ file, key: e.key, action, old: cur, new: e.target === "" ? null : e.target });
      }
    }
    counts.commentsPreserved += commentCount(doc);
    counts.disabledPreserved += disabledCount(doc);
    counts.files += 1;
    staged.push({ file, newText: docToText(doc), changed });
  }
  return { mode, format, language: lang, counts, warnings, preview, staged };
}

export async function applyImportPlain(
  root: string, lang: string, plan: ImportPlan, entries: ImportEntry[],
): Promise<{ backup: string | null; written: number }> {
  let written = 0;
  const reviewed = new Set<string>();
  for (const e of entries) {
    if (e.status === "reviewed") reviewed.add(`${e.file}:${e.key}`);
  }
  const changedFiles: string[] = [];
  for (const st of plan.staged) {
    if (!st.changed) continue;
    const relPath = `languages/${lang}/${st.file}`;
    const path = joinPath(root, relPath);
    if ((await readOptionalText(path)) !== null) await backupFile(root, relPath);
    await writeText(path, st.newText);
    changedFiles.push(st.file);
    written += 1;
  }
  if (plan.counts.new + plan.counts.updated > 0) {
    const state = await loadState(root);
    const ls = emptyLangState(state, lang);
    const now = nowIso();
    for (const item of plan.preview) {
      if (item.action !== "new" && item.action !== "updated") continue;
      const meta = (ls.units[`${item.file}:${item.key}`] ??= {});
      meta.state = reviewed.has(`${item.file}:${item.key}`) ? "reviewed" : "translated";
      meta.updatedAt = now;
      meta.by = "yerel";
    }
    await saveState(root, state);
  }
  await appendHistory(root, "import", `${lang}`, "", `${plan.mode}: ${plan.counts.new} new, ${plan.counts.updated} updated`);
  return {
    backup: changedFiles.length > 0 ? BACKUP_DIR : null,
    written,
  };
}

export function pathInside(child: string, parent: string): boolean {
  const norm = (p: string) => {
    const s = p.replace(/\\/g, "/");
    const absolute = /^[A-Za-z]:\//.test(s) || s.startsWith("/") ? s : `${location.pathname}${s}`;
    const parts: string[] = [];
    for (const part of absolute.split("/")) {
      if (!part || part === ".") continue;
      if (part === "..") parts.pop();
      else parts.push(part);
    }
    return parts.join("/").toLowerCase();
  };
  const c = norm(child);
  const p = norm(parent);
  return c === p || c.startsWith(`${p}/`);
}

export interface ExportResult {
  files: string[];
  units: number;
}

export async function exportData(
  root: string, target: string, lang: string, format: "warband-csv" | "bilingual-csv" | "json",
  units: Unit[], state: TrState,
): Promise<ExportResult> {
  const languagesDir = joinPath(root, "languages");
  if (pathInside(target, languagesDir)) {
    throw new Error("Projenin languages/ klasörüne dışa aktarım reddedildi.");
  }
  const files: string[] = [];
  if (format === "warband-csv") {
    const byFile = new Map<string, Unit[]>();
    for (const u of units) {
      const list = byFile.get(u.file) ?? [];
      list.push(u);
      byFile.set(u.file, list);
    }
    for (const [file, list] of Array.from(byFile.entries()).sort((a, b) => a[0].localeCompare(b[0]))) {
      let out = "\uFEFF";
      for (const u of list) {
        if (u.state === "disabled") out += `;${u.key}|${u.target ?? ""}\r\n`;
        else if (u.target !== null) out += `${u.key}|${u.target}\r\n`;
      }
      const rel = `languages/${lang}/${file}`;
      await writeText(joinPath(target, rel), out);
      files.push(rel);
    }
  } else if (format === "bilingual-csv") {
    const rel = `${lang}-bilingual.csv`;
    await writeText(joinPath(target, rel), unitsToBilingual(units, state, lang));
    files.push(rel);
  } else {
    const rel = `${lang}-uw-tr.json`;
    await writeText(joinPath(target, rel), JSON.stringify(unitsToJson(units, state, lang), null, 2) + "\n");
    files.push(rel);
  }
  return { files, units: units.length };
}

export function defaultExportDir(root: string): string {
  return joinPath(root, META_DIR, "disa_aktarim", backupStamp());
}

export async function filesForLanguage(root: string, lang: string): Promise<Record<string, string>> {
  const files = await listProjectFiles(root);
  const out: Record<string, string> = {};
  for (const f of files.languages[lang] ?? []) out[f.file] = f.path;
  return out;
}

export { malformedCount };
