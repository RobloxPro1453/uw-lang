// Single panel registry for UW Studio (tool hub, ARAC_MERKEZI_PLANI §4).
// Studio no longer ships its own record, map, scene or 3D editors: those jobs go
// to community tools opened from the "Araçlar" page. What is left is the home
// page, the tool hub, the code editor, the game launcher and the two bottom
// panels (problems, console).

import { lazy, type ComponentType, type LazyExoticComponent } from "react";
import { Boxes, Bug, FileCode2, Home, Play, Terminal, type LucideIcon } from "lucide-react";

export type PanelKind = "welcome" | "tools" | "editor" | "play" | "problems" | "console";

export type PanelCategory = "general" | "tools" | "run" | "diagnostics";

export interface PanelCategoryMeta {
  id: PanelCategory;
  label: string;
}

export const PANEL_CATEGORIES: readonly PanelCategoryMeta[] = [
  { id: "general", label: "Genel" },
  { id: "tools", label: "Araçlar ve kod" },
  { id: "run", label: "Oyunda dene" },
  { id: "diagnostics", label: "Çıktı" },
];

export type RailPlacement = "primary" | "bottom";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type PanelComponent = LazyExoticComponent<ComponentType<any>>;

export interface PanelMeta {
  kind: PanelKind;
  /** Window/tab title and default openPanel title. */
  title: string;
  shortLabel: string;
  /** Tooltip / menu label. */
  label: string;
  /** Short hint shown in the command palette. */
  hint: string;
  icon: LucideIcon;
  category: PanelCategory;
  rail: RailPlacement | null;
  component: PanelComponent;
  /** Center anchor priority for store.openPanel (lower = more stable). */
  centerRank?: number;
}

export const PANEL_REGISTRY: readonly PanelMeta[] = [
  {
    kind: "welcome",
    title: "Ana sayfa",
    shortLabel: "Ana sayfa",
    label: "Ana sayfa: proje ve son işler",
    hint: "proje aç, yeni mod",
    icon: Home,
    category: "general",
    rail: "primary",
    centerRank: 0,
    component: lazy(() => import("../panels/welcome")),
  },
  {
    kind: "tools",
    title: "Araçlar",
    shortLabel: "Araçlar",
    label: "Araçlar: topluluk araçlarını indir, kur, aç",
    hint: "OpenBRF, Thorgrim, Morgh, Cartographer…",
    icon: Boxes,
    category: "tools",
    rail: "primary",
    centerRank: 1,
    component: lazy(() => import("../panels/tools")),
  },
  {
    kind: "editor",
    title: "Kod",
    shortLabel: "Kod",
    label: "Kod: UW dosyalarını düzenle",
    hint: "UW kodu düzenle",
    icon: FileCode2,
    category: "tools",
    rail: null,
    centerRank: 2,
    component: lazy(() => import("../panels/editor")),
  },
  {
    kind: "play",
    title: "Oyunda dene",
    shortLabel: "Oyna",
    label: "Oyunda dene: modu kur, oyunu başlat, log izle",
    hint: "Warband başlat ve rgl_log izle",
    icon: Play,
    category: "run",
    rail: "primary",
    centerRank: 3,
    component: lazy(() => import("../panels/play")),
  },
  {
    kind: "problems",
    title: "Sorunlar",
    shortLabel: "Sorunlar",
    label: "Sorunlar",
    hint: "derleyici uyarı ve hataları",
    icon: Bug,
    category: "diagnostics",
    rail: "bottom",
    component: lazy(() => import("../panels/problems")),
  },
  {
    kind: "console",
    title: "Konsol",
    shortLabel: "Konsol",
    label: "Konsol",
    hint: "çalışma günlüğü",
    icon: Terminal,
    category: "diagnostics",
    rail: "bottom",
    component: lazy(() => import("../panels/console")),
  },
];

/** Dockview component loaders keyed by panel kind. */
export const PANEL_COMPONENTS = Object.fromEntries(
  PANEL_REGISTRY.map((panel) => [panel.kind, panel.component]),
) as Record<PanelKind, PanelComponent>;

export function panelByKind(kind: PanelKind): PanelMeta | undefined {
  return PANEL_REGISTRY.find((p) => p.kind === kind);
}

/** Default window/tab title for a panel kind. */
export function panelTitle(kind: PanelKind): string {
  return panelByKind(kind)?.title ?? kind;
}

/** Bottom-dock kinds (Konsol / Sorunlar), derived from rail placement. */
export const BOTTOM_PANEL_KINDS: ReadonlySet<string> = new Set(
  PANEL_REGISTRY.filter((p) => p.rail === "bottom").map((p) => p.kind),
);

/** Center reference anchors, most stable first (by centerRank). */
export const CENTER_PANEL_ORDER: readonly PanelKind[] = PANEL_REGISTRY.filter((p) => p.centerRank !== undefined)
  .slice()
  .sort((a, b) => (a.centerRank ?? 0) - (b.centerRank ?? 0))
  .map((p) => p.kind);
