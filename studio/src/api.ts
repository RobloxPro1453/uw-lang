// Frontend <-> Tauri backend contract. The Rust side (studio/src-tauri) must
// implement exactly these command names and payload shapes; the frontend
// never reaches across the boundary any other way.
//
// Job output streaming: long `uw` jobs emit one Tauri event per output line:
//   listen("uw-log", (e) => ...)  // e.payload: string
// and the `run_job` command resolves with the process exit code.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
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
 * `colors` is present only when some vertex color is not opaque white;
 * `tangents`/`tangentHandedness` only for Warband tangent-space meshes.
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
  listRecords(table: string): Promise<RecordRow[]> {
    return invoke("list_records", { table });
  },
  /** Flow graph projected from the cached mod (call after loadMod). */
  flowFromMod(): Promise<FlowData> {
    return invoke("flow_from_mod");
  },
  /** Built-in demo flow (no folder needed). */
  flowDemo(): Promise<FlowData> {
    return invoke("flow_demo");
  },
  listFiles(root: string): Promise<FileEntry[]> {
    return invoke("list_files", { root });
  },
  readTextFile(path: string): Promise<string> {
    return invoke("read_text_file", { path });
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
  /** Absolute path of the resolved `uw` binary (dev fallback included). */
  locateUw(): Promise<string> {
    return invoke("locate_uw");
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
  /** Run `uw` and capture full output (Atlas panel: `words --json`). */
  runCapture(args: string[], cwd?: string): Promise<CaptureResult> {
    return invoke("run_capture", { args, cwd: cwd ?? null });
  },
  /**
   * Records parsed directly from a UW project's own .uw sources (no
   * decompile output needed): { tableName: [{id, value}] } where value is an
   * array of field tokens (strings). Used by Forge/Translate on UW projects.
   */
  projectRecords(root: string): Promise<Record<string, { id: string; value: unknown }[]>> {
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
  /** Spawn Photocraft and embed its window into this Studio window at the
   *  given physical-pixel rect [x, y, w, h] (client-area relative). */
  photocraftEmbed(exe: string, file: string | null, rect: [number, number, number, number]): Promise<number> {
    return invoke("photocraft_embed", { exe, file, rect });
  },
  photocraftPlace(pid: number, rect: [number, number, number, number]): Promise<void> {
    return invoke("photocraft_place", { pid, rect });
  },
  photocraftClose(pid: number): Promise<void> {
    return invoke("photocraft_close", { pid });
  },
  /** `uw words --json` from a directory that has the atlas (Atlas panel). */
  atlasWords(): Promise<string> {
    return invoke("atlas_words_json");
  },
  /** Run an arbitrary program (git) and capture output (Team panel). */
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
};

export interface CaptureResult {
  code: number;
  stdout: string;
  stderr: string;
}

/**
 * One `uw words --json` NDJSON line (crates/uw_cli/src/words.rs), as returned
 * (raw stdout text) by `atlasWords()` / `runCapture`.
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
