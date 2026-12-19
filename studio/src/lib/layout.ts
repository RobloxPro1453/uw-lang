// Versioned Studio layout storage and migration.
//
// Studio writes dock layouts under `uw-layout-v4` as a small versioned
// envelope around the Dockview serialized layout. Before the Dockview 8
// upgrade, layouts were stored raw under `uw-dock-layout-v3` / `-v2`.
// This module is pure (no React/Tauri/localStorage globals) so it can be
// unit tested and reused by the shell. All migration/validation is defensive:
// saved layout data is untrusted input, and dropping a valid panel is data
// loss, so known panels are copied field-by-field and unknown entries are
// reported instead of crashing the restore.

export const LAYOUT_STORAGE_KEY = "uw-layout-v4";
export const LEGACY_LAYOUT_KEYS = ["uw-dock-layout-v3", "uw-dock-layout-v2"] as const;
export const LAYOUT_SCHEMA_VERSION = 4;
export const LAYOUT_ENGINE = "dockview-8";

export type LegacyLayoutKey = (typeof LEGACY_LAYOUT_KEYS)[number];
export type LayoutSource = typeof LAYOUT_STORAGE_KEY | LegacyLayoutKey;

export interface LayoutStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

export interface DockviewPanelState {
  id: string;
  contentComponent: string;
  tabComponent?: string;
  title?: string;
  params?: Record<string, unknown>;
  renderer?: string;
  minimumWidth?: number;
  minimumHeight?: number;
  maximumWidth?: number;
  maximumHeight?: number;
  pinned?: boolean;
}

export interface DockviewGroupState {
  id: string;
  views: string[];
  activeView?: string;
  locked?: boolean | "no-drop-target";
  hideHeader?: boolean;
  headerPosition?: string;
  tabGroups?: unknown;
}

export interface DockviewGridNode {
  type: "leaf" | "branch";
  data: DockviewGroupState | DockviewGridNode[];
  size?: number;
  visible?: boolean;
}

export interface DockviewGrid {
  root: DockviewGridNode;
  width: number;
  height: number;
  orientation: string;
  maximizedNode?: unknown;
}

export interface DockviewLayout {
  grid: DockviewGrid;
  panels: Record<string, DockviewPanelState>;
  activeGroup?: string;
  floatingGroups?: unknown[];
  popoutGroups?: unknown[];
}

export interface LayoutV4Profile {
  center: DockviewLayout;
  updatedAt?: string;
}

export interface LayoutV4Record {
  schemaVersion: typeof LAYOUT_SCHEMA_VERSION;
  engine: typeof LAYOUT_ENGINE;
  workspaceKey: string | null;
  activeProfile: string;
  profiles: Record<string, LayoutV4Profile>;
}

export interface DroppedPanel {
  id: string;
  component: string;
  reason: "unknown-component" | "blocked-component" | "missing-state" | "invalid-panel";
}

export interface LayoutRepair {
  droppedPanels: DroppedPanel[];
  adjustments: string[];
}

export type LayoutErrorCode =
  | "invalid-json"
  | "invalid-structure"
  | "missing-version"
  | "unsupported-version";

export interface LayoutErrorInfo {
  code: LayoutErrorCode;
  message: string;
  path?: string;
  source?: LayoutSource;
}

export type NormalizeResult =
  | { ok: true; layout: DockviewLayout | null; repaired: boolean; repair: LayoutRepair }
  | { ok: false; error: LayoutErrorInfo };

export interface LayoutNormalizeOptions {
  /** Dock panel kinds that the current shell knows how to render. */
  allowedComponents: ReadonlySet<string>;
  /** Known kinds that must not be restored as dock tabs (e.g. standalone photo bench). */
  blockedComponents?: ReadonlySet<string>;
}

export interface LayoutV4WriteOptions {
  workspaceKey?: string | null;
  activeProfile?: string;
  updatedAt?: string;
}

export interface LayoutWriteResult {
  ok: boolean;
  error?: string;
}

export interface LoadLayoutResult {
  layout: DockviewLayout | null;
  source: LayoutSource | "none";
  /** True when the layout came from a legacy raw Dockview key. */
  migrated: boolean;
  repaired: boolean;
  droppedPanels: DroppedPanel[];
  adjustments: string[];
  errors: LayoutErrorInfo[];
  /** User-facing Turkish notice; empty/undefined when a clean load needs no message. */
  notice?: string;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function cloneJson(value: unknown, depth = 0): unknown {
  if (depth > 64) return undefined;
  if (value === null) return null;
  const kind = typeof value;
  if (kind === "string" || kind === "boolean") return value;
  if (kind === "number") return Number.isFinite(value as number) ? value : undefined;
  if (Array.isArray(value)) {
    const out: unknown[] = [];
    for (const item of value) {
      const cloned = cloneJson(item, depth + 1);
      out.push(cloned === undefined ? null : cloned);
    }
    return out;
  }
  if (isRecord(value)) {
    const out: Record<string, unknown> = {};
    for (const [key, entry] of Object.entries(value)) {
      if (entry === undefined) continue;
      const cloned = cloneJson(entry, depth + 1);
      if (cloned !== undefined) out[key] = cloned;
    }
    return out;
  }
  return undefined;
}

function jsonParse(raw: string): { ok: true; value: unknown } | { ok: false; error: string } {
  try {
    return { ok: true, value: JSON.parse(raw) as unknown };
  } catch (err) {
    return { ok: false, error: err instanceof Error ? err.message : String(err) };
  }
}

/**
 * Validate and normalize an old (Dockview 4.x / legacy v3-v2) or current
 * (Dockview 8.x) serialized layout. The output is a clean Dockview 8.x
 * layout: known panels keep their kind, title, params, tab order, active
 * view, group sizes and grid shape; unknown/blocked/missing panels are
 * removed and reported.
 */
export function normalizeLayout(raw: unknown, options: LayoutNormalizeOptions): NormalizeResult {
  if (!isRecord(raw)) {
    return { ok: false, error: { code: "invalid-structure", message: "Serialized layout must be a JSON object." } };
  }
  const rawGrid = raw.grid;
  if (!isRecord(rawGrid)) {
    return {
      ok: false,
      error: { code: "invalid-structure", message: "Serialized layout is missing grid.", path: "grid" },
    };
  }
  const rawRoot = rawGrid.root;
  if (!isRecord(rawRoot) || rawRoot.type !== "branch" || !Array.isArray(rawRoot.data)) {
    return {
      ok: false,
      error: {
        code: "invalid-structure",
        message: "Serialized layout grid.root must be a branch node with a data array.",
        path: "grid.root",
      },
    };
  }
  const rawPanels = raw.panels;
  if (!isRecord(rawPanels)) {
    return {
      ok: false,
      error: { code: "invalid-structure", message: "Serialized layout is missing panels map.", path: "panels" },
    };
  }

  const adjustments: string[] = [];
  const droppedById = new Map<string, DroppedPanel>();
  const panelCache = new Map<string, DockviewPanelState | null>();
  const placed = new Set<string>();
  const groupIds = new Set<string>();

  const dropPanel = (id: string, component: string, reason: DroppedPanel["reason"]) => {
    if (!droppedById.has(id)) droppedById.set(id, { id, component, reason });
  };

  const getPanel = (id: string): DockviewPanelState | null => {
    if (panelCache.has(id)) return panelCache.get(id) ?? null;
    const rawState = rawPanels[id];
    if (!isRecord(rawState)) {
      dropPanel(id, "", "missing-state");
      panelCache.set(id, null);
      return null;
    }
    const component =
      typeof rawState.contentComponent === "string"
        ? rawState.contentComponent
        : typeof rawState.component === "string"
          ? rawState.component
          : "";
    if (component === "") {
      dropPanel(id, "", "invalid-panel");
      panelCache.set(id, null);
      return null;
    }
    if (options.blockedComponents?.has(component)) {
      dropPanel(id, component, "blocked-component");
      panelCache.set(id, null);
      return null;
    }
    if (!options.allowedComponents.has(component)) {
      dropPanel(id, component, "unknown-component");
      panelCache.set(id, null);
      return null;
    }

    const state: DockviewPanelState = { id, contentComponent: component };
    if (typeof rawState.id === "string" && rawState.id !== id) {
      adjustments.push(`panels.${id}: panel id normalized to its map key`);
    }
    if (typeof rawState.tabComponent === "string") state.tabComponent = rawState.tabComponent;
    if (typeof rawState.title === "string") state.title = rawState.title;
    if (rawState.params !== undefined) {
      if (isRecord(rawState.params)) {
        const cloned = cloneJson(rawState.params);
        if (isRecord(cloned)) {
          state.params = cloned;
        } else {
          adjustments.push(`panels.${id}.params: invalid value dropped`);
        }
      } else {
        adjustments.push(`panels.${id}.params: non-object value dropped`);
      }
    }
    if (typeof rawState.renderer === "string") state.renderer = rawState.renderer;
    for (const key of ["minimumWidth", "minimumHeight", "maximumWidth", "maximumHeight"] as const) {
      const value = rawState[key];
      if (typeof value === "number" && Number.isFinite(value)) state[key] = value;
    }
    if (rawState.pinned === true) state.pinned = true;

    panelCache.set(id, state);
    return state;
  };

  const normalizeGroup = (rawGroup: unknown, path: string): DockviewGroupState | null => {
    if (!isRecord(rawGroup) || typeof rawGroup.id !== "string" || rawGroup.id === "") {
      adjustments.push(`${path}: group dropped (missing id)`);
      return null;
    }
    if (!Array.isArray(rawGroup.views)) {
      adjustments.push(`${path}.${rawGroup.id}: group dropped (missing views array)`);
      return null;
    }
    const kept: string[] = [];
    const seenInGroup = new Set<string>();
    for (const rawView of rawGroup.views) {
      if (typeof rawView !== "string" || rawView === "") {
        adjustments.push(`${path}.${rawGroup.id}: non-string view dropped`);
        continue;
      }
      if (seenInGroup.has(rawView)) {
        adjustments.push(`${path}.${rawGroup.id}: duplicate view ${rawView} dropped`);
        continue;
      }
      const panel = getPanel(rawView);
      if (!panel) continue;
      if (placed.has(rawView)) {
        adjustments.push(`${path}.${rawGroup.id}: duplicate placement of ${rawView} dropped`);
        continue;
      }
      kept.push(rawView);
      seenInGroup.add(rawView);
      placed.add(rawView);
    }
    if (kept.length === 0) {
      adjustments.push(`${path}: group ${rawGroup.id} dropped (no valid panels)`);
      return null;
    }

    const originalActive = rawGroup.activeView;
    let activeView: string | undefined;
    if (typeof originalActive === "string" && kept.includes(originalActive)) {
      activeView = originalActive;
    } else if (originalActive !== undefined) {
      activeView = kept[kept.length - 1];
      adjustments.push(`${path}.${rawGroup.id}: activeView fallback to ${activeView}`);
    }

    const group: DockviewGroupState = { id: rawGroup.id, views: kept };
    if (activeView !== undefined) group.activeView = activeView;
    if (typeof rawGroup.locked === "boolean" || rawGroup.locked === "no-drop-target") {
      group.locked = rawGroup.locked;
    }
    if (typeof rawGroup.hideHeader === "boolean") group.hideHeader = rawGroup.hideHeader;
    if (typeof rawGroup.headerPosition === "string") group.headerPosition = rawGroup.headerPosition;
    if (Array.isArray(rawGroup.tabGroups)) {
      const cloned = cloneJson(rawGroup.tabGroups);
      if (Array.isArray(cloned)) group.tabGroups = cloned;
    }
    groupIds.add(group.id);
    return group;
  };

  const normalizeSize = (rawSize: unknown, path: string): number => {
    if (typeof rawSize === "number" && Number.isFinite(rawSize) && rawSize >= 0) return rawSize;
    adjustments.push(`${path}: missing/invalid size defaulted to 100`);
    return 100;
  };

  const normalizeNode = (rawNode: unknown, path: string, depth: number): DockviewGridNode | null => {
    if (depth > 64) {
      adjustments.push(`${path}: layout nesting too deep, branch dropped`);
      return null;
    }
    if (!isRecord(rawNode)) {
      adjustments.push(`${path}: invalid grid node dropped`);
      return null;
    }
    if (rawNode.type === "leaf") {
      const group = normalizeGroup(rawNode.data, `${path}.data`);
      if (!group) return null;
      const leaf: DockviewGridNode = {
        type: "leaf",
        data: group,
        size: normalizeSize(rawNode.size, path),
      };
      if (typeof rawNode.visible === "boolean") leaf.visible = rawNode.visible;
      return leaf;
    }
    if (rawNode.type === "branch") {
      if (!Array.isArray(rawNode.data)) {
        adjustments.push(`${path}: branch data is not an array, branch dropped`);
        return null;
      }
      const children: DockviewGridNode[] = [];
      rawNode.data.forEach((child, index) => {
        const normalized = normalizeNode(child, `${path}.data[${index}]`, depth + 1);
        if (normalized) children.push(normalized);
      });
      if (children.length === 0) return null;
      const branch: DockviewGridNode = {
        type: "branch",
        data: children,
        size: normalizeSize(rawNode.size, path),
      };
      if (typeof rawNode.visible === "boolean") branch.visible = rawNode.visible;
      return branch;
    }
    adjustments.push(`${path}: unknown grid node type dropped`);
    return null;
  };

  const normalizeGrid = (rawGridValue: Record<string, unknown>, path: string): DockviewGrid | null => {
    const rootRaw = rawGridValue.root;
    if (!isRecord(rootRaw) || rootRaw.type !== "branch" || !Array.isArray(rootRaw.data)) return null;
    const root = normalizeNode(rootRaw, `${path}.root`, 0);
    if (!root || root.type !== "branch") return null;
    let width = 0;
    let height = 0;
    if (typeof rawGridValue.width === "number" && Number.isFinite(rawGridValue.width)) {
      width = rawGridValue.width;
    } else {
      adjustments.push(`${path}.width: missing/invalid value defaulted to 0`);
    }
    if (typeof rawGridValue.height === "number" && Number.isFinite(rawGridValue.height)) {
      height = rawGridValue.height;
    } else {
      adjustments.push(`${path}.height: missing/invalid value defaulted to 0`);
    }
    let orientation = "HORIZONTAL";
    if (typeof rawGridValue.orientation === "string") {
      orientation = rawGridValue.orientation;
    } else {
      adjustments.push(`${path}.orientation: missing value defaulted to HORIZONTAL`);
    }
    const grid: DockviewGrid = { root, width, height, orientation };
    if (isRecord(rawGridValue.maximizedNode)) {
      const cloned = cloneJson(rawGridValue.maximizedNode);
      if (isRecord(cloned)) grid.maximizedNode = cloned;
    }
    return grid;
  };

  const mainGrid = normalizeGrid(rawGrid, "grid");
  if (!mainGrid) {
    return {
      ok: true,
      layout: null,
      repaired: true,
      repair: { droppedPanels: [...droppedById.values()], adjustments },
    };
  }

  const normalizeWindowGroups = (
    rawGroups: unknown,
    path: string,
    popout: boolean,
  ): unknown[] | undefined => {
    if (rawGroups === undefined) return undefined;
    if (!Array.isArray(rawGroups)) {
      adjustments.push(`${path}: expected array, window groups dropped`);
      return undefined;
    }
    const out: unknown[] = [];
    rawGroups.forEach((entry, index) => {
      if (!isRecord(entry)) {
        adjustments.push(`${path}[${index}]: invalid entry dropped`);
        return;
      }
      const next: Record<string, unknown> = {};
      let hasGroup = false;
      if (entry.data !== undefined) {
        const group = normalizeGroup(entry.data, `${path}[${index}].data`);
        if (group) {
          next.data = group;
          hasGroup = true;
        }
      }
      if (entry.grid !== undefined) {
        if (isRecord(entry.grid)) {
          const nested = normalizeGrid(entry.grid, `${path}[${index}].grid`);
          if (nested) {
            next.grid = nested;
            hasGroup = true;
          }
        } else {
          adjustments.push(`${path}[${index}].grid: invalid nested grid dropped`);
        }
      }
      if (!hasGroup) {
        adjustments.push(`${path}[${index}]: window group dropped (no valid panels)`);
        return;
      }
      if (Object.prototype.hasOwnProperty.call(entry, "position")) {
        const cloned = cloneJson(entry.position);
        if (cloned !== undefined) next.position = cloned;
      }
      if (popout) {
        if (typeof entry.url === "string") next.url = entry.url;
        if (typeof entry.gridReferenceGroup === "string") next.gridReferenceGroup = entry.gridReferenceGroup;
      }
      out.push(next);
    });
    return out.length > 0 ? out : undefined;
  };

  const floatingGroups = normalizeWindowGroups(raw.floatingGroups, "floatingGroups", false);
  const popoutGroups = normalizeWindowGroups(raw.popoutGroups, "popoutGroups", true);
  if (raw.edgeGroups !== undefined) {
    adjustments.push("edgeGroups: not used by Studio and dropped");
  }

  const panels: Record<string, DockviewPanelState> = {};
  for (const id of Object.keys(rawPanels)) {
    if (!placed.has(id)) continue;
    const state = panelCache.get(id);
    if (state) panels[id] = state;
  }

  const layout: DockviewLayout = { grid: mainGrid, panels };
  if (typeof raw.activeGroup === "string" && groupIds.has(raw.activeGroup)) {
    layout.activeGroup = raw.activeGroup;
  } else if (raw.activeGroup !== undefined) {
    adjustments.push("activeGroup: unknown group dropped");
  }
  if (floatingGroups) layout.floatingGroups = floatingGroups;
  if (popoutGroups) layout.popoutGroups = popoutGroups;

  const repair: LayoutRepair = { droppedPanels: [...droppedById.values()], adjustments };
  const repaired = repair.droppedPanels.length > 0 || repair.adjustments.length > 0;
  if (Object.keys(panels).length === 0) {
    return { ok: true, layout: null, repaired: true, repair };
  }
  return { ok: true, layout, repaired, repair };
}

/** Parse a `uw-layout-v4` record (schemaVersion 4 with profiles.default.center). */
export function parseLayoutV4(raw: string, options: LayoutNormalizeOptions): NormalizeResult {
  const parsed = jsonParse(raw);
  if (!parsed.ok) {
    return {
      ok: false,
      error: { code: "invalid-json", message: `Layout JSON could not be parsed: ${parsed.error}` },
    };
  }
  const record = parsed.value;
  if (!isRecord(record)) {
    return {
      ok: false,
      error: { code: "invalid-structure", message: "Layout v4 record must be a JSON object." },
    };
  }
  if (!("schemaVersion" in record)) {
    return {
      ok: false,
      error: { code: "missing-version", message: "Layout v4 record is missing schemaVersion.", path: "schemaVersion" },
    };
  }
  if (record.schemaVersion !== LAYOUT_SCHEMA_VERSION) {
    return {
      ok: false,
      error: {
        code: "unsupported-version",
        message: `Unsupported layout schemaVersion ${String(record.schemaVersion)}; expected ${LAYOUT_SCHEMA_VERSION}.`,
        path: "schemaVersion",
      },
    };
  }
  if (
    record.engine !== undefined &&
    record.engine !== LAYOUT_ENGINE &&
    record.engine !== "dockview-4"
  ) {
    return {
      ok: false,
      error: {
        code: "unsupported-version",
        message: `Unsupported layout engine ${String(record.engine)}; expected ${LAYOUT_ENGINE}.`,
        path: "engine",
      },
    };
  }
  if (typeof record.activeProfile !== "string" || !isRecord(record.profiles)) {
    return {
      ok: false,
      error: {
        code: "invalid-structure",
        message: "Layout v4 record is missing activeProfile/profiles.",
        path: "profiles",
      },
    };
  }
  const profile = record.profiles[record.activeProfile];
  if (!isRecord(profile) || !isRecord(profile.center)) {
    return {
      ok: false,
      error: {
        code: "invalid-structure",
        message: `Layout v4 profile ${record.activeProfile} is missing center layout.`,
        path: "profiles",
      },
    };
  }
  return normalizeLayout(profile.center, options);
}

/** Parse a legacy raw Dockview layout stored under uw-dock-layout-v3/v2. */
export function parseLegacyLayout(raw: string, options: LayoutNormalizeOptions): NormalizeResult {
  const parsed = jsonParse(raw);
  if (!parsed.ok) {
    return {
      ok: false,
      error: { code: "invalid-json", message: `Legacy layout JSON could not be parsed: ${parsed.error}` },
    };
  }
  return normalizeLayout(parsed.value, options);
}

export function buildLayoutV4(layout: unknown, options: LayoutV4WriteOptions = {}): LayoutV4Record {
  const activeProfile = options.activeProfile ?? "default";
  const profile: LayoutV4Profile = { center: layout as DockviewLayout };
  if (options.updatedAt) profile.updatedAt = options.updatedAt;
  return {
    schemaVersion: LAYOUT_SCHEMA_VERSION,
    engine: LAYOUT_ENGINE,
    workspaceKey: options.workspaceKey ?? null,
    activeProfile,
    profiles: { [activeProfile]: profile },
  };
}

export function serializeLayoutV4(layout: unknown, options: LayoutV4WriteOptions = {}): string {
  return JSON.stringify(buildLayoutV4(layout, options));
}

export function writeLayoutToStorage(
  storage: LayoutStorage,
  layout: unknown,
  options: LayoutV4WriteOptions = {},
): LayoutWriteResult {
  try {
    const record = buildLayoutV4(layout, {
      ...options,
      updatedAt: options.updatedAt ?? new Date().toISOString(),
    });
    storage.setItem(LAYOUT_STORAGE_KEY, JSON.stringify(record));
    return { ok: true };
  } catch (err) {
    return { ok: false, error: err instanceof Error ? err.message : String(err) };
  }
}

function noticeFor(
  source: LayoutSource | "none",
  migrated: boolean,
  repaired: boolean,
  dropped: DroppedPanel[],
  errors: LayoutErrorInfo[],
): string | undefined {
  const parts: string[] = [];
  if (errors.length > 0) {
    const corrupt = errors.map((e) => `${e.source ?? "kayıt"}: ${e.code}`).join(", ");
    parts.push(`Bozuk yerleşim kaydı atlandı (${corrupt}).`);
  }
  if (source === "none") {
    if (errors.length > 0) parts.push("Yerleşim onarıldı: kayıt okunamadı, varsayılan düzene dönüldü.");
    return parts.length > 0 ? parts.join(" ") : undefined;
  }
  if (dropped.length > 0) {
    const names = dropped.map((p) => (p.component ? `${p.id} [${p.component}]` : p.id)).join(", ");
    parts.push(`Yerleşim onarıldı: ${dropped.length} panel kaldırıldı (${names}).`);
  } else if (repaired) {
    parts.push("Yerleşim onarıldı: eksik alanlar düzeltildi.");
  }
  if (migrated && !repaired) {
    parts.push("Yerleşim yeni biçime taşındı.");
  }
  return parts.length > 0 ? parts.join(" ") : undefined;
}

/**
 * Read the versioned layout store with fallback:
 * 1. `uw-layout-v4` (schema v4, Dockview 8 normalized)
 * 2. `uw-dock-layout-v3` (legacy Dockview 4.x raw JSON)
 * 3. `uw-dock-layout-v2` (older raw JSON)
 * Legacy keys are never deleted, so they remain as a recovery copy.
 */
export function loadLayoutFromStorage(
  storage: LayoutStorage,
  options: LayoutNormalizeOptions,
): LoadLayoutResult {
  const errors: LayoutErrorInfo[] = [];

  const rawV4 = storage.getItem(LAYOUT_STORAGE_KEY);
  if (rawV4 !== null) {
    const parsedV4 = parseLayoutV4(rawV4, options);
    if (parsedV4.ok) {
      const repaired = parsedV4.repaired || parsedV4.layout === null;
      return {
        layout: parsedV4.layout,
        source: LAYOUT_STORAGE_KEY,
        migrated: false,
        repaired,
        droppedPanels: parsedV4.repair.droppedPanels,
        adjustments: parsedV4.repair.adjustments,
        errors: [],
        notice: noticeFor(LAYOUT_STORAGE_KEY, false, repaired, parsedV4.repair.droppedPanels, []),
      };
    }
    errors.push({ ...parsedV4.error, source: LAYOUT_STORAGE_KEY });
  }

  for (const key of LEGACY_LAYOUT_KEYS) {
    const raw = storage.getItem(key);
    if (raw === null) continue;
    const parsed = parseLegacyLayout(raw, options);
    if (parsed.ok && parsed.layout) {
      const repaired = parsed.repaired || errors.length > 0;
      return {
        layout: parsed.layout,
        source: key,
        migrated: true,
        repaired,
        droppedPanels: parsed.repair.droppedPanels,
        adjustments: parsed.repair.adjustments,
        errors,
        notice: noticeFor(key, true, repaired, parsed.repair.droppedPanels, errors),
      };
    }
    if (parsed.ok) {
      errors.push({
        code: "invalid-structure",
        message: `Layout under ${key} has no usable panels.`,
        source: key,
      });
    } else {
      errors.push({ ...parsed.error, source: key });
    }
  }

  return {
    layout: null,
    source: "none",
    migrated: false,
    repaired: errors.length > 0,
    droppedPanels: [],
    adjustments: [],
    errors,
    notice: noticeFor("none", false, errors.length > 0, [], errors),
  };
}
