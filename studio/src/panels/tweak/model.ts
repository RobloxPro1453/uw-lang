// Pure model for the Oyun Ayarları (Game Settings) Studio panel (S29b).
//
// No React and no Tauri imports: every rule here (validation, filtering,
// profile import/export, line diff, grouped list building and Turkish error
// descriptions) is unit-tested under Node with esbuild.

export interface SettingRange {
  min: number;
  max: number;
  step: number;
}

export interface TweakMbSource {
  module_file: string;
  line_id: string;
  available?: boolean;
  is_special?: boolean;
}

/** One record of the embedded `tweak-catalog/ayarlar-1171.json` (Rust serde names). */
export interface Setting {
  id: string;
  title_tr: string;
  desc_tr: string;
  category: string;
  section: string;
  kit_target: string | null;
  kit_sites: string[];
  default: number | null;
  catalog_default: string;
  catalog_note: string | null;
  kind: string;
  range: SettingRange | null;
  safety: string;
  safety_reason?: string | null;
  uw_form: string;
  uw_template: string | null;
  effect_tr: string;
  test_tr: string;
  conflicts: string[];
  verified: string;
  tweakmb?: TweakMbSource | null;
}

export interface Catalog {
  schema: number;
  target: { game: string; kit: string; source: string };
  catalog_origin: {
    name: string;
    license: string;
    copyright: string;
    url: string;
    note?: string | null;
  };
  settings: Setting[];
}

export interface TemplateMeta {
  name: string;
  file: string;
  uwForm: string;
  status: "enabled" | "disabled_pending_e6" | string;
  disabledReason: string | null;
  kitTarget: string;
  kitSpan: string;
  placeholders: string[];
  nativeLock: { table: string; id: string; fingerprint: string };
  kitStaleReasons: string[];
  lockStaleReasons: string[];
  body: string;
}

export interface TweakCounts {
  g: number;
  r: number;
  d: number;
  unverified: number;
  kitLine: number;
  catalogMismatch: number;
  verified: number;
  total: number;
  enabledTemplates: number;
  writableNow: number;
}

export interface BackupEntry {
  file: string;
  original: string;
  created_at: string;
  bytes: number;
  sha256: string;
  /** Present for `ayarlar/denge.uw` backups: number of changed settings stored. */
  settingCount?: number | null;
  /** Present for `ayarlar/denge.uw` backups: the stored changed settings. */
  assignments?: Record<string, number> | null;
}

/** Number of settings whose value differs between a backup and the current disk state. */
export function backupChangeSummary(
  entry: BackupEntry,
  currentChanged: Record<string, number>,
): { stored: number | null; diff: number | null } {
  if (entry.settingCount === null || entry.assignments === null || entry.assignments === undefined) {
    return { stored: entry.settingCount ?? null, diff: null };
  }
  const stored = entry.assignments ?? {};
  const keys = new Set([...Object.keys(stored), ...Object.keys(currentChanged)]);
  let diff = 0;
  for (const key of keys) {
    if (stored[key] !== currentChanged[key]) diff++;
  }
  return { stored: entry.settingCount ?? Object.keys(stored).length, diff };
}

export interface MainImportState {
  file: string;
  exists: boolean;
  imported: boolean;
  line: number | null;
  error?: string;
}

export interface TargetState {
  rel: string;
  exists: boolean;
  bytes: number;
  sha256: string | null;
  source: string;
  changed: Record<string, number>;
  readbackError: string | null;
}

export interface TweakLoadOk {
  ok: true;
  root: string;
  catalog: Catalog;
  counts: TweakCounts;
  templates: TemplateMeta[];
  kitDir: string | null;
  kitStatus: "ok" | "missing" | "stale" | string;
  nativeLock: { state: "ok" | "missing" | "invalid" | string; message?: string };
  target: TargetState;
  mainImport: MainImportState;
  externalConflicts: Array<{ file: string; line: number; target: string }>;
  backups: BackupEntry[];
  warnings: string[];
}

export interface TweakErrorPayload {
  kind: string;
  message: string;
  id?: string;
  safety?: string;
  value?: number;
  min?: number;
  max?: number;
  step?: number;
  template?: string;
  reason?: string;
  target?: string;
  settings?: string[];
  reasons?: string[];
  file?: string;
  line?: number;
  path?: string;
}

export interface ErrorReply {
  ok: false;
  error: TweakErrorPayload;
}

export interface TemplateUse {
  name: string;
  kitTarget: string;
  kitSpan: string;
  changedSettings: string[];
  values: Record<string, number>;
}

export interface PreviewOk {
  ok: true;
  source: string;
  changed: Record<string, number>;
  skeleton: boolean;
  templates: TemplateUse[];
}

export type PreviewResult = PreviewOk | ErrorReply;

export interface ApplyOk extends PreviewOk {
  sha256: string;
  bytesWritten: number;
  created: boolean;
  backup: BackupEntry | null;
  importAdded: boolean;
  importBackup: BackupEntry | null;
  mainImport: MainImportState;
  backups: BackupEntry[];
  path: string;
  mainMissing?: boolean;
}

export type ApplyResult = ApplyOk | ErrorReply;

export interface RestoreOk {
  ok: true;
  original: string;
  restoredFrom: string;
  sha256: string;
  bytes: number;
  preRestore: BackupEntry | null;
  backups: BackupEntry[];
  source?: string;
  changed?: Record<string, number>;
  mainImport?: MainImportState;
}

export type RestoreResult = RestoreOk | ErrorReply;

export type GridValues = Record<string, number>;

// ---------------------------------------------------------------------------
// Categories / sections (the 10 TweakMB-Reborn panes, Turkish labels)
// ---------------------------------------------------------------------------

export interface CategoryDef {
  id: string;
  label: string;
}

export const CATEGORIES: readonly CategoryDef[] = [
  { id: "battle", label: "Savaş" },
  { id: "economy", label: "Ekonomi" },
  { id: "parties_morale", label: "Parti & Moral" },
  { id: "towns_villages", label: "Köy & Kale" },
  { id: "prisoners", label: "Esaret" },
  { id: "skills_misc", label: "Beceri & Çeşitli" },
  { id: "reputation_honor", label: "İtibar & Onur" },
  { id: "quests", label: "Görevler" },
  { id: "faction_colors", label: "Fraksiyon Rengi" },
  { id: "unscoped", label: "Kapsam Dışı" },
];

export const SECTION_LABELS: Readonly<Record<string, string>> = {
  ucAILords: "AI lordlar",
  ucArena: "Arena",
  ucAssigningFiefs: "Tımar atama",
  ucBanditInfestations: "Haydut istilaları",
  ucBanditMaxParties: "Haydut partileri",
  ucBattleMapSize: "Savaş haritası boyutu",
  ucBattleMisc: "Savaş çeşitli",
  ucCattle: "Sığır",
  ucCompanionManagement: "Refakatçi yönetimi",
  ucEnemyLordEscapeCaptureRates: "Lord kaçış oranları",
  ucEnterpriseDetail: "İşletme ayrıntıları",
  ucEnterprisePrices: "İşletme fiyatları",
  ucEnterpriseStart: "İşletme kurulum",
  ucFactionColors: "Krallık rengi",
  ucFiefIncome: "Tımar geliri",
  ucFoodConsumption: "Yemek tüketimi",
  ucHonorOther: "Onur (diğer)",
  ucHowFiefsAreAwarded: "Tımar dağıtımı",
  ucImprovementEffects: "Geliştirme etkileri",
  ucImprovementsBuildingsWFS: "WFAS binaları (kitte yok)",
  ucMerchants: "Tüccarlar",
  ucMisc: "Çeşitli",
  ucPartySize: "Parti boyutu",
  ucPartySizeBandits: "Haydut parti boyutu",
  ucPrisoners: "Esirler",
  ucProsperityGeneral: "Refah (genel)",
  ucProsperityVillage: "Refah (köy)",
  ucQuestsLady: "Leydi görevleri",
  ucQuestsLord: "Lord görevleri",
  ucQuestsMayor: "Muhtar görevleri",
  ucQuestsVillage: "Köy görevleri",
  ucRecruitPrisoners: "Esir askere alma",
  ucReinforcements: "Takviyeler",
  ucReputationLady: "Leydi ilişkisi",
  ucReputationLord: "Lord ilişkisi",
  ucReputationTown: "Kasaba ilişkisi",
  ucReputationVillage: "Köy ilişkisi",
  ucResting: "Dinlenme",
  ucRightToRule: "Hakimiyet hakkı",
  ucSieges: "Kuşatmalar",
  ucTaxInefficiency: "Vergi verimsizliği",
  ucTournamentFrequency: "Turnuva sıklığı",
  ucTroopRecruitment: "Asker toplama",
  ucTroopWages: "Asker ücretleri",
  ucVillageImprovements: "Köy geliştirmeleri",
  filler: "Kapsam dışı metin kopyaları",
};

export function categoryLabel(id: string): string {
  return CATEGORIES.find((c) => c.id === id)?.label ?? id;
}

export function sectionLabel(id: string): string {
  return SECTION_LABELS[id] ?? id;
}

export function categoryOrder(id: string): number {
  const index = CATEGORIES.findIndex((c) => c.id === id);
  return index >= 0 ? index : CATEGORIES.length;
}

// ---------------------------------------------------------------------------
// Setting capabilities, units and validation
// ---------------------------------------------------------------------------

export function isEditable(setting: Setting): boolean {
  return setting.safety === "G" && setting.verified !== "unverified" && setting.default !== null;
}

export function isWritableNow(setting: Setting, templates: readonly TemplateMeta[]): boolean {
  if (!isEditable(setting) || !setting.uw_template) return false;
  const template = templates.find((t) => t.name === setting.uw_template);
  return template !== undefined && template.status === "enabled";
}

/** Non-null blocker for a template-backed setting (stale kit/lock, disabled, lock invalid). */
export function templateBlocker(
  setting: Setting,
  templates: readonly TemplateMeta[],
  load: Pick<TweakLoadOk, "nativeLock" | "kitStatus">,
): string | null {
  if (!isEditable(setting)) return null;
  if (!setting.uw_template) return "UW şablonu henüz yok";
  const template = templates.find((t) => t.name === setting.uw_template);
  if (!template) return "Şablon katalogda bulunamadı";
  if (template.status !== "enabled") {
    return template.disabledReason?.includes("E6")
      ? "E6 oyun deneyi bekleniyor (devre dışı şablon)"
      : "Şablon devre dışı";
  }
  if (template.kitStaleReasons.length > 0) return "Kit satırı değişti; şablon bayat";
  if (template.lockStaleReasons.length > 0) return "native.lock izi şablonla uyuşmuyor";
  if (load.nativeLock.state === "invalid") return "native.lock okunamadı; yazma reddedilir";
  return null;
}

export function unitSuffix(kind: string): string {
  switch (kind) {
    case "percent":
      return "%";
    case "mul":
      return "×";
    case "divider":
      return "÷";
    default:
      return "";
  }
}

export function kindLabel(kind: string): string {
  switch (kind) {
    case "int":
      return "Tam sayı";
    case "percent":
      return "Yüzde (%)";
    case "divider":
      return "Bölen (≥1)";
    case "mul":
      return "Çarpan";
    case "flag":
      return "Aç / kapa (0–1)";
    case "color":
      return "Renk (32 bit)";
    case "choice":
      return "Seçim";
    case "special":
      return "Özel";
    default:
      return kind;
  }
}

export function isFlagSetting(setting: Setting): boolean {
  return setting.kind === "flag" && setting.range !== null && setting.range.min === 0 && setting.range.max === 1;
}

/**
 * Generic unit sample shown in the inspector ("örnek hesap"). It illustrates the
 * kind/unit only and never claims to be the Native formula for the setting.
 */
export function sampleCalculation(setting: Setting, value: number | null): string {
  if (value === null) return "Varsayılan değer yok — salt okunur bilgi.";
  switch (setting.kind) {
    case "percent": {
      const ratio = value / 100;
      return `${value}% → oran ${value}/100 = ${Number.isInteger(ratio) ? ratio : ratio.toFixed(2)} (örnek: 100 birimde ${value})`;
    }
    case "divider":
      return value > 0
        ? `Bölen ${value}: 1000 ÷ ${value} ≈ ${(1000 / value).toFixed(2)} (genel örnek)`
        : "Bölen 0 olamaz; bu değer geçersizdir.";
    case "mul":
      return `Çarpan ${value}: 100 × ${value} = ${100 * value} (genel örnek)`;
    case "flag":
      return value === 1 ? "1 = açık; 0 = kapalı" : value === 0 ? "0 = kapalı; 1 = açık" : `0/1 beklenir; şimdiki ${value}`;
    case "color":
      return `32 bit paketli renk (0x${(value >>> 0).toString(16).toUpperCase()})`;
    case "special":
      return "Özel kayıt — katalogda genel tür tanımı yok; açıklamaya ve kit kanıtına bakın.";
    default:
      return `Tam sayı birim: ${value}`;
  }
}

/** Validates an integer against a setting's range/step; returns Turkish reason or null. */
export function validateValue(setting: Setting, value: number): string | null {
  if (!isEditable(setting)) {
    return setting.safety !== "G"
      ? `Salt okunur (${setting.safety}): bu ayar değiştirilemez.`
      : "Bu kayıt doğrulanmamış; salt okunur.";
  }
  if (!Number.isInteger(value) || !Number.isSafeInteger(value)) return "Tam sayı girin.";
  const range = setting.range;
  if (!range) return "Bu ayar için aralık tanımlı değil.";
  if (value < range.min || value > range.max) {
    return `Aralık dışı: ${range.min}…${range.max} olmalı.`;
  }
  const step = range.step > 0 ? range.step : 1;
  const mod = ((value - range.min) % step + step) % step;
  if (step > 1 && mod !== 0) {
    return `${range.min} tabanından itibaren ${step} adımlı olmalı.`;
  }
  return null;
}

export interface ParseOk {
  ok: true;
  value: number;
}

export interface ParseErr {
  ok: false;
  error: string;
}

/** Strict text-box parsing: no empty, no decimals, no clamping. */
export function parseInput(setting: Setting, raw: string): ParseOk | ParseErr {
  const text = raw.trim();
  if (text === "") return { ok: false, error: "Değer boş olamaz." };
  if (!/^[+-]?\d+$/.test(text)) return { ok: false, error: "Tam sayı girin (ondalık yok)." };
  const value = Number(text);
  if (!Number.isSafeInteger(value)) return { ok: false, error: "Sayı çok büyük." };
  const invalid = validateValue(setting, value);
  if (invalid) return { ok: false, error: invalid };
  return { ok: true, value };
}

// ---------------------------------------------------------------------------
// Grid state
// ---------------------------------------------------------------------------

export function defaultValues(catalog: Catalog): GridValues {
  const out: GridValues = {};
  for (const setting of catalog.settings) {
    if (isEditable(setting) && setting.default !== null) out[setting.id] = setting.default;
  }
  return out;
}

export function valuesFromDisk(catalog: Catalog, diskChanged: Record<string, number>): GridValues {
  const out = defaultValues(catalog);
  for (const setting of catalog.settings) {
    if (!isEditable(setting) || setting.default === null) continue;
    const saved = diskChanged[setting.id];
    if (typeof saved === "number" && Number.isFinite(saved)) out[setting.id] = saved;
  }
  return out;
}

/** Only non-default editable settings, sorted by id (the generator contract). */
export function changedOnly(catalog: Catalog, values: GridValues): Record<string, number> {
  const ids: string[] = [];
  for (const setting of catalog.settings) {
    if (!isEditable(setting) || setting.default === null) continue;
    const value = values[setting.id];
    if (typeof value === "number" && value !== setting.default) ids.push(setting.id);
  }
  ids.sort();
  const out: Record<string, number> = {};
  for (const id of ids) out[id] = values[id] as number;
  return out;
}

export function changedCount(catalog: Catalog, values: GridValues): number {
  return Object.keys(changedOnly(catalog, values)).length;
}

export function isSettingChanged(setting: Setting, values: GridValues): boolean {
  if (!isEditable(setting) || setting.default === null) return false;
  const value = values[setting.id];
  return typeof value === "number" && value !== setting.default;
}

export function isDraftDirty(catalog: Catalog, values: GridValues, diskChanged: Record<string, number>): boolean {
  const draft = changedOnly(catalog, values);
  const disk = changedOnly(catalog, valuesFromDisk(catalog, diskChanged));
  const draftKeys = Object.keys(draft);
  const diskKeys = Object.keys(disk);
  if (draftKeys.length !== diskKeys.length) return true;
  for (const key of draftKeys) if (draft[key] !== disk[key]) return true;
  return false;
}

export function resetSetting(catalog: Catalog, values: GridValues, id: string): GridValues {
  const setting = catalog.settings.find((s) => s.id === id);
  if (!setting || !isEditable(setting) || setting.default === null) return values;
  if (values[id] === setting.default) return values;
  return { ...values, [id]: setting.default };
}

export function resetCategory(catalog: Catalog, values: GridValues, category: string): GridValues {
  let changed = false;
  const out: GridValues = { ...values };
  for (const setting of catalog.settings) {
    if (setting.category !== category || !isEditable(setting) || setting.default === null) continue;
    if (out[setting.id] !== setting.default) {
      out[setting.id] = setting.default;
      changed = true;
    }
  }
  return changed ? out : values;
}

export function resetAll(catalog: Catalog, _values: GridValues): GridValues {
  return defaultValues(catalog);
}

// ---------------------------------------------------------------------------
// Profiles (export / import JSON)
// ---------------------------------------------------------------------------

export const PROFILE_FORMAT = "uw-tweak-profile/1";

export interface TweakProfile {
  format: string;
  catalogSchema: number;
  exportedAt: string;
  values: Record<string, number>;
}

export function buildProfile(catalog: Catalog, values: GridValues, exportedAt = new Date().toISOString()): string {
  const profile: TweakProfile = {
    format: PROFILE_FORMAT,
    catalogSchema: catalog.schema,
    exportedAt,
    values: changedOnly(catalog, values),
  };
  return `${JSON.stringify(profile, null, 2)}\n`;
}

export type ParseProfileResult =
  | { ok: true; values: Record<string, number>; changed: number; skippedDefaults: number }
  | { ok: false; error: string };

export function parseProfile(text: string, catalog: Catalog): ParseProfileResult {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (e) {
    return { ok: false, error: `Profil JSON değil: ${e instanceof Error ? e.message : String(e)}` };
  }
  if (raw === null || typeof raw !== "object" || Array.isArray(raw)) {
    return { ok: false, error: "Profil bir JSON nesnesi olmalı." };
  }
  const obj = raw as Record<string, unknown>;
  if (obj.format !== PROFILE_FORMAT) {
    return { ok: false, error: `Desteklenmeyen profil biçimi (${PROFILE_FORMAT} beklenir).` };
  }
  if (obj.catalogSchema !== catalog.schema) {
    return { ok: false, error: `Katalog şeması uyuşmuyor (${catalog.schema} beklenir).` };
  }
  const rawValues = obj.values;
  if (rawValues === null || typeof rawValues !== "object" || Array.isArray(rawValues)) {
    return { ok: false, error: "Profilde `values` nesnesi yok." };
  }
  const entries = Object.entries(rawValues as Record<string, unknown>).sort(([a], [b]) => a.localeCompare(b));
  const out: Record<string, number> = {};
  let skippedDefaults = 0;
  for (const [id, rawValue] of entries) {
    const setting = catalog.settings.find((s) => s.id === id);
    if (!setting) return { ok: false, error: `Profildaki ayar katalogda yok: ${id}` };
    if (!isEditable(setting)) {
      return { ok: false, error: `Profil salt okunur ayar içeriyor: ${id} (${setting.safety})` };
    }
    if (typeof rawValue !== "number" || !Number.isInteger(rawValue)) {
      return { ok: false, error: `${id} için tam sayı bekleniyordu.` };
    }
    const invalid = validateValue(setting, rawValue);
    if (invalid) return { ok: false, error: `${id}: ${invalid}` };
    if (rawValue === setting.default) {
      skippedDefaults++;
      continue;
    }
    out[id] = rawValue;
  }
  return { ok: true, values: out, changed: Object.keys(out).length, skippedDefaults };
}

export function applyProfile(catalog: Catalog, profileValues: Record<string, number>): GridValues {
  return { ...defaultValues(catalog), ...profileValues };
}

// ---------------------------------------------------------------------------
// Search, filter, grouping
// ---------------------------------------------------------------------------

export function foldTurkish(input: string): string {
  let out = "";
  for (const ch of input) {
    switch (ch) {
      case "İ":
      case "I":
      case "ı":
        out += "i";
        break;
      case "Ğ":
      case "ğ":
        out += "g";
        break;
      case "Ü":
      case "ü":
        out += "u";
        break;
      case "Ş":
      case "ş":
        out += "s";
        break;
      case "Ö":
      case "ö":
        out += "o";
        break;
      case "Ç":
      case "ç":
        out += "c";
        break;
      case "Â":
      case "â":
        out += "a";
        break;
      case "Î":
      case "î":
        out += "i";
        break;
      case "Û":
      case "û":
        out += "u";
        break;
      default:
        out += ch.toLowerCase();
    }
  }
  return out;
}

type SearchToken = { kind: "plain" | "id" | "file"; term: string };

function parseQuery(query: string): SearchToken[] {
  const tokens: SearchToken[] = [];
  for (const part of query.trim().split(/\s+/)) {
    if (!part) continue;
    const lower = foldTurkish(part);
    if (lower.startsWith("id:")) {
      const term = foldTurkish(part.slice(3));
      if (term) tokens.push({ kind: "id", term });
    } else if (lower.startsWith("dosya:") || lower.startsWith("file:")) {
      const cut = lower.startsWith("dosya:") ? 6 : 5;
      const term = foldTurkish(part.slice(cut));
      if (term) tokens.push({ kind: "file", term });
    } else {
      tokens.push({ kind: "plain", term: lower });
    }
  }
  return tokens;
}

export function matchesQuery(setting: Setting, query: string, values?: GridValues): boolean {
  const tokens = parseQuery(query);
  if (tokens.length === 0) return true;
  const idText = foldTurkish(setting.id);
  const fileText = foldTurkish(`${setting.kit_sites.join(" ")} ${setting.kit_target ?? ""}`);
  const haystack = foldTurkish(
    [
      setting.id,
      setting.title_tr,
      setting.desc_tr,
      setting.effect_tr,
      setting.test_tr,
      setting.kit_target ?? "",
      setting.kit_sites.join(" "),
      setting.catalog_default,
      setting.default ?? "",
      values?.[setting.id] ?? "",
      categoryLabel(setting.category),
      sectionLabel(setting.section),
      setting.uw_form,
      kindLabel(setting.kind),
    ].join(" "),
  );
  return tokens.every((token) => {
    if (token.kind === "id") return idText.includes(token.term);
    if (token.kind === "file") return fileText.includes(token.term);
    return haystack.includes(token.term);
  });
}

export interface HighlightSeg {
  text: string;
  match: boolean;
}

/** Splits `text` into highlighted segments for plain search terms (1:1 fold keeps offsets). */
export function highlightSegments(text: string, query: string): HighlightSeg[] {
  const terms = parseQuery(query)
    .filter((t) => t.kind === "plain")
    .map((t) => t.term)
    .filter(Boolean);
  if (terms.length === 0) return [{ text, match: false }];
  const folded = foldTurkish(text);
  const ranges: Array<[number, number]> = [];
  for (const term of terms) {
    let from = 0;
    while (from <= folded.length - term.length) {
      const at = folded.indexOf(term, from);
      if (at < 0) break;
      ranges.push([at, at + term.length]);
      from = at + Math.max(1, term.length);
    }
  }
  if (ranges.length === 0) return [{ text, match: false }];
  ranges.sort((a, b) => a[0] - b[0]);
  const merged: Array<[number, number]> = [];
  for (const range of ranges) {
    const last = merged[merged.length - 1];
    if (last && range[0] <= last[1]) last[1] = Math.max(last[1], range[1]);
    else merged.push([range[0], range[1]]);
  }
  const out: HighlightSeg[] = [];
  let pos = 0;
  for (const [start, end] of merged) {
    if (start > pos) out.push({ text: text.slice(pos, start), match: false });
    out.push({ text: text.slice(start, end), match: true });
    pos = end;
  }
  if (pos < text.length) out.push({ text: text.slice(pos), match: false });
  return out;
}

export type FilterChip = "all" | "G" | "R" | "D" | "changed" | "mismatch" | "unverified";

export interface FilterOptions {
  query: string;
  category: string | null;
  chip: FilterChip;
}

export function filterSettings(catalog: Catalog, opts: FilterOptions, values: GridValues): Setting[] {
  const out: Setting[] = [];
  for (const setting of catalog.settings) {
    if (opts.category && setting.category !== opts.category) continue;
    switch (opts.chip) {
      case "G":
      case "R":
      case "D":
        if (setting.safety !== opts.chip) continue;
        break;
      case "changed":
        if (!isSettingChanged(setting, values)) continue;
        break;
      case "mismatch":
        if (setting.verified !== "catalog_mismatch") continue;
        break;
      case "unverified":
        if (setting.verified !== "unverified") continue;
        break;
      default:
        break;
    }
    if (!matchesQuery(setting, opts.query, values)) continue;
    out.push(setting);
  }
  return out;
}

export interface CategoryCount {
  id: string;
  label: string;
  count: number;
  changed: number;
  editable: number;
}

export function categoryCounts(catalog: Catalog, values: GridValues): CategoryCount[] {
  const counts = new Map<string, CategoryCount>();
  for (const def of CATEGORIES) {
    counts.set(def.id, { id: def.id, label: def.label, count: 0, changed: 0, editable: 0 });
  }
  for (const setting of catalog.settings) {
    let entry = counts.get(setting.category);
    if (!entry) {
      entry = { id: setting.category, label: categoryLabel(setting.category), count: 0, changed: 0, editable: 0 };
      counts.set(setting.category, entry);
    }
    entry.count++;
    if (isEditable(setting)) entry.editable++;
    if (isSettingChanged(setting, values)) entry.changed++;
  }
  const out: CategoryCount[] = [];
  for (const def of CATEGORIES) {
    const entry = counts.get(def.id);
    if (entry) out.push(entry);
  }
  for (const [id, entry] of counts) {
    if (!CATEGORIES.some((def) => def.id === id)) out.push(entry);
  }
  return out;
}

export type ListItem =
  | {
      kind: "header";
      key: string;
      label: string;
      category: string;
      section: string;
      count: number;
      changed: number;
    }
  | { kind: "row"; key: string; setting: Setting; index: number };

/**
 * Groups filtered settings by category (when all categories are shown) and
 * section, in catalog category order; first catalog occurrence orders sections.
 */
export function buildListItems(
  catalog: Catalog,
  filtered: Setting[],
  showCategory: boolean,
  values: GridValues,
): ListItem[] {
  const order = new Map<string, number>();
  catalog.settings.forEach((s, i) => order.set(s.id, i));
  const groups = new Map<string, { category: string; section: string; items: Setting[] }>();
  for (const setting of filtered) {
    const key = `${setting.category}\u0000${setting.section}`;
    let group = groups.get(key);
    if (!group) {
      group = { category: setting.category, section: setting.section, items: [] };
      groups.set(key, group);
    }
    group.items.push(setting);
  }
  const sorted = [...groups.values()].sort((a, b) => {
    const cat = categoryOrder(a.category) - categoryOrder(b.category);
    if (cat !== 0) return cat;
    const first = (order.get(a.items[0]?.id ?? "") ?? 0) - (order.get(b.items[0]?.id ?? "") ?? 0);
    if (first !== 0) return first;
    return a.section.localeCompare(b.section);
  });
  const out: ListItem[] = [];
  for (const group of sorted) {
    const label = showCategory
      ? `${categoryLabel(group.category)} › ${sectionLabel(group.section)}`
      : sectionLabel(group.section);
    out.push({
      kind: "header",
      key: `h:${group.category}:${group.section}`,
      label,
      category: group.category,
      section: group.section,
      count: group.items.length,
      changed: group.items.filter((s) => isSettingChanged(s, values)).length,
    });
    for (const setting of group.items) {
      out.push({
        kind: "row",
        key: `r:${setting.id}`,
        setting,
        index: out.length,
      });
    }
  }
  return out;
}

// ---------------------------------------------------------------------------
// Line diff for the preview pane
// ---------------------------------------------------------------------------

export type DiffOp = "same" | "add" | "del";

export interface DiffLine {
  type: DiffOp;
  text: string;
}

function splitLines(text: string): string[] {
  if (text === "") return [];
  const lines = text.replace(/\r\n/g, "\n").split("\n");
  if (lines.length > 0 && lines[lines.length - 1] === "") lines.pop();
  return lines;
}

/** Line-based LCS diff: old lines removed are `del`, new lines added are `add`. */
export function diffLines(oldText: string, newText: string): DiffLine[] {
  const a = splitLines(oldText);
  const b = splitLines(newText);
  const n = a.length;
  const m = b.length;
  // Trim common prefix/suffix to keep the DP small for large unchanged files.
  let prefix = 0;
  while (prefix < n && prefix < m && a[prefix] === b[prefix]) prefix++;
  let suffix = 0;
  while (
    suffix < n - prefix &&
    suffix < m - prefix &&
    a[n - 1 - suffix] === b[m - 1 - suffix]
  ) {
    suffix++;
  }
  const midA = a.slice(prefix, n - suffix);
  const midB = b.slice(prefix, m - suffix);
  const rows = midA.length;
  const cols = midB.length;
  const out: DiffLine[] = [];
  for (let i = 0; i < prefix; i++) out.push({ type: "same", text: a[i] as string });
  if (rows === 0) {
    for (const line of midB) out.push({ type: "add", text: line });
  } else if (cols === 0) {
    for (const line of midA) out.push({ type: "del", text: line });
  } else {
    const dp: Uint32Array[] = Array.from({ length: rows + 1 }, () => new Uint32Array(cols + 1));
    for (let i = rows - 1; i >= 0; i--) {
      const row = dp[i] as Uint32Array;
      const next = dp[i + 1] as Uint32Array;
      for (let j = cols - 1; j >= 0; j--) {
        row[j] =
          midA[i] === midB[j]
            ? (next[j + 1] as number) + 1
            : Math.max(next[j] as number, row[j + 1] as number);
      }
    }
    let i = 0;
    let j = 0;
    while (i < rows && j < cols) {
      if (midA[i] === midB[j]) {
        out.push({ type: "same", text: midA[i] as string });
        i++;
        j++;
      } else if ((dp[i + 1]?.[j] as number) >= (dp[i]?.[j + 1] as number)) {
        out.push({ type: "del", text: midA[i] as string });
        i++;
      } else {
        out.push({ type: "add", text: midB[j] as string });
        j++;
      }
    }
    while (i < rows) out.push({ type: "del", text: midA[i++] as string });
    while (j < cols) out.push({ type: "add", text: midB[j++] as string });
  }
  for (let i = n - suffix; i < n; i++) out.push({ type: "same", text: a[i] as string });
  return out;
}

export function diffStats(lines: readonly DiffLine[]): { added: number; removed: number } {
  let added = 0;
  let removed = 0;
  for (const line of lines) {
    if (line.type === "add") added++;
    else if (line.type === "del") removed++;
  }
  return { added, removed };
}

// ---------------------------------------------------------------------------
// Honest status strings and error descriptions
// ---------------------------------------------------------------------------

export function honestCountsText(counts: TweakCounts): string {
  return (
    `${counts.verified} doğrulanmış (${counts.writableNow} şimdi yazılabilir) · ` +
    `${counts.r} riskli · ${counts.d} değiştirilemez · ${counts.unverified} doğrulanmamış kayıt`
  );
}

export function nativeLockText(lock: TweakLoadOk["nativeLock"]): string {
  if (lock.state === "ok") return "native.lock: iz güncel";
  if (lock.state === "missing") return "native.lock: henüz yok (ilk derlemede oluşur)";
  if (lock.state === "invalid") return "native.lock: okunamadı (yazma reddedilir)";
  return `native.lock: ${lock.state}`;
}

export function kitText(kitStatus: string): string {
  if (kitStatus === "ok") return "kit 1.171: doğrulandı";
  if (kitStatus === "missing") return "kit 1.171: bulunamadı";
  if (kitStatus === "stale") return "kit 1.171: değişti — yeniden doğrula";
  return `kit: ${kitStatus}`;
}

export function describeError(error: TweakErrorPayload | string): string {
  if (typeof error === "string") return error;
  switch (error.kind) {
    case "missing_template":
      return "Bu ayar için henüz doğrulanmış UW şablonu yok; taslakta kalır, Uygula yazamaz.";
    case "template_disabled":
      return error.reason && /E6/i.test(error.reason)
        ? "Şablon E6 oyun deneyi gelene kadar devre dışı (düz-script reg0 kalıbı)."
        : `Şablon devre dışı: ${error.reason ?? error.template ?? ""}`;
    case "stale_template":
      return `Kit sürümü veya native.lock izi değişti; şablon tazelenmeli (${error.template ?? "?"}).`;
    case "external_override":
      return `Çakışma: ${error.file ?? "?"}:${error.line ?? "?"} zaten ${error.target ?? "?"} hedefini override ediyor. O dosyayı düzenle ya da ayarı pasif bırak.`;
    case "concurrent_modification":
      return "Dosya diskte okunduktan sonra değişti. Yeniden yükleyip tekrar dene; hiçbir şey yazılmadı.";
    case "out_of_range":
      return `Aralık dışı: ${error.min ?? "?"}…${error.max ?? "?"} aralığında olmalı (adım ${error.step ?? 1}).`;
    case "read_only":
      return `Salt okunur (${error.safety ?? "R/D"}): bu ayar değiştirilemez.`;
    case "conflict":
      return `Çakışan ayarlar: ${(error.settings ?? []).join(", ")} (${error.target ?? "?"}).`;
    case "unknown_setting":
      return `Bilinmeyen ayar: ${error.id ?? "?"}.`;
    case "native_lock_invalid":
      return "native.lock okunamadı; güvenlik için yazma reddedildi.";
    case "backup_corrupt":
      return "Yedek bozuk (özet uyuşmuyor); geri yükleme reddedildi.";
    case "backup_invalid":
      return "Yedek geçerli bir ayar dosyası değil; geri yükleme reddedildi.";
    case "invalid_backup_path":
      return "Yedek yolu proje dışına çıkıyor ya da güvenli değil; reddedildi.";
    case "template":
    case "target_mismatch":
    case "catalog":
    case "readback":
    case "backup":
    case "atomic_write_failed":
    case "io":
      return error.message;
    default:
      return error.message || "Bilinmeyen hata.";
  }
}

export function errorTextFromUnknown(err: unknown): string {
  if (err && typeof err === "object" && "kind" in err && "message" in err) {
    return describeError(err as TweakErrorPayload);
  }
  return err instanceof Error ? err.message : String(err);
}

export function formatKitSite(site: string): { file: string; line: number } | null {
  const at = site.lastIndexOf(":");
  if (at <= 0) return null;
  const line = Number(site.slice(at + 1));
  if (!Number.isInteger(line) || line <= 0) return null;
  return { file: site.slice(0, at), line };
}

export function backupLabel(entry: BackupEntry): string {
  const date = new Date(entry.created_at);
  const when = Number.isNaN(date.getTime()) ? entry.created_at : date.toLocaleString("tr-TR");
  return `${when} · ${entry.original} · ${entry.bytes} bayt · ${entry.sha256.slice(0, 8)}…`;
}

/** Short human label for a UW form token from the catalog. */
export function uwFormLabel(form: string): string {
  switch (form) {
    case "p1_hook_body":
      return "P1a — hook formül gövdesi";
    case "p1_script_body":
      return "P1b — düz script gövdesi";
    case "p2_menu_enter":
      return "P2 — menü girişi";
    case "p2_menu_option":
      return "P2 — menü seçeneği";
    case "p2_menu_entry":
      return "P2 — menü girişi (tek)";
    case "p3_dialog_line":
      return "P3 — diyalog satırı";
    case "p3_trigger":
      return "P3 — tetik";
    case "record_field":
      return "P4 — kayıt alanı";
    case "none":
      return "— (kitte karşılığı yok)";
    default:
      return form;
  }
}
