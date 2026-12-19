// Registry-driven shell surfaces for UW Studio:
//   • TitleBar menu definitions derived from PANEL_REGISTRY + command ids
//   • sidebar view metadata derived from the panel registry (explorer is the
//     one shell-owned view until it gets its own registry entry)
//   • bounded menu pagination (max 16 options, overflow under "Devamı")
//   • settings dialog event bridge and keybinding-editor helpers
//
// This module is intentionally free of hard-coded panel lists: adding a panel
// to lib/panels.ts automatically adds it to the matching TitleBar menu.

import { PANEL_REGISTRY, type PanelCategory, type PanelKind, type PanelMeta } from "./panels";
import { chordsOf, type BindingMap, type CommandDef } from "../keybindings";

export const MAX_MENU_OPTIONS = 16;
export const CONTINUATION_LABEL = "Devamı";

// ---------------------------------------------------------------------------
// Settings dialog open bridge (used by TitleBar, palette and command handlers
// without requiring a prop drill through App.tsx).
// ---------------------------------------------------------------------------

export type SettingsTab = "general" | "shortcuts";

export interface OpenSettingsDetail {
  tab: SettingsTab;
}

export const OPEN_SETTINGS_EVENT = "uw-open-settings";

/** Ask the always-mounted SettingsDialog to open on the given tab. */
export function requestOpenSettings(tab: SettingsTab = "general"): void {
  if (typeof window === "undefined") return;
  window.dispatchEvent(new CustomEvent<OpenSettingsDetail>(OPEN_SETTINGS_EVENT, { detail: { tab } }));
}

// ---------------------------------------------------------------------------
// Sidebar views
// ---------------------------------------------------------------------------

export type SidebarViewId = "files" | "search" | "team-notes";

export interface SidebarViewDef {
  id: SidebarViewId;
  label: string;
  title: string;
  /** Backing dock panel kind when the view maps to a registered panel. */
  panelKind?: PanelKind;
}

/**
 * Sidebar views shown by the primary sidebar. Panel-backed views read their
 * labels from PANEL_REGISTRY; the explorer is still a shell-owned view because
 * it is not a dock panel kind, so its metadata lives only here.
 */
export function sidebarViews(panels: readonly PanelMeta[] = PANEL_REGISTRY): SidebarViewDef[] {
  const references = panels.find((panel) => panel.kind === "references");
  const team = panels.find((panel) => panel.kind === "team");
  return [
    { id: "files", label: "Dosyalar", title: "Dosya Gezgini" },
    {
      id: "search",
      label: references?.shortLabel ?? "Ara",
      title: references?.title ?? "Referanslar",
      panelKind: references ? references.kind : undefined,
    },
    {
      id: "team-notes",
      label: team?.shortLabel ?? "Ekip",
      title: team?.title ?? "Ekip",
      panelKind: team ? team.kind : undefined,
    },
  ];
}

// ---------------------------------------------------------------------------
// TitleBar menus
// ---------------------------------------------------------------------------

export type TitleMenuId = "dosya" | "kod" | "mod" | "gorunum" | "calistir" | "ayarlar" | "yardim";

export type LocalActionId = "newFile" | "newFolder" | "exit" | "shortcutReference" | "about" | "photoToCode";

export const LOCAL_ACTION_LABELS: Readonly<Record<LocalActionId, string>> = {
  newFile: "Yeni Dosya…",
  newFolder: "Yeni Klasör…",
  exit: "Çıkış",
  shortcutReference: "Kısayol Başvurusu",
  about: "UW Studio Hakkında",
  photoToCode: "Kod Görünümüne Dön",
};

export const LOCAL_ACTION_SHORTCUTS: Partial<Record<LocalActionId, string>> = {
  exit: "Alt+F4",
};

export type MenuEntry =
  | { kind: "separator" }
  | { kind: "heading"; heading: string }
  | { kind: "command"; commandId: string; panelKind?: PanelKind; whenPhoto?: boolean }
  | { kind: "local"; action: LocalActionId; shortcut?: string; whenPhoto?: boolean }
  | { kind: "submenu"; id: string; label: string; entries: MenuEntry[] };

export interface TitleMenuDef {
  id: TitleMenuId;
  label: string;
  entries: MenuEntry[];
}

function panelCategoryEntries(panels: readonly PanelMeta[], category: PanelCategory): MenuEntry[] {
  return panels
    .filter((panel) => panel.category === category)
    .map((panel) => ({
      kind: "command" as const,
      commandId: `panel.open.${panel.kind}`,
      panelKind: panel.kind,
    }));
}

function command(commandId: string): MenuEntry {
  return { kind: "command", commandId };
}

function local(action: LocalActionId, extra: Partial<{ shortcut: string; whenPhoto: boolean }> = {}): MenuEntry {
  return { kind: "local", action, shortcut: extra.shortcut ?? LOCAL_ACTION_SHORTCUTS[action], whenPhoto: extra.whenPhoto };
}

function separator(): MenuEntry {
  return { kind: "separator" };
}

function heading(headingText: string): MenuEntry {
  return { kind: "heading", heading: headingText };
}

function isDecorative(entry: MenuEntry): boolean {
  return entry.kind === "separator" || entry.kind === "heading";
}

interface MenuUnit {
  decorations: MenuEntry[];
  entry: MenuEntry;
}

/**
 * Splits flat entries into leaf units carrying their preceding headings or
 * separators. Decorative entries at the very end are dropped.
 */
function toUnits(entries: readonly MenuEntry[]): MenuUnit[] {
  const units: MenuUnit[] = [];
  let pending: MenuEntry[] = [];
  for (const entry of entries) {
    if (isDecorative(entry)) {
      pending.push(entry);
      continue;
    }
    if (entry.kind === "submenu") {
      units.push({ decorations: pending, entry });
      pending = [];
      continue;
    }
    units.push({ decorations: pending, entry });
    pending = [];
  }
  return units;
}

function flattenUnits(units: readonly MenuUnit[]): MenuEntry[] {
  const out: MenuEntry[] = [];
  for (const unit of units) {
    for (const decoration of unit.decorations) {
      if (out.length === 0 && decoration.kind === "separator") continue;
      out.push(decoration);
    }
    out.push(unit.entry);
  }
  return out;
}

function withContinuation(units: readonly MenuUnit[], limit: number): MenuEntry[] {
  if (units.length <= limit) return flattenUnits(units);
  const head = units.slice(0, limit - 1);
  const rest = units.slice(limit - 1);
  const firstRest = rest[0];
  const cleanedRest: MenuUnit[] = firstRest
    ? [
        {
          decorations: firstRest.decorations.filter((entry) => entry.kind !== "separator"),
          entry: firstRest.entry,
        },
        ...rest.slice(1),
      ]
    : rest;
  return [
    ...flattenUnits(head),
    {
      kind: "submenu",
      id: `devami-${units.length}`,
      label: CONTINUATION_LABEL,
      entries: withContinuation(cleanedRest, limit),
    },
  ];
}

/**
 * Ensures no menu shows more than `limit` option rows. Overflow moves into a
 * "Devamı" submenu, recursively bounded by the same limit.
 */
export function paginateMenuEntries(entries: readonly MenuEntry[], limit: number = MAX_MENU_OPTIONS): MenuEntry[] {
  const safeLimit = Math.max(2, Math.floor(limit));
  const units = toUnits(entries);
  if (units.length <= safeLimit) return flattenUnits(units);
  return withContinuation(units, safeLimit);
}

/** Counts visible option rows (commands, local actions and submenus). */
export function countMenuOptionRows(entries: readonly MenuEntry[]): number {
  let count = 0;
  for (const entry of entries) {
    if (entry.kind === "separator" || entry.kind === "heading") continue;
    count += 1;
  }
  return count;
}

/** Collects leaf command/local entries from a menu tree (for coverage tests). */
export function collectMenuLeaves(entries: readonly MenuEntry[]): Array<Extract<MenuEntry, { kind: "command" | "local" }>> {
  const out: Array<Extract<MenuEntry, { kind: "command" | "local" }>> = [];
  for (const entry of entries) {
    if (entry.kind === "command" || entry.kind === "local") out.push(entry);
    else if (entry.kind === "submenu") out.push(...collectMenuLeaves(entry.entries));
  }
  return out;
}

/**
 * Builds the seven TitleBar menus. Panel options are derived exclusively from
 * the registry: every registry kind appears exactly once via panel.open.<kind>.
 */
export function buildTitleMenus(panels: readonly PanelMeta[] = PANEL_REGISTRY): TitleMenuDef[] {
  const menus: Array<{ id: TitleMenuId; label: string; entries: MenuEntry[] }> = [
    {
      id: "dosya",
      label: "Dosya",
      entries: [
        command("project.openFolder"),
        separator(),
        heading("Dosya İşlemleri"),
        local("newFile"),
        local("newFolder"),
        separator(),
        local("exit"),
      ],
    },
    {
      id: "kod",
      label: "Kod",
      entries: [
        heading("Düzenle"),
        command("edit.undo"),
        command("edit.redo"),
        separator(),
        heading("Kod ve Gelişmiş"),
        ...panelCategoryEntries(panels, "tools"),
        separator(),
        heading("Çıktı"),
        ...panelCategoryEntries(panels, "diagnostics"),
      ],
    },
    {
      id: "mod",
      label: "Mod",
      entries: [
        heading("Veri ve Dünya"),
        ...panelCategoryEntries(panels, "modding"),
        separator(),
        heading("3B ve Varlıklar"),
        ...panelCategoryEntries(panels, "assets"),
      ],
    },
    {
      id: "gorunum",
      label: "Görünüm",
      entries: [
        command("view.commandPalette"),
        separator(),
        command("view.toggleSidebar"),
        command("view.toggleBottomPanel"),
        separator(),
        heading("Genel"),
        ...panelCategoryEntries(panels, "general"),
      ],
    },
    {
      id: "calistir",
      label: "Çalıştır",
      entries: [
        command("project.check"),
        command("project.build"),
        command("project.decompile"),
        separator(),
        heading("Çalıştır ve Yayınla"),
        ...panelCategoryEntries(panels, "run"),
      ],
    },
    {
      id: "ayarlar",
      label: "Ayarlar",
      entries: [
        command("view.openSettings"),
        command("view.editKeybindings"),
        separator(),
        heading("Tema"),
        command("theme.dark"),
        command("theme.light"),
        command("theme.warband"),
        command("theme.system"),
        separator(),
        local("photoToCode", { whenPhoto: true }),
      ],
    },
    {
      id: "yardim",
      label: "Yardım",
      entries: [
        command("help.shortcuts"),
        local("shortcutReference"),
        local("about"),
      ],
    },
  ];
  return menus.map((menu) => ({
    id: menu.id,
    label: menu.label,
    entries: paginateMenuEntries(menu.entries, MAX_MENU_OPTIONS),
  }));
}

// ---------------------------------------------------------------------------
// Keybinding editor / shortcut help helpers
// ---------------------------------------------------------------------------

function foldTurkish(input: string): string {
  return input
    .replace(/İ/g, "i")
    .replace(/I/g, "ı")
    .replace(/[ğĞ]/g, "g")
    .replace(/[üÜ]/g, "u")
    .replace(/[şŞ]/g, "s")
    .replace(/[ıİi]/g, "i")
    .replace(/[öÖ]/g, "o")
    .replace(/[çÇ]/g, "c")
    .replace(/[âÂ]/g, "a")
    .replace(/[îÎ]/g, "i")
    .replace(/[ûÛ]/g, "u")
    .toLocaleLowerCase("tr-TR");
}

export interface ResolvedCommandRow {
  command: CommandDef;
  keys: string[];
}

/** Filters commands for the settings keybinding editor (Turkish-aware). */
export function filterCommandsForSettings(
  commands: readonly CommandDef[],
  bindings: BindingMap,
  query: string,
): ResolvedCommandRow[] {
  const rows = commands.map((command) => ({ command, keys: chordsOf(bindings, command.id) }));
  const q = foldTurkish(query.trim());
  if (!q) return rows;
  const tokens = q.split(/\s+/);
  return rows.filter(({ command, keys }) => {
    const haystack = foldTurkish(
      `${command.title} ${command.group} ${command.id} ${command.keywords.join(" ")} ${keys.join(" ")}`,
    );
    return tokens.every((token) => haystack.includes(token));
  });
}

export interface ShortcutHelpRow {
  id: string;
  title: string;
  group: string;
  groupOrder: number;
  keys: string[];
}

/** Builds the shortcut reference from the command registry + active bindings. */
export function shortcutHelpRows(commands: readonly CommandDef[], bindings: BindingMap): ShortcutHelpRow[] {
  const rows: ShortcutHelpRow[] = [];
  for (const command of commands) {
    const keys = chordsOf(bindings, command.id);
    if (keys.length === 0) continue;
    rows.push({
      id: command.id,
      title: command.title,
      group: command.group,
      groupOrder: command.groupOrder,
      keys,
    });
  }
  rows.sort((a, b) => a.groupOrder - b.groupOrder || a.title.localeCompare(b.title, "tr"));
  return rows;
}
