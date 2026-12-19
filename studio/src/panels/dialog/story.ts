// Hikaye Atolyesi - typed bridge to the `story_*` Tauri commands plus small
// display helpers shared by the dialog/menu/flow/preview tabs.

import { invoke } from "@tauri-apps/api/core";
import type { CSSProperties } from "react";
import type { FlowGraphNode } from "../../api";

export interface StoryFileInfo {
  sha256: string;
  bytes: number;
  lines: number;
}

export interface StoryPlace {
  kind: "before" | "after" | string;
  anchor?: string;
}

export interface StoryDialogLine {
  state: string;
  to: string;
  player: boolean;
  text: string;
  when: string | null;
  body: string;
  has_body: boolean;
  file: string;
  line: number;
  end_line: number;
}

export interface StoryMenuOptionDecl {
  id: string;
  text: string;
  when: string | null;
  body: string;
  place: StoryPlace | null;
  line: number;
  end_line: number;
}

export interface StoryMenuDecl {
  name: string;
  text: string;
  flags: string[];
  flags_raw: string | null;
  text_color: string | null;
  mesh_name: string | null;
  extra_fields?: Array<{ name: string; raw: string }>;
  enter_body: string | null;
  background_mesh: string | null;
  options: StoryMenuOptionDecl[];
  file: string;
  line: number;
  end_line: number;
}

export interface StoryExtendDecl {
  menu: string;
  syntax: "new" | "extend" | string;
  id: string;
  text: string;
  when: string | null;
  body: string;
  place: StoryPlace | null;
  file: string;
  line: number;
  end_line: number;
  item_line: number;
  item_end_line: number;
}

export interface StoryOverrideDecl {
  text: string | null;
  when: string | null;
  disable: boolean;
  body: string | null;
  has_body: boolean;
  file: string;
  line: number;
  end_line: number;
  state?: string;
  index?: number;
  target?: string;
  menu?: string;
  optionId?: string;
}

export interface StoryNewDialog {
  id: string;
  file: string;
  line: number;
  end_line: number;
  raw: string;
}

export interface StoryEnterHook {
  menu: string;
  body: string;
  file: string;
  line: number;
  end_line: number;
}

export interface StoryIndex {
  format: string;
  files: Record<string, StoryFileInfo>;
  dialogs: StoryDialogLine[];
  menus: StoryMenuDecl[];
  extends: StoryExtendDecl[];
  overrideDialogs: StoryOverrideDecl[];
  overrideMenus: StoryOverrideDecl[];
  overrideMenuOptions: StoryOverrideDecl[];
  newDialogs: StoryNewDialog[];
  menuEnterHooks: StoryEnterHook[];
  parseErrors: Array<{ file: string; message: string }>;
}

export interface StoryExpected {
  file: string;
  sha256: string;
}

export interface StoryApplyResult {
  file: string;
  path: string;
  created: boolean;
  backup: StoryOverrideDecl | null | Record<string, unknown>;
  bytesBefore: number;
  bytesAfter: number;
  sha256: string;
}

export interface NativeStateMeta {
  state: string;
  line_count: number;
  is_initial: boolean;
}

export interface NativeStateList {
  state_count: number;
  line_count: number;
  states: NativeStateMeta[];
}

export interface NativeSpeaker {
  flags: string[];
  troop: number | null;
}

export interface NativeOp {
  op: string;
  args: string[];
  not?: boolean;
  or_next?: boolean;
  text_tr?: string;
}

export interface NativeDialogLine {
  native_index: number;
  key: string;
  speaker: NativeSpeaker;
  text: string;
  to: string;
  conditional: boolean;
  condition: NativeOp[];
  does: NativeOp[];
  source: string;
}

export interface NativeDialogState {
  state: string;
  line_count: number;
  is_initial: boolean;
  lines: NativeDialogLine[];
}

export interface NativeMenuMeta {
  flags: string[];
  text_color: string | null;
  mesh_name: string;
  source: string;
}

export interface StoryBackupEntry {
  file: string;
  backup: string;
  sha256: string;
  timestamp: number;
  bytes: number;
  editKind: string;
}

export interface StoryBackupManifest {
  version: number;
  tool: string;
  entries: StoryBackupEntry[];
}

export type StoryEdit = Record<string, unknown> & { kind: string };

export type SaveResult = string | null;
export type SaveFn = (
  edit: StoryEdit,
  opts?: { confirm?: string; translate?: boolean; successMsg?: string; expectedFile?: string },
) => Promise<SaveResult>;

export const fieldLabelStyle: CSSProperties = {
  display: "block",
  fontSize: "var(--fs-xs)",
  color: "var(--muted)",
  marginBottom: 2,
  marginTop: 7,
};

export const fieldInputStyle: CSSProperties = {
  width: "100%",
  boxSizing: "border-box",
  border: "1px solid var(--border-strong)",
  borderRadius: 2,
  background: "var(--bg)",
  color: "var(--text)",
  fontSize: "var(--fs-md)",
  padding: "4px 6px",
  fontFamily: "inherit",
};

export const monoInputStyle: CSSProperties = {
  ...fieldInputStyle,
  fontFamily: "var(--font-mono, monospace)",
  fontSize: "var(--fs-sm)",
};

export const sectionTitleStyle: CSSProperties = {
  fontSize: "var(--fs-sm)",
  fontWeight: 600,
  color: "var(--text-strong)",
  marginBottom: 4,
};

export const noteStyle: CSSProperties = {
  fontSize: "var(--fs-xs)",
  color: "var(--muted)",
  lineHeight: 1.45,
  marginTop: 4,
};

export const errorBoxStyle: CSSProperties = {
  fontSize: "var(--fs-sm)",
  color: "var(--error)",
  background: "var(--error-soft)",
  border: "1px solid var(--error)",
  borderRadius: 2,
  padding: "4px 6px",
  marginTop: 6,
  whiteSpace: "pre-wrap",
};

export const warningBoxStyle: CSSProperties = {
  fontSize: "var(--fs-sm)",
  color: "var(--warning)",
  background: "var(--warning-soft)",
  border: "1px solid var(--warning)",
  borderRadius: 2,
  padding: "5px 7px",
  marginTop: 6,
  lineHeight: 1.45,
};

export const storyApi = {
  projectIndex(root: string): Promise<StoryIndex> {
    return invoke("story_project_index", { root });
  },
  nativeDialogs(root: string, state?: string): Promise<NativeStateList | NativeDialogState> {
    return invoke("story_native_dialogs", { root, state: state ?? null });
  },
  nativeMenus(root: string): Promise<{ menus: Record<string, NativeMenuMeta> }> {
    return invoke("story_native_menus", { root });
  },
  apply(root: string, edits: StoryEdit[], expected?: StoryExpected[]): Promise<StoryApplyResult> {
    return invoke("story_apply", { root, edits, expected: expected ?? null });
  },
  backups(root: string, file?: string): Promise<StoryBackupManifest> {
    return invoke("story_backups", { root, file: file ?? null });
  },
  restoreBackup(root: string, file: string, backup: string): Promise<StoryApplyResult> {
    return invoke("story_restore_backup", { root, file, backup });
  },
};

export function isNativeStateList(v: unknown): v is NativeStateList {
  return !!v && typeof v === "object" && Array.isArray((v as NativeStateList).states);
}

export function isNativeDialogState(v: unknown): v is NativeDialogState {
  return !!v && typeof v === "object" && Array.isArray((v as NativeDialogState).lines);
}

/** Shortens display text without cutting surrogate pairs. */
export function clip(text: string, max: number): string {
  const t = text.replace(/\s+/g, " ").trim();
  if (t.length <= max) return t;
  return `${t.slice(0, Math.max(0, max - 1))}…`;
}

export function isIdent(s: string): boolean {
  return /^[A-Za-z_][A-Za-z0-9_]*$/.test(s.trim());
}

export function validStateName(s: string): boolean {
  return isIdent(s);
}

/** Turkish-locale-aware lowercase search. */
export function lowerTr(s: string): string {
  try {
    return s.toLocaleLowerCase("tr-TR");
  } catch {
    return s.toLowerCase();
  }
}

export function includesTr(hay: string, needle: string): boolean {
  return lowerTr(hay).includes(lowerTr(needle.trim()));
}

export function parseOrigin(origin: string | undefined): { file: string; line: number } | null {
  if (!origin) return null;
  const m = /^(.+):(\d+)$/.exec(origin.trim());
  if (!m) return null;
  return { file: m[1] as string, line: Number.parseInt(m[2] as string, 10) };
}

export function opsSummary(ops: NativeOp[] | undefined): string {
  if (!ops || ops.length === 0) return "";
  return ops
    .map((o) => {
      const prefix = `${o.not ? "not " : ""}${o.or_next ? "or " : ""}`;
      return `${prefix}${o.op}${o.args && o.args.length ? `(${o.args.join(", ")})` : ""}`;
    })
    .join(" · ");
}

export function nativeSpeakerLabel(speaker: NativeSpeaker | undefined): string {
  if (!speaker) return "Native konuşan";
  const flags = speaker.flags ?? [];
  if (flags.includes("plyr")) return "Oyuncu";
  if (flags.includes("party_tpl")) return "Parti şablonu";
  if (speaker.troop !== null && speaker.troop !== undefined) return `Native asker #${speaker.troop}`;
  if (flags.includes("anyone")) return "Karşı taraf (anyone)";
  return `Native konuşan: ${flags.join("|") || "?"}`;
}

export function nativeStripMenuId(id: string): string {
  if (id.startsWith("menu_")) return id.slice(6);
  if (id.startsWith("mnu_")) return id.slice(4);
  return id;
}

export function stripMno(id: string): string {
  return id.startsWith("mno_") ? id.slice(4) : id;
}

/** Unique project file list from the index, main.uw/features first. */
export function projectFiles(index: StoryIndex | null): string[] {
  const files = Object.keys(index?.files ?? {});
  return files.sort((a, b) => {
    const score = (f: string) => (f === "main.uw" ? 0 : f.startsWith("features/") ? 1 : 2);
    return score(a) - score(b) || a.localeCompare(b);
  });
}

/** Default target file for a new declaration: existing override file, else first feature file. */
export function defaultStoryFile(index: StoryIndex | null, prefer?: string | null): string {
  if (prefer && index?.files[prefer]) return prefer;
  const files = projectFiles(index);
  const feat = files.find((f) => f !== "main.uw" && !/overrides?\.uw$/i.test(f));
  const ov = files.find((f) => /overrides?\.uw$/i.test(f));
  return prefer && prefer.trim() ? prefer : feat ?? ov ?? files.find((f) => f === "main.uw") ?? files[0] ?? "main.uw";
}

export function fmtTimestamp(ms: number): string {
  try {
    const d = new Date(ms);
    const pad = (n: number) => String(n).padStart(2, "0");
    return `${pad(d.getDate())}.${pad(d.getMonth() + 1)}.${d.getFullYear()} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
  } catch {
    return String(ms);
  }
}

export const MNFlAG_HELP: Record<string, string> = {
  "mnf.join_battle": "Savaşa katılma menüsü olarak düşünülür",
  "mnf.auto_enter": "İlk seçenekle otomatik girilir",
  "mnf.enable_hot_keys": "P/I/C kısayolları açık",
  "mnf.disable_all_keys": "Tüm tuşlar kapalı",
  "mnf.scale_picture": "Arka plan resmi ekran oranına ölçeklenir",
};

export function meshDisplayName(mesh: string): string {
  return mesh.replace(/^mesh\./, "");
}

// ---------------------------------------------------------------------------
// Merged view models shared by the tabs and the preview
// ---------------------------------------------------------------------------

export interface MenuOptionRow {
  key: string;
  id: string;
  flowId?: string;
  text: string;
  when: string | null;
  body: string;
  conditionSummary: string;
  goesTo: Array<{ op: string; to: string }>;
  kind: "native" | "uw" | "override" | "new";
  edited: boolean;
  hidden: boolean;
  conditional: boolean;
  originFile?: string;
  originLine?: number;
  expected?: { menu: string; optionId: string };
  override?: StoryOverrideDecl;
  extend?: StoryExtendDecl;
  projectOption?: StoryMenuOptionDecl;
  source?: string;
}

export interface MenuEntry {
  key: string;
  name: string;
  native: boolean;
  text: string;
  flags: string[];
  textColor: string | null;
  meshName: string | null;
  backgroundMesh: string | null;
  backgroundConditional: boolean;
  source?: string;
  file?: string;
  line?: number;
  decl?: StoryMenuDecl;
  flowNode?: FlowGraphNode;
  options: MenuOptionRow[];
  overrideMenu?: StoryOverrideDecl;
  enterHooks: StoryEnterHook[];
  reachable: boolean | null;
}

export interface DialogStateMeta {
  state: string;
  nativeCount: number;
  uwCount: number;
  overrideCount: number;
  isInitial: boolean;
  reachable: boolean | null;
  hasNative: boolean;
  hasUw: boolean;
  hasChanged: boolean;
  nativeDisabled: number;
}

export interface PreviewDraft {
  kind: "line" | "option" | "menu";
  state?: string;
  menuKey?: string;
  lineKey?: string;
  optionKey?: string;
  player?: boolean;
  to?: string;
  text?: string;
  when?: string;
  body?: string;
  backgroundMesh?: string | null;
}

/** Unique state names with counts/reachability for the Diyalog tab. */
export function buildDialogStates(
  index: StoryIndex | null,
  doc: import("../../api").FlowGraphDoc | null,
  nativeStates: NativeStateMeta[],
): DialogStateMeta[] {
  const map = new Map<string, DialogStateMeta>();
  const ensure = (state: string): DialogStateMeta => {
    let m = map.get(state);
    if (!m) {
      m = {
        state,
        nativeCount: 0,
        uwCount: 0,
        overrideCount: 0,
        isInitial: false,
        reachable: null,
        hasNative: false,
        hasUw: false,
        hasChanged: false,
        nativeDisabled: 0,
      };
      map.set(state, m);
    }
    return m;
  };
  for (const s of nativeStates) {
    const m = ensure(s.state);
    m.nativeCount = s.line_count;
    m.hasNative = true;
    m.isInitial = s.is_initial;
  }
  for (const l of index?.dialogs ?? []) {
    const m = ensure(l.state);
    m.uwCount += 1;
    m.hasUw = true;
    m.hasChanged = true;
  }
  for (const o of index?.overrideDialogs ?? []) {
    if (!o.state) continue;
    const m = ensure(o.state);
    m.overrideCount += 1;
    m.hasChanged = true;
    if (o.disable) m.nativeDisabled += 1;
  }
  const unreachable = new Set(doc?.unreachable ?? []);
  for (const n of doc?.nodes ?? []) {
    if (n.kind !== "dialog" || !n.id.startsWith("dialog:")) continue;
    const state = n.id.slice(7);
    const m = ensure(state);
    m.reachable = !unreachable.has(n.id) && (n as FlowGraphNode & { reachable?: boolean }).reachable !== false;
  }
  return [...map.values()].sort((a, b) => a.state.localeCompare(b.state));
}

/** Builds the Native line of a state with its project override merged in. */
export function mergeNativeLines(
  state: string,
  nativeLines: NativeDialogLine[],
  index: StoryIndex | null,
): Array<{ line: NativeDialogLine; override?: StoryOverrideDecl }> {
  return nativeLines.map((line) => ({
    line,
    override: index?.overrideDialogs.find((o) => o.state === state && o.index === line.native_index),
  }));
}

/** Background meshes seen in the menu's enter block (Native flow or project body). */
export function backgroundMeshesOf(entry: MenuEntry): string[] {
  const out: string[] = [];
  const flow = entry.flowNode?.on_enter_does;
  if (Array.isArray(flow)) {
    for (const raw of flow) {
      const st = raw as { op?: string; args?: string[] };
      if (st && st.op === "set_background_mesh" && st.args && st.args[0]) {
        out.push(meshDisplayName(st.args[0]));
      }
    }
  }
  const body = entry.decl?.enter_body ?? entry.enterHooks.map((h) => h.body).join("\n");
  for (const line of body.split(/\r?\n/)) {
    const m = /game\.background_mesh\s*=\s*mesh\.([A-Za-z0-9_]+)/.exec(line);
    if (m) out.push(m[1] as string);
  }
  return [...new Set(out)];
}
