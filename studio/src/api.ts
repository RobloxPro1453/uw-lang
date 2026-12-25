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
import { openPath, openUrl } from "@tauri-apps/plugin-opener";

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
 *  listing short (`MAX_LIST_ENTRIES = 100_000` entries / `MAX_LIST_DEPTH = 16`
 *  in `studio/src-tauri/src/platform.rs`). Callers must show `truncated`. */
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

// ---------------------------------------------------------------------------
// Asset Atelier writes (S25b, asset_write.rs) and DDS inspection wrappers
// ---------------------------------------------------------------------------

export interface DdsLevelInfo {
  level: number;
  width: number;
  height: number;
  bytes: number;
}

export interface DdsWarning {
  code: string;
  detail: string;
}

export interface DdsInfo {
  width: number;
  height: number;
  format: string;
  fourcc: string | null;
  dx10: boolean;
  flags: number;
  caps: number;
  declaredMipCount: number;
  mipCount: number;
  levels: DdsLevelInfo[];
  dataBytes: number;
  fileBytes: number;
  expectedMaxMips: number;
  warbandCompatible: boolean;
  canPreview: boolean;
  warnings: DdsWarning[];
}

export interface AssetFingerprint {
  size: number;
  mtimeMs: number;
  sha256: string;
}

export interface AssetShaderOption {
  map: number;
  colorOp: number;
  alphaOp: number;
  flags: number;
}

export interface AssetShaderDetail {
  name: string;
  flags: number;
  requirements: number;
  technique: string;
  alternates: string[];
  options: AssetShaderOption[];
  unknownFlags: number;
  undefined: boolean;
}

export interface AssetMaterialDetail {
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
  unknownFlags: number;
}

export interface AssetTextureRefDetail {
  name: string;
  flags: number;
}

export interface AssetMeshInfo {
  name: string;
  flags: number;
  materialName: string;
  vertexCount: number;
  triangleCount: number;
  boneGroups: number;
  extraFrames: number;
}

export interface AssetNamedDetail {
  name: string;
  flags: number;
  count: number;
}

export interface AssetBrfIssue {
  severity: "error" | "warning" | "info";
  code: string;
  message: string;
  sectionIndex: number | null;
}

export interface AssetBrfDoc {
  path: string;
  sizeBytes: number;
  fingerprint: AssetFingerprint;
  warband: boolean;
  rfver: number | null;
  materials: AssetMaterialDetail[];
  shaders: AssetShaderDetail[];
  textures: AssetTextureRefDetail[];
  meshes: AssetMeshInfo[];
  skeletons: AssetNamedDetail[];
  animations: AssetNamedDetail[];
  bodies: AssetNamedDetail[];
  issues: AssetBrfIssue[];
}

export type BrfObjectKind = "mesh" | "material" | "texture" | "shader" | "skeleton" | "animation" | "body";

export type BrfEditOp =
  | { op: "renameObject"; kind: BrfObjectKind; oldName: string; newName: string }
  | { op: "setFlags"; kind: BrfObjectKind; name: string; flags: number }
  | {
      op: "setMaterial";
      name: string;
      newName?: string | null;
      shader?: string | null;
      slot?: "diffuseA" | "diffuseB" | "bump" | "environ" | "specular" | null;
      value?: string | null;
      flags?: number | null;
      coeff?: number | null;
      specularRgb?: [number, number, number] | null;
    }
  | { op: "deleteObject"; kind: BrfObjectKind; name: string }
  | { op: "duplicateObject"; kind: BrfObjectKind; source: string; newName: string }
  | {
      op: "addObject";
      kind: BrfObjectKind;
      name: string;
      fromPath?: string | null;
      fromName?: string | null;
      shader?: string | null;
      flags?: number | null;
      diffuseA?: string | null;
      diffuseB?: string | null;
      bump?: string | null;
      environ?: string | null;
      specular?: string | null;
      coeff?: number | null;
      specularRgb?: [number, number, number] | null;
    };

export interface AssetBrfSaveReport {
  path: string;
  relPath: string;
  bytesWritten: number;
  sha256: string;
  backupId: string | null;
  backupPath: string | null;
  verified: boolean;
  warnings: string[];
  errorCount: number;
  warningCount: number;
  opsApplied: number;
  fingerprint: AssetFingerprint;
}

export interface AssetBrfValidateResult {
  path: string;
  fingerprint: AssetFingerprint;
  issues: AssetBrfIssue[];
  errorCount: number;
  warningCount: number;
  infoCount: number;
  roundTripOk: boolean;
  roundTripError: string | null;
}

export interface AssetTextureSaveReport {
  path: string;
  relPath: string;
  bytesWritten: number;
  sha256: string;
  backupId: string | null;
  backupPath: string | null;
  verified: boolean;
  format: string;
  width: number;
  height: number;
  mipCount: number;
  warbandCompatible: boolean | null;
  warnings: string[];
  fingerprint: AssetFingerprint;
}

export interface AssetBackupEntry {
  id: string;
  originalRel: string;
  kind: string;
  createdAt: string;
  sha256: string;
  bytes: number;
  reason: string;
}

export interface AssetRestoreResult {
  originalRel: string;
  bytes: number;
  sha256: string;
  preRestoreId: string | null;
}

export type ImageOutputFormat =
  | "png"
  | "dds"
  | `dds:${"dxt1" | "dxt3" | "dxt5" | "bc5" | "rgba8"}${"" | ":nomip"}`;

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

/** One community tool from the tool hub catalog (studio/src-tauri/tools/catalog.json). */
export interface ToolStatus {
  id: string;
  name: string;
  job: string;
  author: string;
  license: string;
  page: string;
  route: "direct" | "manual";
  url: string | null;
  version: string | null;
  exe: string | null;
  tested_1174: string;
  installed: boolean;
  custom_attached?: boolean;
  install_dir: string;
  exe_path: string | null;
  pending_download: string | null;
  pending_download_kind?: string | null;
  context_hint?: string | null;
}

export interface CliOutput {
  exitCode: number;
  stdout: string;
  stderr: string;
}

export interface PieceInfo {
  id: string;
  summary: string;
  installed: boolean;
}

export interface PreviewIssue {
  screen: string;
  severity: string;
  message: string;
}

export interface PreviewResult {
  exitCode: number;
  htmlPath: string;
  html: string;
  screens: string[];
  issues: PreviewIssue[];
  stdout: string;
  stderr: string;
}

export interface ProjectMeta {
  isPascalV4: boolean;
  hasLock: boolean;
  hasPieces: boolean;
  pieceCount: number;
  entryFile: string;
  warbandPath: string | null;
}

export interface JobInfo {
  id: string;
  label: string;
  args: string[];
  cwd: string | null;
  status: "running" | "succeeded" | "failed" | "cancelled";
  stage: string | null;
  exitCode: number | null;
  startedAtMs: number;
  finishedAtMs: number | null;
}

export interface JobEvent {
  jobId: string;
  kind: "started" | "stage" | "log" | "finished" | "cancelled";
  label: string;
  line: string | null;
  stage: string | null;
  exitCode: number | null;
}

export interface ChangedToolFile {
  relPath: string;
  kind: "added" | "modified" | "deleted";
  sizeBytes: number;
  sha256: string | null;
}

export interface ToolSessionInfo {
  sessionId: string;
  toolId: string;
  toolName: string;
  workspace: string;
  stagingDir: string;
  baselineDir: string;
  watchDir: string;
  pid: number | null;
  status: "running" | "exited";
  changedFiles: ChangedToolFile[];
  startedAtMs: number;
  exitedAtMs: number | null;
  configBackupPath: string | null;
  note: string;
}

export interface ToolSessionEvent {
  sessionId: string;
  toolId: string;
  kind: "started" | "changed" | "exited";
  changedCount: number;
  note: string;
}

export interface Wse2BackupStatus {
  hasBackup: boolean;
  gameRoot: string | null;
  backupDir: string | null;
  fileCount: number;
  createdAtMs: number | null;
}

export interface EditModeStatus {
  warbandFound: boolean;
  gameRoot: string | null;
  rglConfigPath: string | null;
  sceneObjCount: number;
}

export interface ToolRecordDiff {
  table: string;
  recordId: string;
  kind: "modified" | "added" | "deleted";
  summary: string;
  beforePreview: string;
  afterPreview: string;
  proposedUw: string;
  targetFile: string;
  conflict: boolean;
  conflictReason: string | null;
}

export interface ToolAssetDiff {
  kind: "map" | "scene" | "brf";
  relPath: string;
  sourcePath: string;
  targetPath: string;
  summary: string;
  sizeBytes: number;
}

export interface BrfAssetReport {
  brfFiles: string[];
  missingModuleIniEntries: string[];
  missingTextures: string[];
  moduleIniExists: boolean;
  appliedEntries: string[];
}

export interface ToolSyncDiffReport {
  sessionId: string | null;
  toolId: string;
  workspace: string;
  stagingDir: string;
  records: ToolRecordDiff[];
  assets: ToolAssetDiff[];
  brfReport: BrfAssetReport | null;
  warnings: string[];
}

export interface ApprovedRecordSync {
  table: string;
  recordId: string;
  targetFile: string;
  proposedUw: string;
  resolution: "tool" | "keep_project";
}

export interface ApprovedAssetSync {
  sourcePath: string;
  targetPath: string;
  relPath: string;
}

export interface ToolSyncApplyResult {
  backupDir: string;
  writtenFiles: string[];
  appliedRecords: number;
  appliedAssets: number;
  addedBrfEntries: string[];
  verifiedWithCheck: boolean;
  note: string;
}

export interface ProjectSearchHit {
  file: string;
  relPath: string;
  line: number;
  column: number;
  text: string;
}

export interface ProjectSearchResult {
  hits: ProjectSearchHit[];
  truncated: boolean;
  searchedFiles: number;
}

export interface RglLogEntry {
  severity: "error" | "warning" | "info";
  rawLine: string;
  uwFile: string | null;
  uwLine: number | null;
  opcode: string | null;
}

export interface RglLogAnalysis {
  sourcePath: string | null;
  entries: RglLogEntry[];
  rawTail: string;
  errorCount: number;
}

export interface DiagnosticBundleResult {
  zipPath: string;
  errorCount: number;
  snippetCount: number;
  bytesWritten: number;
}

export interface ReleaseCheckItem {
  id: string;
  label: string;
  status: "pass" | "warn" | "fail";
  detail: string;
}

export interface ReleasePreflight {
  ready: boolean;
  modName: string;
  checks: ReleaseCheckItem[];
  includedFileCount: number;
  totalBytes: number;
}

export interface ReleasePackResult {
  zipPath: string;
  manifestPath: string;
  fileCount: number;
  totalBytes: number;
  zipSha256: string;
}

export const api = {
  /** Create a new Pascal v4 (or empty/classic) mod using `uw new` / `uw create`. */
  createPascalMod(parentDir: string, name: string, preset: "native" | "empty" | "classic" = "native"): Promise<string> {
    return invoke("create_pascal_mod", { parentDir, name, preset });
  },
  /** List built-in UW pieces via `uw add` and mark which ones are installed. */
  listPieces(workspace?: string | null): Promise<PieceInfo[]> {
    return invoke("list_pieces", { workspace: workspace ?? null });
  },
  /** Add a piece (built-in id, folder path or git URL) into `workspace` via `uw add`. */
  addPiece(workspace: string, source: string): Promise<CliOutput> {
    return invoke("add_piece", { workspace, source });
  },
  /** Render screens/HUDs with `uw preview` into HTML/SVG and return audit issues. */
  runPreview(workspace: string, screen?: string | null): Promise<PreviewResult> {
    return invoke("run_preview", { workspace, screen: screen ?? null });
  },
  /** Run an allow-listed `uw` subcommand and return captured stdout/stderr. */
  runCliCapture(args: string[], cwd?: string | null): Promise<CliOutput> {
    return invoke("run_cli_capture", { args, cwd: cwd ?? null });
  },
  /** Run a deterministic `uw play` session with queued commands. */
  runPlayScript(workspace: string, commands: string[], seed?: number | null): Promise<CliOutput> {
    return invoke("run_play_script", { workspace, commands, seed: seed ?? null });
  },
  /** Detect Pascal v4 vs classic project metadata and Warband install path. */
  detectProjectMeta(workspace: string): Promise<ProjectMeta> {
    return invoke("detect_project_meta", { workspace });
  },
  /** Return modder-owned / modified project-relative files for fast Explorer filtering. */
  listChangedFiles(workspace: string): Promise<string[]> {
    return invoke("list_changed_files", { workspace });
  },
  /** Format UW text via `uw fmt --stdin` without touching disk. */
  formatUwText(workspace: string | null, filePath: string, content: string): Promise<string> {
    return invoke("format_uw_text", { workspace, filePath, content });
  },
  /** Run `uw fix imports` (preview or --write). */
  fixProjectImports(workspace: string, write: boolean): Promise<CliOutput> {
    return invoke("fix_project_imports", { workspace, write });
  },
  /** Fast project-wide search over .uw and languages/*.csv. */
  findInProject(workspace: string, query: string, part = true): Promise<ProjectSearchResult> {
    return invoke("find_in_project", { workspace, query, part });
  },
  /** Preview (apply=false) or apply (apply=true) `uw rename <record> <newName>`. */
  renameRecord(workspace: string, record: string, newName: string, apply: boolean): Promise<CliOutput> {
    return invoke("rename_record", { workspace, record, newName, apply });
  },
  /** Analyze `rgl_log.txt` via `uw log` (sourcemap) with fallback to raw file. */
  analyzeRglLog(workspace: string): Promise<RglLogAnalysis> {
    return invoke("analyze_rgl_log", { workspace });
  },
  /** Export anonymized diagnostic support `.zip` (`report.json`, `logs.json`, `snippets.json`). */
  exportDiagnosticBundle(workspace: string, outZip: string): Promise<DiagnosticBundleResult> {
    return invoke("export_diagnostic_bundle", { workspace, outZip });
  },
  /** Run release preflight checklist (uw check, module.ini, BRF/DDS, packageable file count). */
  releasePreflight(workspace: string): Promise<ReleasePreflight> {
    return invoke("release_preflight", { workspace });
  },
  /** Build deterministic `<ModName>/...` release `.zip` + `uw-pack.json` manifest. */
  exportReleaseZip(workspace: string, outZip: string, modVersion?: string): Promise<ReleasePackResult> {
    return invoke("export_release_zip", { workspace, outZip, modVersion: modVersion ?? null });
  },
  toolsList(workspace?: string | null): Promise<ToolStatus[]> {
    return invoke("tools_list", { workspace: workspace ?? null });
  },
  /** Download from the tool's own source, check SHA-256, unpack. */
  toolInstall(id: string): Promise<string> {
    return invoke("tool_install", { id });
  },
  /** Install the archive/exe the owner downloaded into Downloads (manual route). */
  toolInstallFromDownload(id: string): Promise<string> {
    return invoke("tool_install_from_download", { id });
  },
  /** Install a user-picked .zip or .exe file into the managed tool directory. */
  toolInstallArchive(id: string, archivePath: string): Promise<string> {
    return invoke("tool_install_archive", { id, archivePath });
  },
  /** Attach an already-installed external .exe (persisted in custom_paths.json). */
  toolAttachExe(id: string, exePath: string): Promise<string> {
    return invoke("tool_attach_exe", { id, exePath });
  },
  /** Remove managed install or detach custom-attached .exe. */
  toolUninstall(id: string): Promise<void> {
    return invoke("tool_uninstall", { id });
  },
  toolLaunch(id: string, workspace?: string | null): Promise<string> {
    return invoke("tool_launch", { id, workspace: workspace ?? null });
  },
  /** Launch an external tool with isolated staging, backed-up config patch, and live watcher. */
  toolLaunchSession(id: string, workspace?: string | null): Promise<ToolSessionInfo> {
    return invoke("tool_launch_session", { id, workspace: workspace ?? null });
  },
  toolSessionsList(): Promise<ToolSessionInfo[]> {
    return invoke("tool_sessions_list");
  },
  toolSessionDismiss(sessionId: string): Promise<boolean> {
    return invoke("tool_session_dismiss", { sessionId });
  },
  onToolEvent(cb: (ev: ToolSessionEvent) => void): Promise<UnlistenFn> {
    return listen<ToolSessionEvent>("uw-tool-event", (e) => cb(e.payload));
  },
  editModeStatus(workspace?: string | null): Promise<EditModeStatus> {
    return invoke("edit_mode_status", { workspace: workspace ?? null });
  },
  launchEditMode(workspace: string): Promise<ToolSessionInfo> {
    return invoke("launch_edit_mode", { workspace });
  },
  wse2BackupStatus(workspace?: string | null): Promise<Wse2BackupStatus> {
    return invoke("wse2_backup_status", { workspace: workspace ?? null });
  },
  wse2BackupGame(workspace?: string | null): Promise<{ gameRoot: string; backupDir: string; fileCount?: number }> {
    return invoke("wse2_backup_game", { workspace: workspace ?? null });
  },
  wse2RestoreGame(): Promise<string> {
    return invoke("wse2_restore_game");
  },
  diffToolChanges(sessionId: string): Promise<ToolSyncDiffReport> {
    return invoke("diff_tool_changes", { sessionId });
  },
  applyToolChanges(
    workspace: string,
    records: ApprovedRecordSync[],
    assets: ApprovedAssetSync[],
    applyModuleIniBrfs: boolean,
  ): Promise<ToolSyncApplyResult> {
    return invoke("apply_tool_changes", { workspace, records, assets, applyModuleIniBrfs });
  },
  syncBrfAssets(workspace: string, apply: boolean): Promise<BrfAssetReport> {
    return invoke("sync_brf_assets", { workspace, apply });
  },
  /** Whether real game pictures can be shown (genuine Steam install only). */
  gameArtStatus(workspace: string): Promise<{ available: boolean; reason: string }> {
    return invoke("game_art_status", { workspace });
  },
  /** One game texture (`pic_town1`) as a JPEG data URL, read from the owner's Steam install. */
  gameArt(workspace: string, name: string, max?: number): Promise<string> {
    return invoke("game_art", { workspace, name, max: max ?? null });
  },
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
  /** Runs the `uw` CLI with args; output lines stream via "uw-log" and "uw-job-event".
   *  Resolves with the exit code. */
  runJob(args: string[], cwd?: string): Promise<number> {
    return invoke("run_job", { args, cwd: cwd ?? null });
  },
  /** Starts a managed background job immediately and returns its JobInfo. */
  startJob(args: string[], label?: string, cwd?: string): Promise<JobInfo> {
    return invoke("start_job", { label: label ?? null, args, cwd: cwd ?? null });
  },
  /** Cancels a running background job by ID. */
  cancelJob(jobId: string): Promise<boolean> {
    return invoke("cancel_job", { jobId });
  },
  /** Lists active and recently finished background jobs. */
  listJobs(): Promise<JobInfo[]> {
    return invoke("list_jobs");
  },
  /** Clears finished jobs from the registry. */
  clearFinishedJobs(): Promise<void> {
    return invoke("clear_finished_jobs");
  },
  /** Structured job lifecycle & stage events. */
  onJobEvent(cb: (ev: JobEvent) => void): Promise<UnlistenFn> {
    return listen<JobEvent>("uw-job-event", (e) => cb(e.payload));
  },
  /** One output line of a running job. */
  onLog(cb: (line: string) => void): Promise<UnlistenFn> {
    return listen<string>("uw-log", (e) => cb(e.payload));
  },
  /** Decode any supported image (incl. .dds/.tga) to a PNG data URL. */
  convertImageToPngDataUrl(path: string): Promise<string> {
    return invoke("convert_image_to_png_data_url", { path });
  },
  /** Write an edited PNG data URL to disk: PNG or classic D3D9 DDS (codec + optional :nomip). */
  writeImageFile(path: string, pngDataUrl: string, format: ImageOutputFormat | string): Promise<void> {
    return invoke("write_image_file", { path, pngDataUrl, format });
  },
  /** DDS header/mip/compatibility inspection (`convert_image_to_png_data_url info=true`). */
  async ddsInfo(path: string): Promise<DdsInfo> {
    const raw = await invoke<string>("convert_image_to_png_data_url", { path, info: true });
    return JSON.parse(raw) as DdsInfo;
  },
  /** Decode any supported image (incl. DDS mip level) to a PNG data URL. */
  imageToPngDataUrl(path: string, mip?: number): Promise<string> {
    return invoke("convert_image_to_png_data_url", { path, mip: mip ?? null });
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
  /** Shader content (requirements, technique, alternates, 16-byte options). */
  parseBrfShaders(path: string): Promise<AssetShaderDetail[]> {
    return invoke("parse_brf_shaders", { path });
  },
  /** Full lossless BRF document summary + fingerprint for the edit session. */
  assetBrfOpen(path: string): Promise<AssetBrfDoc> {
    return invoke("asset_brf_open", { path });
  },
  /** Read-only validation + in-memory round-trip check. */
  assetBrfValidate(path: string): Promise<AssetBrfValidateResult> {
    return invoke("asset_brf_validate", { path });
  },
  /** TOCTOU-checked, backed-up, atomically written BRF edit batch. */
  assetBrfSave(
    workspace: string,
    path: string,
    expectedSha256: string,
    ops: BrfEditOp[],
  ): Promise<AssetBrfSaveReport> {
    return invoke("asset_brf_save", { workspace, path, expectedSha256, ops });
  },
  /** Create a new `.brf` inside the workspace (optionally cloned from a template). */
  assetBrfCreate(workspace: string, path: string, templatePath?: string | null): Promise<AssetBrfSaveReport> {
    return invoke("asset_brf_create", { workspace, path, templatePath: templatePath ?? null });
  },
  /** Copy an existing BRF file into the workspace (overwrite is backed up + conflict checked). */
  assetBrfCopyFile(
    workspace: string,
    sourcePath: string,
    destPath: string,
    overwrite = false,
    expectedSha256?: string | null,
  ): Promise<AssetBrfSaveReport> {
    return invoke("asset_brf_copy_file", {
      workspace,
      sourcePath,
      destPath,
      overwrite,
      expectedSha256: expectedSha256 ?? null,
    });
  },
  /** Encode + backup + atomically save a texture (DDS/PNG) inside the workspace. */
  assetTextureSave(
    workspace: string,
    path: string,
    pngDataUrl: string,
    format: ImageOutputFormat | string,
    expectedSha256?: string | null,
  ): Promise<AssetTextureSaveReport> {
    return invoke("asset_texture_save", {
      workspace,
      path,
      pngDataUrl,
      format,
      expectedSha256: expectedSha256 ?? null,
    });
  },
  /** SHA-256 + size/mtime fingerprint for optimistic concurrency (TOCTOU). */
  assetFileFingerprint(path: string): Promise<AssetFingerprint> {
    return invoke("asset_file_fingerprint", { path });
  },
  /** Shared backup manifest list (`.uw-studio/backups/<tool>/manifest.json`), newest first. */
  assetBackupsList(workspace: string, tool = "varlik"): Promise<AssetBackupEntry[]> {
    return invoke("asset_backups_list", { workspace, tool });
  },
  /** Restore a recorded backup (current content backed up as `pre_restore` first). */
  assetBackupRestore(workspace: string, id: string, tool = "varlik"): Promise<AssetRestoreResult> {
    return invoke("asset_backups_restore", { workspace, id, tool });
  },
  /** Scene Atelier (S19a, read-only): narrow scene/`.sco` index. Uses its own
   *  bounded scan (never `list_files`) and reports `truncated` explicitly. */
  sceneIndex(root: string): Promise<SceneIndexResult> {
    return invoke("scene_index", { root });
  },
  /** Opens one `.sco` read-only by workspace-relative path or scene record id. */
  sceneOpen(root: string, target: { relPath?: string | null; sceneId?: string | null }): Promise<SceneOpenResult> {
    return invoke("scene_open", {
      root,
      relPath: target.relPath ?? null,
      sceneId: target.sceneId ?? null,
    });
  },
  /** Preview buffers (base64 LE transforms / grids / AI geometry) for an open doc. */
  scenePreview(docId: string): Promise<ScenePreviewResult> {
    return invoke("scene_preview", { docId });
  },
  /** Releases a read-only scene document slot (backend keeps at most 4 open). */
  sceneClose(docId: string): Promise<void> {
    return invoke("scene_close", { docId });
  },
  /** "Oyunda Dene (Edit Mode)" probe: source vs installed module file state. */
  sceneEditModeProbe(
    root: string,
    sceneId: string,
    exePath?: string | null,
    moduleName?: string | null,
  ): Promise<SceneEditModeProbeResult> {
    return invoke("scene_edit_mode_probe", {
      root,
      sceneId,
      exePath: exePath ?? null,
      moduleName: moduleName ?? null,
    });
  },
  /** S19b semantic object edit on the backend session (raw AI/terrain stay). */
  sceneApply(docId: string, op: SceneOpPayload): Promise<SceneApplyResult> {
    return invoke("scene_apply", { docId, op });
  },
  sceneUndo(docId: string): Promise<SceneStateResult> {
    return invoke("scene_undo", { docId });
  },
  sceneRedo(docId: string): Promise<SceneStateResult> {
    return invoke("scene_redo", { docId });
  },
  sceneValidate(docId: string): Promise<SceneStateResult> {
    return invoke("scene_validate", { docId });
  },
  /** Validate -> backup -> conflict check -> atomic write -> read-back verify. */
  sceneSave(
    docId: string,
    args: {
      expectedSha256?: string | null;
      acceptWarnings?: boolean;
      overwriteDisk?: boolean;
      allowCreate?: boolean;
    },
  ): Promise<SceneSaveResult> {
    return invoke("scene_save", {
      docId,
      expectedSha256: args.expectedSha256 ?? null,
      acceptWarnings: args.acceptWarnings ?? false,
      overwriteDisk: args.overwriteDisk ?? false,
      allowCreate: args.allowCreate ?? false,
    });
  },
  sceneBackupList(root: string, sceneId: string): Promise<SceneBackupListResult> {
    return invoke("scene_backup_list", { root, sceneId });
  },
  sceneRestoreBackup(
    root: string,
    sceneId: string,
    backupId: string,
    expectedSha256?: string | null,
    force?: boolean,
  ): Promise<SceneRestoreResult> {
    return invoke("scene_restore_backup", {
      root,
      sceneId,
      backupId,
      expectedSha256: expectedSha256 ?? null,
      force: force ?? false,
    });
  },
  sceneImport(
    root: string,
    sceneId: string,
    srcPath: string,
    expectedTargetSha?: string | null,
    overwrite?: boolean,
  ): Promise<SceneImportResult> {
    return invoke("scene_import", {
      root,
      sceneId,
      srcPath,
      expectedTargetSha: expectedTargetSha ?? null,
      overwrite: overwrite ?? false,
    });
  },
  sceneEditModeAdopt(
    root: string,
    sceneId: string,
    args: {
      exePath?: string | null;
      moduleName?: string | null;
      baselineSha?: string | null;
      source?: "installed" | "source";
    },
  ): Promise<SceneAdoptResult> {
    return invoke("scene_edit_mode_adopt", {
      root,
      sceneId,
      exePath: args.exePath ?? null,
      moduleName: args.moduleName ?? null,
      baselineSha: args.baselineSha ?? null,
      source: args.source ?? "installed",
    });
  },
  /** S19c: decodes a terrain_code hex key into its 15 fields (pure Rust). */
  terrainCodeDecode(hex: string): Promise<TerrainCodeResult> {
    return invoke("terrain_code_decode", { hex });
  },
  /** S19c: encodes terrain key fields into the canonical 48-hex code. */
  terrainCodeEncode(fields: TerrainCodeFields): Promise<TerrainCodeResult> {
    return invoke("terrain_code_encode", { fields });
  },
  /** S19d: exports the AI mesh as OBJ text (optionally atomically to disk). */
  sceneAiObjExport(docId: string, destPath?: string | null): Promise<SceneTextFileResult> {
    return invoke("scene_ai_obj_export", { docId, destPath: destPath ?? null });
  },
  /** S19d: safe OBJ import; only vertex positions when topology matches. */
  sceneAiObjImport(
    docId: string,
    args: { objText?: string | null; srcPath?: string | null; apply?: boolean },
  ): Promise<SceneAiObjImportResult> {
    return invoke("scene_ai_obj_import", {
      docId,
      objText: args.objText ?? null,
      srcPath: args.srcPath ?? null,
      apply: args.apply ?? false,
    });
  },
  /** S19d: elevation -> 16-bit grayscale PNG + JSON metadata. */
  sceneHeightmapExport(docId: string, destPath?: string | null): Promise<SceneHeightmapExportResult> {
    return invoke("scene_heightmap_export", { docId, destPath: destPath ?? null });
  },
  /** S19d: heightmap PNG+JSON preview or confirmed apply into elevation. */
  sceneHeightmapImport(
    docId: string,
    args: {
      pngB64?: string | null;
      pngPath?: string | null;
      metaJson?: string | null;
      metaPath?: string | null;
      apply?: boolean;
      confirm?: boolean;
    },
  ): Promise<SceneHeightmapImportResult> {
    return invoke("scene_heightmap_import", {
      docId,
      pngB64: args.pngB64 ?? null,
      pngPath: args.pngPath ?? null,
      metaJson: args.metaJson ?? null,
      metaPath: args.metaPath ?? null,
      apply: args.apply ?? false,
      confirm: args.confirm ?? false,
    });
  },
  /** S19d: selected objects -> portable prefab JSON (relative to anchor). */
  scenePrefabExport(
    docId: string,
    args: { ids: number[]; name?: string | null; anchor?: [number, number, number] | null; destPath?: string | null },
  ): Promise<SceneTextFileResult> {
    return invoke("scene_prefab_export", {
      docId,
      ids: args.ids,
      name: args.name ?? null,
      anchor: args.anchor ?? null,
      destPath: args.destPath ?? null,
    });
  },
  /** S19d: places a prefab JSON at a world position as one undoable edit. */
  scenePrefabApply(
    docId: string,
    args: { prefabJson?: string | null; srcPath?: string | null; at: [number, number, number] },
  ): Promise<SceneApplyResult> {
    return invoke("scene_prefab_apply", {
      docId,
      prefabJson: args.prefabJson ?? null,
      srcPath: args.srcPath ?? null,
      at: args.at,
    });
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

// ---------------------------------------------------------------------------
// Scene Atelier (S19a read-only `.sco` inspection; SAHNE_ATOLYESI.md §6.7)
// ---------------------------------------------------------------------------

export interface SceneFinding {
  code: string;
  severity: "error" | "warning" | "info";
  message: string;
  objectIndex?: number;
  layerSpec?: number;
}

export interface SceneScoEntry {
  relPath: string;
  fileName: string;
  size: number;
  /** "v0" | "v2" | "v3" | "v4" | "not_sco" | "malformed" | "unreadable" */
  detect: string;
  version: number | null;
  sha256?: string | null;
  objectCount: number;
  aiVertices: number;
  aiEdges: number;
  aiFaces: number;
  terrainLayers: number;
  terrainWidth: number | null;
  terrainHeight: number | null;
  ownerSceneId?: string | null;
  orphan: boolean;
  error?: string | null;
}

export interface SceneIndexEntry {
  sceneId: string;
  recordFile: string;
  recordLine: number;
  recordMode: string;
  recordLike?: string | null;
  recordError?: string | null;
  hasSource: boolean;
  sourceRel: string;
  /** "ok" | "missing_file" | "override_missing" */
  status: string;
  meshName?: string | null;
  terrainCode?: string | null;
  sco?: SceneScoEntry | null;
}

export interface SceneIndexResult {
  root: string;
  scenes: SceneIndexEntry[];
  orphanScos: SceneScoEntry[];
  missingFiles: string[];
  truncated: boolean;
  scanErrors: string[];
  scannedScoFiles: number;
  scanLimit: number;
}

export interface SceneObjectDto {
  /** Session-stable object id (never written; ask `order` for file order). */
  index: number;
  /** 0-based file order (shifts after delete/add). */
  order: number;
  typeRaw: number;
  typeKey: string;
  id: number;
  unkHex: string;
  matrix: number[];
  pos: [number, number, number];
  tag: string;
  tagHex: string;
  variation1: number;
  variation2: number | null;
  scale: [number, number, number] | null;
  negativeScale: boolean;
  scaleZero: boolean;
  hasTag: boolean;
}

export interface SceneAiSummary {
  present: boolean;
  vertices: number;
  edges: number;
  faces: number;
  encoding: string;
  faceCountMinusOne: number;
  hasMoreFaces: number;
  empty: boolean;
}

export interface SceneTerrainLayerSummary {
  specNo: number;
  name: string;
  enabled: number;
  kind: "u8" | "f32" | "u32" | "opaque" | string;
  cellCount: number;
  rleBlocks: number;
  hasCells: boolean;
}

export interface SceneTerrainSummary {
  present: boolean;
  width: number;
  height: number;
  layerCount: number;
  opaque: boolean;
  layers: SceneTerrainLayerSummary[];
  hasElevation: boolean;
  hasColor: boolean;
  textureLayers: number;
}

export interface SceneSummary {
  objectCount: number;
  typeCounts: {
    prop: number;
    entry: number;
    item: number;
    unused: number;
    plant: number;
    passage: number;
    unknown: number;
  };
  negativeScaleCount: number;
  nonUnitScaleCount: number;
  ai: SceneAiSummary;
  terrain: SceneTerrainSummary;
  tailBytes: number;
}

export interface SceneCapabilities {
  editObjects: boolean;
  editAiVertices: boolean;
  editAiTopology: boolean;
  editTerrainTexture: boolean;
  editTerrainColor: boolean;
  editTerrainElevation: boolean;
  save: boolean;
  /** Why the color brush stays disabled (CHECKUP #5 gate); shown as tooltip. */
  editTerrainColorReason?: string | null;
  /** S19d: why AI topology stays disabled (CHECKUP #11 gate). */
  editAiTopologyReason?: string | null;
}

export interface SceneAiDiagnostics {
  vertices: number;
  edges: number;
  faces: number;
  encoding: string;
  boundaryEdges: number;
  nonManifoldEdges: number;
  faceCountMinusOne: number;
  hasMoreFaces: number;
  nonTriQuadFaces: number;
  zeroAreaFaces: number;
  duplicateVertices: number;
  components: number;
  nonfiniteVertices: number;
  outOfRangeRefs: number;
  belowGroundVertices: number;
  topologyDataEligible: boolean;
  topologyGateReason: string;
}

export interface SceneAiInfo {
  present: boolean;
  empty: boolean;
  encoding: string;
  vertices: Array<[number, number, number]>;
  diagnostics: SceneAiDiagnostics | null;
  topologyGateReason: string;
}

export interface SceneTextFileResult {
  text: string;
  bytes: number;
  sha256: string;
  wrotePath?: string | null;
}

export interface SceneAiObjImportResult {
  applied: boolean;
  changed: number;
  ignoredRecords: number;
  vertices: number;
  faces: number;
  topologyMatches: boolean;
  message: string;
}

export interface SceneHeightmapExportResult {
  pngB64: string;
  metaJson: string;
  width: number;
  height: number;
  minHeight: number;
  maxHeight: number;
  pngBytes: number;
  pngSha256: string;
  wrotePath?: string | null;
  wroteMetaPath?: string | null;
}

export interface SceneHeightmapImportResult {
  applied: boolean;
  changed: number;
  clipped: number;
  width: number;
  height: number;
  minHeight: number;
  maxHeight: number;
  cells: number;
  message: string;
}

export interface TerrainCodeFields {
  seed1: number;
  seed2: number;
  deepWater: number;
  seed3: number;
  sizeX: number;
  sizeY: number;
  shadeOccluded: number;
  placeRiver: number;
  valley: number;
  hillHeight: number;
  ruggedness: number;
  vegetation: number;
  regionType: number;
  regionDetail: number;
  disableGrass: number;
}

export interface TerrainCodeError {
  field?: string | null;
  code: string;
  message: string;
}

export interface TerrainCodeResult {
  fields: TerrainCodeFields | null;
  hex: string;
  valid: boolean;
  errors: TerrainCodeError[];
  warnings: string[];
}

export interface SceneOpenResult {
  docId: string;
  writable: boolean;
  reason: string;
  detectReason?: string | null;
  detect: string;
  version: number | null;
  relPath: string;
  fileName: string;
  size: number;
  sha256?: string | null;
  summary: SceneSummary;
  objects: SceneObjectDto[];
  findings: SceneFinding[];
  capabilities: SceneCapabilities;
  ai: SceneAiInfo;
}

export interface ScenePreviewObject {
  index: number;
  typeRaw: number;
  id: number;
  tag: string;
  pos: [number, number, number];
  matrix: number[];
  scale: [number, number, number];
}

export interface ScenePreviewAi {
  verticesB64: string;
  edges: Array<[number, number]>;
  faces: number[][];
}

export interface ScenePreviewTerrainLayer {
  specNo: number;
  name: string;
  enabled: number;
  kind: "u8" | "f32" | "u32" | "opaque" | string;
  cellsB64?: string | null;
}

export interface ScenePreviewTerrain {
  width: number;
  height: number;
  layers: ScenePreviewTerrainLayer[];
}

export interface ScenePreviewResult {
  docId: string;
  version: number | null;
  objects: ScenePreviewObject[];
  ai: ScenePreviewAi | null;
  terrain: ScenePreviewTerrain | null;
  bounds: { min: [number, number, number]; max: [number, number, number] } | null;
  previewLimited: boolean;
  limitReason?: string | null;
}

export interface SceneEditModeProbeResult {
  sceneId: string;
  sourceRel: string;
  sourceExists: boolean;
  sourceSize?: number | null;
  sourceSha256?: string | null;
  sourceVersion: number | null;
  exePath: string;
  exeFound: boolean;
  moduleName: string;
  moduleDir: string;
  moduleDirFound: boolean;
  moduleIniFound: boolean;
  installedPath: string;
  installedExists: boolean;
  installedSize?: number | null;
  installedSha256?: string | null;
  installedVersion: number | null;
  changed: boolean;
}

// ---------------------------------------------------------------------------
// Scene Atelier (S19b editable objects: state, ops, save, backups, import)
// ---------------------------------------------------------------------------

export interface SceneStateResult {
  docId: string;
  writable: boolean;
  reason: string;
  detect: string;
  version: number | null;
  relPath: string;
  size: number;
  baseSha256?: string | null;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  undoLabel?: string | null;
  redoLabel?: string | null;
  summary: SceneSummary;
  objects: SceneObjectDto[];
  findings: SceneFinding[];
  capabilities: SceneCapabilities;
  ai: SceneAiInfo;
}

export interface SceneApplyResult {
  state: SceneStateResult;
  added: number[];
  redoCleared: boolean;
}

export interface SceneFieldPatchPayload {
  typeRaw?: number;
  id?: number;
  tag?: string;
  variation1?: number;
  variation2?: number;
}

export interface SceneAddItemPayload {
  typeRaw: number;
  id: number;
  pos: [number, number, number];
  matrix?: number[];
  tag?: string;
  variation1?: number;
  variation2?: number;
  scale?: number[] | null;
  allowUnkZero?: boolean;
}

export type SceneOpPayload =
  | { kind: "setFields"; ids: number[]; fields: SceneFieldPatchPayload }
  | {
      kind: "setPosition";
      ids: number[];
      pos?: [number, number, number];
      delta?: [number, number, number];
    }
  | { kind: "rotate"; ids: number[]; axis: "x" | "y" | "z" | "u"; degrees: number }
  | { kind: "setRotationEuler"; ids: number[]; euler: [number, number, number] }
  | { kind: "resetRotation"; ids: number[] }
  | { kind: "scale"; ids: number[]; scale: [number, number, number] }
  | { kind: "scaleBy"; ids: number[]; factor: [number, number, number] }
  | { kind: "resetScale"; ids: number[] }
  | { kind: "addObjects"; items: SceneAddItemPayload[] }
  | { kind: "deleteObjects"; ids: number[] }
  | { kind: "duplicateObjects"; ids: number[]; offset: [number, number, number] }
  | {
      kind: "randomize";
      ids: number[];
      rotationDeg?: [number, number] | null;
      scaleRange?: [number, number] | null;
      seed: number;
    }
  | { kind: "snapToGround"; ids: number[]; zOffset?: number }
  | {
      kind: "terrainStroke";
      layerSpec: number;
      mode: "raise" | "lower" | "smooth" | "level" | "paint" | "erase" | "color";
      samples: Array<[number, number]>;
      radius: number;
      weight: number;
      hardness: number;
      strength?: number | null;
      targetLevel?: number | null;
      color?: number | null;
    }
  | {
      kind: "terrainFill";
      layerSpec: number;
      mode: "paint" | "erase" | "level" | "color";
      value?: number;
      color?: number | null;
    }
  | {
      kind: "aiMoveVertices";
      ids: number[];
      delta?: [number, number, number];
      positions?: Array<[number, number, number]>;
    }
  | { kind: "aiTopology"; topologyOp: string }
  | { kind: "terrainOffset"; amount: number };

export interface SceneSaveResult {
  ok: boolean;
  bytesWritten: number;
  sha256: string;
  backupId?: string | null;
  findings: SceneFinding[];
  warnings: number;
  errors: number;
  savedAt: string;
  state: SceneStateResult;
}

export interface SceneBackupEntry {
  id: string;
  createdAt: string;
  sha256: string;
  bytes: number;
  reason: string;
  version?: number | null;
  objectCount?: number | null;
}

export interface SceneBackupListResult {
  sceneId: string;
  relDir: string;
  entries: SceneBackupEntry[];
}

export interface SceneRestoreResult {
  ok: boolean;
  sha256: string;
  bytesWritten: number;
  preRestoreBackupId?: string | null;
  version: number | null;
}

export interface SceneImportResult {
  targetRel: string;
  sha256: string;
  bytesWritten: number;
  version: number | null;
  objectCount: number;
  backupId?: string | null;
}

export interface SceneAdoptResult {
  imported: boolean;
  sha256: string;
  bytesWritten: number;
  backupId?: string | null;
  version: number | null;
  objectCount: number;
  diff: {
    objectsFrom: number;
    objectsTo: number;
    versionFrom: number | null;
    versionTo: number | null;
  };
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
  /** Open a web page in the default browser (tool download pages). */
  openUrl(url: string): Promise<void> {
    return openUrl(url);
  },
};

/** True when running inside the Tauri webview (false under `vite dev` in a
 *  plain browser, where invoke() would fail). Panels should degrade to a
 *  visible notice instead of crashing. */
export const inTauri = "__TAURI_INTERNALS__" in window;
