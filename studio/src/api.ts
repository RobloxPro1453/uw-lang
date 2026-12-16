// Frontend <-> Tauri backend contract. The Rust side (studio/src-tauri) must
// implement exactly these command names and payload shapes; file/process
// access goes only through these invoke() wrappers. The shell chrome
// (TitleBar/App) additionally uses the Tauri window/dialog plugins directly
// for window controls and confirmations — that is the one deliberate
// exception to "no other way across", kept visible here.
//
// Job output streaming: long `uw` jobs emit one Tauri event per output line:
//   listen("uw-log", (e) => ...)  // e.payload: string
// and the `run_job` command resolves with the process exit code.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { ask as askDialog, open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";

export interface ModBlockRef {
  id: string;
  label: string;
}

export interface ModRecordRef {
  id: string;
}

export interface ModTableInfo {
  blocks: ModBlockRef[];
  records: ModRecordRef[];
}

export interface ModSummary {
  folder: string;
  uwDir: string;
  tables: Record<string, ModTableInfo>;
  variables: string[];
  report: string | null;
  blockCount: number;
  recordCount: number;
}

export interface XrefHit {
  kind: string; // "call" | "mention" | ...
  opName: string;
  blockLabel: string;
  table: string;
}

export interface RecordRow {
  id: string;
  value: unknown;
}

export interface FileEntry {
  /** Absolute path. */
  path: string;
  /** Path relative to the listed root (dirs end with "/"). */
  rel: string;
  name: string;
  kind: "file" | "dir";
  ext: string;
}

export interface Diagnostic {
  file: string;
  line: number;
  column: number;
  endLine: number;
  endColumn: number;
  severity: string; // "error" | "warning" | ...
  code: string;
  message: string;
  help?: string;
}

/** Result of `list_files`: entries plus whether the backend caps cut the
 *  listing short (4000 entries / depth 6 on the Rust side). */
export interface ListFilesResult {
  entries: FileEntry[];
  truncated: boolean;
}

/** Result of `project_records`: the tables plus scan warnings (skipped
 *  files, caps) so panels never present a partial scan as complete. */
export interface ProjectRecordsResult {
  tables: Record<string, { id: string; value: unknown }[]>;
  warnings: string[];
  skippedFiles: number;
  truncated: boolean;
}

/** The one severity normalization every surface (Problems counts/filter,
 *  StatusBar, ActivityBar badge, Play preflight, editor markers) shares,
 *  so the numbers can never disagree. Backend emits "error"/"warning";
 *  case/whitespace and common aliases are tolerated. */
export function severityOf(d: { severity?: string | null }): "error" | "warning" | "info" {
  const s = (d.severity ?? "").trim().toLowerCase();
  if (s === "error" || s === "err" || s === "fatal" || s === "critical") return "error";
  if (s === "warning" || s === "warn") return "warning";
  return "info";
}

/** Single-segment name check for "new folder/file under the workspace root"
 *  creations (TitleBar menu + Explorer inline create share this one rule). */
export function validateCreateName(
  raw: string,
): { ok: true; name: string } | { ok: false; error: string } {
  const name = raw.trim();
  if (name === "") return { ok: false, error: "Bir ad yazın." };
  if (name === "." || name === "..") return { ok: false, error: "“.” ve “..” ad olarak kullanılamaz." };
  if (/[/\\:*?"<>|]/.test(name)) {
    return { ok: false, error: "Ad; / \\ : * ? \" < > | karakterlerini içeremez." };
  }
  if (name.endsWith(".")) return { ok: false, error: "Ad nokta ile bitemez." };
  return { ok: true, name };
}

export interface FlowClusterMeta {
  id: string;
  label: string;
  node_count: number;
  kinds: string[];
  min_level: number;
  max_level: number;
}

export interface FlowSummary {
  node_count: number;
  edge_count: number;
  max_level: number;
  entry_points: string[];
  orphans: string[];
  unreachable: string[];
  component_count: number;
  cluster_count: number;
  by_kind: Record<string, number>;
  clusters: FlowClusterMeta[];
}

/** One `uw-flow/1` edge (object form). `via_condition` is additive: true when the
 *  arrow was found in a condition block (a menu option's or dialog line's "when"),
 *  false/absent for consequence, on-enter, transition and one-hop stub edges. */
export interface FlowEdge {
  from?: string | number;
  to?: string | number;
  op?: string;
  via_option?: string | null;
  option_index?: number | null;
  via_condition?: boolean;
  [k: string]: unknown;
}

/** Flow graph in the `uw-flow/1` shape serialized by the Rust `data::Flow`
 *  (nodes/edges with options, on_enter hooks, statements). Treat loosely. */
export type FlowData = {
  nodes: Array<{
    id: string;
    kind: string;
    index: number;
    text: string;
    stub?: boolean;
    summary_tr?: string;
    options?: Array<{
      id: string;
      text: string;
      index: number;
      conditional?: boolean;
      goes_to?: Array<{ op: string; to: string }>;
    }>;
    on_enter_goes_to?: Array<{ op: string; to: string }>;
    on_enter_does?: Array<{ op: string; args?: string[] }>;
    level?: number;
    cluster?: string;
    is_entry?: boolean;
    is_orphan?: boolean;
    [k: string]: unknown;
  }>;
  edges: Array<[number, number, FlowEdge?] | FlowEdge>;
  summary?: FlowSummary;
  clusters?: FlowClusterMeta[];
  [k: string]: unknown;
};

/** BRF bounding box (`parse_brf_summary` / `parse_brf_mesh`). */
export interface BrfBbox {
  min: [number, number, number];
  max: [number, number, number];
}

export interface BrfMeshSummary {
  name: string;
  materialName: string;
  flags: number;
  vertexCount: number;
  positionCount: number;
  triangleCount: number;
  extraFrames: number;
  boneGroups: number;
  bbox: BrfBbox | null;
  hasTangents: boolean;
  warbandFormat: boolean;
  /** Mesh material's `diffuse_a`, when resolvable (local material first,
   *  then sibling-resolved — same resolution as mesh detail); `null`
   *  when the material is unknown/empty. Present before detail loads. */
  textureName: string | null;
  /** First existing `<name>.dds` next to the origin `.brf`; `null` when
   *  none exists — the pre-detail missing-texture badge signal. */
  texturePath: string | null;
}

export interface BrfMaterial {
  name: string;
  flags: number;
  shaderName: string;
  diffuseA: string;
  diffuseB: string;
  bump: string;
  environ: string;
  specular: string;
  specularCoeff: number;
  specularColor: [number, number, number];
}

export interface BrfSummary {
  path: string;
  fileName: string;
  sizeBytes: number;
  warband: boolean;
  rfver: number | null;
  meshes: BrfMeshSummary[];
  materials: BrfMaterial[];
  textures: string[];
  shaders: string[];
  skeletons: string[];
  skeletonAnims: string[];
  bodies: string[];
  warnings: string[];
}

/**
 * One expanded BRF mesh (base frame). `positions`/`normals`/`tangents` are
 * base64 little-endian f32 triples per vertex, `uvs` raw f32 pairs (v is NOT
 * flipped — decision pending the Phase-0 screenshot check, see
 * docs/bilgi/brf-formati.md), `indices` base64 LE u32 per triangle corner.
 * `colors` is base64 LE **u32 per vertex** (bytes R,G,B,A in file order —
 * decode as U32 and expand, never as f32); present only when some vertex
 * color is not opaque white. `tangents`/`tangentHandedness` only for
 * Warband tangent-space meshes.
 */
export interface BrfMeshDetail {
  path: string;
  fileName: string;
  name: string;
  materialName: string;
  flags: number;
  vertexCount: number;
  triangleCount: number;
  bbox: BrfBbox | null;
  positions: string;
  normals: string;
  uvs: string;
  indices: string;
  colors: string | null;
  tangents: string | null;
  tangentHandedness: string | null;
  textureName: string | null;
  texturePath: string | null;
  warnings: string[];
}

export const api = {
  /** Loads (and caches in the backend) `<folder>/uw/` decompile output. */
  loadMod(folder: string): Promise<ModSummary> {
    return invoke("load_mod", { folder });
  },
  getBlockText(label: string): Promise<string> {
    return invoke("get_block_text", { label });
  },
  getRecordText(id: string): Promise<string> {
    return invoke("get_record_text", { id });
  },
  xrefsFor(target: string): Promise<XrefHit[]> {
    return invoke("xrefs_for", { target });
  },
  listRecords(table: string, folder?: string): Promise<RecordRow[]> {
    return invoke("list_records", { table, folder: folder ?? null });
  },
  /** Flow graph projected from the cached mod (call after loadMod). */
  flowFromMod(): Promise<FlowData> {
    return invoke("flow_from_mod");
  },
  /** Built-in demo flow (no folder needed). */
  flowDemo(): Promise<FlowData> {
    return invoke("flow_demo");
  },
  listFiles(root: string): Promise<ListFilesResult> {
    return invoke("list_files", { root });
  },
  readTextFile(path: string): Promise<string> {
    return invoke("read_text_file", { path });
  },
  /** Replaces the quoted text of one `talk`/`reply` source line (Dialog
   *  Graph write side; line must still be a talk/reply line, candidate is
   *  re-parsed before the atomic write). */
  talkLineSave(
    root: string,
    file: string,
    line: number,
    text: string,
    fromState: string,
    toState: string,
    player: boolean,
  ): Promise<string> {
    return invoke("talk_line_save", { root, file, line, text, fromState, toState, player });
  },
  writeTextFile(path: string, content: string): Promise<void> {
    return invoke("write_text_file", { path, content });
  },
  /** Creates a directory (including parents); rejects empty paths and the kit folder. */
  createDir(path: string): Promise<void> {
    return invoke("create_dir", { path });
  },
  /** `uw check --json <root>`; resolves with parsed diagnostics. */
  runCheck(root: string): Promise<Diagnostic[]> {
    return invoke("run_check", { root });
  },
  /** Runs the `uw` CLI with args; output lines stream via "uw-log" events.
   *  Resolves with the exit code. */
  runJob(args: string[], cwd?: string): Promise<number> {
    return invoke("run_job", { args, cwd: cwd ?? null });
  },
  /** One output line of a running job. */
  onLog(cb: (line: string) => void): Promise<UnlistenFn> {
    return listen<string>("uw-log", (e) => cb(e.payload));
  },
  /** Decode any supported image (incl. .dds/.tga) to a PNG data URL. */
  convertImageToPngDataUrl(path: string): Promise<string> {
    return invoke("convert_image_to_png_data_url", { path });
  },
  /** Write an edited PNG data URL to disk: as PNG, or encoded to DDS (BC1). */
  writeImageFile(path: string, pngDataUrl: string, format: "png" | "dds"): Promise<void> {
    return invoke("write_image_file", { path, pngDataUrl, format });
  },
  /** Image file as a data URL (Photo preview, no asset protocol needed). */
  readImageDataUrl(path: string): Promise<string> {
    return invoke("read_image_data_url", { path });
  },
  /** Folder from the command line (`--folder <dir>`), if any. */
  initialFolder(): Promise<string | null> {
    return invoke("initial_folder");
  },
  /** Launch an external executable detached (the game, Play panel). */
  launchExe(path: string, args: string[] = [], cwd?: string): Promise<void> {
    return invoke("launch_exe", { path, args, cwd: cwd ?? null });
  },
  /** Last N lines of a log file (rgl_log tail). */
  readLogTail(path: string, lines = 300): Promise<string> {
    return invoke("read_log_tail", { path, lines });
  },
  /**
   * Records parsed directly from a UW project's own .uw sources (no
   * decompile output needed): tables { tableName: [{id, value}] } where
   * value is an array of field tokens (strings), plus scan warnings for
   * skipped files/caps. Used by Forge/Translate on UW projects.
   */
  projectRecords(root: string): Promise<ProjectRecordsResult> {
    return invoke("project_records", { root });
  },
  /**
   * Writes ONE edited text field back into its `.uw` source file under `root`
   * (Translate/Forge, UW-project source only). The backend anchors on the
   * record header (kind -> `table`, plus `recordId`) and the `field` name,
   * replaces only that field's string literal, and refuses (rejects) when the
   * anchor is missing or ambiguous — no file is touched then. Resolves with
   * the saved file's path.
   */
  saveRecordText(
    root: string,
    table: string,
    recordId: string,
    field: string,
    text: string,
  ): Promise<string> {
    return invoke("save_record_text", { root, table, recordId, field, text });
  },
  /** Detected PhotoCraft executable path, if installed (Photo bench). */
  photocraftPath(): Promise<string | null> {
    return invoke("photocraft_path");
  },
  /** Download/refresh the managed portable Photocraft copy from GitHub
   *  releases and return its exe path. */
  photocraftEnsure(): Promise<string> {
    return invoke("photocraft_ensure");
  },
  /** `uw words --json` from a directory that has the atlas (Atlas panel). */
  atlasWords(): Promise<string> {
    return invoke("atlas_words_json");
  },
  /** Lightweight project + Native Atlas table entries for SearchSelect pickers. */
  atlasTableEntries(table: string, root?: string | null): Promise<AtlasTableEntry[]> {
    return invoke("atlas_table_entries", { root: root ?? null, table });
  },
  /** `uw explain --json <word>` plain-text explanation for Monaco hover tooltips. */
  explainWord(word: string, root?: string | null): Promise<string | null> {
    return invoke("explain_word_json", { word, root: root ?? null });
  },
  /** AST-indexed top-level UW declarations across `.uw` files in `root` (Monaco IntelliSense / F12). */
  workspaceSymbols(root: string): Promise<WorkspaceSymbol[]> {
    return invoke("workspace_symbols", { root });
  },
  /** `uw coverage --json` stdout (single JSON object, Coverage panel).
   *  `all` adds `--all`: the empty list then also carries hook/op cells. */
  coverageJson(all: boolean): Promise<string> {
    return invoke("coverage_json", { all });
  },
  /** Raw line search over the project's `.uw` sources + languages CSVs
   *  (References panel): every line containing the needle, whole-word by
   *  default, substring with `part`. */
  referencesSearch(root: string, needle: string, part: boolean): Promise<ReferencesResult> {
    return invoke("references_search", { root, needle, part });
  },
  /** Stateless `.uw` snapshot (path+mtime+size) for the Watch poll loop. */
  watchSnapshot(root: string): Promise<WatchSnapshotResult> {
    return invoke("watch_snapshot", { root });
  },
  /** Zips a module folder for publishing (entries under the folder name).
   *  Resolves with the destination path. */
  packageZip(root: string, dest: string): Promise<string> {
    return invoke("package_zip", { root, dest });
  },
  /** Typed record declarations of a UW project (Table Editor panel):
   *  schema fields with written flags + atlas-decoded effective values. */
  tableProjectRecords(root: string, table?: string): Promise<TableProjectRecordsResult> {
    return invoke("table_project_records", { root, table: table ?? null });
  },
  /** Writes edited field values of one declaration back to its source file
   *  (Table Editor save). `text` is the field's kit-layout value text. */
  tableSaveRecordFields(
    root: string,
    file: string,
    mode: "new" | "override",
    kind: string,
    id: string,
    fields: TableSaveFieldInput[],
  ): Promise<string> {
    return invoke("table_save_record_fields", { root, file, mode, kind, id, fields });
  },
  /** `uw graph --project <root> --json` document (`uw-flow/1`, Dialog Graph
   *  panel). The backend runs the CLI against a temp file and returns the
   *  parsed document. */
  graphFlowJson(root: string): Promise<FlowGraphDoc> {
    return invoke("graph_flow_json", { root });
  },
  /** The open project's lowered scripts (Sim panel list). */
  simProject(root: string): Promise<SimProjectResult> {
    return invoke("sim_project", { root });
  },
  /** Runs one lowered script on the headless Vm and returns the end state. */
  simRun(root: string, script: string, params: number[]): Promise<SimRunResult> {
    return invoke("sim_run", { root, script, params });
  },
  /** Native-base parties from the atlas (Map Editor base layer). */
  nativeParties(root: string): Promise<NativePartiesResult> {
    return invoke("native_parties", { root });
  },
  /** Rasterized Warband `map.txt` terrain PNG + world bounds (Map Editor). */
  readMapTerrain(root: string | null, dark: boolean): Promise<MapTerrainResult | null> {
    return invoke("read_map_terrain", { root, dark });
  },
  /** Extract a Three.js-ready 3D terrain mesh + heightfield directly from Warband's `map.txt`. */
  readMapTerrainMesh(root: string | null, dark: boolean): Promise<MapTerrainMeshResult | null> {
    return invoke("read_map_terrain_mesh", { root, dark });
  },
  /** Load Map Editor 2.0 spatial zones/routes from `.uw-studio/map_zones.json`. */
  mapZonesLoad(root: string): Promise<MapZonesDoc> {
    return invoke("map_zones_load", { root });
  },
  /** Save Map Editor 2.0 spatial zones/routes atomically to `.uw-studio/map_zones.json`. */
  mapZonesSave(root: string, doc: MapZonesDoc): Promise<MapZonesDoc> {
    return invoke("map_zones_save", { root, doc });
  },
  /** Export spatial zones/routes as a pure UW module (`import std.geo`). */
  mapZonesExportUw(root: string, relPath: string | null, doc: MapZonesDoc): Promise<MapZonesExportResult> {
    return invoke("map_zones_export_uw", { root, relPath, doc });
  },
  /** Ensure main.uw imports all generated Map Editor modules (`map_parties`, `map_icons`, ...). */
  mapSyncMainImports(root: string): Promise<string[]> {
    return invoke("map_sync_main_imports", { root });
  },
  /** Create a new party (`mode="new"`) or override a Native party (`mode="override"`) in project `.uw`. */
  mapUpsertPartyUw(
    root: string,
    mode: "new" | "override",
    id: string,
    name: string | null,
    likeId: string | null,
    x: number,
    y: number,
  ): Promise<MapPartyWriteResult> {
    return invoke("map_upsert_party_uw", { root, mode, id, name, likeId, x, y });
  },
  /** Safely delete a `new party.<id>` or `override party.<id>` declaration from its `.uw` file. */
  mapDeletePartyUw(
    root: string,
    file: string,
    mode: "new" | "override",
    id: string,
  ): Promise<string> {
    return invoke("map_delete_party_uw", { root, file, mode, id });
  },
  /** Scaffold a pure-UW custom map_icon, scene, or menu (+ encounter hook) into project `.uw`. */
  mapScaffoldLocationAsset(
    root: string,
    spec: MapLocationAssetSpec,
  ): Promise<MapLocationAssetResult> {
    return invoke("map_scaffold_location_asset", { root, spec });
  },
  /** Render a Native atlas record (script/menu/presentation/dialog/...) as UW code in-process (`uw view`). */
  viewNativeRecord(target: string, root?: string | null): Promise<NativeViewResult> {
    return invoke("view_native_record", { root: root ?? null, target });
  },
  /** Scaffold a validated `override <target>` block into `features/overrides.uw` atomically. */
  scaffoldNativeOverride(
    root: string,
    target: string,
    mode: "wrap" | "disable" | "replace",
  ): Promise<ScaffoldOverrideResult> {
    return invoke("scaffold_native_override", { root, target, mode });
  },
  /** Run `git` (allowlisted subcommands only, enforced in the backend) and
   *  capture output (Team panel). */
  runCaptureProg(program: string, args: string[], cwd?: string): Promise<CaptureResult> {
    return invoke("run_capture_prog", { program, args, cwd: cwd ?? null });
  },
  /** Parse a `.brf` file's summary (meshes/materials/textures/warnings). */
  parseBrfSummary(path: string): Promise<BrfSummary> {
    return invoke("parse_brf_summary", { path });
  },
  /** One expanded mesh from a `.brf` (base64 LE buffers; see BrfMeshDetail). */
  parseBrfMesh(path: string, meshName: string): Promise<BrfMeshDetail> {
    return invoke("parse_brf_mesh", { path, meshName });
  },
  /** Safely delete a file or folder strictly inside the active workspace. */
  deleteEntry(path: string, workspaceRoot: string): Promise<void> {
    return invoke("delete_entry", { path, workspaceRoot });
  },
  /** Safely rename a file or folder strictly inside the active workspace. */
  renameEntry(oldPath: string, newPath: string, workspaceRoot: string): Promise<void> {
    return invoke("rename_entry", { oldPath, newPath, workspaceRoot });
  },
  /** Reveal a file or folder in the OS file manager (Windows Explorer / Finder). */
  revealInExplorer(path: string): Promise<void> {
    return invoke("reveal_in_explorer", { path });
  },
  /** Unified UW Studio + CLI version, binary paths, channel, and PATH status. */
  ecosystemStatus(): Promise<EcosystemStatus> {
    return invoke("ecosystem_status");
  },
  /** Copy uw + uw-studio into %LOCALAPPDATA%\UW\bin and add to User PATH. */
  installEcosystemToPath(): Promise<string> {
    return invoke("install_ecosystem_to_path");
  },
  /** Check GitHub Releases (RobloxPro1453/uw-lang) for a newer UW version. */
  checkEcosystemUpdate(): Promise<EcosystemUpdateInfo> {
    return invoke("check_ecosystem_update");
  },
  /** Download and atomically swap uw.exe + uw-studio.exe from the latest GitHub Release. */
  applyEcosystemUpdate(): Promise<string> {
    return invoke("apply_ecosystem_update");
  },
};

export interface EcosystemStatus {
  studioVersion: string;
  studioPath: string;
  uwVersion: string | null;
  uwPath: string | null;
  channel: "dev" | "release" | string;
  installBinDir: string;
  inPath: boolean;
}

export interface EcosystemUpdateInfo {
  current: string;
  latest: string | null;
  updateAvailable: boolean;
  url: string;
  error: string | null;
}

export interface CaptureResult {
  code: number;
  stdout: string;
  stderr: string;
}

/** One coverage section (`uw coverage --json`: ops/tables/hooks/game_hooks). */
export interface CoverageSection {
  filled: number;
  total: number;
  percent: number;
  gold?: number;
}

/** One `references_search` hit: a project-relative file + line containing
 *  the needle (the trimmed line text). */
export interface ReferenceHit {
  file: string;
  line: number;
  text: string;
}

export interface ReferencesResult {
  hits: ReferenceHit[];
  truncated: boolean;
}

export interface WatchEntry {
  path: string;
  mtime: number;
  len: number;
}

export interface WatchSnapshotResult {
  entries: WatchEntry[];
  truncated: boolean;
}

/** One schema-typed field of a project record (Table Editor). `value` is the
 *  effective JSON value (atlas-decoded when possible, else the written
 *  literal); `text` is its kit-layout spelling. */
export interface TableField {
  name: string;
  ty: string;
  written: boolean;
  value: unknown;
  text: string;
}

/** One `new … like …` / record `override …` declaration in a project. */
export interface TableRecord {
  kind: string;
  id: string;
  mode: "new" | "override" | "decompile";
  like: string | null;
  file: string;
  line: number;
  error: string | null;
  fields: TableField[];
}

export interface TableSchemaPart {
  name: string;
  ty: string | null;
  shift: number;
  width: number;
}

export interface TableSchemaField {
  name: string;
  ty: string;
  optional: boolean;
  parts: TableSchemaPart[];
}

export interface TableInfo {
  table: string;
  kind: string;
  fields: TableSchemaField[];
}

export interface TableProjectRecordsResult {
  tables: Record<string, TableRecord[]>;
  schemas: TableInfo[];
  warnings: string[];
  atlasFound: boolean;
  truncated: boolean;
  /** True when the folder is a core UW project (main.uw, not old-syntax mod). */
  coreProject: boolean;
}

/** One option of an `uw-flow/1` graph node (crates/uw_cli/src/flow_json.rs). */
export interface FlowGraphOption {
  index: number;
  id: string;
  text: string;
  conditional: boolean;
  goes_to: Array<{ op: string; to: string }>;
  condition?: unknown;
  does?: unknown;
}

/** One `uw-flow/1` node: a menu, dialog state, script, screen, scene… */
export interface FlowGraphNode {
  id: string;
  kind: string;
  index: number;
  text?: string;
  source?: string;
  stub?: boolean;
  detail_tr?: string;
  confidence?: string;
  on_enter_goes_to?: Array<{ op: string; to: string }>;
  on_enter_does?: unknown;
  options?: FlowGraphOption[];
  lines?: FlowGraphLine[];
}

export interface FlowGraphEdge {
  from: string;
  to: string;
  op: string;
  via_option?: string | null;
  option_index?: number;
  via_condition?: boolean;
}

/** The `uw-flow/1` document `uw graph --project --json` writes. */
/** One Native-base party from the atlas (Map Editor overlay). */
export interface NativeParty {
  id: string;
  name: string;
  kind: string;
  x: number;
  y: number;
  /** True for internal `{!}` / `pf_disabled` engine placeholder parties. */
  system?: boolean;
}

export interface NativePartiesResult {
  parties: NativeParty[];
  skipped: number;
}

export type MapZoneKind = "polygon" | "circle" | "route";

export interface MapZone {
  id: string;
  label: string;
  kind: MapZoneKind;
  color: string;
  points: Array<[number, number]>;
  radius: number;
  looping: boolean;
  notes: string;
}

export interface MapZonesDoc {
  version: number;
  zones: MapZone[];
}

export interface MapZonesExportResult {
  path: string;
  zoneCount: number;
  lines: number;
  code: string;
}

export interface MapTerrainMeshResult {
  positions: string;
  colors: string;
  faceCount: number;
  vertexCount: number;
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
  minZ: number;
  maxZ: number;
  gridSize: number;
  heightGrid: number[];
  sourcePath: string;
}

export interface MapPartyWriteResult {
  path: string;
  line: number;
  id: string;
  mode: "new" | "override" | string;
}

export interface NativeViewResult {
  target: string;
  code: string;
  writtenOps: number;
  totalOps: number;
}

export interface ScaffoldOverrideResult {
  path: string;
  line: number;
  target: string;
  alreadyExisted: boolean;
}

export interface WorkspaceSymbol {
  name: string;
  qualified: string;
  kind: "fn" | "var" | "const" | "class" | "event" | "record" | "override" | "menu" | "screen" | string;
  detail: string;
  doc?: string;
  meta?: string;
  file: string;
  line: number;
  column: number;
}

export interface AtlasTableEntry {
  id: string;
  label: string;
  source: "project" | "native" | "brf" | string;
  detail?: string;
}

export interface MenuOptionSpec {
  id: string;
  label: string;
  action: "scene" | "menu" | "return" | "custom";
  targetScene?: string;
  missionTemplate?: string;
  targetMenu?: string;
  customCode?: string;
}

export type MapLocationAssetSpec =
  | {
      kind: "map_icon";
      id: string;
      like_id?: string | null;
      mesh_name: string;
      scale?: number | null;
      party_id?: string | null;
    }
  | {
      kind: "scene";
      id: string;
      like_id?: string | null;
      scene_flags?: string[];
      mesh_name?: string | null;
      terrain_code?: string | null;
    }
  | {
      kind: "menu";
      id: string;
      text: string;
      mesh_name?: string | null;
      text_color?: string | null;
      menu_flags?: string[];
      party_id?: string | null;
      options?: MenuOptionSpec[];
    };

export interface MapLocationAssetResult {
  path: string;
  line: number;
  id: string;
  kind: string;
  code: string;
}

export interface MapTerrainResult {
  dataUrl: string;
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
  width: number;
  height: number;
  vertices: number;
  faces: number;
  sourcePath: string;
}

/** One lowered script of the open project (Sim panel). */
export interface SimScript {
  name: string;
  ops: number;
  origin: string | null;
}

export interface SimProjectResult {
  scripts: SimScript[];
  warnings: string[];
}

/** Observable end state of one sim run. `completed` is null on error. */
export interface SimRunResult {
  script: string;
  completed: boolean | null;
  error: string | null;
  steps: number;
  messages: string[];
  logMessages: string[];
  globals: Array<[string, number]>;
  currentMenu: number | null;
  currentScene: number | null;
  triggerResult: number;
  unboundNames: string[];
}

/** One `talk`/`reply` line of a dialog graph node (`uw-flow/1` lines[]). */
export interface FlowGraphLine {
  index: number;
  id: string;
  player: boolean;
  from: string;
  to: string;
  text: string;
  conditional?: boolean;
  origin?: string;
  goes_to?: Array<{ op: string; to: string }>;
}

export interface FlowGraphDoc {
  format: string;
  generator?: string;
  kit_hash?: string | null;
  roots: Array<{ id: string; why: string }>;
  nodes: FlowGraphNode[];
  edges: FlowGraphEdge[];
  unreachable?: string[];
  core?: boolean;
}

/** One edited field for `tableSaveRecordFields` (kit-layout value text). */
export interface TableSaveFieldInput {
  name: string;
  text: string;
}

/** Core-word coverage sub-object of the coverage report. */
export interface CoverageCore {
  words: number;
  reachable: number;
  total: number;
  percent: number;
  lowered: number;
  skipped: number;
}

/**
 * Parsed `uw coverage --json` report (crates/uw_cli/src/coverage.rs).
 * Fields the panel does not read (atlas paths, golden file names) stay
 * untyped extras; `empty` holds the unproven cell names (table cells, plus
 * hooks/ops cells when measured with `--all`).
 */
export interface CoverageReport {
  overall: number;
  ops: CoverageSection;
  tables: CoverageSection;
  hooks: CoverageSection;
  game_hooks: CoverageSection;
  core: CoverageCore;
  gold_cells: string[];
  empty: string[];
  tags_without_proof?: Array<{ test: string; cell: string; reason: string }>;
}

/**
 * One `uw words --json` NDJSON line (crates/uw_cli/src/words.rs), as returned
 * (raw stdout text) by `atlasWords()`.
 *
 * `table` is the structured facet added for the Atlas panel: the RAW atlas
 * table name of a game-name entry (`kind === "name"`, e.g. `"parties"`,
 * `"troops"` — the atlas key, not the readable kind in `detail`), and
 * `null` for `word`/`field`/`keyword` entries. It is additive: older `uw`
 * binaries omit the field entirely, so consumers must treat a missing
 * `table` exactly like `null` (`table?: string | null`).
 */
export interface AtlasEntry {
  label: string;
  kind: string; // "name" | "word" | "field" | "keyword"
  detail: string;
  table?: string | null;
}

export const dialogs = {
  pickFolder(title?: string): Promise<string | null> {
    return openDialog({
      directory: true,
      multiple: false,
      title: title ?? "Mod klasörü seç",
    }) as Promise<string | null>;
  },
  pickFile(title?: string, filters?: { name: string; extensions: string[] }[]): Promise<string | null> {
    return openDialog({
      directory: false,
      multiple: false,
      title: title ?? "Dosya seç",
      filters,
    }) as Promise<string | null>;
  },
  saveFile(title?: string, defaultPath?: string): Promise<string | null> {
    return saveDialog({ title, defaultPath }) as Promise<string | null>;
  },
  /** Warning confirmation (exit guards): resolves true when the user agrees
   *  to discard unsaved work. Panels reach the dialog plugin only here. */
  confirm(message: string, title = "UW Studio"): Promise<boolean> {
    return askDialog(message, { title, kind: "warning" });
  },
};

export const opener = {
  /** Open a path with the OS default application (PhotoCraft, Blender, …). */
  open(path: string): Promise<void> {
    return openPath(path);
  },
};

/** True when running inside the Tauri webview (false under `vite dev` in a
 *  plain browser, where invoke() would fail). Panels should degrade to a
 *  visible notice instead of crashing. */
export const inTauri = "__TAURI_INTERNALS__" in window;
