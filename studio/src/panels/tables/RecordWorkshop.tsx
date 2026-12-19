// Kayıt Atölyesi (S06/S07): 9-tab Record Workshop shell with the Morgh-parity
// Troop form and Item form, draft/save engine on the shared S28 history stack,
// right rail (usage, promotion tree, 64-slot inventory / item mesh preview),
// source / warning / lock bottom strip and the raw 27-table view as last tab.

import { PageHeader } from "../../components/kit";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent as ReactKeyboardEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  AlertTriangle,
  Copy,
  GitCompare,
  ListChecks,
  MoreHorizontal,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  Search,
  Trash2,
} from "lucide-react";
import {
  api,
  dialogs,
  inTauri,
  type TableRecord,
  type TableSaveFieldInput,
} from "../../api";
import { useStudio } from "../../store";
import { createValueCommand, type HistoryEvent } from "../../history";
import CenterNote from "../../components/CenterNote";
import { useContextMenu } from "../../components/ContextMenu";
import { useDevDetails } from "../../devDetails";
import SearchSelect from "../../components/SearchSelect";
import RawTablesPanel from "./RawTablesPanel";
import TroopForm from "./TroopForm";
import TroopRail from "./TroopRail";
import UpgradeTreeView from "./UpgradeTreeView";
import CharacterPreview from "../character/CharacterPreview";
import { roleFromItemTypes, type TreeTroop } from "./upgradeTree";
import ItemForm from "./ItemForm";
import ItemRail, { type ItemCodeHit, type ItemTroopUse } from "./ItemRail";
import SchemaForm from "./SchemaForm";
import RecordRail, { type ForwardRefRow, type ReverseUseGroup } from "./RecordRail";
import { useItemBrfIndex } from "./itemBrfIndex";
import NewRecordDialog, { type DraftCreation } from "./NewRecordDialog";
import BulkEditPanel, { type BulkEditPreset } from "./BulkEditPanel";
import ComparePanel from "./ComparePanel";
import { applyBulkChangesToState, type BulkChange, type BulkTarget } from "./bulkModel";
import { buildCompareSide, type CompareSide } from "./compareModel";
import {
  buildDeleteNewOp,
  buildRevertOverrideOp,
  canDeleteNewRecord,
  canRevertOverride,
  deleteConfirmMessage,
  revertConfirmMessage,
} from "./recordLifecycle";
import { getTableMeta, metaLabel, type TableBridge } from "./tableForms";
import type { SearchSelectOption } from "../../components/SearchSelect";
import {
  loadWorkshopRecords,
  tableApplyChanges,
  tableAtlasRecords,
  tableBaseRecord,
  type WorkshopChange,
  type WorkshopRecordsResult,
} from "./workshopApi";
import { SaveRecordsWorkshopCommand } from "./workshopCommands";
import {
  EMPTY_EDITOR_STATE,
  addToListText,
  cleanRefToken,
  cloneEditorState,
  computeEdits,
  draftRecord,
  enumOptionNames,
  extractRefValues,
  initialDisplay,
  itemTypeLabel,
  itemTypeOf,
  itemTypeOfNames,
  itemWarnings,
  listItemCount,
  moveInListText,
  parseFieldType,
  parseRefList,
  parseRefListFromText,
  parseTupleRowsFromText,
  parseTypedTupleList,
  recordKey,
  refInKnown,
  refTablesInType,
  refVariants,
  refsEqual,
  removeFromListText,
  schemaRecordWarnings,
  troopWarnings,
  validateRecordInputs,
  type ComputedEdits,
  type EditorState,
  type NewDraft,
  type WarningItem,
  type WorkshopSchema,
  type WorkshopSchemaField,
} from "./workshopModel";

/** Page title, one-line purpose and real game picture per record page (UX_PLANI Ş1). */
const PAGE_META: Record<string, { title: string; lead: string; art: string }> = {
  troops: { title: "Birlikler", lead: "Askerleri seç, değiştir ya da yenisini yap.", art: "pic_mb_warrior_1" },
  items: { title: "Eşyalar", lead: "Silah, zırh ve atların fiyatı, gücü, görünüşü.", art: "pic_arms_swadian" },
  party_templates: { title: "Ordu bileşimleri", lead: "Hangi ordu hangi askerlerden oluşur.", art: "pic_recruits" },
  parties: { title: "Şehir, kale, köy", lead: "Haritadaki yerler ve sabit gruplar.", art: "pic_castle1" },
  factions: { title: "Krallıklar", lead: "Krallıklar, renkleri ve birbirleriyle ilişkileri.", art: "pic_arms_vaegir" },
  skills: { title: "Beceriler", lead: "Becerilerin adı ve üst sınırı.", art: "pic_mb_warrior_3" },
  scene_props: { title: "Sahne nesneleri", lead: "Sahnelere konan nesneler.", art: "pic_camp" },
  quests: { title: "Görevler", lead: "Oyuncuya verilen görevler.", art: "pic_messenger" },
};

const TABS = [
  { id: "troops", label: "Birlikler" },
  { id: "items", label: "Eşyalar" },
  { id: "party_templates", label: "Parti Şablonları" },
  { id: "parties", label: "Partiler" },
  { id: "factions", label: "Fraksiyonlar" },
  { id: "skills", label: "Beceriler" },
  { id: "scene_props", label: "Sahne Nesneleri" },
  { id: "quests", label: "Görevler" },
  { id: "raw", label: "27 Tablo (ham)" },
] as const;
type TabId = (typeof TABS)[number]["id"];
const SPECIAL_TABLES = [
  "troops",
  "items",
  "party_templates",
  "parties",
  "factions",
  "skills",
  "scene_props",
  "quests",
] as const;
function isSpecialTable(table: string): table is (typeof SPECIAL_TABLES)[number] {
  return (SPECIAL_TABLES as readonly string[]).includes(table);
}

function refFieldsInType(ty: string, target: string): boolean {
  return refTablesInType(ty).includes(target);
}

/** First readable name-like field of a record (for select labels/list rows). */
function recordDisplayName(r: TableRecord): string {
  const names = ["name", "quest_name", "field_1", "resource_name", "mesh_name", "body_name", "skeleton_name", "description", "dialog_text", "text", "physics_object_name"];
  for (const name of names) {
    const field = r.fields.find((f) => f.name === name);
    if (!field) continue;
    const text = initialDisplay(field, undefined);
    if (text.trim()) return text;
  }
  return "";
}

interface WorkshopEntry {
  key: string;
  record: TableRecord;
  draft: NewDraft | null;
  isNative: boolean;
}

function buildEntriesForTable(
  schema: WorkshopSchema,
  table: string,
  projectRecords: TableRecord[],
  atlasRecords: TableRecord[],
  created: Record<string, NewDraft>,
): WorkshopEntry[] {
  const out: WorkshopEntry[] = [];
  for (const r of projectRecords) {
    out.push({ key: recordKey(r), record: r, draft: null, isNative: false });
  }
  for (const d of Object.values(created)) {
    if (d.table !== table) continue;
    out.push({ key: d.key, record: draftRecord(d, schema), draft: d, isNative: false });
  }
  if (atlasRecords.length > 0) {
    const shadowed = new Set<string>();
    for (const r of projectRecords) shadowed.add(r.id);
    for (const d of Object.values(created)) {
      if (d.table === table) shadowed.add(d.id);
    }
    for (const r of atlasRecords) {
      if (shadowed.has(r.id)) continue;
      shadowed.add(r.id);
      out.push({ key: `native::${r.id}::${r.line}`, record: r, draft: null, isNative: true });
    }
  }
  return out;
}

const EMPTY_COMPUTED: ComputedEdits = { edits: [], clears: [], missingRequired: [], dirtyParts: 0 };
const COMPARE_SEP = "||";

function compareOptionValue(table: string, entryKey: string): string {
  return `${table}${COMPARE_SEP}${entryKey}`;
}

function entryModeLabel(entry: WorkshopEntry): string {
  if (entry.draft) return "taslak";
  if (entry.isNative) return "native";
  const mode = entry.record.mode;
  if (mode === "new") return "yeni";
  if (mode === "decompile") return "decompile";
  return "override";
}

function resolveProjectFile(file: string, workspace: string | null): string {
  const norm = file.trim().replace(/\\/g, "/");
  if (norm === "" || !workspace) return norm;
  if (/^[a-zA-Z]:\//.test(norm) || norm.startsWith("/")) return norm;
  const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
  return norm.startsWith("./") ? `${ws}/${norm.slice(2)}` : `${ws}/${norm}`;
}

function trLower(s: string): string {
  return s.toLocaleLowerCase("tr");
}

function baseName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

const smallBtn: CSSProperties = {
  height: 26,
  fontSize: "var(--fs-sm)",
  padding: "0 7px",
};

/** Upgrade tree portraits drawn this app session, by troop key. */
const PORTRAIT_CACHE: Record<string, string> = {};

export default function RecordWorkshop(props: IDockviewPanelProps) {
  const {
    workspace,
    openEditor,
    pushConsole,
    registerGuard,
    history,
    historyState,
    historyExecute,
    historyMarkSaved,
    openPanel,
  } = useStudio();
  const [data, setData] = useState<WorkshopRecordsResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<TabId>("troops");
  const [rawTable, setRawTable] = useState("scenes");
  const [rawLegacy, setRawLegacy] = useState(false);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [pendingSelect, setPendingSelect] = useState<{ kind: string; id: string } | null>(null);
  const [editor, setEditor] = useState<EditorState>(() => cloneEditorState(EMPTY_EDITOR_STATE));
  const editorRef = useRef(editor);
  editorRef.current = editor;
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [filter, setFilter] = useState("");
  const [factionFilter, setFactionFilter] = useState("");
  const [typeFilter, setTypeFilter] = useState("");
  const [onlyWritten, setOnlyWritten] = useState(false);
  const [treeView, setTreeView] = useState(false);
  const [treeFaction, setTreeFaction] = useState("");
  // Upgrade tree portraits: one live 3D view draws each troop in turn and
  // its snapshot becomes the node's medallion (kept for the app session).
  const [portraits, setPortraits] = useState<Record<string, string>>(() => ({ ...PORTRAIT_CACHE }));
  const [portraitQueue, setPortraitQueue] = useState<string[]>([]);
  const onPortrait = useCallback(
    (key: string, url: string) => {
      PORTRAIT_CACHE[key] = url;
      setPortraits((p) => ({ ...p, [key]: url }));
      setPortraitQueue((q) => (q[0] === key ? q.slice(1) : q));
    },
    [],
  );
  useEffect(() => {
    const head = portraitQueue[0];
    if (!head) return;
    setSelectedKey(head);
    // A troop with nothing to draw never settles: skip it after a while.
    const timer = window.setTimeout(() => setPortraitQueue((q) => (q[0] === head ? q.slice(1) : q)), 8000);
    return () => window.clearTimeout(timer);
  }, [portraitQueue]);
  const { openContextMenu } = useContextMenu();
  const devDetails = useDevDetails();
  const [listLimit, setListLimit] = useState(300);
  const [itemPreviewIndex, setItemPreviewIndex] = useState<number | null>(null);
  const [codeHitsState, setCodeHitsState] = useState<{
    hits: ItemCodeHit[];
    loading: boolean;
    truncated: boolean;
  }>({ hits: [], loading: false, truncated: false });
  const [atlasMap, setAtlasMap] = useState<Record<string, TableRecord[]>>({});
  const [atlasLoading, setAtlasLoading] = useState(false);
  const atlasRef = useRef<Record<string, TableRecord[]>>({});
  const atlasInflight = useRef<Set<string>>(new Set());
  const atlasWorkspaceRef = useRef<string | null>(null);
  const [baseCache, setBaseCache] = useState<Record<string, TableRecord | null>>({});
  const [sourceTexts, setSourceTexts] = useState<Record<string, string>>({});
  const [dialog, setDialog] = useState<{ mode: "new" | "duplicate"; source: TableRecord | null } | null>(null);
  const [backupsInfo, setBackupsInfo] = useState<string | null>(null);
  const [bulkOpen, setBulkOpen] = useState(false);
  const [bulkSelection, setBulkSelection] = useState<Set<string>>(() => new Set());
  const [bulkPreset, setBulkPreset] = useState<BulkEditPreset | null>(null);
  const [bulkPresetId, setBulkPresetId] = useState(0);
  const [pinnedA, setPinnedA] = useState<string | null>(null);
  const [pinnedB, setPinnedB] = useState<string | null>(null);
  const [compareOpen, setCompareOpen] = useState(false);
  const [compareInitialA, setCompareInitialA] = useState<string | null>(null);
  const [compareInitialB, setCompareInitialB] = useState<string | null>(null);
  const [rowMenu, setRowMenu] = useState<{ key: string; x: number; y: number } | null>(null);
  const bulkAnchorRef = useRef<string | null>(null);
  const searchRef = useRef<HTMLInputElement | null>(null);
  const runRef = useRef(0);
  const loadRef = useRef<() => Promise<void>>(async () => {});
  const afterDiskRef = useRef<() => Promise<void>>(async () => {});

  const activeTable = activeTab === "raw" ? rawTable : activeTab;
  const schema: WorkshopSchema | undefined = useMemo(
    () => data?.schemas.find((s) => s.table === activeTable),
    [data, activeTable],
  );
  const projectTroops = useMemo(() => data?.tables.troops ?? [], [data]);
  const projectItems = useMemo(() => data?.tables.items ?? [], [data]);
  const projectParties = useMemo(() => data?.tables.parties ?? [], [data]);
  const projectRecords = useMemo(
    () => (data?.tables[activeTable] ?? []) as TableRecord[],
    [data, activeTable],
  );
  const atlasRecords = useMemo(() => atlasMap[activeTable] ?? [], [atlasMap, activeTable]);
  const atlas = useMemo(
    () => ({
      troops: atlasMap.troops ?? [],
      items: atlasMap.items ?? [],
      factions: atlasMap.factions ?? [],
      missions: atlasMap.mission_templates ?? [],
      loading: atlasLoading,
    }),
    [atlasMap, atlasLoading],
  );
  const needBrf = useMemo(
    () =>
      activeTable === "items" ||
      ["scene_props", "map_icons", "meshes", "scenes", "skins", "particle_systems", "menus"].includes(activeTable),
    [activeTable],
  );
  const brfIndex = useItemBrfIndex(workspace, needBrf);

  const load = useCallback(async () => {
    if (!inTauri || !workspace) return;
    const run = ++runRef.current;
    setLoading(true);
    try {
      const result = await loadWorkshopRecords(workspace);
      if (run !== runRef.current) return;
      setData(result);
      setError(null);
      setSourceTexts({});
    } catch (e: unknown) {
      if (run === runRef.current) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (run === runRef.current) setLoading(false);
    }
  }, [workspace]);
  loadRef.current = load;
  afterDiskRef.current = load;

  useEffect(() => {
    void load();
  }, [load]);

  // Workspace switch: clear drafts, selection, caches (never mix two projects).
  useEffect(() => {
    setEditor(cloneEditorState(EMPTY_EDITOR_STATE));
    setSelectedKey(null);
    setPendingSelect(null);
    setBaseCache({});
    setSourceTexts({});
    setSaveError(null);
    setFilter("");
    setFactionFilter("");
    setTypeFilter("");
    setOnlyWritten(true);
    setItemPreviewIndex(null);
    setCodeHitsState({ hits: [], loading: false, truncated: false });
    setActiveTab("troops");
    setRawTable("scenes");
    setRawLegacy(false);
    setDialog(null);
    setBulkOpen(false);
    setBulkSelection(new Set());
    setBulkPreset(null);
    setBulkPresetId(0);
    setPinnedA(null);
    setPinnedB(null);
    setCompareOpen(false);
    setCompareInitialA(null);
    setCompareInitialB(null);
    setRowMenu(null);
  }, [workspace]);

  // Lazily decode Native atlas tables (active table, its reference targets,
  // tables that reference it, plus the four S06/S07 shared tables).
  const loadAtlasTables = useCallback(
    async (tables: string[]) => {
      if (!inTauri || !workspace) return;
      if (atlasWorkspaceRef.current !== workspace) {
        atlasWorkspaceRef.current = workspace;
        atlasRef.current = {};
        atlasInflight.current = new Set();
      }
      const needed = Array.from(new Set(tables)).filter(
        (t) => atlasRef.current[t] === undefined && !atlasInflight.current.has(t),
      );
      if (needed.length === 0) {
        setAtlasMap({ ...atlasRef.current });
        return;
      }
      for (const t of needed) atlasInflight.current.add(t);
      setAtlasLoading(true);
      await Promise.all(
        needed.map(async (t) => {
          let recs: TableRecord[] = [];
          try {
            recs = await tableAtlasRecords(workspace, t);
          } catch {
            recs = [];
          } finally {
            atlasInflight.current.delete(t);
          }
          if (atlasWorkspaceRef.current !== workspace) return;
          atlasRef.current = { ...atlasRef.current, [t]: recs };
        }),
      );
      if (atlasWorkspaceRef.current === workspace) {
        setAtlasMap({ ...atlasRef.current });
        setAtlasLoading(atlasInflight.current.size > 0);
      }
    },
    [workspace],
  );

  useEffect(() => {
    if (!inTauri || !workspace) {
      atlasRef.current = {};
      atlasInflight.current = new Set();
      atlasWorkspaceRef.current = null;
      setAtlasMap({});
      setAtlasLoading(false);
      return;
    }
    const wanted = new Set<string>(["troops", "items", "factions", "mission_templates", activeTable]);
    if (schema) {
      for (const sf of schema.fields) {
        for (const target of refTablesInType(sf.ty)) wanted.add(target);
        for (const part of sf.parts) {
          if (part.ty) for (const target of refTablesInType(part.ty)) wanted.add(target);
        }
      }
    }
    for (const other of data?.schemas ?? []) {
      const refsActive = other.fields.some(
        (sf) =>
          sf.ty.includes(`ref:${activeTable}`) ||
          sf.parts.some((p) => p.ty?.includes(`ref:${activeTable}`)),
      );
      if (refsActive) wanted.add(other.table);
    }
    void loadAtlasTables(Array.from(wanted));
  }, [workspace, activeTable, schema, data?.schemas, loadAtlasTables]);

  // History error / state feedback for this workshop.
  useEffect(() => {
    if (!history) return;
    const unsub = history.subscribe((ev: HistoryEvent) => {
      const belongs =
        ev.workshop === "kayit" ||
        ev.command?.workshop === "kayit" ||
        ev.label?.includes("Kaydet") ||
        ev.label?.includes("Taslağ");
      if (!belongs) return;
      if (ev.type === "error") {
        const msg = ev.error?.message ?? "İşlem başarısız";
        setSaveError(msg);
        pushConsole(`✖ Kayıt Atölyesi: ${msg}`);
      }
    });
    return unsub;
  }, [history, pushConsole]);

  // Draft base field cache + source file preview text.
  const entries: WorkshopEntry[] = useMemo(() => {
    if (!schema) return [];
    return buildEntriesForTable(schema, activeTable, projectRecords, atlasRecords, editor.created);
  }, [schema, projectRecords, activeTable, editor.created, atlasRecords]);

  // Keep selection valid; resolve pending select after saves/reloads.
  useEffect(() => {
    if (entries.length === 0) {
      if (selectedKey !== null) setSelectedKey(null);
      return;
    }
    if (pendingSelect) {
      const matches = entries.filter(
        (e) => !e.draft && e.record.kind === pendingSelect.kind && e.record.id === pendingSelect.id,
      );
      const match = matches.find((e) => !e.isNative) ?? matches[0];
      if (match) {
        setSelectedKey(match.key);
        setPendingSelect(null);
        return;
      }
    }
    if (selectedKey && entries.some((e) => e.key === selectedKey)) return;
    const firstProject = entries.find((e) => !e.isNative && !e.draft);
    // "Projem" with no project records shows the empty page, not a game record.
    setSelectedKey((firstProject ?? (onlyWritten ? undefined : entries[0]) ?? { key: null }).key);
  }, [entries, selectedKey, pendingSelect, onlyWritten]);

  const selectedEntry: WorkshopEntry | null = useMemo(
    () => entries.find((e) => e.key === selectedKey) ?? null,
    [entries, selectedKey],
  );

  const baseRefForEntry = useCallback(
    (entry: WorkshopEntry): string | null => {
      if (entry.isNative || entry.draft || entry.record.mode === "decompile") return null;
      if (entry.record.mode === "override") return entry.record.id;
      return entry.record.like ?? null;
    },
    [],
  );

  // Lazily fetch the Native/like base record for the selected record's
  // inherited-field display (after Kalıtıma döndür).
  const selectedBaseRef = selectedEntry ? baseRefForEntry(selectedEntry) : null;
  useEffect(() => {
    if (!workspace || !schema || !selectedEntry || !selectedBaseRef) return;
    const cacheKey = `${schema.table}:${selectedBaseRef}`;
    if (baseCache[cacheKey] !== undefined) return;
    let cancelled = false;
    tableBaseRecord(workspace, schema.table, selectedBaseRef)
      .then((rec) => {
        if (!cancelled) setBaseCache((prev) => ({ ...prev, [cacheKey]: rec }));
      })
      .catch(() => {
        if (!cancelled) setBaseCache((prev) => ({ ...prev, [cacheKey]: null }));
      });
    return () => {
      cancelled = true;
    };
  }, [workspace, schema, selectedEntry, selectedBaseRef, baseCache]);

  const baseRecordForEntry = useCallback(
    (entry: WorkshopEntry): TableRecord | null => {
      if (entry.draft) return null;
      const ref = baseRefForEntry(entry);
      if (!ref || !schema) return null;
      return baseCache[`${schema.table}:${ref}`] ?? null;
    },
    [baseCache, baseRefForEntry, schema],
  );

  // Source file text cache for the bottom source-preview strip.
  const selectedSourceFile =
    selectedEntry && !selectedEntry.draft && !selectedEntry.isNative && selectedEntry.record.mode !== "decompile"
      ? selectedEntry.record.file
      : null;
  useEffect(() => {
    if (!workspace || !selectedSourceFile) return;
    if (sourceTexts[selectedSourceFile] !== undefined) return;
    let cancelled = false;
    api
      .readTextFile(resolveProjectFile(selectedSourceFile, workspace))
      .then((text) => {
        if (!cancelled) setSourceTexts((prev) => ({ ...prev, [selectedSourceFile]: text }));
      })
      .catch(() => {
        if (!cancelled) setSourceTexts((prev) => ({ ...prev, [selectedSourceFile]: "" }));
      });
    return () => {
      cancelled = true;
    };
  }, [workspace, selectedSourceFile, sourceTexts]);

  // Combined items / troops / factions indexes (project records win over Native).
  const allItems: TableRecord[] = useMemo(() => {
    const byId = new Map<string, TableRecord>();
    for (const r of atlas.items) if (!byId.has(r.id)) byId.set(r.id, r);
    for (const r of projectItems) byId.set(r.id, r);
    return Array.from(byId.values());
  }, [atlas.items, projectItems]);

  const itemsById = useMemo(() => {
    // Record ids are bare (`scythe`) while inventories write the kit name (`itm_scythe`):
    // index both so a Native item is never reported as unknown.
    const map = new Map<string, TableRecord>();
    for (const r of allItems) {
      map.set(r.id, r);
      if (!r.id.startsWith("itm_")) map.set(`itm_${r.id}`, r);
    }
    return map;
  }, [allItems]);

  const troopsById = useMemo(() => {
    const map = new Map<string, TableRecord>();
    for (const r of atlas.troops) if (!map.has(r.id)) map.set(r.id, r);
    for (const r of projectTroops) map.set(r.id, r);
    const troopSchema = data?.schemas.find((s) => s.table === "troops");
    if (troopSchema) {
      for (const d of Object.values(editor.created)) {
        if (d.table === "troops") map.set(d.id, draftRecord(d, troopSchema));
      }
    }
    return map;
  }, [atlas.troops, projectTroops, editor.created, data]);

  // Ids are bare (`swadian_militia`); record fields write the kit name (`trp_swadian_militia`).
  const knownTroops = useMemo(() => {
    const ids = new Set<string>();
    for (const id of troopsById.keys()) {
      ids.add(id);
      if (!id.startsWith("trp_")) ids.add(`trp_${id}`);
    }
    return ids;
  }, [troopsById]);

  // Generic per-table record indexes and select options (project wins over
  // Native; unsaved drafts are offered too). Shared by the S06/S07 forms and
  // the S08 schema-driven forms/rails.
  const optionsByTable = useMemo(() => {
    const map = new Map<string, Array<{ value: string; label: string; sublabel?: string; group?: string }>>();
    const tables = new Set<string>([
      ...(data?.schemas ?? []).map((s) => s.table),
      ...Object.keys(atlasMap),
      "troops",
      "items",
      "factions",
    ]);
    for (const table of tables) {
      const byId = new Map<string, { value: string; label: string; sublabel?: string; group?: string }>();
      for (const r of atlasMap[table] ?? []) {
        const name = recordDisplayName(r);
        byId.set(r.id, { value: r.id, label: name || r.id, sublabel: r.id, group: "Oyunun kendi" });
      }
      for (const r of data?.tables[table] ?? []) {
        const name = recordDisplayName(r);
        byId.set(r.id, { value: r.id, label: name || r.id, sublabel: r.id, group: "Proje" });
      }
      const schemaOfTable = data?.schemas.find((s) => s.table === table);
      if (schemaOfTable) {
        for (const d of Object.values(editor.created)) {
          if (d.table !== table) continue;
          const r = draftRecord(d, schemaOfTable);
          const name = recordDisplayName(r);
          byId.set(r.id, { value: r.id, label: `${name || r.id} (kaydedilmedi)`, sublabel: r.id, group: "Taslak" });
        }
      }
      map.set(table, Array.from(byId.values()));
    }
    return map;
  }, [data, atlasMap, editor.created]);

  const getRefOptions = useCallback(
    (table: string) => optionsByTable.get(table) ?? [],
    [optionsByTable],
  );

  const knownSets = useMemo(() => {
    const map = new Map<string, Set<string>>();
    for (const [table, options] of optionsByTable) {
      const prefix = data?.schemas.find((s) => s.table === table)?.idPrefix ?? "";
      const set = new Set<string>();
      for (const opt of options) {
        set.add(opt.value);
        for (const variant of refVariants(opt.value, prefix)) set.add(variant);
      }
      map.set(table, set);
    }
    return map;
  }, [optionsByTable, data]);

  const knownFor = useCallback(
    (table: string): Set<string> => knownSets.get(table) ?? new Set<string>(),
    [knownSets],
  );

  const idPrefixOf = useCallback(
    (table: string): string => data?.schemas.find((s) => s.table === table)?.idPrefix ?? "",
    [data],
  );

  const factionOptions = useMemo(() => getRefOptions("factions"), [getRefOptions]);
  const knownFactions = useMemo(() => {
    const ids = new Set<string>();
    for (const o of factionOptions) {
      ids.add(o.value);
      if (!o.value.startsWith("fac_")) ids.add(`fac_${o.value}`);
    }
    return ids;
  }, [factionOptions]);
  const troopOptions = useMemo(() => getRefOptions("troops"), [getRefOptions]);
  const troopIndexOptions = useMemo(() => {
    const byIndex = new Map<string, { value: string; label: string; sublabel?: string }>();
    for (const r of atlas.troops) {
      const idx = String(r.line);
      const name = recordDisplayName(r);
      byIndex.set(idx, { value: idx, label: `${r.id} — ${name || "?"}`, sublabel: `#${idx}` });
    }
    return Array.from(byIndex.values()).sort((a, b) => Number(a.value) - Number(b.value));
  }, [atlas.troops]);

  // --- effective display helpers -------------------------------------------
  const displayWithState = useCallback(
    (
      entry: WorkshopEntry,
      sf: WorkshopSchemaField,
      partName: string | undefined,
      state: EditorState,
    ): string => {
      const field = entry.record.fields.find((f) => f.name === sf.name);
      if (entry.isNative || entry.record.mode === "decompile") {
        return initialDisplay(field, sf, partName);
      }
      const cleared = state.cleared[entry.key] ?? {};
      if (cleared[sf.name]) {
        const base = baseRecordForEntry(entry);
        if (!base) return "";
        return initialDisplay(base.fields.find((f) => f.name === sf.name), sf, partName);
      }
      const draftKey = partName ? `${sf.name}.${partName}` : sf.name;
      const initial = initialDisplay(field, sf, partName);
      return state.values[entry.key]?.[draftKey] ?? initial;
    },
    [baseRecordForEntry],
  );

  const displayForEntry = useCallback(
    (entry: WorkshopEntry, sf: WorkshopSchemaField, partName?: string): string =>
      displayWithState(entry, sf, partName, editor),
    [displayWithState, editor],
  );

  /** Display helper for entries of another table (cross-table comparison). */
  const displayForEntryInTable = useCallback(
    (table: string, entry: WorkshopEntry, sf: WorkshopSchemaField, partName?: string): string => {
      if (table === activeTable) return displayForEntry(entry, sf, partName);
      const field = entry.record.fields.find((f) => f.name === sf.name);
      if (entry.isNative || entry.record.mode === "decompile") {
        return initialDisplay(field, sf, partName);
      }
      if (editor.cleared[entry.key]?.[sf.name]) {
        const ref = entry.record.mode === "override" ? entry.record.id : entry.record.like ?? null;
        const base = ref ? baseCache[`${table}:${ref}`] : null;
        if (base) return initialDisplay(base.fields.find((f) => f.name === sf.name), sf, partName);
        return initialDisplay(field, sf, partName);
      }
      const draftKey = partName ? `${sf.name}.${partName}` : sf.name;
      return editor.values[entry.key]?.[draftKey] ?? initialDisplay(field, sf, partName);
    },
    [activeTable, displayForEntry, editor, baseCache],
  );

  const displayForKey = useCallback(
    (entry: WorkshopEntry, draftKey: string): string => {
      if (!schema) return "";
      const sf = schema.fields.find((f) => f.name === draftKey || draftKey.startsWith(`${f.name}.`));
      if (!sf) return "";
      if (draftKey.includes(".")) {
        const part = draftKey.slice(draftKey.indexOf(".") + 1);
        return displayForEntry(entry, sf, part);
      }
      return displayForEntry(entry, sf);
    },
    [schema, displayForEntry],
  );

  // --- history-backed draft commands ---------------------------------------
  const editValue = useCallback(
    (entry: WorkshopEntry | null, draftKey: string, value: string, label: string) => {
      if (!entry || entry.isNative || entry.record.mode === "decompile" || !workspace) return;
      const key = entry.key;
      const pack = draftKey.includes(".") ? draftKey.slice(0, draftKey.indexOf(".")) : draftKey;
      const wasCleared = editorRef.current.cleared[key]?.[pack] === true;
      const before = displayForKey(entry, draftKey);
      if (before === value && !wasCleared) return;
      const cmd = createValueCommand<{
        key: string;
        draftKey: string;
        value: string;
        clearPack: string | null;
        clearState: boolean | null;
      }>({
        label,
        workshop: "kayit",
        before: {
          key,
          draftKey,
          value: before,
          clearPack: wasCleared ? pack : null,
          clearState: wasCleared ? true : null,
        },
        after: {
          key,
          draftKey,
          value,
          clearPack: wasCleared ? pack : null,
          clearState: wasCleared ? false : null,
        },
        apply: (p) => {
          setEditor((prev) => {
            const next = cloneEditorState(prev);
            const vals = { ...(next.values[p.key] ?? {}) };
            vals[p.draftKey] = p.value;
            next.values[p.key] = vals;
            if (p.clearPack !== null && p.clearState !== null) {
              const cl = { ...(next.cleared[p.key] ?? {}) };
              if (p.clearState) cl[p.clearPack] = true;
              else delete cl[p.clearPack];
              if (Object.keys(cl).length > 0) next.cleared[p.key] = cl;
              else delete next.cleared[p.key];
            }
            return next;
          });
        },
        coalesceKey: `kayit:${workspace}:${key}:${draftKey}`,
      });
      setSaveError(null);
      void historyExecute(cmd);
    },
    [workspace, historyExecute, displayForKey],
  );

  const toggleClear = useCallback(
    (entry: WorkshopEntry | null, fieldName: string, clear: boolean) => {
      if (!entry || entry.isNative || entry.draft || !workspace) return;
      const key = entry.key;
      const cmd = createValueCommand<{ key: string; field: string; clear: boolean }>({
        label: `${clear ? "Kalıtıma döndür" : "Kalıtıma dönüşü iptal"}: ${fieldName} · ${entry.record.id}`,
        workshop: "kayit",
        before: { key, field: fieldName, clear: !clear },
        after: { key, field: fieldName, clear },
        apply: (p) => {
          setEditor((prev) => {
            const next = cloneEditorState(prev);
            const cl = { ...(next.cleared[p.key] ?? {}) };
            if (p.clear) cl[p.field] = true;
            else delete cl[p.field];
            if (Object.keys(cl).length > 0) next.cleared[p.key] = cl;
            else delete next.cleared[p.key];
            return next;
          });
        },
      });
      setSaveError(null);
      void historyExecute(cmd);
    },
    [workspace, historyExecute],
  );

  const createDraft = useCallback(
    (creation: DraftCreation) => {
      if (!schema) return;
      const key = `draft:${Date.now()}:${Object.keys(editorRef.current.created).length}`;
      const draft: NewDraft = {
        key,
        id: creation.id,
        kind: schema.kind,
        table: schema.table,
        mode: creation.mode,
        like: creation.mode === "new" ? creation.like : null,
        file: creation.file,
        baseFields: creation.baseRecord ? creation.baseRecord.fields.map((f) => ({ ...f })) : [],
        seed: { ...creation.seed },
      };
      const payload = { draft, values: { ...creation.values } };
      const cmd = createValueCommand<typeof payload | null>({
        label: `Yeni taslak: ${draft.kind} ${draft.id}`,
        workshop: "kayit",
        before: null,
        after: payload,
        apply: (p) => {
          setEditor((prev) => {
            const next = cloneEditorState(prev);
            if (p) {
              next.created[p.draft.key] = p.draft;
              next.values[p.draft.key] = { ...p.values };
              delete next.cleared[p.draft.key];
            } else {
              delete next.created[key];
              delete next.values[key];
              delete next.cleared[key];
            }
            return next;
          });
        },
      });
      setDialog(null);
      void historyExecute(cmd).then((result) => {
        if (result.ok) {
          setSelectedKey(key);
          if (isSpecialTable(schema.table)) {
            setActiveTab(schema.table);
          } else {
            setActiveTab("raw");
            setRawTable(schema.table);
            setRawLegacy(false);
          }
          pushConsole(`ℹ Taslak oluşturuldu: ${draft.kind} ${draft.id} (${draft.file}) — Kaydet ile diske yazılır.`);
        }
      });
    },
    [schema, historyExecute, pushConsole],
  );

  const cancelDraft = useCallback(
    (draft: NewDraft) => {
      if (!workspace) return;
      const key = draft.key;
      const current = editorRef.current;
      if (!current.created[key]) return;
      const payload = {
        draft: current.created[key]!,
        values: { ...(current.values[key] ?? {}) },
        cleared: { ...(current.cleared[key] ?? {}) },
      };
      const cmd = createValueCommand<typeof payload | null>({
        label: `Taslağı iptal et: ${draft.kind} ${draft.id}`,
        workshop: "kayit",
        before: payload,
        after: null,
        apply: (p) => {
          setEditor((prev) => {
            const next = cloneEditorState(prev);
            if (p) {
              next.created[key] = p.draft;
              next.values[key] = { ...p.values };
              if (Object.keys(p.cleared).length > 0) next.cleared[key] = { ...p.cleared };
            } else {
              delete next.created[key];
              delete next.values[key];
              delete next.cleared[key];
            }
            return next;
          });
        },
      });
      setSaveError(null);
      void historyExecute(cmd);
    },
    [workspace, historyExecute],
  );

  // --- computed edits & dirty summary --------------------------------------
  const dirtyByKey = useMemo(() => {
    const map = new Map<string, ComputedEdits>();
    if (!schema) return map;
    for (const entry of entries) {
      if (entry.isNative || entry.record.mode === "decompile") {
        map.set(entry.key, EMPTY_COMPUTED);
        continue;
      }
      map.set(entry.key, computeEdits(entry.record, schema, entry.key, editor, entry.draft));
    }
    return map;
  }, [entries, schema, editor]);

  const entryIsDirty = useCallback(
    (entry: WorkshopEntry): boolean => {
      const c = dirtyByKey.get(entry.key);
      if (!c) return false;
      if (entry.draft) {
        return entry.draft.mode === "new" || c.edits.length > 0 || c.clears.length > 0;
      }
      return c.edits.length > 0 || c.clears.length > 0;
    },
    [dirtyByKey],
  );
  const dirtyEntries = useMemo(
    () => entries.filter((e) => entryIsDirty(e)),
    [entries, entryIsDirty],
  );
  const unsavedDrafts = Object.keys(editor.created).length;
  const selectedComputed = selectedEntry ? dirtyByKey.get(selectedEntry.key) ?? EMPTY_COMPUTED : EMPTY_COMPUTED;

  // Dirty records in every other table: keeps the exit guard honest across
  // all 27 tables when the user switches tabs and closes the panel.
  const otherTabDirtyCount = useMemo(() => {
    if (!data) return 0;
    let count = 0;
    for (const otherSchema of data.schemas) {
      const table = otherSchema.table;
      if (table === activeTable) continue;
      const otherEntries = buildEntriesForTable(
        otherSchema,
        table,
        (data.tables[table] ?? []) as TableRecord[],
        atlasMap[table] ?? [],
        editor.created,
      );
      for (const entry of otherEntries) {
        if (entry.isNative || entry.record.mode === "decompile") continue;
        if (!entry.draft && !editor.values[entry.key] && !editor.cleared[entry.key]) continue;
        const computed = computeEdits(entry.record, otherSchema, entry.key, editor, entry.draft);
        const dirty = entry.draft
          ? entry.draft.mode === "new" || computed.edits.length > 0 || computed.clears.length > 0
          : computed.edits.length > 0 || computed.clears.length > 0;
        if (dirty) count += 1;
      }
    }
    return count;
  }, [data, activeTable, editor, atlasMap]);

  const dupEntryKeys = useMemo(() => {
    const counts = new Map<string, string[]>();
    for (const e of entries) {
      if (e.isNative || e.draft) continue;
      const k = `${e.record.kind}.${e.record.id}`;
      const list = counts.get(k) ?? [];
      list.push(e.key);
      counts.set(k, list);
    }
    const out = new Set<string>();
    for (const keys of counts.values()) if (keys.length > 1) keys.forEach((k) => out.add(k));
    return out;
  }, [entries]);

  // Exit guard across every draft and unsaved edit (both form tabs).
  const dirtyRef = useRef(0);
  dirtyRef.current = dirtyEntries.length + unsavedDrafts + otherTabDirtyCount;
  const panelId = props.api.id;
  useEffect(() => {
    const unregister = registerGuard(async (reason, targetPanelId) => {
      if (dirtyRef.current === 0) return true;
      if (reason === "tab-close" && targetPanelId !== panelId) return true;
      if (reason === "photo-exit" || reason === "panel-open") return true;
      return dialogs.confirm(
        "Kayıt Atölyesi'nde kaydedilmemiş düzenlemeler/taslaklar var.\nAtılırlarsa bu değişiklikler silinecek. Yine de devam etmek istiyor musun?",
      );
    });
    return unregister;
  }, [registerGuard, panelId]);

  // --- save engine ----------------------------------------------------------
  const buildOpsForState = useCallback(
    (
      targets: WorkshopEntry[],
      state: EditorState,
    ): { ops: WorkshopChange[]; label: string; missing: string[] } => {
      const ops: WorkshopChange[] = [];
      const missing: string[] = [];
      if (!schema || !data) return { ops, label: "Kaydet", missing };
      const computedOf = (entry: WorkshopEntry): ComputedEdits =>
        entry.isNative || entry.record.mode === "decompile"
          ? EMPTY_COMPUTED
          : computeEdits(entry.record, schema, entry.key, state, entry.draft);
      const dirtyOf = (entry: WorkshopEntry, computed: ComputedEdits): boolean =>
        entry.draft
          ? entry.draft.mode === "new" || computed.edits.length > 0 || computed.clears.length > 0
          : computed.edits.length > 0 || computed.clears.length > 0;
      for (const entry of targets) {
        const computed = computedOf(entry);
        if (entry.draft) {
          if (entry.draft.mode === "override" && computed.edits.length === 0) continue;
          if (computed.missingRequired.length > 0) {
            missing.push(
              `${entry.record.kind}.${entry.record.id}: ${computed.missingRequired.join(", ")}`,
            );
            continue;
          }
          const draft = entry.draft;
          const expected = data.fileHashes[draft.file] ?? "absent";
          ops.push({
            op: "create",
            file: draft.file,
            expectedHash: expected,
            mode: draft.mode,
            kind: draft.kind,
            id: draft.id,
            like: draft.mode === "new" ? draft.like : null,
            fields: computed.edits.map((e) => ({ name: e.name, text: e.text })),
          });
          continue;
        }
        if (computed.edits.length === 0 && computed.clears.length === 0) continue;
        if (computed.missingRequired.length > 0) {
          missing.push(
            `${entry.record.kind}.${entry.record.id}: ${computed.missingRequired
              .map((f) => schema.fields.find((s) => s.name === f)?.name ?? f)
              .join(", ")}`,
          );
          continue;
        }
        {
          const hash = data.fileHashes[entry.record.file] ?? "absent";
          for (const field of computed.clears) {
            ops.push({
              op: "clear",
              file: entry.record.file,
              expectedHash: hash,
              mode: entry.record.mode === "override" ? "override" : "new",
              kind: entry.record.kind,
              id: entry.record.id,
              field,
            });
          }
          if (computed.edits.length > 0) {
            const fields: TableSaveFieldInput[] = computed.edits.map((e) => ({ name: e.name, text: e.text }));
            ops.push({
              op: "edit",
              file: entry.record.file,
              expectedHash: hash,
              mode: entry.record.mode === "override" ? "override" : "new",
              kind: entry.record.kind,
              id: entry.record.id,
              fields: fields.map((f) => ({ name: f.name, text: f.text })),
            });
          }
        }
      }
      const ids = targets.filter((e) => dirtyOf(e, computedOf(e)));
      const label =
        ids.length === 1
          ? `Kaydet: ${ids[0]?.record.kind}.${ids[0]?.record.id}`
          : `Tümünü kaydet (${ids.length} kayıt)`;
      return { ops, label, missing };
    },
    [schema, data],
  );

  const buildOps = useCallback(
    (targets: WorkshopEntry[]) => buildOpsForState(targets, editor),
    [buildOpsForState, editor],
  );

  const saveTargets = useCallback(
    async (targets: WorkshopEntry[]) => {
      if (!workspace || !data || saving) return;
      const dupTarget = targets.find((e) => dupEntryKeys.has(e.key));
      if (dupTarget) {
        setSaveError(`Çift tanım: ${dupTarget.record.kind}.${dupTarget.record.id} birden çok bildirimde geçiyor; kaydetme engellendi.`);
        return;
      }
      if (schema && activeTable !== "troops" && activeTable !== "items") {
        const invalid: string[] = [];
        for (const entry of targets) {
          if (entry.isNative || entry.record.mode === "decompile") continue;
          if (!entry.draft && !editor.values[entry.key] && !editor.cleared[entry.key]) continue;
          const errs = validateRecordInputs(schema, activeTable, (sf, part) => displayForEntry(entry, sf, part));
          if (errs.length > 0) invalid.push(`${entry.record.kind}.${entry.record.id}: ${errs[0]!.text}`);
        }
        if (invalid.length > 0) {
          setSaveError(`Doğrulama hatası — ${invalid.join("; ")}`);
          return;
        }
      }
      const { ops, label, missing } = buildOps(targets);
      if (missing.length > 0) {
        setSaveError(`Zorunlu alanlar eksik — ${missing.join("; ")}`);
        return;
      }
      if (ops.length === 0) return;
      setSaving(true);
      setSaveError(null);
      const savedEntries = targets.filter((e) => entryIsDirty(e));
      const cmd = new SaveRecordsWorkshopCommand({
        label,
        root: workspace,
        ops,
        reason: ops.length === 1 && ops[0]?.op === "create" ? "Yeni kayıt" : "Kaydet",
        apply: tableApplyChanges,
        meta: { paths: Array.from(new Set(ops.map((o) => resolveProjectFile(o.file, workspace)))) },
        onAfter: async () => {
          await afterDiskRef.current();
        },
        onWarnings: (warnings) => {
          for (const w of warnings) pushConsole(`⚠ Kayıt Atölyesi: ${w}`);
        },
      });
      try {
        const result = await historyExecute(cmd);
        if (result.ok) {
          const keys = savedEntries.map((e) => e.key);
          setEditor((prev) => {
            const next = cloneEditorState(prev);
            for (const k of keys) {
              delete next.values[k];
              delete next.cleared[k];
              delete next.created[k];
            }
            return next;
          });
          const first = savedEntries[0];
          if (first) {
            setPendingSelect({
              kind: first.draft ? first.draft.kind : first.record.kind,
              id: first.draft ? first.draft.id : first.record.id,
            });
          }
          historyMarkSaved(label);
          const res = cmd.getLastResult();
          const fileCount = res?.files.filter((f) => f.changed).length ?? 0;
          pushConsole(`✔ Kayıt Atölyesi: ${label} — ${fileCount} dosya yazıldı (${ops.length} işlem).`);
        } else {
          const msg = result.error?.message ?? "Kaydetme başarısız";
          setSaveError(msg);
          pushConsole(`✖ Kayıt Atölyesi kaydedilemedi: ${msg}`);
        }
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : String(e);
        setSaveError(msg);
        pushConsole(`✖ Kayıt Atölyesi kaydedilemedi: ${msg}`);
      } finally {
        setSaving(false);
      }
    },
    [
      workspace,
      data,
      saving,
      buildOps,
      entryIsDirty,
      historyExecute,
      historyMarkSaved,
      pushConsole,
      editValue,
      displayForKey,
      schema,
      activeTable,
      displayForEntry,
      dupEntryKeys,
      editor,
    ],
  );

  const saveSelected = useCallback(() => {
    if (!selectedEntry) return;
    if (selectedEntry.isNative || selectedEntry.draft === null && selectedEntry.record.mode === "decompile") return;
    void saveTargets([selectedEntry]);
  }, [selectedEntry, saveTargets]);

  const saveAll = useCallback(() => {
    void saveTargets(dirtyEntries);
  }, [dirtyEntries, saveTargets]);

  // --- S09: lifecycle, bulk edit and compare support -----------------------
  const lifecycleCtx = useMemo(
    () => ({ coreProject: !!data?.coreProject, atlasFound: !!data?.atlasFound }),
    [data],
  );
  const selectedDeleteEligibility = useMemo(
    () => canDeleteNewRecord(selectedEntry, lifecycleCtx),
    [selectedEntry, lifecycleCtx],
  );
  const selectedRevertEligibility = useMemo(
    () => canRevertOverride(selectedEntry, lifecycleCtx),
    [selectedEntry, lifecycleCtx],
  );

  const editableEntries = useMemo(
    () => entries.filter((e) => !e.isNative && e.record.mode !== "decompile"),
    [entries],
  );

  const bulkTargetFor = useCallback(
    (entry: WorkshopEntry): BulkTarget => ({
      key: entry.key,
      id: entry.record.id,
      isDraft: entry.draft !== null,
      display: (sf, part) => displayForEntry(entry, sf, part),
      canReadField: (sf) => {
        if (entry.isNative || entry.record.mode === "decompile" || entry.draft) return true;
        if (!editor.cleared[entry.key]?.[sf.name]) return true;
        return baseRecordForEntry(entry) !== null;
      },
    }),
    [displayForEntry, editor, baseRecordForEntry],
  );
  const bulkTargetsSelected = useMemo(
    () => editableEntries.filter((e) => bulkSelection.has(e.key)).map(bulkTargetFor),
    [editableEntries, bulkSelection, bulkTargetFor],
  );
  const bulkAllTargets = useMemo(() => editableEntries.map(bulkTargetFor), [editableEntries, bulkTargetFor]);
  const bulkSourceTargets = useMemo(() => entries.map(bulkTargetFor), [entries, bulkTargetFor]);
  const bulkSourceOptions = useMemo(
    () =>
      entries.map((entry) => {
        const r = entry.record;
        return {
          value: entry.key,
          label: r.id,
          sublabel: `${recordDisplayName(r) || r.kind} · ${entryModeLabel(entry)}`,
          group: entry.isNative ? "Native" : entry.draft ? "Taslak" : "Proje",
        };
      }),
    [entries],
  );
  const readOnlyNativeCount = useMemo(() => entries.filter((e) => e.isNative).length, [entries]);

  // Prune multi-selection / pins when records reload or disappear.
  useEffect(() => {
    const valid = new Set(editableEntries.map((e) => e.key));
    setBulkSelection((prev) => {
      let changed = false;
      const next = new Set<string>();
      for (const k of prev) {
        if (valid.has(k)) next.add(k);
        else changed = true;
      }
      return changed ? next : prev;
    });
    setPinnedA((prev) =>
      prev && prev.startsWith(`${activeTable}${COMPARE_SEP}`) &&
      !entries.some((e) => compareOptionValue(activeTable, e.key) === prev)
        ? null
        : prev,
    );
    setPinnedB((prev) =>
      prev && prev.startsWith(`${activeTable}${COMPARE_SEP}`) &&
      !entries.some((e) => compareOptionValue(activeTable, e.key) === prev)
        ? null
        : prev,
    );
  }, [editableEntries, activeTable, entries]);

  // Whole-project compare options: active table entries (incl. Native) first,
  // then project records / drafts of the other 26 tables grouped by table.
  const sideOptions = useMemo<SearchSelectOption[]>(() => {
    if (!data) return [];
    const out: SearchSelectOption[] = [];
    const pushTable = (tableSchema: WorkshopSchema, tableEntries: WorkshopEntry[], active: boolean) => {
      const meta = getTableMeta(tableSchema.table);
      for (const entry of tableEntries) {
        if (!active && entry.isNative) continue;
        const r = entry.record;
        out.push({
          value: compareOptionValue(tableSchema.table, entry.key),
          label: r.id,
          sublabel: `${recordDisplayName(r) || r.kind} · ${entryModeLabel(entry)}${
            tableSchema.table !== activeTable ? ` · ${tableSchema.table}` : ""
          }`,
          group: active
            ? entry.isNative
              ? `Native · ${meta.recordLabel}`
              : entry.draft
                ? `Taslak · ${meta.recordLabel}`
                : `Proje · ${meta.recordLabel}`
            : `Diğer tablo · ${tableSchema.table}`,
        });
      }
    };
    const activeSchema = data.schemas.find((s) => s.table === activeTable);
    if (activeSchema) pushTable(activeSchema, entries, true);
    for (const s of data.schemas) {
      if (s.table === activeTable) continue;
      const project = (data.tables[s.table] ?? []) as TableRecord[];
      const tableEntries = buildEntriesForTable(s, s.table, project, [], editor.created);
      pushTable(s, tableEntries, false);
    }
    return out;
  }, [data, activeTable, entries, editor.created]);

  const resolveCompareSide = useCallback(
    (value: string): CompareSide | null => {
      if (!data) return null;
      const sep = value.indexOf(COMPARE_SEP);
      if (sep < 0) return null;
      const table = value.slice(0, sep);
      const entryKey = value.slice(sep + COMPARE_SEP.length);
      const tableSchema = data.schemas.find((s) => s.table === table);
      if (!tableSchema) return null;
      let entry: WorkshopEntry | undefined;
      if (table === activeTable) {
        entry = entries.find((e) => e.key === entryKey);
      } else {
        const project = (data.tables[table] ?? []) as TableRecord[];
        const tableEntries = buildEntriesForTable(tableSchema, table, project, [], editor.created);
        entry = tableEntries.find((e) => e.key === entryKey);
      }
      if (!entry) return null;
      const found = entry;
      return buildCompareSide({
        entryKey: found.key,
        table,
        schema: tableSchema,
        meta: getTableMeta(table),
        record: found.record,
        isNative: found.isNative,
        isDraft: found.draft !== null,
        display: (sf, part) =>
          table === activeTable
            ? displayForEntry(found, sf, part)
            : displayForEntryInTable(table, found, sf, part),
        fieldWritten: (sf) => found.record.fields.find((f) => f.name === sf.name)?.written === true,
        fieldCleared: (sf) => editor.cleared[found.key]?.[sf.name] === true,
        fieldDirty: (sf) => {
          const vals = editor.values[found.key];
          if (vals && Object.keys(vals).some((k) => k === sf.name || k.startsWith(`${sf.name}.`))) return true;
          return editor.cleared[found.key]?.[sf.name] === true;
        },
      });
    },
    [data, activeTable, entries, editor, displayForEntry, displayForEntryInTable],
  );

  const loadCompareBaseSide = useCallback(
    async (table: string, baseRef: string): Promise<CompareSide | null> => {
      if (!workspace || !data || !inTauri) return null;
      const tableSchema = data.schemas.find((s) => s.table === table);
      if (!tableSchema) return null;
      const rec = await tableBaseRecord(workspace, table, baseRef);
      return buildCompareSide({
        entryKey: `base:${table}:${baseRef}`,
        table,
        schema: tableSchema,
        meta: getTableMeta(table),
        record: rec,
        isNative: true,
        isDraft: false,
        display: (sf, part) => initialDisplay(rec.fields.find((f) => f.name === sf.name), sf, part),
        fieldWritten: () => false,
      });
    },
    [workspace, data, inTauri],
  );

  const openCompare = useCallback(
    (overrideA?: string | null, overrideB?: string | null) => {
      const valid = new Set(sideOptions.map((o) => o.value));
      const currentVal =
        selectedEntry && activeTable ? compareOptionValue(activeTable, selectedEntry.key) : null;
      let a = overrideA ?? pinnedA ?? (currentVal && valid.has(currentVal) ? currentVal : null);
      if (!a || !valid.has(a)) a = sideOptions[0]?.value ?? null;
      let b = overrideB ?? pinnedB ?? null;
      if (b && (!valid.has(b) || b === a)) b = null;
      if (!b) {
        const activeVals = sideOptions
          .filter((o) => o.value.startsWith(`${activeTable}${COMPARE_SEP}`))
          .map((o) => o.value);
        const idx = activeVals.indexOf(a ?? "");
        b =
          activeVals[idx + 1] ??
          activeVals.find((v) => v !== a) ??
          sideOptions.find((o) => o.value !== a)?.value ??
          a;
      }
      setCompareInitialA(a);
      setCompareInitialB(b);
      setCompareOpen(true);
      setRowMenu(null);
    },
    [selectedEntry, activeTable, sideOptions, pinnedA, pinnedB],
  );

  const applyDraftChanges = useCallback(
    async (changes: BulkChange[], label: string): Promise<boolean> => {
      if (!workspace || changes.length === 0) return false;
      const before = cloneEditorState(editorRef.current);
      const after = applyBulkChangesToState(before, changes);
      const cmd = createValueCommand<EditorState>({
        label,
        workshop: "kayit",
        before,
        after,
        apply: (p) => {
          setEditor(cloneEditorState(p));
        },
      });
      setSaveError(null);
      try {
        const result = await historyExecute(cmd);
        if (!result.ok) {
          const msg = result.error?.message ?? "İşlem uygulanamadı";
          setSaveError(msg);
          pushConsole(`✖ Kayıt Atölyesi: ${msg}`);
          return false;
        }
        pushConsole(
          `✔ Kayıt Atölyesi: ${label} — ${changes.length} alan taslağa uygulandı (Kaydet'e kadar diske yazılmaz).`,
        );
        return true;
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : String(e);
        setSaveError(msg);
        pushConsole(`✖ Kayıt Atölyesi: ${msg}`);
        return false;
      }
    },
    [workspace, historyExecute, pushConsole],
  );

  const applyAndSaveChanges = useCallback(
    async (changes: BulkChange[], summary: string): Promise<boolean> => {
      if (!workspace || !data || !schema || saving || changes.length === 0) return false;
      const keys = new Set(changes.map((c) => c.entryKey));
      const targets = editableEntries.filter((e) => keys.has(e.key));
      if (targets.length === 0) {
        setSaveError("Uygulanacak düzenlenebilir kayıt yok.");
        return false;
      }
      const dupTarget = targets.find((e) => dupEntryKeys.has(e.key));
      if (dupTarget) {
        setSaveError(
          `Çift tanım: ${dupTarget.record.kind}.${dupTarget.record.id} birden çok bildirimde geçiyor; kaydetme engellendi.`,
        );
        return false;
      }
      const before = cloneEditorState(editorRef.current);
      const afterState = applyBulkChangesToState(before, changes);
      if (schema && activeTable !== "troops" && activeTable !== "items") {
        const invalid: string[] = [];
        for (const entry of targets) {
          const errs = validateRecordInputs(schema, activeTable, (sf, part) =>
            displayWithState(entry, sf, part, afterState),
          );
          if (errs.length > 0) invalid.push(`${entry.record.kind}.${entry.record.id}: ${errs[0]!.text}`);
        }
        if (invalid.length > 0) {
          setSaveError(`Doğrulama hatası — ${invalid.join("; ")}`);
          return false;
        }
      }
      const { ops, missing } = buildOpsForState(targets, afterState);
      if (missing.length > 0) {
        setSaveError(`Zorunlu alanlar eksik — ${missing.join("; ")}`);
        return false;
      }
      if (ops.length === 0) return false;
      const ok = await dialogs.confirm(
        `${summary}\n${changes.length} alan değişikliği ${targets.length} kayda uygulanıp diske yazılacak.\n` +
          "Önce .uw-studio/backups/kayit/ altına yedek alınır; hata halinde dosyalar değişmez, Ctrl+Z ile geri alınabilir.\nDevam edilsin mi?",
      );
      if (!ok) return false;
      setSaving(true);
      setSaveError(null);
      const cmd = new SaveRecordsWorkshopCommand({
        label: summary,
        root: workspace,
        ops,
        reason: "Toplu düzenleme",
        apply: tableApplyChanges,
        meta: { paths: Array.from(new Set(ops.map((o) => resolveProjectFile(o.file, workspace)))) },
        onAfter: async () => {
          await afterDiskRef.current();
        },
        onWarnings: (warnings) => {
          for (const w of warnings) pushConsole(`⚠ Kayıt Atölyesi: ${w}`);
        },
      });
      try {
        const result = await historyExecute(cmd);
        if (result.ok) {
          const targetKeys = targets.map((e) => e.key);
          setEditor((prev) => {
            const next = cloneEditorState(prev);
            for (const k of targetKeys) {
              delete next.values[k];
              delete next.cleared[k];
              delete next.created[k];
            }
            return next;
          });
          historyMarkSaved(summary);
          const res = cmd.getLastResult();
          const fileCount = res?.files.filter((f) => f.changed).length ?? 0;
          pushConsole(
            `✔ Kayıt Atölyesi: ${summary} — ${fileCount} dosya yazıldı (${ops.length} işlem, yedek alındı; Ctrl+Z geri alır).`,
          );
          return true;
        }
        const msg = result.error?.message ?? "Kaydetme başarısız";
        setSaveError(msg);
        pushConsole(`✖ Kayıt Atölyesi kaydedilemedi: ${msg}`);
        return false;
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : String(e);
        setSaveError(msg);
        pushConsole(`✖ Kayıt Atölyesi kaydedilemedi: ${msg}`);
        return false;
      } finally {
        setSaving(false);
      }
    },
    [
      workspace,
      data,
      schema,
      saving,
      editableEntries,
      dupEntryKeys,
      activeTable,
      buildOpsForState,
      displayWithState,
      historyExecute,
      historyMarkSaved,
      pushConsole,
    ],
  );

  const removeRecord = useCallback(
    async (entry: WorkshopEntry, mode: "delete" | "revert_override"): Promise<void> => {
      if (!workspace || !data || saving) return;
      setRowMenu(null);
      const eligibility =
        mode === "delete" ? canDeleteNewRecord(entry, lifecycleCtx) : canRevertOverride(entry, lifecycleCtx);
      if (!eligibility.ok) {
        setSaveError(eligibility.reason);
        return;
      }
      const record = entry.record;
      const confirmed = await dialogs.confirm(
        mode === "delete" ? deleteConfirmMessage(record) : revertConfirmMessage(record),
      );
      if (!confirmed) return;
      const expectedHash = data.fileHashes[record.file] ?? "absent";
      const op =
        mode === "delete"
          ? buildDeleteNewOp(record, expectedHash)
          : buildRevertOverrideOp(record, expectedHash);
      const label =
        mode === "delete"
          ? `Kaydı sil: ${record.kind}.${record.id}`
          : `Override'ı geri al: ${record.kind}.${record.id}`;
      const reason = mode === "delete" ? "Kaydı sil" : "Override'ı geri al";
      setSaving(true);
      setSaveError(null);
      const cmd = new SaveRecordsWorkshopCommand({
        label,
        root: workspace,
        ops: [op],
        reason,
        apply: tableApplyChanges,
        meta: { paths: [resolveProjectFile(record.file, workspace)] },
        onAfter: async () => {
          await afterDiskRef.current();
        },
        onWarnings: (warnings) => {
          for (const w of warnings) pushConsole(`⚠ Kayıt Atölyesi: ${w}`);
        },
      });
      try {
        const result = await historyExecute(cmd);
        if (result.ok) {
          setEditor((prev) => {
            const next = cloneEditorState(prev);
            delete next.values[entry.key];
            delete next.cleared[entry.key];
            delete next.created[entry.key];
            return next;
          });
          setPendingSelect(null);
          historyMarkSaved(label);
          const res = cmd.getLastResult();
          const fileCount = res?.files.filter((f) => f.changed).length ?? 0;
          pushConsole(
            `✔ Kayıt Atölyesi: ${label} — ${fileCount} dosya yazıldı (yedek alındı; Ctrl+Z ile geri alınabilir).`,
          );
        } else {
          const msg = result.error?.message ?? "İşlem başarısız";
          setSaveError(msg);
          pushConsole(`✖ Kayıt Atölyesi: ${msg}`);
        }
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : String(e);
        setSaveError(msg);
        pushConsole(`✖ Kayıt Atölyesi: ${msg}`);
      } finally {
        setSaving(false);
      }
    },
    [workspace, data, saving, lifecycleCtx, historyExecute, historyMarkSaved, pushConsole],
  );

  const openBulkFromItem = useCallback(
    (itemId: string, mode: "replace" | "remove") => {
      if (!data) return;
      const troopSchema = data.schemas.find((s) => s.table === "troops");
      if (!troopSchema) return;
      const projectTroopsTable = (data.tables.troops ?? []) as TableRecord[];
      const troopEntries = buildEntriesForTable(
        troopSchema,
        "troops",
        projectTroopsTable,
        atlasMap.troops ?? [],
        editor.created,
      );
      const invSf = troopSchema.fields.find((f) => f.name === "inventory");
      const inventoryText = (entry: WorkshopEntry): string => {
        const field = entry.record.fields.find((f) => f.name === "inventory");
        if (!invSf) return "";
        if (entry.isNative) return initialDisplay(field, invSf);
        if (editor.cleared[entry.key]?.inventory) {
          const ref = entry.record.mode === "override" ? entry.record.id : entry.record.like ?? null;
          const base = ref ? baseCache[`troops:${ref}`] : null;
          return base
            ? initialDisplay(base.fields.find((f) => f.name === "inventory"), invSf)
            : initialDisplay(field, invSf);
        }
        return editor.values[entry.key]?.inventory ?? initialDisplay(field, invSf);
      };
      const keys = troopEntries
        .filter(
          (entry) =>
            !entry.isNative &&
            entry.record.mode !== "decompile" &&
            parseRefListFromText(inventoryText(entry)).some((id) => refsEqual(id, itemId, "itm_")),
        )
        .map((entry) => entry.key);
      setActiveTab("troops");
      setFilter("");
      setFactionFilter("");
      setTypeFilter("");
      setSaveError(null);
      setRowMenu(null);
      setCompareOpen(false);
      setPinnedA(null);
      setPinnedB(null);
      setBulkSelection(new Set(keys));
      setBulkOpen(true);
      setBulkPreset(
        mode === "replace"
          ? { op: "replace_ref", fieldKey: "inventory", oldId: itemId }
          : { op: "list", field: "inventory", action: "remove", value: itemId },
      );
      setBulkPresetId((n) => n + 1);
      bulkAnchorRef.current = null;
      pushConsole(
        mode === "replace"
          ? `ℹ Toplu düzenleme: "${itemId}" eşyasını kullanan ${keys.length} proje birliği seçildi — yeni hedefi seçin.`
          : `ℹ Toplu düzenleme: "${itemId}" eşyası ${keys.length} proje birliğinin envanterinden çıkarılacak.`,
      );
    },
    [data, atlasMap, editor, baseCache, pushConsole],
  );

  // --- filtered list --------------------------------------------------------
  const filteredEntries = useMemo(() => {
    if (!schema) return [];
    const needle = trLower(filter.trim());
    return entries.filter((entry) => {
      if (onlyWritten && entry.isNative) return false;
      if (activeTable === "items") {
        const flagsSf = schema.fields.find((f) => f.name === "item_flags");
        const soldSf = schema.fields.find((f) => f.name === "sold_in");
        const typeName = flagsSf ? itemTypeOfNames(displayForEntry(entry, flagsSf)) : "";
        if (typeFilter && typeName !== typeFilter) return false;
        if (factionFilter) {
          const sold = soldSf ? parseRefListFromText(displayForEntry(entry, soldSf)) : [];
          if (!sold.some((id) => refsEqual(id, factionFilter, idPrefixOf("factions")))) return false;
        }
        if (!needle) return true;
        const idText = trLower(`${entry.record.kind} ${entry.record.id}`);
        if (idText.includes(needle)) return true;
        const nameSf = schema.fields.find((f) => f.name === "name");
        const name = nameSf ? trLower(displayForEntry(entry, nameSf)) : "";
        const typeLabel = trLower(itemTypeLabel(typeName));
        const flagsRaw = trLower(typeName);
        return (
          name.includes(needle) ||
          typeLabel.includes(needle) ||
          flagsRaw.includes(needle) ||
          typeName.includes(needle)
        );
      }
      if (activeTable === "parties" && typeFilter && entry.record.kind !== typeFilter) return false;
      if (factionFilter) {
        const sf = schema.fields.find((f) => f.name === "faction");
        if (!sf) return false;
        const value = displayForEntry(entry, sf);
        if (!refsEqual(value, factionFilter, idPrefixOf("factions"))) return false;
      }
      if (!needle) return true;
      const idText = trLower(`${entry.record.kind} ${entry.record.id}`);
      if (idText.includes(needle)) return true;
      const meta = getTableMeta(activeTable);
      const searchFields = Array.from(
        new Set([
          ...meta.searchFields,
          ...schema.fields.filter((f) => f.ty === "text").map((f) => f.name),
        ]),
      );
      for (const fieldName of searchFields) {
        const sf = schema.fields.find((f) => f.name === fieldName);
        if (!sf) continue;
        if (trLower(displayForEntry(entry, sf)).includes(needle)) return true;
      }
      const factionSf = schema.fields.find((f) => f.name === "faction");
      if (factionSf && trLower(displayForEntry(entry, factionSf)).includes(needle)) return true;
      return false;
    });
  }, [entries, schema, activeTable, filter, factionFilter, typeFilter, onlyWritten, displayForEntry, idPrefixOf]);

  // --- S09: multi-selection, context menu and table interaction resets ----
  const canEditEntry = useCallback(
    (entry: WorkshopEntry) => !entry.isNative && entry.record.mode !== "decompile",
    [],
  );
  const enterBulkMode = useCallback(() => {
    if (!schema) return;
    setBulkOpen(true);
    setBulkPreset(null);
    setRowMenu(null);
    setBulkSelection((prev) => {
      if (prev.size > 0) return prev;
      if (selectedEntry && canEditEntry(selectedEntry)) return new Set([selectedEntry.key]);
      return prev;
    });
  }, [schema, selectedEntry, canEditEntry]);
  const exitBulkMode = useCallback(() => {
    setBulkOpen(false);
    setBulkPreset(null);
    setRowMenu(null);
  }, []);
  const toggleBulkKey = useCallback(
    (key: string, opts?: { shift?: boolean }) => {
      const order = filteredEntries.filter(canEditEntry).map((e) => e.key);
      setBulkSelection((prev) => {
        const next = new Set(prev);
        const anchor = bulkAnchorRef.current;
        if (opts?.shift && anchor && order.includes(anchor) && order.includes(key)) {
          const a = order.indexOf(anchor);
          const b = order.indexOf(key);
          const lo = Math.min(a, b);
          const hi = Math.max(a, b);
          const shouldAdd = !next.has(key);
          for (let i = lo; i <= hi; i += 1) {
            const k = order[i]!;
            if (shouldAdd) next.add(k);
            else next.delete(k);
          }
        } else if (next.has(key)) {
          next.delete(key);
        } else {
          next.add(key);
        }
        bulkAnchorRef.current = key;
        return next;
      });
    },
    [filteredEntries, canEditEntry],
  );
  const selectAllBulk = useCallback(() => {
    setBulkSelection(new Set(editableEntries.map((e) => e.key)));
    bulkAnchorRef.current = null;
  }, [editableEntries]);
  const clearBulkSelection = useCallback(() => {
    setBulkSelection(new Set());
    bulkAnchorRef.current = null;
  }, []);

  const resetTableInteractions = useCallback(() => {
    setBulkOpen(false);
    setBulkPreset(null);
    setBulkSelection(new Set());
    bulkAnchorRef.current = null;
    setPinnedA(null);
    setPinnedB(null);
    setCompareOpen(false);
    setCompareInitialA(null);
    setCompareInitialB(null);
    setRowMenu(null);
  }, []);

  useEffect(() => {
    if (!rowMenu) return;
    const close = () => setRowMenu(null);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    window.addEventListener("resize", close);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("resize", close);
      window.removeEventListener("keydown", onKey);
    };
  }, [rowMenu]);

  const rowMenuEntry = rowMenu ? entries.find((e) => e.key === rowMenu.key) ?? null : null;
  const rowMenuDeleteEligibility = rowMenuEntry
    ? canDeleteNewRecord(rowMenuEntry, lifecycleCtx)
    : { ok: false, reason: "" };
  const rowMenuRevertEligibility = rowMenuEntry
    ? canRevertOverride(rowMenuEntry, lifecycleCtx)
    : { ok: false, reason: "" };

  const itemTypeFilterOptions = useMemo(() => {
    const itemSchema = data?.schemas.find((s) => s.table === "items");
    const flags = itemSchema?.fields.find((f) => f.name === "item_flags");
    if (!flags) return [];
    const idx = flags.enums.findIndex((e) => e.prefix.includes("type_"));
    if (idx < 0) return [];
    const seen = new Set<string>();
    const options = enumOptionNames(flags, idx)
      .filter((name) => (seen.has(name) ? false : (seen.add(name), true)))
      .map((name) => ({ value: name, label: itemTypeLabel(name), sublabel: name }));
    return options;
  }, [data]);

  const partiesKindOptions = useMemo(() => {
    const set = new Set<string>();
    for (const e of entries) set.add(e.record.kind);
    return Array.from(set).sort((a, b) => a.localeCompare(b, "tr"));
  }, [entries]);

  // --- warnings for selected entry -----------------------------------------
  const selectedWarnings = useMemo<WarningItem[]>(() => {
    if (!selectedEntry || !schema) return [];
    const sfOf = (name: string) => schema.fields.find((f) => f.name === name);
    if (activeTable === "items") {
      const flagsSf = sfOf("item_flags");
      const soldSf = sfOf("sold_in");
      const meshesSf = sfOf("meshes");
      return itemWarnings({
        flagsText: flagsSf ? displayForEntry(selectedEntry, flagsSf) : "",
        soldIn: soldSf ? parseRefListFromText(displayForEntry(selectedEntry, soldSf)) : [],
        meshes: meshesSf ? parseTupleRowsFromText(displayForEntry(selectedEntry, meshesSf)) : [],
        knownFactions,
      });
    }
    if (activeTable !== "troops") {
      const meta = getTableMeta(activeTable);
      const out = schemaRecordWarnings({
        table: activeTable,
        schema,
        meta,
        recordId: selectedEntry.record.id,
        draftLike: selectedEntry.draft?.like ?? selectedEntry.record.like ?? null,
        isOverride: selectedEntry.draft?.mode === "override" || selectedEntry.record.mode === "override",
        display: (sf, part) => displayForEntry(selectedEntry, sf, part),
        known: knownFor,
        idPrefixOf,
        meshKnown:
          activeTable === "scene_props"
            ? (mesh) =>
                brfIndex.meshToBrf.has(mesh)
                  ? true
                  : brfIndex.files.length === 0 || brfIndex.loading
                    ? null
                    : false
            : undefined,
        knownTroopIndexes: new Set(atlas.troops.map((r) => r.line)),
      });
      // The record layer's same_shape keeps list lengths of like/override
      // bases; changing a list's row count can be refused at save/build.
      const computed = dirtyByKey.get(selectedEntry.key) ?? EMPTY_COMPUTED;
      const hasBase =
        selectedEntry.record.mode === "override" ||
        (selectedEntry.record.mode === "new" && selectedEntry.record.like !== null);
      const warnShape = (fieldName: string, extra: string) => {
        if (out.some((w) => w.field === fieldName && w.text.includes("same_shape"))) return;
        out.push({
          field: fieldName,
          text: `Kayıt katmanı (same_shape) bu alanda ${extra} değişimini like/override tabanında E0218 ile reddedebilir; like none taslakta çalışır (engellemez, kaydetmede denenir).`,
        });
      };
      if (hasBase && computed.edits.some((e) => e.name === "stacks") && activeTable === "party_templates") {
        warnShape("stacks", "ham stacks listesi");
      }
      if (hasBase) {
        const baseRec = baseRecordForEntry(selectedEntry);
        for (const edit of computed.edits) {
          const sf = schema.fields.find((f) => f.name === edit.name);
          if (!sf || !(sf.ty.startsWith("list:") || sf.ty === "raw")) continue;
          if (edit.name === "stacks" && activeTable === "party_templates") continue;
          const beforeText = selectedEntry.draft
            ? initialDisplay(selectedEntry.record.fields.find((f) => f.name === sf.name), sf)
            : baseRec
              ? initialDisplay(baseRec.fields.find((f) => f.name === sf.name), sf)
              : null;
          if (beforeText === null) continue;
          if (listItemCount(sf.ty, beforeText) !== listItemCount(sf.ty, edit.text)) {
            warnShape(edit.name, "liste satır sayısı");
          }
        }
      }
      return out;
    }
    const invSf = sfOf("inventory");
    const flagsSf = sfOf("troop_flags");
    const attrsSf = sfOf("attributes");
    const factionSf = sfOf("faction");
    const inventoryIds = invSf ? parseRefListFromText(displayForEntry(selectedEntry, invSf)) : [];
    const flagsText = flagsSf ? displayForEntry(selectedEntry, flagsSf) : "";
    const attributes: Record<string, string> = {};
    if (attrsSf) {
      for (const p of attrsSf.parts) attributes[p.name] = displayForEntry(selectedEntry, attrsSf, p.name);
    }
    const upgrades = new Map<string, string[]>();
    for (const entry of entries) {
      if (entry.isNative) continue;
      const u1 = sfOf("upgrade_1");
      const u2 = sfOf("upgrade_2");
      const targets: string[] = [];
      for (const sf of [u1, u2]) {
        if (!sf) continue;
        const val = displayForEntry(entry, sf).trim().replace(/^.*\./, "");
        if (val && val !== "none" && val !== "0") targets.push(val);
      }
      upgrades.set(entry.record.id, targets);
    }
    const factionId = factionSf ? displayForEntry(selectedEntry, factionSf).trim().replace(/^.*\./, "") : "";
    const out = troopWarnings({
      recordId: selectedEntry.record.id,
      flagsText,
      inventoryIds,
      attributes,
      upgrades,
      itemsById,
      knownTroops,
      knownFactions,
      factionId,
      itemTypeLabel: (t) => t,
      flagNames: [],
    });
    // Upgrade target existence warnings.
    for (const fieldName of ["upgrade_1", "upgrade_2"]) {
      const sf = sfOf(fieldName);
      if (!sf) continue;
      const val = displayForEntry(selectedEntry, sf).trim().replace(/^.*\./, "");
      if (val && val !== "none" && val !== "0" && !knownTroops.has(val)) {
        out.push({ field: fieldName, text: `Terfi hedefi bulunamadı: ${val} (kırık referans).` });
      }
    }
    return out;
  }, [
    selectedEntry,
    schema,
    activeTable,
    displayForEntry,
    entries,
    itemsById,
    knownTroops,
    knownFactions,
    knownFor,
    idPrefixOf,
    brfIndex,
    atlas.troops,
    dirtyByKey,
    baseRecordForEntry,
  ]);
  const invSf = schema?.fields.find((f) => f.name === "inventory");
  const selectedInventoryIds =
    selectedEntry && invSf ? parseRefListFromText(displayForEntry(selectedEntry, invSf)) : [];
  const inventoryText = selectedEntry && invSf ? displayForEntry(selectedEntry, invSf) : "[]";
  const editInventory = (nextText: string, label: string) => {
    if (!selectedEntry || !invSf) return;
    editValue(selectedEntry, "inventory", nextText, `Envanter ${label}: ${selectedEntry.record.id}`);
  };

  const selectTroopById = useCallback(
    (id: string) => {
      const match = entries.find((e) => !e.draft && e.record.id === id) ?? entries.find((e) => e.record.id === id);
      if (match) {
        setSelectedKey(match.key);
        setActiveTab("troops");
      }
    },
    [entries],
  );

  // --- S07 item relations: usage, template refs, text hits, preview ---------
  const selectedItemId = activeTable === "items" ? selectedEntry?.record.id ?? null : null;

  useEffect(() => {
    setItemPreviewIndex(null);
  }, [activeTab, selectedKey]);

  const itemTroopUsage = useMemo<ItemTroopUse[]>(() => {
    const troopSchema = data?.schemas.find((s) => s.table === "troops");
    const invField = troopSchema?.fields.find((f) => f.name === "inventory");
    if (!invField || !selectedItemId) return [];
    const seen = new Set<string>();
    const out: ItemTroopUse[] = [];
    const inspect = (r: TableRecord, key: string, isNative: boolean) => {
      if (seen.has(r.id)) return;
      seen.add(r.id);
      const field = r.fields.find((f) => f.name === "inventory");
      let text = "";
      if (isNative) {
        text = initialDisplay(field, invField);
      } else if (editor.cleared[key]?.inventory) {
        const ref = r.mode === "override" ? r.id : r.like ?? null;
        const base = ref ? baseCache[`troops:${ref}`] : null;
        text = base ? initialDisplay(base.fields.find((f) => f.name === "inventory"), invField) : initialDisplay(field, invField);
      } else {
        text = editor.values[key]?.inventory ?? initialDisplay(field, invField);
      }
      const slots = parseRefListFromText(text)
        .map((id, i) => (id === selectedItemId ? i + 1 : 0))
        .filter((n) => n > 0);
      if (slots.length === 0) return;
      const nameField = r.fields.find((f) => f.name === "name");
      const name = nameField ? initialDisplay(nameField, undefined) : "";
      out.push({ troopId: r.id, troopName: name, slots });
    };
    if (troopSchema) {
      for (const d of Object.values(editor.created)) {
        if (d.table === "troops") inspect(draftRecord(d, troopSchema), d.key, false);
      }
    }
    for (const r of projectTroops) inspect(r, recordKey(r), false);
    for (const r of atlas.troops) inspect(r, `native::${r.id}::${r.line}`, true);
    return out.sort((a, b) => a.troopId.localeCompare(b.troopId, "tr"));
  }, [selectedItemId, data, editor, projectTroops, atlas.troops, baseCache]);

  const itemTemplateUsers = useMemo(() => {
    if (!selectedItemId) return [];
    const seen = new Set<string>();
    const out: string[] = [];
    const check = (r: TableRecord) => {
      if (seen.has(r.id)) return;
      seen.add(r.id);
      const field = r.fields.find((f) => f.name === "spawn_records");
      if (!field) return;
      if (parseRefList(field).includes(selectedItemId)) out.push(r.id);
    };
    for (const r of data?.tables.mission_templates ?? []) check(r);
    for (const r of atlas.missions) check(r);
    return out.sort((a, b) => a.localeCompare(b, "tr"));
  }, [selectedItemId, data, atlas.missions]);

  // --- S08 generic relations: reverse uses and forward references ----------
  const reverseUses = useMemo<ReverseUseGroup[]>(() => {
    if (!selectedEntry || !data || !schema || activeTable === "troops" || activeTable === "items") return [];
    const prefix = schema.idPrefix ?? "";
    const selectedLower = new Set(
      refVariants(selectedEntry.record.id, prefix).map((v) => trLower(cleanRefToken(v))),
    );
    const matches = (token: string) =>
      refVariants(token, prefix).some((v) => selectedLower.has(trLower(cleanRefToken(v))));
    const out: ReverseUseGroup[] = [];
    for (const sourceSchema of data.schemas) {
      const refFields = sourceSchema.fields.filter((sf) => {
        if (refFieldsInType(sf.ty, activeTable)) return true;
        if (sf.parts.some((p) => p.ty && refFieldsInType(p.ty, activeTable))) return true;
        if (activeTable === "factions" && sourceSchema.table === "factions" && sf.name === "relations") return true;
        return false;
      });
      if (refFields.length === 0) continue;
      const sourceMeta = getTableMeta(sourceSchema.table);
      const found = new Map<string, { id: string; details: Set<string> }>();
      const inspect = (record: TableRecord, key: string, isNative: boolean, draft: NewDraft | null) => {
        if (found.has(record.id)) return;
        const displayField = (sf: WorkshopSchemaField, partName?: string): string => {
          const field = record.fields.find((f) => f.name === sf.name);
          const dk = partName ? `${sf.name}.${partName}` : sf.name;
          if (draft) return editor.values[draft.key]?.[dk] ?? initialDisplay(field, sf, partName);
          if (isNative || record.mode === "decompile") return initialDisplay(field, sf, partName);
          if (editor.cleared[key]?.[sf.name]) return "";
          return editor.values[key]?.[dk] ?? initialDisplay(field, sf, partName);
        };
        const details = new Set<string>();
        for (const sf of refFields) {
          const label = metaLabel(sourceMeta, sf.name);
          if (sf.ty === "bits") {
            for (const part of sf.parts) {
              if (!part.ty || !refFieldsInType(part.ty, activeTable)) continue;
              const desc = parseFieldType(part.ty);
              if (desc.kind === "ref" && matches(displayField(sf, part.name))) details.add(`${label} › ${part.name}`);
            }
            continue;
          }
          if (activeTable === "factions" && sourceSchema.table === "factions" && sf.name === "relations") {
            for (const row of parseTypedTupleList(displayField(sf))) {
              const target = (row[0] ?? "").trim().replace(/^"|"$/g, "");
              if (matches(target)) details.add(label);
            }
            continue;
          }
          const desc = parseFieldType(sf.ty);
          for (const ref of extractRefValues(desc, displayField(sf))) {
            if (ref.table === activeTable && matches(ref.token)) details.add(label);
          }
        }
        if (details.size > 0) {
          found.set(record.id, { id: record.id, details });
        }
      };
      if (sourceSchema) {
        for (const d of Object.values(editor.created)) {
          if (d.table === sourceSchema.table) inspect(draftRecord(d, sourceSchema), d.key, false, d);
        }
      }
      for (const r of data.tables[sourceSchema.table] ?? []) inspect(r, recordKey(r), false, null);
      for (const r of atlasMap[sourceSchema.table] ?? []) inspect(r, `native::${r.id}::${r.line}`, true, null);
      if (found.size > 0) {
        out.push({
          sourceTable: sourceSchema.table,
          entries: Array.from(found.values()).map((e) => ({
            id: e.id,
            detail: Array.from(e.details).join(", "),
          })),
        });
      }
    }
    return out;
  }, [selectedEntry, schema, activeTable, data, editor, atlasMap]);

  const forwardRefs = useMemo<ForwardRefRow[]>(() => {
    if (!selectedEntry || !schema || activeTable === "troops" || activeTable === "items") return [];
    const meta = getTableMeta(activeTable);
    const out: ForwardRefRow[] = [];
    for (const sf of schema.fields) {
      if (sf.name === "id") continue;
      const label = metaLabel(meta, sf.name);
      if (sf.ty === "bits") {
        for (const part of sf.parts) {
          if (!part.ty || !part.ty.startsWith("ref:")) continue;
          const desc = parseFieldType(part.ty);
          if (desc.kind !== "ref") continue;
          const token = displayForEntry(selectedEntry, sf, part.name).trim();
          if (!token) continue;
          const ok =
            token === "none" ||
            token === "0" ||
            refInKnown(token, knownFor(desc.table), idPrefixOf(desc.table));
          out.push({ field: `${sf.name}.${part.name}`, label: `${label} › ${part.name}`, targetTable: desc.table, value: token, ok });
        }
        continue;
      }
      if (sf.ty === "raw") continue;
      const desc = parseFieldType(sf.ty);
      for (const ref of extractRefValues(desc, displayForEntry(selectedEntry, sf))) {
        const ok = refInKnown(ref.token, knownFor(ref.table), idPrefixOf(ref.table));
        out.push({ field: sf.name, label, targetTable: ref.table, value: ref.token, ok });
      }
    }
    return out;
  }, [selectedEntry, schema, activeTable, displayForEntry, knownFor, idPrefixOf]);

  const openRecordByTable = useCallback(
    (table: string, id: string) => {
      resetTableInteractions();
      setFilter("");
      setFactionFilter("");
      setTypeFilter("");
      setSaveError(null);
      if (isSpecialTable(table)) {
        setActiveTab(table);
      } else {
        setActiveTab("raw");
        setRawTable(table);
        setRawLegacy(false);
      }
      const targetSchema = data?.schemas.find((s) => s.table === table);
      setPendingSelect({ kind: targetSchema?.kind ?? table, id });
    },
    [data, resetTableInteractions],
  );

  const openBridge = useCallback(
    (bridge: TableBridge) => {
      openPanel(bridge.panel, { params: bridge.params ?? {} });
    },
    [openPanel],
  );

  const selectedEntryKey = selectedEntry?.key ?? null;
  const selectedEntryRecordId = selectedEntry?.record.id ?? null;
  useEffect(() => {
    if (activeTable === "troops" || !workspace || !selectedEntryRecordId || !inTauri) {
      setCodeHitsState({ hits: [], loading: false, truncated: false });
      return;
    }
    let cancelled = false;
    const id = selectedEntryRecordId;
    setCodeHitsState((prev) => ({ ...prev, loading: true }));
    api
      .referencesSearch(workspace, id, false)
      .then((res) => {
        if (cancelled) return;
        setCodeHitsState({
          hits: res.hits.map((h) => ({ file: h.file, line: h.line, text: h.text })),
          loading: false,
          truncated: res.truncated,
        });
      })
      .catch(() => {
        if (!cancelled) setCodeHitsState({ hits: [], loading: false, truncated: false });
      });
    return () => {
      cancelled = true;
    };
  }, [activeTable, workspace, selectedEntryKey, selectedEntryRecordId]);

  const openTroopFromItem = useCallback(
    (id: string) => {
      resetTableInteractions();
      setFilter("");
      setFactionFilter("");
      setTypeFilter("");
      setActiveTab("troops");
      setPendingSelect({ kind: "troop", id });
    },
    [resetTableInteractions],
  );

  const openAssetInViewer = useCallback(
    (path: string, meshName: string) => {
      openPanel("model3d", {
        id: `model:${path}`,
        title: `${baseName(path)}${meshName ? ` · ${meshName}` : ""}`,
        params: { path },
      });
    },
    [openPanel],
  );

  const openCodeHit = useCallback(
    (file: string, line: number) => {
      openEditor(resolveProjectFile(file, workspace), line);
    },
    [openEditor, workspace],
  );

  const switchTab = useCallback(
    (tab: TabId) => {
      if (tab === activeTab) return;
      resetTableInteractions();
      setActiveTab(tab);
      setFilter("");
      setFactionFilter("");
      setTypeFilter("");
      setSaveError(null);
    },
    [activeTab, resetTableInteractions],
  );

  // The Studio navigation opens a table by page parameter (NavSidebar).
  const paramTab = (props.params as { tab?: string } | undefined)?.tab;
  useEffect(() => {
    if (paramTab && TABS.some((t) => t.id === paramTab)) switchTab(paramTab as TabId);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [paramTab]);

  const openCode = () => {
    if (!selectedEntry || !workspace || selectedEntry.isNative || selectedEntry.draft) return;
    openEditor(resolveProjectFile(selectedEntry.record.file, workspace), selectedEntry.record.line);
  };

  const openOverrideForNative = (native: TableRecord) => {
    if (!schema) return;
    createDraft({
      id: native.id,
      mode: "override",
      like: null,
      file: defaultTargetFile(),
      baseRecord: native,
      seed: {},
      values: {},
    });
  };

  const defaultTargetFile = (): string => {
    if (selectedEntry && !selectedEntry.isNative && !selectedEntry.draft) return selectedEntry.record.file;
    const files = Object.keys(data?.fileHashes ?? {});
    if (files.includes("main.uw")) return "main.uw";
    return files[0] ?? "main.uw";
  };

  const duplicateSource = useMemo(() => {
    if (!selectedEntry || selectedEntry.isNative || selectedEntry.record.mode === "decompile") return null;
    return selectedEntry.record;
  }, [selectedEntry]);

  const openNewDialog = () => {
    if (!schema) return;
    setDialog({ mode: "new", source: null });
  };
  const openDuplicateDialog = () => {
    if (!duplicateSource) return;
    setDialog({ mode: "duplicate", source: duplicateSource });
  };

  const refreshBackupsInfo = useCallback(async () => {
    if (!workspace) return;
    try {
      const res = await (await import("./workshopApi")).tableBackups(workspace);
      setBackupsInfo(`${res.tool}: ${res.entries.length} yedek (dosya başına son ${res.keepPerFile})`);
    } catch {
      setBackupsInfo(null);
    }
  }, [workspace]);

  // Keyboard shortcuts (panel-scoped, bubble through inputs where safe).
  const onKeyDown = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (activeTab === "raw" && rawLegacy) return;
    if (e.key === "Escape") {
      if (compareOpen) {
        e.preventDefault();
        setCompareOpen(false);
        return;
      }
      if (rowMenu) {
        setRowMenu(null);
        return;
      }
    }
    // Overlays own their keyboard handling; never cancel a selected draft
    // behind an open bulk panel or compare view.
    if (bulkOpen || compareOpen) return;
    const target = e.target as HTMLElement | null;
    const tag = target?.tagName ?? "";
    const isText =
      tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target?.isContentEditable === true;
    const mod = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();
    if (mod && key === "s") {
      e.preventDefault();
      if (e.shiftKey) saveAll();
      else void saveSelected();
      return;
    }
    if (mod && key === "n") {
      e.preventDefault();
      if (!isText) openNewDialog();
      return;
    }
    if (mod && key === "d") {
      e.preventDefault();
      if (!isText) openDuplicateDialog();
      return;
    }
    if (mod && key === "f") {
      e.preventDefault();
      searchRef.current?.focus();
      return;
    }
    if (e.key === "Delete" && !isText) {
      if (selectedEntry?.draft) {
        e.preventDefault();
        cancelDraft(selectedEntry.draft);
      }
      return;
    }
    if (e.key === "F5") {
      e.preventDefault();
      void load();
    }
  };

  // Source preview lines around the declaration.
  const sourcePreview = useMemo(() => {
    if (!selectedEntry) return null;
    if (selectedEntry.isNative) {
      return { title: "Native atlas kaydı", lines: [`${selectedEntry.record.kind} ${selectedEntry.record.id} (atlas)`], startLine: 0, highlight: 0 };
    }
    if (selectedEntry.draft) {
      const d = selectedEntry.draft;
      const header =
        d.mode === "new" ? `new ${d.kind} ${d.id} like ${d.like ?? "none"} {` : `override ${d.kind}.${d.id} {`;
      return {
        title: `Taslak hedefi: ${d.file}`,
        lines: [header, ...(selectedComputed.edits.map((e) => `  ${e.name} ${e.text}`) ?? []), "}"],
        startLine: 0,
        highlight: 0,
      };
    }
    const file = selectedEntry.record.file;
    const text = sourceTexts[file];
    if (text === undefined) return { title: `${file}:${selectedEntry.record.line}`, lines: ["(kaynak okunuyor...)"], startLine: 0, highlight: 0 };
    const all = text.split(/\r?\n/);
    const line = Math.max(1, selectedEntry.record.line);
    const start = Math.max(1, line - 1);
    const end = Math.min(all.length, line + 12);
    return {
      title: `${file}:${line}`,
      lines: all.slice(start - 1, end),
      startLine: start,
      highlight: line - start,
    };
  }, [selectedEntry, selectedComputed, sourceTexts]);

  const lockPrediction = useMemo(() => {
    if (!selectedEntry) return "";
    if (selectedEntry.draft) {
      if (selectedEntry.draft.mode === "override") {
        return "Native ezme (override) — native.lock parmak izi korumalı; id aynı kalır, yeni numara verilmez. Kit güncellenirse parmak izi uyuşmazsa uw build durur ve --relock ister; atölye otomatik yeniden kilitlemez.";
      }
      return `Yeni kayıt (new) — tablonun sonuna eklenir; yer/numara slots.lock [new_${schema?.table ?? "troops"}] ile kilitlenir; mevcut numaralar değişmez. Öngörü: sessiz (kilit satırını derleyici ilk derlemede yazar).`;
    }
    if (selectedEntry.isNative) {
      return "Native kayıt salt okunur; düzenlemek override taslağı ister. Native ezmeleri native.lock parmak iziyle korunur.";
    }
    if (selectedEntry.record.mode === "override") {
      return "Native ezme (override) — id ve numara değişmez; native.lock parmak izi kit güncellenince --relock ister. Atölye otomatik yeniden kilitlemez. S09: \"Override'ı Geri Al\" bildirimi kaynaktan kaldırır, Native tanım yeniden geçerli olur (yedek + Ctrl+Z).";
    }
    if (selectedEntry.record.mode === "decompile") {
      return "Decompile çıktısı salt okunur; disk yazımı kapalı.";
    }
    return `Mevcut new kaydı — alan değişikliği sıra/numara üretmez. S09: "Sil" yalnız proje new kaydını kaynaktan kaldırır (dosya silinmez; yedek alınır, Ctrl+Z geri getirir); slots.lock [new_${schema?.table ?? "troops"}] sırası ve derleme kayıt etkisi raporu kontrol edilmelidir.`;
  }, [selectedEntry, schema?.table]);

  const totalRecords = data ? Object.values(data.tables).reduce((n, rows) => n + rows.length, 0) : 0;

  const selectedItemMeshesSf = schema?.fields.find((f) => f.name === "meshes");
  // Faction shown by its in-game name in the troop header ("Kingdom of Swadia"), not its id.
  const selectedFactionLabel = (() => {
    if (activeTable !== "troops" || !selectedEntry || !schema) return undefined;
    const sf = schema.fields.find((f) => f.name === "faction");
    if (!sf) return undefined;
    const raw = displayForEntry(selectedEntry, sf).trim().replace(/^.*\./, "");
    if (!raw || raw === "none" || raw === "0") return undefined;
    const bare = raw.replace(/^fac_/, "");
    const opt = factionOptions.find((o) => o.value === raw || o.value === bare);
    return opt?.label?.replace(/^.*·\s*/, "") || bare;
  })();
  // Upgrade tree data (Troops page, "Terfi ağacı"): every troop, project and game.
  const normFaction = (raw: string) => raw.trim().replace(/^.*\./, "").replace(/^fac_/, "");
  const treeTroops: TreeTroop[] = useMemo(() => {
    if (activeTable !== "troops" || !schema) return [];
    const f = (n: string) => schema.fields.find((x) => x.name === n);
    const nameSf = f("name");
    const attrsSf = f("attributes");
    const facSf = f("faction");
    const u1 = f("upgrade_1");
    const u2 = f("upgrade_2");
    const inv = f("inventory");
    return entries.map((e) => {
      const lvl = attrsSf && attrsSf.parts.some((p) => p.name === "level") ? Number(displayForEntry(e, attrsSf, "level")) : NaN;
      const types = inv
        ? parseRefListFromText(displayForEntry(e, inv)).map((id) => {
            const it = itemsById.get(id) ?? itemsById.get(id.replace(/^itm_/, ""));
            return it ? itemTypeOf(it) : "";
          })
        : [];
      return {
        key: e.key,
        id: e.record.id,
        name: (nameSf ? displayForEntry(e, nameSf) : "").trim() || e.record.id,
        level: Number.isFinite(lvl) ? lvl : null,
        faction: facSf ? normFaction(displayForEntry(e, facSf)) : "",
        upgrades: [u1, u2].map((sf) => (sf ? displayForEntry(e, sf) : "")).filter(Boolean),
        role: roleFromItemTypes(types),
        isNative: e.isNative,
      };
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeTable, schema, entries, itemsById, displayForEntry]);
  const treeFactionValue =
    treeFaction ||
    (selectedEntry ? treeTroops.find((t) => t.key === selectedEntry.key)?.faction ?? "" : "") ||
    treeTroops.find((t) => !t.isNative)?.faction ||
    "";

  const selectedItemNameSf = schema?.fields.find((f) => f.name === "name");
  const selectedItemFlagsSf = schema?.fields.find((f) => f.name === "item_flags");
  const selectedItemMeshes =
    activeTable === "items" && selectedEntry && selectedItemMeshesSf
      ? parseTupleRowsFromText(displayForEntry(selectedEntry, selectedItemMeshesSf))
      : [];
  const selectedItemName =
    activeTable === "items" && selectedEntry && selectedItemNameSf
      ? displayForEntry(selectedEntry, selectedItemNameSf)
      : "";
  const selectedItemType =
    activeTable === "items" && selectedEntry && selectedItemFlagsSf
      ? itemTypeOfNames(displayForEntry(selectedEntry, selectedItemFlagsSf))
      : "";

  const visibleEntries = filteredEntries.slice(0, listLimit);
  useEffect(() => {
    setListLimit(300);
  }, [filter, factionFilter, typeFilter, onlyWritten, activeTable, workspace]);
  useEffect(() => {
    const idx = filteredEntries.findIndex((e) => e.key === selectedKey);
    if (idx >= 0 && idx >= listLimit) {
      setListLimit(Math.min(filteredEntries.length, idx + 40));
    }
  }, [selectedKey, filteredEntries, listLimit]);

  if (!inTauri) {
    return (
      <div className="uw-panel">
        <CenterNote icon="info" title="Kayıt Atölyesi masaüstü uygulamasında çalışır." />
      </div>
    );
  }
  if (!workspace) {
    return (
      <div className="uw-panel">
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Kayıt Atölyesi açık UW projesinin kayıtlarını düzenler."
        />
      </div>
    );
  }

  return (
    <div
      className="uw-panel"
      style={{ position: "relative", display: "flex", flexDirection: "column", minHeight: 0, flex: 1 }}
      onKeyDown={onKeyDown}
    >
      {/* Tabs */}
      <div
        role="tablist"
        aria-label="Kayıt Atölyesi sekmeleri"
        className="uw-dev"
        style={{
          display: "flex",
          flexWrap: "wrap",
          gap: 2,
          padding: "4px 8px 0",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface-subtle)",
          flexShrink: 0,
        }}
      >
        {TABS.map((tab) => {
          const active = activeTab === tab.id;
          return (
            <button
              key={tab.id}
              type="button"
              role="tab"
              aria-selected={active}
              className={`uw-btn uw-btn-sm ${active ? "uw-btn-primary" : ""}`}
              style={{
                height: 27,
                fontSize: "var(--fs-sm)",
                borderRadius: "4px 4px 0 0",
                borderBottom: active ? "2px solid var(--accent)" : undefined,
              }}
              onClick={() => switchTab(tab.id)}
            >
              {tab.label}
            </button>
          );
        })}
      </div>

      {activeTab === "raw" && rawLegacy ? (
        <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
          <div className="uw-toolbar" style={{ flexShrink: 0 }}>
            <button type="button" className="uw-btn uw-btn-sm" onClick={() => setRawLegacy(false)}>
              Tipli görünüme dön
            </button>
            <span className="uw-toolbar-meta">Eski ham şema ızgarası (27 tablo)</span>
          </div>
          <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
            <RawTablesPanel {...props} />
          </div>
        </div>
      ) : (
        <>
          {PAGE_META[activeTab] ? (
            <PageHeader compact title={PAGE_META[activeTab]!.title} lead={PAGE_META[activeTab]!.lead} art={PAGE_META[activeTab]!.art}>
              <button
                type="button"
                className="uw-btn uw-btn-primary"
                disabled={!schema || !data?.atlasFound}
                title={!data?.atlasFound ? "Oyun verisi gerekli" : "Ctrl+N"}
                onClick={openNewDialog}
              >
                <Plus size={13} /> Yeni {getTableMeta(activeTable).recordLabel.toLocaleLowerCase("tr")}
              </button>
            </PageHeader>
          ) : null}
          {/* Toolbar */}
          <div className="uw-toolbar" style={{ flexWrap: "wrap", gap: 6, rowGap: 4 }}>
            {activeTab === "raw" && data ? (
              <div style={{ width: 210 }}>
                <SearchSelect
                  value={rawTable}
                  onChange={(val) => {
                    if (isSpecialTable(val)) {
                      switchTab(val);
                      return;
                    }
                    resetTableInteractions();
                    setRawTable(val);
                    setSelectedKey(null);
                    setFilter("");
                    setFactionFilter("");
                    setTypeFilter("");
                    setSaveError(null);
                  }}
                  height={26}
                  searchPlaceholder="Tablo ara (animations, scenes, skins…)"
                  placeholder="Tablo seç..."
                  options={data.schemas.map((s) => ({
                    value: s.table,
                    label: `${s.table} · ${getTableMeta(s.table).recordLabel}`,
                    sublabel: `${(data.tables[s.table] ?? []).length}`,
                  }))}
                />
              </div>
            ) : null}
            {activeTab === "raw" ? (
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={smallBtn}
                title="Eski ham şema ızgarasına geç"
                onClick={() => setRawLegacy(true)}
              >
                Eski ham görünüm
              </button>
            ) : null}
            {data && (
              <div className="uw-search" style={{ width: 230, height: 26 }}>
                <Search size={12} color="var(--faint)" style={{ flexShrink: 0 }} />
                <input
                  ref={searchRef}
                  value={filter}
                  onChange={(e) => setFilter(e.target.value)}
                  placeholder="Ara…"
                  aria-label={`${getTableMeta(activeTable).recordLabel} ara`}
                />
              </div>
            )}
            {schema && activeTable === "items" ? (
              <div style={{ width: 186 }}>
                <SearchSelect
                  value={typeFilter}
                  onChange={setTypeFilter}
                  height={26}
                  searchPlaceholder="Eşya türü ara..."
                  options={[
                    { value: "", label: "Tümü", sublabel: "tür" },
                    ...itemTypeFilterOptions,
                  ]}
                />
              </div>
            ) : null}
            {schema && activeTable === "parties" ? (
              <div style={{ width: 168 }}>
                <SearchSelect
                  value={typeFilter}
                  onChange={setTypeFilter}
                  height={26}
                  searchPlaceholder="Parti türü ara..."
                  options={[
                    { value: "", label: "Tümü", sublabel: "tür" },
                    ...partiesKindOptions.map((k) => ({ value: k, label: k || "(türsüz)", sublabel: "parti türü" })),
                  ]}
                />
              </div>
            ) : null}
            {schema && factionOptions.length > 0 &&
            (activeTable === "troops" ||
              activeTable === "items" ||
              schema.fields.some((f) => f.name === "faction" || f.name === "sold_in")) ? (
              <div style={{ width: 178 }} className={activeTable === "troops" ? undefined : "uw-dev"}>
                <SearchSelect
                  value={factionFilter}
                  onChange={setFactionFilter}
                  height={26}
                  searchPlaceholder={activeTable === "items" ? "Satıldığı fraksiyon ara..." : "Fraksiyon ara..."}
                  placeholder={activeTable === "items" ? "Satıldığı fraksiyon" : undefined}
                  options={[
                    { value: "", label: "Tüm fraksiyonlar" },
                    ...factionOptions,
                  ]}
                />
              </div>
            ) : null}
            <div className="uw-segmented uw-dev" role="group" aria-label="Hangi kayıtlar">
              <button
                type="button"
                className={onlyWritten ? "active" : ""}
                onClick={() => setOnlyWritten(true)}
                title="Yalnız bu projede yazılan kayıtlar"
              >
                Projem
              </button>
              <button
                type="button"
                className={!onlyWritten ? "active" : ""}
                onClick={() => setOnlyWritten(false)}
                title="Proje kayıtları ve oyunun kendi (Native) kayıtları"
              >
                Tümü
              </button>
            </div>
            {activeTable === "troops" ? (
              <div className="uw-segmented" role="group" aria-label="Görünüm">
                <button type="button" className={!treeView ? "active" : ""} onClick={() => setTreeView(false)}>
                  Liste
                </button>
                <button type="button" className={treeView ? "active" : ""} onClick={() => setTreeView(true)}>
                  Terfi ağacı
                </button>
              </div>
            ) : null}
            <span style={{ flex: 1 }} />
            {!data?.atlasFound && data ? (
              <span
                style={{ fontSize: "var(--fs-sm)", color: "var(--warning)", whiteSpace: "nowrap" }}
                title="Oyun verisi bağlı değil: kalıtım değerleri ve doğrulama kapalı. Çözüm: uw setup"
              >
                <AlertTriangle size={12} style={{ verticalAlign: -2 }} /> Oyun verisi yok
              </span>
            ) : null}
            {PAGE_META[activeTab] ? null : (
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={smallBtn}
                disabled={!schema || !data?.atlasFound}
                title={!data?.atlasFound ? "Oyun verisi gerekli (uw setup)" : "Yeni kayıt (Ctrl+N)"}
                onClick={openNewDialog}
              >
                <Plus size={12} /> Yeni
              </button>
            )}
            <button
              type="button"
              className="uw-btn uw-btn-sm uw-btn-icon"
              style={smallBtn}
              aria-label="Diğer işlemler"
              title="Diğer işlemler"
              onClick={(e) => {
                const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
                openContextMenu(
                  { clientX: r.left, clientY: r.bottom + 2, preventDefault() {}, stopPropagation() {} } as unknown as MouseEvent,
                  [
                    { label: "Çoğalt", shortcut: "Ctrl+D", icon: <Copy size={13} />, disabled: !duplicateSource, onSelect: openDuplicateDialog },
                    {
                      label: bulkOpen ? "Toplu düzenlemeden çık" : "Toplu düzenle",
                      icon: <ListChecks size={13} />,
                      disabled: !schema,
                      onSelect: () => (bulkOpen ? exitBulkMode() : enterBulkMode()),
                    },
                    {
                      label: "Karşılaştır",
                      icon: <GitCompare size={13} />,
                      disabled: !schema || sideOptions.length === 0,
                      onSelect: () => openCompare(),
                    },
                    { separator: true },
                    {
                      label: "Native hâline döndür",
                      icon: <RotateCcw size={13} />,
                      disabled: !selectedRevertEligibility.ok || saving,
                      onSelect: () => {
                        if (selectedEntry) void removeRecord(selectedEntry, "revert_override");
                      },
                    },
                    {
                      label: "Sil",
                      icon: <Trash2 size={13} />,
                      danger: true,
                      disabled: !selectedDeleteEligibility.ok || saving,
                      onSelect: () => {
                        if (selectedEntry) void removeRecord(selectedEntry, "delete");
                      },
                    },
                    { separator: true },
                    { label: "Diskten yenile", shortcut: "F5", icon: <RefreshCw size={13} />, disabled: loading, onSelect: () => void load() },
                    {
                      label: "Yedekleri göster",
                      onSelect: () => void refreshBackupsInfo().then(() => pushConsole("ℹ Yedek bilgisi okundu.")),
                    },
                  ],
                );
              }}
            >
              <MoreHorizontal size={14} />
            </button>
            {dirtyEntries.length > 1 ? (
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              style={smallBtn}
              disabled={saving}
              title={
                otherTabDirtyCount > 0
                  ? `Bu sekmedeki değişiklikleri kaydet (Ctrl+Shift+S). Diğer sekmede ${otherTabDirtyCount} kayıt bekliyor.`
                  : "Değişiklikleri kaydet (Ctrl+Shift+S)"
              }
              onClick={saveAll}
            >
              <Save size={12} /> Hepsini kaydet ({dirtyEntries.length})
            </button>
            ) : null}
          </div>


          {backupsInfo ? (
            <div style={{ padding: "3px 12px", fontSize: "var(--fs-sm)", color: "var(--muted)", borderBottom: "1px solid var(--border)" }}>
              {backupsInfo}
            </div>
          ) : null}

          {loading && !data ? (
            <CenterNote icon="info" title="Kayıtlar okunuyor..." />
          ) : error && !data ? (
            <CenterNote icon="error" title="Kayıtlar okunamadı." body={error} />
          ) : !data ? (
            <CenterNote icon="info" title="Henüz okunmadı." />
          ) : (
            <>
              {!data.coreProject && totalRecords > 0 ? (
                <div
                  style={{
                    flexShrink: 0,
                    padding: "5px 12px",
                    borderBottom: "1px solid var(--border)",
                    background: "var(--surface-subtle)",
                    color: "var(--muted)",
                    fontSize: "var(--fs-md)",
                  }}
                >
                  Decompile çıktısı (salt okunur). Düzenlemek için <span className="mono">main.uw</span> olan bir UW
                  projesi açın.
                </div>
              ) : null}
              {!data.atlasFound ? (
                <div
                  style={{
                    flexShrink: 0,
                    padding: "5px 12px",
                    borderBottom: "1px solid var(--border)",
                    background: "var(--surface-subtle)",
                    color: "var(--warning)",
                    fontSize: "var(--fs-md)",
                  }}
                >
                  Atlas yok: kalıtım değerleri ve bayrak sabitleri gösterilemiyor; yazma doğrulaması için{" "}
                  <span className="mono">uw setup</span> çalıştırın ya da <span className="mono">UW_ATLAS</span>{" "}
                  ayarlayın.
                </div>
              ) : null}
              {data.warnings.length > 0 ? (
                <div
                  style={{
                    flexShrink: 0,
                    padding: "5px 12px",
                    borderBottom: "1px solid var(--border)",
                    background: "var(--surface-subtle)",
                    color: "var(--warning)",
                    fontSize: "var(--fs-sm)",
                    whiteSpace: "pre-wrap",
                    lineHeight: 1.4,
                  }}
                >
                  {data.warnings.slice(0, 2).join("\n")}
                  {data.warnings.length > 2 ? `\n(+${data.warnings.length - 2} uyarı daha)` : ""}
                  {data.truncated ? "\nTarama üst sınıra ulaştı; liste kısaltıldı." : ""}
                </div>
              ) : null}
              {!schema ? (
                <CenterNote
                  icon="error"
                  title="Tablo şeması bulunamadı."
                  body={`Gömülü ${activeTable} şeması yüklenemedi.`}
                />
              ) : (
                <>
                  {/* Three columns */}
                  <div style={{ display: "flex", flex: 1, minHeight: 0, overflow: "hidden", position: "relative" }}>
                    {treeView && activeTable === "troops" ? (
                      <div style={{ position: "absolute", inset: 0, zIndex: 3, display: "flex", background: "var(--bg)" }}>
                        <UpgradeTreeView
                          troops={treeTroops}
                          faction={treeFactionValue}
                          factionOptions={factionOptions}
                          selectedKey={selectedKey}
                          onFaction={setTreeFaction}
                          onSelect={(key) => {
                            setPortraitQueue([]);
                            setSelectedKey(key);
                          }}
                          portraits={portraits}
                          drawingLeft={portraitQueue.length}
                          onDrawPortraits={setPortraitQueue}
                          onOpen={(key) => {
                            setOnlyWritten(!treeTroops.find((t) => t.key === key)?.isNative);
                            setSelectedKey(key);
                            setTreeView(false);
                          }}
                          preview={
                            selectedEntry ? (
                              <>
                                <div className="uw-tree-preview-head">
                                  <div style={{ minWidth: 0 }}>
                                    <div className="uw-record-title" style={{ fontSize: "var(--fs-lg)" }}>
                                      {treeTroops.find((t) => t.key === selectedEntry.key)?.name ?? selectedEntry.record.id}
                                    </div>
                                    <div className="uw-record-summary">
                                      <span className="mono">{selectedEntry.record.id}</span>
                                    </div>
                                  </div>
                                  <button
                                    type="button"
                                    className="uw-btn uw-btn-primary"
                                    onClick={() => {
                                      setOnlyWritten(!selectedEntry.isNative);
                                      setTreeView(false);
                                    }}
                                  >
                                    Aç
                                  </button>
                                </div>
                                <CharacterPreview
                                  key={selectedEntry.key}
                                  record={selectedEntry.record}
                                  inventoryIds={selectedInventoryIds}
                                  itemsById={itemsById}
                                  compact
                                  onPortrait={(url) => onPortrait(selectedEntry.key, url)}
                                />
                              </>
                            ) : null
                          }
                        />
                      </div>
                    ) : null}
                    {/* Left list */}
                    <div
                      style={{
                        width: 272,
                        flexShrink: 0,
                        borderRight: "1px solid var(--border)",
                        display: "flex",
                        flexDirection: "column",
                        minHeight: 0,
                        background: "var(--surface)",
                      }}
                    >
                      <div
                        style={{
                          display: "flex",
                          alignItems: "center",
                          gap: 6,
                          padding: "5px 10px",
                          borderBottom: "1px solid var(--border)",
                          fontSize: "var(--fs-sm)",
                          color: "var(--muted)",
                          flexShrink: 0,
                        }}
                      >
                        <span>
                          {filteredEntries.length} {getTableMeta(activeTable).recordLabel.toLocaleLowerCase("tr")}
                        </span>
                        {bulkOpen ? (
                          <span style={{ color: "var(--accent)" }}>seçili {bulkSelection.size}</span>
                        ) : null}
                        <span style={{ flex: 1 }} />
                        {atlas.loading ? <span style={{ color: "var(--faint)" }}>Native yükleniyor...</span> : null}
                      </div>
                      <div className="uw-scroll" style={{ flex: 1, overflow: "auto", padding: "4px 0" }}>
                        {filteredEntries.length === 0 ? (
                          <div style={{ color: "var(--muted)", fontSize: "var(--fs-md)", padding: "12px 14px" }}>
                            {entries.length === 0 ? "Kayıt yok — + Yeni ile başla." : "Eşleşen kayıt yok."}
                          </div>
                        ) : (
                          visibleEntries.map((entry) => {
                            const r = entry.record;
                            const editableEntry = canEditEntry(entry);
                            const active = bulkOpen ? bulkSelection.has(entry.key) : entry.key === selectedKey;
                            const compareKey = compareOptionValue(activeTable, entry.key);
                            const isPinnedA = pinnedA === compareKey;
                            const isPinnedB = pinnedB === compareKey;
                            const dirty = (dirtyByKey.get(entry.key)?.dirtyParts ?? 0) > 0;
                            const rowMeta = getTableMeta(activeTable);
                            const nameSf = schema.fields.find((f) => f.name === rowMeta.listLabelField);
                            const name = nameSf ? displayForEntry(entry, nameSf) : recordDisplayName(r);
                            let meta = "";
                            if (activeTable === "items") {
                              const flagsSf = schema.fields.find((f) => f.name === "item_flags");
                              const typeName = flagsSf ? itemTypeOfNames(displayForEntry(entry, flagsSf)) : "";
                              const valueSf = schema.fields.find((f) => f.name === "value");
                              const val = valueSf ? displayForEntry(entry, valueSf).trim() : "";
                              meta = [itemTypeLabel(typeName), val ? `Değer ${val}` : ""].filter(Boolean).join(" · ");
                            } else if (activeTable !== "troops") {
                              meta = rowMeta.listMetaFields
                                .map((fn) => {
                                  const sf = schema.fields.find((f) => f.name === fn);
                                  if (!sf) return "";
                                  const val = displayForEntry(entry, sf).trim();
                                  return val && val !== "none" && val !== "0" ? val : "";
                                })
                                .filter(Boolean)
                                .join(" · ");
                            }
                            const attrsSf = schema.fields.find((f) => f.name === "attributes");
                            const levelPart = attrsSf?.parts.find((p) => p.name === "level");
                            const lvl = activeTable === "troops" && attrsSf && levelPart ? displayForEntry(entry, attrsSf, "level") : "";
                            const factionSf = schema.fields.find((f) => f.name === "faction");
                            const fac = activeTable === "troops" && factionSf ? displayForEntry(entry, factionSf).replace(/^.*\./, "") : "";
                            const modeLabel = entryModeLabel(entry);
                            return (
                              <div
                                key={entry.key}
                                role="button"
                                tabIndex={0}
                                title={`${r.id}${name ? ` — ${name}` : ""}${bulkOpen && !editableEntry ? " (Native kayıt salt okunur)" : ""}`}
                                className={`uw-list-row ${active ? "selected" : ""}`}
                                style={{ flexDirection: "column", alignItems: "stretch", gap: 2, padding: "8px 14px" }}
                                onClick={(e) => {
                                  if (bulkOpen) {
                                    if (editableEntry) toggleBulkKey(entry.key, { shift: e.shiftKey });
                                    return;
                                  }
                                  setSelectedKey(entry.key);
                                  setSaveError(null);
                                }}
                                onContextMenu={(e) => {
                                  e.preventDefault();
                                  setRowMenu({
                                    key: entry.key,
                                    x: Math.max(4, Math.min(e.clientX, window.innerWidth - 220)),
                                    y: Math.max(4, Math.min(e.clientY, window.innerHeight - 260)),
                                  });
                                }}
                                onKeyDown={(e) => {
                                  if ((e.target as HTMLElement | null)?.tagName === "INPUT") return;
                                  if (e.key === "Enter" || e.key === " ") {
                                    e.preventDefault();
                                    if (bulkOpen) {
                                      if (editableEntry) toggleBulkKey(entry.key, { shift: e.shiftKey });
                                    } else {
                                      setSelectedKey(entry.key);
                                      setSaveError(null);
                                    }
                                  }
                                }}
                              >
                                <div style={{ display: "flex", alignItems: "center", gap: 5, minWidth: 0 }}>
                                  {bulkOpen ? (
                                    editableEntry ? (
                                      <input
                                        type="checkbox"
                                        checked={bulkSelection.has(entry.key)}
                                        aria-label={`${r.id} toplu seçime ekle`}
                                        onClick={(e) => e.stopPropagation()}
                                        onChange={(e) =>
                                          toggleBulkKey(entry.key, {
                                            shift: (e.nativeEvent as MouseEvent).shiftKey,
                                          })
                                        }
                                        style={{ flexShrink: 0, margin: 0 }}
                                      />
                                    ) : (
                                      <span
                                        title="Native kayıt salt okunur"
                                        style={{ width: 12, height: 12, display: "inline-block", flexShrink: 0 }}
                                      />
                                    )
                                  ) : null}
                                  <span
                                    style={{
                                      fontSize: "var(--fs-md)",
                                      fontWeight: 500,
                                      color: entry.isNative ? "var(--muted)" : "var(--text-strong)",
                                      overflow: "hidden",
                                      textOverflow: "ellipsis",
                                      whiteSpace: "nowrap",
                                      flex: 1,
                                    }}
                                  >
                                    {name || r.id}
                                  </span>
                                  {isPinnedA ? (
                                    <span
                                      title="A olarak sabitlendi"
                                      style={{
                                        fontSize: "var(--fs-xs)",
                                        fontWeight: 700,
                                        color: "var(--accent)",
                                        border: "1px solid var(--accent)",
                                        borderRadius: 3,
                                        padding: "0 3px",
                                        lineHeight: "14px",
                                      }}
                                    >
                                      A
                                    </span>
                                  ) : null}
                                  {isPinnedB ? (
                                    <span
                                      title="B olarak sabitlendi"
                                      style={{
                                        fontSize: "var(--fs-xs)",
                                        fontWeight: 700,
                                        color: "var(--accent)",
                                        border: "1px solid var(--accent)",
                                        borderRadius: 3,
                                        padding: "0 3px",
                                        lineHeight: "14px",
                                      }}
                                    >
                                      B
                                    </span>
                                  ) : null}
                                  {dirty ? (
                                    <span title="Kaydedilmemiş düzenleme var" style={{ color: "var(--accent)", fontSize: "var(--fs-sm)" }}>
                                      *
                                    </span>
                                  ) : null}
                                  {!entry.isNative && r.error ? (
                                    <span title={r.error} style={{ display: "inline-flex" }}>
                                      <AlertTriangle size={12} color="var(--error)" />
                                    </span>
                                  ) : null}
                                  {entry.draft ? (
                                    <span style={{ fontSize: "var(--fs-xs)", color: "var(--accent)" }}>{modeLabel}</span>
                                  ) : null}
                                </div>
                                <div style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                                  <span
                                    style={{
                                      overflow: "hidden",
                                      textOverflow: "ellipsis",
                                      whiteSpace: "nowrap",
                                      flex: 1,
                                    }}
                                  >
                                    <span className="mono">{r.id}</span>
                                  </span>
                                  {activeTable !== "troops" ? (
                                    meta ? (
                                      <span
                                        style={{ color: "var(--faint)", maxWidth: 140, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}
                                        title={meta}
                                      >
                                        {meta}
                                      </span>
                                    ) : null
                                  ) : (
                                    <>
                                      {fac && fac !== "none" ? (
                                        <span className="uw-dev mono" style={{ color: "var(--faint)", maxWidth: 78, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={fac}>
                                          {fac}
                                        </span>
                                      ) : null}
                                      {lvl ? <span className="uw-num" style={{ color: "var(--faint)" }}>Seviye {lvl}</span> : null}
                                    </>
                                  )}
                                </div>
                                {!entry.isNative && !entry.draft ? (
                                  <div className="mono uw-dev" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                                    {r.file}:{r.line}
                                  </div>
                                ) : null}
                              </div>
                            );
                          })
                        )}
                        {filteredEntries.length > visibleEntries.length ? (
                          <div style={{ padding: "6px 10px" }}>
                            <button
                              type="button"
                              className="uw-btn uw-btn-sm"
                              style={{ width: "100%", justifyContent: "center", fontSize: "var(--fs-sm)" }}
                              title="Listenin devamını göster"
                              onClick={() => setListLimit((n) => n + 300)}
                            >
                              DEVAMI ({visibleEntries.length} / {filteredEntries.length})
                            </button>
                          </div>
                        ) : null}
                      </div>
                      <div
                        className="uw-dev"
                        style={{
                          flexShrink: 0,
                          borderTop: "1px solid var(--border)",
                          padding: "4px 10px",
                          fontSize: "var(--fs-sm)",
                          color: "var(--muted)",
                          display: "flex",
                          gap: 8,
                        }}
                      >
                        <span>* {dirtyEntries.length} kirli kayıt</span>
                        <span>taslak {unsavedDrafts}</span>
                      </div>
                    </div>

                    {/* Middle: S09 bulk panel or record form */}
                    {bulkOpen && schema ? (
                      <BulkEditPanel
                        schema={schema}
                        meta={getTableMeta(activeTable)}
                        table={activeTable}
                        targets={bulkTargetsSelected}
                        allTargets={bulkAllTargets}
                        sourceTargets={bulkSourceTargets}
                        sourceOptions={bulkSourceOptions}
                        readOnlyNativeCount={readOnlyNativeCount}
                        refOptions={getRefOptions}
                        isKnownRef={(tbl, token) => refInKnown(token, knownFor(tbl), idPrefixOf(tbl))}
                        preset={bulkPreset}
                        presetId={bulkPresetId}
                        writeBlockedReason={
                          !data.coreProject
                            ? "Salt okur (decompile çıktısı) — düzenlemek için main.uw olan bir UW projesi açın."
                            : !data.atlasFound
                              ? "Atlas yok: yazma doğrulaması için uw setup çalıştırın ya da UW_ATLAS ayarlayın."
                              : null
                        }
                        saving={saving}
                        saveError={saveError}
                        onApplyDraft={(changes, label) => {
                          void applyDraftChanges(changes, label).then((ok) => {
                            if (ok) setBulkOpen(false);
                          });
                        }}
                        onApplyAndSave={(changes, label) => {
                          void applyAndSaveChanges(changes, label).then((ok) => {
                            if (ok) setBulkOpen(false);
                          });
                        }}
                        onClose={exitBulkMode}
                        onSelectAll={selectAllBulk}
                        onClearSelection={clearBulkSelection}
                      />
                    ) : selectedEntry && schema ? (
                      <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", minHeight: 0 }}>
                        {activeTable === "items" ? (
                          <ItemForm
                            record={selectedEntry.record}
                            schema={schema}
                            editorKey={selectedEntry.key}
                            draft={selectedEntry.draft}
                            isNative={selectedEntry.isNative}
                            readOnly={!data.coreProject || !data.atlasFound}
                            editor={editor}
                            baseRecord={baseRecordForEntry(selectedEntry)}
                            cleared={editor.cleared[selectedEntry.key] ?? {}}
                            computed={selectedComputed}
                            warnings={selectedWarnings}
                            factionOptions={factionOptions}
                            brfIndex={brfIndex}
                            previewMeshIndex={itemPreviewIndex}
                            onPreviewMeshIndex={setItemPreviewIndex}
                            saving={saving}
                            saveError={saveError}
                            duplicate={dupEntryKeys.has(selectedEntry.key)}
                            onEdit={(draftKey, value, label) => editValue(selectedEntry, draftKey, value, label)}
                            onClearToggle={(field, clear) => toggleClear(selectedEntry, field, clear)}
                            onSave={saveSelected}
                            onOpenCode={openCode}
                            onNativeOverride={() => openOverrideForNative(selectedEntry.record)}
                            onCancelDraft={() => {
                              if (selectedEntry.draft) cancelDraft(selectedEntry.draft);
                            }}
                            links={
                              <ItemRail
                            itemName={selectedItemName}
                            typeName={selectedItemType}
                            meshes={selectedItemMeshes}
                            previewMeshIndex={itemPreviewIndex}
                            onPreviewMeshIndex={setItemPreviewIndex}
                            brfIndex={brfIndex}
                            troopUsage={itemTroopUsage}
                            templateUsers={itemTemplateUsers}
                            codeHits={codeHitsState.hits}
                            codeHitsLoading={codeHitsState.loading}
                            codeHitsTruncated={codeHitsState.truncated}
                            onOpenTroop={openTroopFromItem}
                            onOpenCodeHit={openCodeHit}
                            onOpenAsset={openAssetInViewer}
                            onReplaceEverywhere={() => {
                              if (selectedItemId) openBulkFromItem(selectedItemId, "replace");
                            }}
                            onRemoveEverywhere={() => {
                              if (selectedItemId) openBulkFromItem(selectedItemId, "remove");
                            }}
                          />
                            }
                          />
                        ) : activeTable === "troops" ? (
                          <TroopForm
                            record={selectedEntry.record}
                            schema={schema}
                            editorKey={selectedEntry.key}
                            draft={selectedEntry.draft}
                            isNative={selectedEntry.isNative}
                            readOnly={!data.coreProject || !data.atlasFound}
                            editor={editor}
                            baseRecord={baseRecordForEntry(selectedEntry)}
                            cleared={editor.cleared[selectedEntry.key] ?? {}}
                            computed={selectedComputed}
                            warnings={selectedWarnings}
                            factionOptions={factionOptions}
                            troopOptions={troopOptions}
                            saving={saving}
                            saveError={saveError}
                            duplicate={dupEntryKeys.has(selectedEntry.key)}
                            onEdit={(draftKey, value, label) => editValue(selectedEntry, draftKey, value, label)}
                            onClearToggle={(field, clear) => toggleClear(selectedEntry, field, clear)}
                            onSave={saveSelected}
                            onOpenCode={openCode}
                            onNativeOverride={() => openOverrideForNative(selectedEntry.record)}
                            onCancelDraft={() => {
                              if (selectedEntry.draft) cancelDraft(selectedEntry.draft);
                            }}
                            factionLabel={selectedFactionLabel}
                            equipment={
                          <TroopRail
                            section="equipment"
                            record={selectedEntry.record}
                            inventoryIds={selectedInventoryIds}
                            itemsById={itemsById}
                            allItems={allItems}
                            troopsById={troopsById}
                            projectTroops={entries.filter((e) => !e.isNative).map((e) => e.record)}
                            parties={projectParties}
                            onAddItem={(id) => editInventory(addToListText(inventoryText, id), `eşya ekle: ${id}`)}
                            onRemoveItem={(idx) => editInventory(removeFromListText(inventoryText, idx), `eşya çıkar #${idx + 1}`)}
                            onMoveItem={(idx, delta) =>
                              editInventory(moveInListText(inventoryText, idx, delta), delta < 0 ? "yukarı taşı" : "aşağı taşı")
                            }
                            onSelectTroopId={selectTroopById}
                          />
                            }
                            links={
                          <TroopRail
                            section="links"
                            record={selectedEntry.record}
                            inventoryIds={selectedInventoryIds}
                            itemsById={itemsById}
                            allItems={allItems}
                            troopsById={troopsById}
                            projectTroops={entries.filter((e) => !e.isNative).map((e) => e.record)}
                            parties={projectParties}
                            onAddItem={(id) => editInventory(addToListText(inventoryText, id), `eşya ekle: ${id}`)}
                            onRemoveItem={(idx) => editInventory(removeFromListText(inventoryText, idx), `eşya çıkar #${idx + 1}`)}
                            onMoveItem={(idx, delta) =>
                              editInventory(moveInListText(inventoryText, idx, delta), delta < 0 ? "yukarı taşı" : "aşağı taşı")
                            }
                            onSelectTroopId={selectTroopById}
                          />
                            }
                          />
                        ) : (
                          <SchemaForm
                            record={selectedEntry.record}
                            schema={schema}
                            meta={getTableMeta(activeTable)}
                            editorKey={selectedEntry.key}
                            draft={selectedEntry.draft}
                            isNative={selectedEntry.isNative}
                            readOnly={!data.coreProject || !data.atlasFound}
                            editor={editor}
                            baseRecord={baseRecordForEntry(selectedEntry)}
                            cleared={editor.cleared[selectedEntry.key] ?? {}}
                            computed={selectedComputed}
                            warnings={selectedWarnings}
                            saving={saving}
                            saveError={saveError}
                            duplicate={dupEntryKeys.has(selectedEntry.key)}
                            brfIndex={brfIndex}
                            getRefOptions={getRefOptions}
                            troopIndexOptions={troopIndexOptions}
                            links={
                          <RecordRail
                            table={activeTable}
                            schema={schema}
                            meta={getTableMeta(activeTable)}
                            record={selectedEntry.record}
                            display={(sf, part) => displayForEntry(selectedEntry, sf, part)}
                            reverseUses={reverseUses}
                            forwardRefs={forwardRefs}
                            codeHits={codeHitsState.hits}
                            codeHitsLoading={codeHitsState.loading}
                            codeHitsTruncated={codeHitsState.truncated}
                            brfIndex={brfIndex}
                            onOpenRecord={openRecordByTable}
                            onOpenCodeHit={openCodeHit}
                            onOpenAsset={openAssetInViewer}
                            onOpenBridge={openBridge}
                          />
                            }
                            onEdit={(draftKey, value, label) => editValue(selectedEntry, draftKey, value, label)}
                            onClearToggle={(field, clear) => toggleClear(selectedEntry, field, clear)}
                            onSave={saveSelected}
                            onOpenCode={openCode}
                            onNativeOverride={() => openOverrideForNative(selectedEntry.record)}
                            onCancelDraft={() => {
                              if (selectedEntry.draft) cancelDraft(selectedEntry.draft);
                            }}
                          />
                        )}
                      </div>
                    ) : (
                      <div style={{ flex: 1, display: "flex", alignItems: "center", justifyContent: "center" }}>
                        {filteredEntries.length === 0 && onlyWritten ? (
                          <CenterNote
                            icon="info"
                            title={`Bu projede henüz ${getTableMeta(activeTable).recordLabel.toLocaleLowerCase("tr")} yok.`}
                            body="Yeni bir tane oluşturun ya da oyunun kendi kayıtlarından birini açıp değiştirin."
                            actionLabel="Oyunun kayıtlarını göster"
                            onAction={() => setOnlyWritten(false)}
                          />
                        ) : (
                          <CenterNote
                            icon="info"
                            title={`Soldan bir ${getTableMeta(activeTable).recordLabel.toLocaleLowerCase("tr")} seçin.`}
                          />
                        )}
                      </div>
                    )}

                  </div>

                  {/* Bottom strip (hidden while the bulk edit panel is open) */}
                  {!bulkOpen && (devDetails || selectedWarnings.length > 0) ? (
                  <div
                    style={{
                      flexShrink: 0,
                      borderTop: "1px solid var(--border)",
                      background: "var(--surface-subtle)",
                      display: "grid",
                      gridTemplateColumns: devDetails
                        ? "minmax(260px, 1.2fr) minmax(200px, 1fr) minmax(240px, 1.2fr)"
                        : "1fr",
                      gap: 0,
                      maxHeight: 146,
                      overflow: "hidden",
                    }}
                  >
                    <div className="uw-dev" style={{ padding: "5px 10px", borderRight: "1px solid var(--border)", overflow: "auto", minHeight: 0 }}>
                      <div style={{ fontSize: "var(--fs-xs)", fontWeight: 700, color: "var(--muted)", letterSpacing: "0.03em", textTransform: "uppercase" }}>
                        Kaynak Önizleme / Fark
                      </div>
                      {sourcePreview ? (
                        <>
                          <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 2 }}>
                            {sourcePreview.title}
                          </div>
                          <pre
                            className="mono"
                            style={{
                              margin: "3px 0 0",
                              fontSize: "var(--fs-xs)",
                              lineHeight: 1.35,
                              whiteSpace: "pre",
                              overflow: "auto",
                              color: "var(--text)",
                            }}
                          >
                            {sourcePreview.lines.map((line, i) => (
                              <div
                                key={i}
                                style={{
                                  background:
                                    i === sourcePreview.highlight
                                      ? "rgba(80,140,255,0.18)"
                                      : selectedComputed.edits.some((e) => line.trim().startsWith(`${e.name} `))
                                        ? "rgba(255,180,0,0.14)"
                                        : undefined,
                                }}
                              >
                                <span style={{ color: "var(--faint)", display: "inline-block", width: 34, textAlign: "right", marginRight: 8 }}>
                                  {sourcePreview.startLine + i}
                                </span>
                                {line}
                              </div>
                            ))}
                          </pre>
                          <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 2 }}>
                            {selectedEntry?.isNative
                              ? "Salt okunur Native kayıt."
                              : selectedComputed.clears.length + selectedComputed.edits.length > 0
                                ? `Kaydet: yalnız ${selectedComputed.clears.length + selectedComputed.edits.length} alan işlenir (${[
                                    ...selectedComputed.clears.map((f) => `↺${f}`),
                                    ...selectedComputed.edits.map((e) => e.name),
                                  ].join(", ")})`
                                : "Değişiklik yok."}
                          </div>
                        </>
                      ) : (
                        <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", marginTop: 4 }}>Kayıt seçilmedi.</div>
                      )}
                    </div>
                    <div style={{ padding: "5px 10px", borderRight: "1px solid var(--border)", overflow: "auto", minHeight: 0 }}>
                      <div style={{ fontSize: "var(--fs-xs)", fontWeight: 700, color: "var(--muted)", letterSpacing: "0.03em", textTransform: "uppercase" }}>
                        Uyarılar ({selectedWarnings.length})
                      </div>
                      {selectedWarnings.length === 0 ? (
                        <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", marginTop: 4 }}>Uyarı yok.</div>
                      ) : (
                        <ul style={{ margin: "3px 0 0", paddingLeft: 16, fontSize: "var(--fs-xs)", color: "var(--warning)", lineHeight: 1.4 }}>
                          {selectedWarnings.slice(0, 8).map((w, i) => (
                            <li key={i}>{w.text}</li>
                          ))}
                          {selectedWarnings.length > 8 ? <li>+{selectedWarnings.length - 8} uyarı daha</li> : null}
                        </ul>
                      )}
                    </div>
                    <div className="uw-dev" style={{ padding: "5px 10px", overflow: "auto", minHeight: 0 }}>
                      <div style={{ fontSize: "var(--fs-xs)", fontWeight: 700, color: "var(--muted)", letterSpacing: "0.03em", textTransform: "uppercase" }}>
                        Kilit & Kayıt Etkisi
                      </div>
                      <div style={{ fontSize: "var(--fs-xs)", color: "var(--text)", marginTop: 3, lineHeight: 1.4 }}>{lockPrediction}</div>
                      <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 3, lineHeight: 1.35 }}>
                        Kesin sonuç uw build kayıt etkisi raporunda çıkar; oyun içi davranış CHECKUP oyun deneyiyle
                        kanıtlanır. Atölye "kayıt güvenli" demez.
                      </div>
                    </div>
                  </div>
                  ) : null}

                  {/* Status line (developer details only) */}
                  <div
                    className="uw-dev"
                    style={{
                      flexShrink: 0,
                      display: "flex",
                      alignItems: "center",
                      gap: 10,
                      padding: "3px 10px",
                      borderTop: "1px solid var(--border)",
                      background: "var(--surface)",
                      fontSize: "var(--fs-xs)",
                      color: "var(--muted)",
                      flexWrap: "wrap",
                    }}
                  >
                    <span>kayıt {entries.filter((e) => !e.isNative && !e.draft).length}</span>
                    <span>* taslak {unsavedDrafts}</span>
                    {otherTabDirtyCount > 0 ? <span>diğer sekme: {otherTabDirtyCount} kirli</span> : null}
                    <span>
                      seçili: {selectedEntry ? `${selectedEntry.record.id} · ${selectedComputed.dirtyParts} kirli alan` : "yok"}
                    </span>
                    {bulkOpen ? <span>toplu seçim: {bulkSelection.size}</span> : null}
                    {pinnedA ? (
                      <span>A: {sideOptions.find((o) => o.value === pinnedA)?.label ?? "sabit"}</span>
                    ) : null}
                    {pinnedB ? (
                      <span>B: {sideOptions.find((o) => o.value === pinnedB)?.label ?? "sabit"}</span>
                    ) : null}
                    <span>{data.atlasFound ? "atlas bağlı" : "atlas yok"}</span>
                    <span>geri al sınırı (S28 ortak): {historyState.maxSteps} adım / {Math.round(historyState.maxBytes / (1024 * 1024))} MB</span>
                    <span>
                      yedek: <span className="mono">.uw-studio/backups/kayit/</span> (son 20)
                    </span>
                  </div>
                </>
              )}
            </>
          )}
        </>
      )}

      {compareOpen && schema && data ? (
        <ComparePanel
          activeTable={activeTable}
          sideOptions={sideOptions}
          resolveSide={resolveCompareSide}
          initialA={compareInitialA}
          initialB={compareInitialB}
          loadBaseSide={loadCompareBaseSide}
          onApply={(changes, label) => {
            void applyDraftChanges(changes, label);
          }}
          onOpenCode={openCodeHit}
          onClose={() => setCompareOpen(false)}
          error={saveError}
          saving={saving}
        />
      ) : null}

      {rowMenu && rowMenuEntry ? (
        <>
          <div
            style={{ position: "fixed", inset: 0, zIndex: 40 }}
            onClick={() => setRowMenu(null)}
            onContextMenu={(e) => {
              e.preventDefault();
              setRowMenu(null);
            }}
          />
          <div
            role="menu"
            aria-label={`${rowMenuEntry.record.id} işlemleri`}
            style={{
              position: "fixed",
              left: rowMenu.x,
              top: rowMenu.y,
              zIndex: 41,
              minWidth: 214,
              background: "var(--surface)",
              border: "1px solid var(--border)",
              borderRadius: 4,
              boxShadow: "0 6px 20px rgba(0,0,0,0.35)",
              padding: "4px 0",
              fontSize: "var(--fs-sm)",
            }}
          >
            {[
              {
                label: "Kaydı Aç",
                disabled: false,
                title: "Kaydı orta formda aç",
                danger: false,
                onClick: () => {
                  if (bulkOpen) {
                    setBulkOpen(false);
                    setBulkPreset(null);
                  }
                  setSelectedKey(rowMenuEntry.key);
                  setSaveError(null);
                  setRowMenu(null);
                },
              },
              {
                label: "Kodu Aç",
                disabled: rowMenuEntry.isNative || rowMenuEntry.draft !== null,
                title:
                  rowMenuEntry.isNative || rowMenuEntry.draft !== null
                    ? "Salt okunur / taslak kaydın kaynak satırı yok"
                    : "Kaydın .uw kaynak satırını düzenleyicide aç",
                danger: false,
                onClick: () => {
                  if (!rowMenuEntry.isNative && !rowMenuEntry.draft) {
                    openEditor(
                      resolveProjectFile(rowMenuEntry.record.file, workspace),
                      rowMenuEntry.record.line,
                    );
                  }
                  setRowMenu(null);
                },
              },
              {
                label: "A olarak sabitle",
                disabled: false,
                title: "Karşılaştırmada A kaydı olarak sabitle",
                danger: false,
                onClick: () => {
                  setPinnedA(compareOptionValue(activeTable, rowMenuEntry.key));
                  pushConsole(`ℹ A olarak sabitlendi: ${rowMenuEntry.record.id}`);
                  setRowMenu(null);
                },
              },
              {
                label: "B olarak sabitle",
                disabled: false,
                title: "Karşılaştırmada B kaydı olarak sabitle",
                danger: false,
                onClick: () => {
                  setPinnedB(compareOptionValue(activeTable, rowMenuEntry.key));
                  pushConsole(`ℹ B olarak sabitlendi: ${rowMenuEntry.record.id}`);
                  setRowMenu(null);
                },
              },
              {
                label: bulkSelection.has(rowMenuEntry.key)
                  ? "Toplu seçimden çıkar"
                  : "Toplu seçime ekle",
                disabled: !canEditEntry(rowMenuEntry),
                title: canEditEntry(rowMenuEntry)
                  ? "Toplu düzenleme seçimine ekle / çıkar"
                  : "Native kayıt salt okunur",
                danger: false,
                onClick: () => {
                  toggleBulkKey(rowMenuEntry.key);
                  setBulkOpen(true);
                  setRowMenu(null);
                },
              },
              {
                label: "Taslağı İptal Et",
                disabled: !rowMenuEntry.draft,
                title: rowMenuEntry.draft
                  ? "Kaydedilmemiş taslağı iptal et (diskte iz kalmaz)"
                  : "Yalnız kaydedilmemiş taslaklarda",
                danger: true,
                onClick: () => {
                  if (rowMenuEntry.draft) cancelDraft(rowMenuEntry.draft);
                  setRowMenu(null);
                },
              },
              {
                label: "Sil (new kaydı)",
                disabled: !rowMenuDeleteEligibility.ok || saving,
                title: rowMenuDeleteEligibility.reason,
                danger: true,
                onClick: () => {
                  void removeRecord(rowMenuEntry, "delete");
                },
              },
              {
                label: "Override'ı Geri Al",
                disabled: !rowMenuRevertEligibility.ok || saving,
                title: rowMenuRevertEligibility.reason,
                danger: true,
                onClick: () => {
                  void removeRecord(rowMenuEntry, "revert_override");
                },
              },
            ]
              .filter((item) => item.label !== "Taslağı İptal Et" || rowMenuEntry.draft !== null)
              .map((item) => (
                <button
                  key={item.label}
                  type="button"
                  role="menuitem"
                  disabled={item.disabled}
                  title={item.title}
                  onClick={item.onClick}
                  style={{
                    display: "block",
                    width: "100%",
                    textAlign: "left",
                    padding: "5px 10px",
                    background: "transparent",
                    border: "none",
                    color: item.danger ? "var(--error)" : "var(--text)",
                    opacity: item.disabled ? 0.42 : 1,
                    cursor: item.disabled ? "default" : "pointer",
                    fontSize: "var(--fs-sm)",
                  }}
                >
                  {item.label}
                </button>
              ))}
          </div>
        </>
      ) : null}

      {dialog && schema && workspace ? (
        <NewRecordDialog
          key={dialog.mode === "duplicate" ? `dup:${dialog.source?.id}:${dialog.source?.file}` : "new"}
          root={workspace}
          schema={schema}
          atlasTroops={atlasRecords}
          projectTroops={projectRecords}
          projectFiles={Object.keys(data?.fileHashes ?? {})}
          defaultFile={defaultTargetFile()}
          duplicateSource={dialog.mode === "duplicate" ? dialog.source : null}
          recordLabel={getTableMeta(activeTable).recordLabel}
          onCancel={() => setDialog(null)}
          onCreate={createDraft}
        />
      ) : null}
    </div>
  );
}
