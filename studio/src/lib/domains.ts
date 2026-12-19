// Modder-centric 4-domain workspace architecture, derived from the single
// panel registry (lib/panels.ts) so no second hard-coded tool list remains.
//   Kod (tools panels) · Veri (modding) · Varlıklar (assets) · Çalıştır (run)

import type { WorkspaceMode } from "../store";
import { PANEL_REGISTRY, panelByKind, type PanelCategory, type PanelKind, type PanelMeta } from "./panels";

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

const DOMAIN_CATEGORY: Readonly<Record<Exclude<DomainId, "start">, PanelCategory>> = {
  code: "tools",
  data: "modding",
  assets: "assets",
  run: "run",
};

const DOMAIN_LABELS: Readonly<Record<Exclude<DomainId, "start">, string>> = {
  code: "Kod",
  data: "Veri",
  assets: "Varlıklar",
  run: "Çalıştır",
};

function toolFromPanel(panel: PanelMeta): DomainTool {
  return { kind: panel.kind, label: panel.shortLabel, panelTitle: panel.title };
}

function toolsForCategory(panels: readonly PanelMeta[], category: PanelCategory): DomainTool[] {
  return panels.filter((panel) => panel.category === category).map(toolFromPanel);
}

/** Tools grouped by workspace domain; every entry comes from PANEL_REGISTRY. */
export const MODDER_DOMAINS: readonly DomainDef[] = (
  ["code", "data", "assets", "run"] as const
).map((id) => ({
  id,
  label: DOMAIN_LABELS[id],
  tools: toolsForCategory(PANEL_REGISTRY, DOMAIN_CATEGORY[id]),
}));

export function domainOfPanel(kind: string | null): DomainId {
  if (!kind || kind === "welcome") return "start";
  if (kind === "editor" || kind === "console" || kind === "problems") return "code";
  for (const domain of MODDER_DOMAINS) {
    if (domain.tools.some((tool) => tool.kind === kind)) return domain.id;
  }
  return "code";
}

function toolForKind(kind: PanelKind, fallbackLabel: string): DomainTool {
  const panel = panelByKind(kind);
  return panel ? toolFromPanel(panel) : { kind, label: fallbackLabel, panelTitle: fallbackLabel };
}

export function defaultToolForDomain(
  domain: Exclude<DomainId, "start">,
  workspaceMode: WorkspaceMode,
): DomainTool {
  if (domain === "data" && workspaceMode === "decompile") {
    return toolForKind("decompile", "Decompile");
  }
  if (domain === "code") {
    return toolForKind("references", "Ara");
  }
  const found = MODDER_DOMAINS.find((item) => item.id === domain);
  return found?.tools[0] ?? toolForKind("references", "Ara");
}
