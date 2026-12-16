// Modder-centric 4-domain workspace architecture:
// Replaces the 15-icon mystery rail with 4 clear mental models:
//   Kod (files/code) · Veri (Warband tables/map/dialog) · Varlıklar (3D/BRF/audit) · Çalıştır (play/package)

import type { PanelKind, WorkspaceMode } from "../store";

export type DomainId = "start" | "code" | "data" | "assets" | "run";

export interface DomainTool {
  kind: PanelKind;
  label: string;
  panelTitle: string;
  secondary?: boolean;
}

export interface DomainDef {
  id: Exclude<DomainId, "start">;
  label: string;
  tools: readonly DomainTool[];
}

export const MODDER_DOMAINS: readonly DomainDef[] = [
  {
    id: "code",
    label: "Kod",
    tools: [
      { kind: "references", label: "Ara", panelTitle: "Referanslar" },
      { kind: "atlas", label: "Sözlük", panelTitle: "Atlas" },
      { kind: "sim", label: "Simülasyon", panelTitle: "Simülasyon" },
      { kind: "watch", label: "Watch", panelTitle: "Watch" },
      { kind: "coverage", label: "Kapsam", panelTitle: "Kapsam" },
    ],
  },
  {
    id: "data",
    label: "Veri",
    tools: [
      { kind: "tables", label: "Tablolar", panelTitle: "Tablo Editörü" },
      { kind: "character", label: "Karakter", panelTitle: "Karakter Stüdyosu" },
      { kind: "map", label: "Harita", panelTitle: "Harita Editörü" },
      { kind: "dialog", label: "Diyalog", panelTitle: "Diyalog Grafı" },
      { kind: "translate", label: "Çeviri", panelTitle: "Çeviri" },
      { kind: "sceneprop", label: "Sahne", panelTitle: "Sahne / Prop" },
      { kind: "decompile", label: "Decompile", panelTitle: "Decompile", secondary: true },
      { kind: "flow", label: "Akış", panelTitle: "Flow", secondary: true },
      { kind: "forge", label: "Forge", panelTitle: "Forge", secondary: true },
    ],
  },
  {
    id: "assets",
    label: "Varlıklar",
    tools: [
      { kind: "model3d", label: "3B Model", panelTitle: "3B Model" },
      { kind: "assets", label: "Dosya Tarayıcı", panelTitle: "Varlıklar" },
      { kind: "audit", label: "Denetim", panelTitle: "Varlık Denetimi" },
    ],
  },
  {
    id: "run",
    label: "Çalıştır",
    tools: [
      { kind: "play", label: "Oyna", panelTitle: "Oyna" },
      { kind: "package", label: "Paketle", panelTitle: "Paketleme" },
      { kind: "team", label: "Ekip", panelTitle: "Ekip" },
      { kind: "academy", label: "Akademi", panelTitle: "Akademi" },
    ],
  },
];

export function domainOfPanel(kind: string | null): DomainId {
  if (!kind || kind === "welcome") return "start";
  if (kind === "editor" || kind === "console" || kind === "problems") return "code";
  for (const d of MODDER_DOMAINS) {
    if (d.tools.some((t) => t.kind === kind)) return d.id;
  }
  return "code";
}

export function defaultToolForDomain(
  domain: Exclude<DomainId, "start">,
  workspaceMode: WorkspaceMode,
): DomainTool {
  if (domain === "data" && workspaceMode === "decompile") {
    return { kind: "decompile", label: "Decompile", panelTitle: "Decompile" };
  }
  if (domain === "code") {
    return { kind: "references", label: "Ara", panelTitle: "Referanslar" };
  }
  const found = MODDER_DOMAINS.find((d) => d.id === domain);
  return found!.tools[0];
}
