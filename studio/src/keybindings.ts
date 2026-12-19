// Central keyboard shortcut registry and command catalog for UW Studio.
//
// Every shell action and every panel registered in lib/panels.ts is a command
// with a stable id. Commands declare default key chords here; the user can
// add, replace or remove chords from the Settings dialog's "Kısayollar" tab
// and the result is persisted as a readable JSON document (`keybindings.json` in the
// Tauri app config directory, mirrored to localStorage for instant startup
// and as the browser-mode store).
//
// Chord handling is layout-independent: events are translated from `e.code`
// (KeyP, Digit1, F1, Backquote…) into canonical chords such as "Ctrl+Shift+P".
// Pure helpers are exported so the shell, the palette and future tests share
// one implementation.

import { useEffect, useMemo, useSyncExternalStore } from "react";
import { appConfigDir, join } from "@tauri-apps/api/path";
import { api, inTauri } from "./api";
import { PANEL_CATEGORIES, PANEL_REGISTRY, type PanelCategory, type PanelKind } from "./lib/panels";

export type CommandCategoryId =
  | "proje"
  | "dosya"
  | "duzenle"
  | "gorunum"
  | "panel"
  | "calistir"
  | "ayarlar"
  | "yardim";

export interface CommandCategoryMeta {
  id: CommandCategoryId;
  label: string;
  order: number;
}

// Chord constants are declared before COMMANDS because command defaults are
// normalized while this module initializes (avoid temporal-dead-zone access).
export const MODIFIER_ORDER = ["Ctrl", "Alt", "Shift"] as const;

const KEY_ALIASES: Readonly<Record<string, string>> = {
  "`": "`",
  "~": "`",
  "-": "-",
  "=": "=",
  "[": "[",
  "]": "]",
  "\\": "\\",
  ";": ";",
  "'": "'",
  ",": ",",
  ".": ".",
  "/": "/",
  space: "Space",
  spacebar: "Space",
  enter: "Enter",
  return: "Enter",
  tab: "Tab",
  backspace: "Backspace",
  delete: "Delete",
  del: "Delete",
  insert: "Insert",
  ins: "Insert",
  up: "Up",
  down: "Down",
  left: "Left",
  right: "Right",
  arrowup: "Up",
  arrowdown: "Down",
  arrowleft: "Left",
  arrowright: "Right",
  home: "Home",
  end: "End",
  pageup: "PageUp",
  pagedown: "PageDown",
};

export const COMMAND_CATEGORIES: readonly CommandCategoryMeta[] = [
  { id: "proje", label: "Proje", order: 0 },
  { id: "calistir", label: "Çalıştır", order: 1 },
  { id: "dosya", label: "Dosya", order: 2 },
  { id: "duzenle", label: "Düzenle", order: 3 },
  { id: "gorunum", label: "Görünüm", order: 4 },
  { id: "panel", label: "Paneller", order: 5 },
  { id: "ayarlar", label: "Ayarlar ve Tema", order: 6 },
  { id: "yardim", label: "Yardım", order: 7 },
];

export interface CommandDef {
  id: string;
  title: string;
  category: CommandCategoryId;
  /** Palette / keybinding editor group heading. */
  group: string;
  /** Group sort key (static categories first, panel categories after). */
  groupOrder: number;
  hint?: string;
  /** Extra search words (English/Turkish synonyms, command ids). */
  keywords: readonly string[];
  /** Default chords (normalized). Empty = unbound by default. */
  defaultKeys: readonly string[];
  /** Set for panel commands generated from PANEL_REGISTRY. */
  panelKind?: PanelKind;
}

interface RawCommandDef {
  id: string;
  title: string;
  category: CommandCategoryId;
  hint?: string;
  keywords?: readonly string[];
  defaultKeys?: readonly string[];
  panelKind?: PanelKind;
}

function categoryMeta(id: CommandCategoryId): CommandCategoryMeta {
  const found = COMMAND_CATEGORIES.find((c) => c.id === id);
  return found ?? { id, label: id, order: 99 };
}

function normalizeDefaultKeys(keys: readonly string[] | undefined): string[] {
  const out: string[] = [];
  for (const raw of keys ?? []) {
    const chord = normalizeChord(raw);
    if (chord && isValidChord(chord) && !out.includes(chord)) out.push(chord);
  }
  return out;
}

function finalize(def: RawCommandDef): CommandDef {
  const cat = categoryMeta(def.category);
  return {
    id: def.id,
    title: def.title,
    category: def.category,
    group: cat.label,
    groupOrder: cat.order,
    hint: def.hint,
    keywords: def.keywords ?? [],
    defaultKeys: normalizeDefaultKeys(def.defaultKeys),
    panelKind: def.panelKind,
  };
}

const STATIC_COMMANDS: readonly RawCommandDef[] = [
  // Proje
  {
    id: "project.openFolder",
    title: "Klasör Aç…",
    category: "proje",
    hint: "Proje klasörü seç",
    keywords: ["open folder", "klasör", "proje", "aç", "workspace"],
  },
  {
    id: "project.welcome",
    title: "Başlangıç / Yeni Proje",
    category: "proje",
    keywords: ["welcome", "başlangıç", "yeni", "proje", "home", "son projeler"],
  },
  // Çalıştır
  {
    id: "project.check",
    title: "Kontrol Et (uw check)",
    category: "calistir",
    keywords: ["check", "kontrol", "doğrula", "uw check", "tanılama", "diagnostics"],
  },
  {
    id: "project.build",
    title: "Derle (uw build)",
    category: "calistir",
    defaultKeys: ["Ctrl+Shift+B"],
    keywords: ["build", "derle", "uw build", "derleme"],
  },
  {
    id: "project.decompile",
    title: "Decompile Et (uw decompile)",
    category: "calistir",
    keywords: ["decompile", "geri derle", "uw decompile", "çöz"],
  },
  // Dosya
  {
    id: "view.quickOpen",
    title: "Dosya Ara (Hızlı Aç)…",
    category: "dosya",
    defaultKeys: ["Ctrl+P"],
    keywords: ["quick open", "dosya", "hızlı aç", "go to file", "open file", "ara", "ctrl+p"],
  },
  {
    id: "view.quickRecords",
    title: "Kayıt Ara (Hızlı Aç)…",
    category: "dosya",
    keywords: ["record", "kayıt", "tablo", "hızlı aç", "ara", "item", "troop", "eşya", "asker"],
  },
  // Düzenle — shared undo/redo stack (S28). Text inputs and Monaco keep
  // their native undo (see isNativeUndoTarget in history.ts).
  {
    id: "edit.undo",
    title: "Geri Al",
    category: "duzenle",
    hint: "Son adımı geri al",
    defaultKeys: ["Ctrl+Z"],
    keywords: ["undo", "geri al", "geri", "adım", "iptal", "geçmiş", "history", "ctrl+z"],
  },
  {
    id: "edit.redo",
    title: "Yinele",
    category: "duzenle",
    hint: "Geri alınan adımı yinele",
    defaultKeys: ["Ctrl+Shift+Z", "Ctrl+Y"],
    keywords: ["redo", "yinele", "ileri al", "yeniden yap", "geri alınan", "geçmiş", "history", "ctrl+y", "ctrl+shift+z"],
  },
  // Görünüm
  {
    id: "view.commandPalette",
    title: "Komut Paleti…",
    category: "gorunum",
    defaultKeys: ["Ctrl+Shift+P", "Ctrl+K", "F1"],
    keywords: ["command palette", "komut", "palet", "ara", "komut paleti"],
  },
  {
    id: "view.toggleSidebar",
    title: "Kenar Çubuğunu Aç / Kapat (Gezgin)",
    category: "gorunum",
    defaultKeys: ["Ctrl+B"],
    keywords: ["sidebar", "explorer", "gezgin", "kenar çubuğu", "dosya gezgini", "dosyalar"],
  },
  {
    id: "view.toggleBottomPanel",
    title: "Alt Paneli Aç / Kapat (Konsol)",
    category: "gorunum",
    defaultKeys: ["Ctrl+`"],
    keywords: ["panel", "bottom", "konsol", "console", "alt panel", "terminal", "sorunlar"],
  },
  // Ayarlar ve Tema
  {
    id: "view.openSettings",
    title: "Ayarlar ve Tema Seçimi…",
    category: "ayarlar",
    defaultKeys: ["Ctrl+,"],
    keywords: ["settings", "ayarlar", "tema", "tercihler", "seçenekler"],
  },
  {
    id: "view.editKeybindings",
    title: "Klavye Kısayolları (Düzenle)…",
    category: "ayarlar",
    keywords: ["keyboard shortcuts", "kısayol", "klavye", "tuş", "keybindings", "json", "düzenle"],
  },
  {
    id: "theme.dark",
    title: "Tema: Koyu",
    category: "ayarlar",
    keywords: ["theme", "tema", "dark", "koyu"],
  },
  {
    id: "theme.light",
    title: "Tema: Açık",
    category: "ayarlar",
    keywords: ["theme", "tema", "light", "açık"],
  },
  {
    id: "theme.warband",
    title: "Tema: UWLang",
    category: "ayarlar",
    keywords: ["theme", "tema", "warband", "uwlang", "parşömen"],
  },
  {
    id: "theme.system",
    title: "Tema: Sistem",
    category: "ayarlar",
    keywords: ["theme", "tema", "system", "sistem", "otomatik"],
  },
  // Yardım
  {
    id: "help.shortcuts",
    title: "Klavye Kısayolları ve Düzenleme…",
    category: "yardim",
    keywords: ["shortcuts", "kısayollar", "yardım", "klavye", "yardim"],
  },
];

function panelCategoryLabel(category: PanelCategory): string {
  return PANEL_CATEGORIES.find((c) => c.id === category)?.label ?? category;
}

/** Default shell chords for individual panels (panel commands are generated). */
const PANEL_DEFAULT_KEYS: Partial<Record<PanelKind, readonly string[]>> = {
  references: ["Ctrl+Shift+F"],
};

function buildPanelCommands(): CommandDef[] {
  const categoryOrder = new Map<string, number>();
  PANEL_CATEGORIES.forEach((cat, index) => categoryOrder.set(cat.id, index));
  return PANEL_REGISTRY.map((panel) => {
    const catLabel = panelCategoryLabel(panel.category);
    const catIndex = categoryOrder.get(panel.category) ?? 99;
    return {
      id: `panel.open.${panel.kind}`,
      title: panel.title,
      category: "panel" as const,
      group: `Paneller · ${catLabel}`,
      groupOrder: 20 + catIndex,
      hint: panel.hint,
      keywords: [
        panel.kind,
        panel.shortLabel,
        panel.label,
        panel.hint,
        "panel",
        "paneli aç",
        "aç",
        "open",
        "göster",
      ],
      defaultKeys: normalizeDefaultKeys(PANEL_DEFAULT_KEYS[panel.kind]),
      panelKind: panel.kind,
    };
  });
}

/** All commands in stable order: static shell commands, then one per panel. */
export const COMMANDS: readonly CommandDef[] = [...STATIC_COMMANDS.map(finalize), ...buildPanelCommands()];

export const COMMAND_BY_ID: Readonly<Record<string, CommandDef>> = Object.fromEntries(
  COMMANDS.map((command) => [command.id, command]),
);

export function defaultKeysFor(commandId: string): string[] {
  return [...(COMMAND_BY_ID[commandId]?.defaultKeys ?? [])];
}

// ---------------------------------------------------------------------------
// Chords
// ---------------------------------------------------------------------------

/** e.code values that name a printable/control key not covered by Key/Digit/F. */
const CODE_TO_KEY: Readonly<Record<string, string>> = {
  Backquote: "`",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Space: "Space",
  Enter: "Enter",
  Tab: "Tab",
  Backspace: "Backspace",
  Delete: "Delete",
  Insert: "Insert",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
};

function canonicalKey(token: string): string | null {
  const t = token.trim();
  if (t.length === 1) {
    if (/^[a-zA-Z]$/.test(t)) return t.toUpperCase();
    if (/^[0-9]$/.test(t)) return t;
  }
  if (/^f([1-9]|1[0-2])$/i.test(t)) return t.toUpperCase();
  const lower = t.toLowerCase();
  if (lower in KEY_ALIASES) return KEY_ALIASES[lower];
  if (t in KEY_ALIASES) return KEY_ALIASES[t];
  return null;
}

function isModifierName(lower: string): boolean {
  return (
    lower === "ctrl" ||
    lower === "control" ||
    lower === "cmd" ||
    lower === "command" ||
    lower === "meta" ||
    lower === "win" ||
    lower === "alt" ||
    lower === "option" ||
    lower === "opt" ||
    lower === "shift"
  );
}

function addModifier(mods: Set<string>, lower: string): boolean {
  if (lower === "ctrl" || lower === "control" || lower === "cmd" || lower === "command" || lower === "meta" || lower === "win") {
    mods.add("Ctrl");
    return true;
  }
  if (lower === "alt" || lower === "option" || lower === "opt") {
    mods.add("Alt");
    return true;
  }
  if (lower === "shift") {
    mods.add("Shift");
    return true;
  }
  return false;
}

/** Normalizes a chord string like "ctrl + shift + p" to "Ctrl+Shift+P". */
export function normalizeChord(raw: string): string | null {
  const text = raw.trim();
  if (!text) return null;
  const parts = text.split("+").map((part) => part.trim());
  if (parts.some((part) => part === "")) return null;
  const mods = new Set<string>();
  let key: string | null = null;
  for (let i = 0; i < parts.length; i++) {
    const part = parts[i];
    const lower = part.toLowerCase();
    const isLast = i === parts.length - 1;
    if (isModifierName(lower)) {
      if (isLast) return null;
      addModifier(mods, lower);
      continue;
    }
    if (!isLast) return null; // a non-modifier token cannot appear before the key
    key = canonicalKey(part);
    if (!key) return null;
  }
  if (!key) return null;
  const ordered = MODIFIER_ORDER.filter((m) => mods.has(m));
  return ordered.length > 0 ? `${ordered.join("+")}+${key}` : key;
}

/** A chord is valid when it has a modifier or is a lone function key. */
export function isValidChord(chord: string): boolean {
  const norm = normalizeChord(chord);
  if (!norm) return false;
  if (norm.includes("+")) return true;
  return /^F([1-9]|1[0-2])$/.test(norm);
}

/**
 * Splits a binding value on commas, except a comma that is itself the key
 * right after a modifier (`Ctrl+,`). Multi-chord values are written with the
 * canonical ", " separator ("Ctrl+Shift+P, Ctrl+K, F1").
 */
export function splitChordList(raw: string): string[] {
  const parts: string[] = [];
  let current = "";
  for (let i = 0; i < raw.length; i++) {
    const ch = raw[i];
    if (ch === "," && !current.trimEnd().endsWith("+")) {
      parts.push(current);
      current = "";
    } else {
      current += ch;
    }
  }
  parts.push(current);
  return parts.map((part) => part.trim()).filter((part) => part.length > 0);
}

/** Parses a comma-separated binding value; collects invalid tokens separately. */
export function normalizeChordList(raw: string): { chords: string[]; invalid: string[] } {
  const chords: string[] = [];
  const invalid: string[] = [];
  for (const token of splitChordList(raw)) {
    const chord = normalizeChord(token);
    if (!chord || !isValidChord(chord)) {
      invalid.push(token);
      continue;
    }
    if (!chords.includes(chord)) chords.push(chord);
  }
  return { chords, invalid };
}

/** Translates a keyboard event to a canonical chord using the physical key code. */
export function chordFromEvent(e: KeyboardEvent): string | null {
  try {
    if (e.getModifierState && e.getModifierState("AltGraph")) return null;
  } catch {
    /* ignore exotic synthetic events */
  }
  let key: string | null = null;
  const code = e.code || "";
  if (/^Key[A-Z]$/.test(code)) key = code.slice(3);
  else if (/^Digit[0-9]$/.test(code)) key = code.slice(5);
  else if (/^F([1-9]|1[0-2])$/.test(code)) key = code;
  else if (code in CODE_TO_KEY) key = CODE_TO_KEY[code];
  else if (e.key && /^F([1-9]|1[0-2])$/.test(e.key)) key = e.key;
  else if (e.key && e.key.length === 1 && /^[a-zA-Z0-9]$/.test(e.key)) key = e.key.toUpperCase();
  if (!key) return null;
  const mods: string[] = [];
  if (e.ctrlKey || e.metaKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  return mods.length > 0 ? `${mods.join("+")}+${key}` : key;
}

/** Formats a stored chord list for display in menus and help surfaces. */
export function formatChords(chords: readonly string[]): string {
  return chords.join(", ");
}

export function matchesChord(chords: readonly string[], chord: string): boolean {
  return chords.some((item) => normalizeChord(item) === chord);
}

// ---------------------------------------------------------------------------
// Bindings map, conflicts, JSON document
// ---------------------------------------------------------------------------

/** Resolved command id -> list of chords ([] = explicitly unbound). */
export type BindingMap = Record<string, string[]>;

export function defaultBindings(): BindingMap {
  const out: BindingMap = {};
  for (const command of COMMANDS) out[command.id] = defaultKeysFor(command.id);
  return out;
}

export function chordsOf(bindings: BindingMap, commandId: string): string[] {
  const own = bindings[commandId];
  if (own !== undefined) return own;
  return defaultKeysFor(commandId);
}

export function findChordOwner(bindings: BindingMap, chord: string, exceptCommandId?: string): string | null {
  const normalized = normalizeChord(chord);
  if (!normalized) return null;
  for (const command of COMMANDS) {
    if (command.id === exceptCommandId) continue;
    if (chordsOf(bindings, command.id).includes(normalized)) return command.id;
  }
  return null;
}

let chordCaptureActive = false;

/**
 * Mutes global chord dispatch while the Settings keybinding editor is
 * recording a chord, so the pressed combination is assigned instead of run.
 */
export function setChordCaptureActive(active: boolean): void {
  chordCaptureActive = active;
}

export function findCommandByChord(bindings: BindingMap, chord: string): string | null {
  if (chordCaptureActive) return null;
  const normalized = normalizeChord(chord);
  if (!normalized) return null;
  for (const command of COMMANDS) {
    if (chordsOf(bindings, command.id).includes(normalized)) return command.id;
  }
  return null;
}

export interface ChordConflict {
  chord: string;
  commandIds: string[];
}

/** Lists chords assigned to more than one command (e.g. hand-edited JSON). */
export function findConflicts(bindings: BindingMap): ChordConflict[] {
  const owners = new Map<string, string[]>();
  for (const command of COMMANDS) {
    for (const chord of chordsOf(bindings, command.id)) {
      const list = owners.get(chord);
      if (list) {
        if (!list.includes(command.id)) list.push(command.id);
      } else {
        owners.set(chord, [command.id]);
      }
    }
  }
  const conflicts: ChordConflict[] = [];
  for (const [chord, commandIds] of owners) {
    if (commandIds.length > 1) conflicts.push({ chord, commandIds });
  }
  return conflicts;
}

export interface KeybindingsDocument {
  version: 1;
  keybindings: Record<string, string>;
}

export const KEYBINDINGS_VERSION = 1;
export const KEYBINDINGS_FILE_NAME = "keybindings.json";
export const KEYBINDINGS_STORAGE_KEY = "uw-keybindings-json";

/** Builds the JSON document written to disk and localStorage. */
export function buildKeybindingsDocument(bindings: BindingMap): KeybindingsDocument {
  const map: Record<string, string> = {};
  for (const command of COMMANDS) {
    map[command.id] = formatChords(chordsOf(bindings, command.id));
  }
  return { version: KEYBINDINGS_VERSION, keybindings: map };
}

export function serializeKeybindings(bindings: BindingMap): string {
  return `${JSON.stringify(buildKeybindingsDocument(bindings), null, 2)}\n`;
}

export type ParseKeybindingsResult =
  | { ok: true; bindings: BindingMap; warnings: string[] }
  | { ok: false; error: string };

/** Parses a keybindings JSON document, falling back to defaults per command. */
export function parseKeybindingsText(text: string): ParseKeybindingsResult {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (e) {
    return { ok: false, error: `JSON çözümlenemedi: ${e instanceof Error ? e.message : String(e)}` };
  }
  if (raw === null || typeof raw !== "object" || Array.isArray(raw)) {
    return { ok: false, error: "Kök değer bir JSON nesnesi olmalı." };
  }
  const obj = raw as Record<string, unknown>;
  if (obj.version !== KEYBINDINGS_VERSION) {
    if (obj.version === undefined) return { ok: false, error: 'Sürüm alanı eksik ("version": 1 olmalı).' };
    return { ok: false, error: `Desteklenmeyen sürüm: ${String(obj.version)} (beklenen ${KEYBINDINGS_VERSION}).` };
  }
  const rawMap = obj.keybindings;
  if (rawMap === null || typeof rawMap !== "object" || Array.isArray(rawMap)) {
    return { ok: false, error: '"keybindings" alanı bir nesne olmalı.' };
  }
  const bindings = defaultBindings();
  const defaults = defaultBindings();
  const warnings: string[] = [];
  for (const [id, value] of Object.entries(rawMap as Record<string, unknown>)) {
    const def = COMMAND_BY_ID[id];
    if (!def) {
      warnings.push(`Bilinmeyen komut yok sayıldı: ${id}`);
      continue;
    }
    if (typeof value !== "string") {
      warnings.push(`${def.title}: değer metin değil, varsayılan kullanıldı.`);
      continue;
    }
    if (value.trim() === "") {
      bindings[id] = [];
      continue;
    }
    const parsed = normalizeChordList(value);
    for (const bad of parsed.invalid) {
      warnings.push(`${def.title}: geçersiz kısayol yok sayıldı: “${bad}”`);
    }
    if (parsed.chords.length === 0) {
      bindings[id] = defaults[id] ?? [];
      warnings.push(`${def.title}: geçerli kısayol yok, varsayılan kullanıldı.`);
    } else {
      bindings[id] = parsed.chords;
    }
  }
  const conflicts = findConflicts(bindings);
  for (const conflict of conflicts) {
    const names = conflict.commandIds.map((id) => COMMAND_BY_ID[id]?.title ?? id).join(" / ");
    warnings.push(`Kısayol çakışması: ${conflict.chord} → ${names}`);
  }
  return { ok: true, bindings, warnings };
}

export function isNotFoundError(message: string): boolean {
  return /(?:os error 2\b|no such file|cannot find|does not exist|\bnot found\b)/i.test(message);
}

// ---------------------------------------------------------------------------
// React hook: keybinding state, validation, JSON persistence
// ---------------------------------------------------------------------------

export type KeybindingsStatus =
  | { kind: "idle" }
  | { kind: "saving" }
  | { kind: "saved"; message: string }
  | { kind: "error"; message: string };

export interface KeybindingsMutationResult {
  ok: boolean;
  error?: string;
}

export type KeybindingsStorageKind = "resolving" | "tauri-json" | "browser-json";

export interface KeybindingsController {
  bindings: BindingMap;
  storagePath: string | null;
  storageKind: KeybindingsStorageKind;
  status: KeybindingsStatus;
  /** Validates and replaces a command's chord list (deduplicated, conflict-free). */
  setCommandChords(commandId: string, chords: readonly string[]): KeybindingsMutationResult;
  /** Appends one chord to a command after validation/conflict checks. */
  addChord(commandId: string, chord: string): KeybindingsMutationResult;
  removeChord(commandId: string, chord: string): void;
  resetCommand(commandId: string): void;
  resetAll(): void;
  clearStatus(): void;
}

function readInitialKeybindings(): { bindings: BindingMap; status: KeybindingsStatus } {
  try {
    if (typeof window === "undefined") return { bindings: defaultBindings(), status: { kind: "idle" } };
    const raw = window.localStorage.getItem(KEYBINDINGS_STORAGE_KEY);
    if (!raw) return { bindings: defaultBindings(), status: { kind: "idle" } };
    const parsed = parseKeybindingsText(raw);
    if (!parsed.ok) {
      return {
        bindings: defaultBindings(),
        status: {
          kind: "error",
          message: `Yerel kısayol kaydı okunamadı: ${parsed.error} Varsayılanlar kullanılıyor.`,
        },
      };
    }
    return {
      bindings: parsed.bindings,
      status: parsed.warnings.length > 0 ? { kind: "error", message: parsed.warnings.join(" ") } : { kind: "idle" },
    };
  } catch {
    return { bindings: defaultBindings(), status: { kind: "idle" } };
  }
}

// ---------------------------------------------------------------------------
// Shared external store: App, TitleBar, CommandPalette and SettingsDialog all
// observe the same bindings/document state through `useKeybindings()`.
// ---------------------------------------------------------------------------

interface KeybindingsSnapshot {
  bindings: BindingMap;
  status: KeybindingsStatus;
  storagePath: string | null;
  storageKind: KeybindingsStorageKind;
}

let rootBindings: BindingMap | null = null;
let rootStatus: KeybindingsStatus = { kind: "idle" };
let rootStoragePath: string | null = null;
let rootStorageKind: KeybindingsStorageKind = inTauri ? "resolving" : "browser-json";
let rootEdited = false;
let hydrationStarted = false;
let writeQueue: Promise<void> = Promise.resolve();
let cachedSnapshot: KeybindingsSnapshot | null = null;
const listeners = new Set<() => void>();

function ensureInitialized(): void {
  if (rootBindings !== null) return;
  const initial = readInitialKeybindings();
  rootBindings = initial.bindings;
  rootStatus = initial.status;
  rootStoragePath = null;
  rootStorageKind = inTauri ? "resolving" : "browser-json";
  rootEdited = false;
  cachedSnapshot = null;
}

function emit(): void {
  cachedSnapshot = null;
  for (const listener of [...listeners]) listener();
}

function getSnapshot(): KeybindingsSnapshot {
  ensureInitialized();
  if (!cachedSnapshot) {
    cachedSnapshot = {
      bindings: rootBindings as BindingMap,
      status: rootStatus,
      storagePath: rootStoragePath,
      storageKind: rootStorageKind,
    };
  }
  return cachedSnapshot;
}

function subscribe(listener: () => void): () => void {
  ensureInitialized();
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function persist(next: BindingMap): void {
  const text = serializeKeybindings(next);
  try {
    if (typeof window !== "undefined") window.localStorage.setItem(KEYBINDINGS_STORAGE_KEY, text);
  } catch {
    /* storage unavailable: keep the in-memory state for this session */
  }
  if (!inTauri) {
    rootStatus = { kind: "saved", message: "JSON tarayıcı yerel depolamasına kaydedildi." };
    emit();
    return;
  }
  const file = rootStoragePath;
  if (!file) {
    rootStatus = {
      kind: "saved",
      message: "JSON yerel depolamaya kaydedildi; dosya yolu hazır olduğunda diske yazılacak.",
    };
    emit();
    return;
  }
  rootStatus = { kind: "saving" };
  emit();
  const run = async () => {
    try {
      await api.writeTextFile(file, text);
      if (rootBindings === next) {
        rootStatus = { kind: "saved", message: `JSON kaydedildi: ${file}` };
        emit();
      }
    } catch (e) {
      if (rootBindings === next) {
        rootStatus = {
          kind: "error",
          message: `Kısayol dosyası yazılamadı: ${e instanceof Error ? e.message : String(e)}`,
        };
        emit();
      }
    }
  };
  writeQueue = writeQueue.then(run, run);
}

function commit(next: BindingMap): void {
  ensureInitialized();
  rootEdited = true;
  rootBindings = next;
  emit();
  persist(next);
}

// Tauri mode: hydrate from `<appConfigDir>/keybindings.json` once. A missing
// file keeps the current/default bindings; malformed JSON reports an error and
// keeps defaults until the user saves a valid document.
function ensureHydrated(): void {
  ensureInitialized();
  if (hydrationStarted || !inTauri) return;
  hydrationStarted = true;
  void (async () => {
    let file: string;
    try {
      const dir = await appConfigDir();
      file = await join(dir, KEYBINDINGS_FILE_NAME);
    } catch (e) {
      rootStorageKind = "browser-json";
      if (!rootEdited) {
        rootStatus = {
          kind: "error",
          message: `Kısayol dosyası yolu çözülemedi; yerel depolama kullanılıyor: ${String(e)}`,
        };
      }
      emit();
      return;
    }
    rootStoragePath = file;
    rootStorageKind = "tauri-json";
    emit();

    let text: string | null = null;
    try {
      text = await api.readTextFile(file);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      if (!isNotFoundError(msg) && !rootEdited) {
        rootStatus = {
          kind: "error",
          message: `Kısayol dosyası okunamadı; varsayılanlar kullanılıyor: ${msg}`,
        };
        emit();
      }
    }
    if (rootEdited) {
      // The user changed bindings while the path was resolving: keep their
      // edits and write them to disk instead of clobbering them.
      persist(rootBindings as BindingMap);
      return;
    }
    if (text !== null) {
      const parsed = parseKeybindingsText(text);
      if (parsed.ok) {
        rootBindings = parsed.bindings;
        try {
          window.localStorage.setItem(KEYBINDINGS_STORAGE_KEY, serializeKeybindings(parsed.bindings));
        } catch {
          /* best effort mirror */
        }
        rootStatus =
          parsed.warnings.length > 0
            ? { kind: "error", message: parsed.warnings.join(" ") }
            : { kind: "idle" };
        emit();
      } else {
        rootStatus = {
          kind: "error",
          message: `Kısayol dosyası okunamadı (${file}): ${parsed.error} Varsayılanlar kullanılıyor.`,
        };
        emit();
      }
    }
  })();
}

function setCommandChords(commandId: string, chords: readonly string[]): KeybindingsMutationResult {
  ensureInitialized();
  const def = COMMAND_BY_ID[commandId];
  if (!def) return { ok: false, error: `Bilinmeyen komut: ${commandId}` };
  const current = rootBindings as BindingMap;
  const normalized: string[] = [];
  for (const raw of chords) {
    const chord = normalizeChord(raw);
    if (!chord || !isValidChord(chord)) {
      return {
        ok: false,
        error: `Geçersiz kısayol: “${raw}”. En az bir değiştirici tuş (Ctrl, Alt veya Shift) gerekli.`,
      };
    }
    if (normalized.includes(chord)) continue;
    const owner = findChordOwner(current, chord, commandId);
    if (owner) {
      return {
        ok: false,
        error: `Bu kısayol zaten “${COMMAND_BY_ID[owner]?.title ?? owner}” komutunda kullanılıyor.`,
      };
    }
    normalized.push(chord);
  }
  const next: BindingMap = { ...current, [commandId]: normalized };
  commit(next);
  return { ok: true };
}

function addChord(commandId: string, chord: string): KeybindingsMutationResult {
  ensureInitialized();
  const def = COMMAND_BY_ID[commandId];
  if (!def) return { ok: false, error: `Bilinmeyen komut: ${commandId}` };
  const normalized = normalizeChord(chord);
  if (!normalized || !isValidChord(normalized)) {
    return {
      ok: false,
      error: `Geçersiz kısayol: “${chord}”. En az bir değiştirici tuş (Ctrl, Alt veya Shift) gerekli.`,
    };
  }
  const current = rootBindings as BindingMap;
  const owner = findChordOwner(current, normalized, commandId);
  if (owner) {
    return {
      ok: false,
      error: `Bu kısayol zaten “${COMMAND_BY_ID[owner]?.title ?? owner}” komutunda kullanılıyor.`,
    };
  }
  const existing = chordsOf(current, commandId);
  if (existing.includes(normalized)) return { ok: true };
  const next: BindingMap = { ...current, [commandId]: [...existing, normalized] };
  commit(next);
  return { ok: true };
}

function removeChord(commandId: string, chord: string): void {
  ensureInitialized();
  if (!COMMAND_BY_ID[commandId]) return;
  const current = rootBindings as BindingMap;
  const normalized = normalizeChord(chord);
  if (!normalized) return;
  const next: BindingMap = {
    ...current,
    [commandId]: chordsOf(current, commandId).filter((item) => item !== normalized),
  };
  commit(next);
}

function resetCommand(commandId: string): void {
  ensureInitialized();
  if (!COMMAND_BY_ID[commandId]) return;
  const next: BindingMap = { ...(rootBindings as BindingMap), [commandId]: defaultKeysFor(commandId) };
  commit(next);
}

function resetAll(): void {
  ensureInitialized();
  commit(defaultBindings());
}

function clearStatus(): void {
  ensureInitialized();
  rootStatus = { kind: "idle" };
  emit();
}

export function useKeybindings(): KeybindingsController {
  const snapshot = useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
  useEffect(() => {
    ensureHydrated();
  }, []);
  return useMemo(
    () => ({
      bindings: snapshot.bindings,
      storagePath: snapshot.storagePath,
      storageKind: snapshot.storageKind,
      status: snapshot.status,
      setCommandChords,
      addChord,
      removeChord,
      resetCommand,
      resetAll,
      clearStatus,
    }),
    [snapshot],
  );
}
