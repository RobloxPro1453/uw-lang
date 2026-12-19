// Hikaye Atolyesi (Story Atelier): one panel, four tabs - Diyalog, Menu,
// Akis, Onizleme. The source of truth is always `.uw` text; every write goes
// through the `story_apply` backend command (SHA-256 drift guard, parse
// validation, rotating backup, atomic replace).

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { ask } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  Code2,
  Eye,
  Loader2,
  MessageSquare,
  Plus,
  RefreshCw,
  Search,
  ShieldAlert,
  Table2,
  X,
} from "lucide-react";
import { api, inTauri, type FlowGraphDoc, type FlowGraphNode } from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import StoryFlow, { loadFlowDoc } from "./StoryFlow";
import PreviewTab from "./PreviewTab";
import { AddLineForm, FileSelect, LineInspector, NativeLineInspector, NewDialogCard } from "./DialogPanels";
import { AddOptionForm, BackupSection, MenuHeaderForm, MenuOptionForm, NewMenuForm } from "./MenuPanels";
import {
  buildDialogStates,
  clip,
  defaultStoryFile,
  includesTr,
  isNativeDialogState,
  isNativeStateList,
  meshDisplayName,
  nativeSpeakerLabel,
  opsSummary,
  projectFiles,
  storyApi,
  type MenuEntry,
  type MenuOptionRow,
  type NativeDialogLine,
  type NativeMenuMeta,
  type NativeOp,
  type NativeStateList,
  type PreviewDraft,
  type SaveFn,
  type StoryApplyResult,
  type StoryEdit,
  type StoryExpected,
  type StoryExtendDecl,
  type StoryIndex,
  type StoryNewDialog,
  type StoryDialogLine,
} from "./story";

type Tab = "dialog" | "menu" | "flow" | "preview";
type SourceMode = "project" | "decompile";
type AssumptionMap = Record<string, "true" | "false" | undefined>;

async function confirmDialog(message: string): Promise<boolean> {
  if (!inTauri) return window.confirm(message);
  try {
    return await ask(message, { title: "Hikâye Atölyesi", kind: "warning" });
  } catch {
    return false;
  }
}

function fileOfEdit(edit: StoryEdit): string | null {
  const origin = edit.origin as { file?: string } | undefined;
  if (origin?.file) return origin.file;
  const target = edit.target as { scope?: string; origin?: { file?: string } } | undefined;
  if (target?.scope === "project" && target.origin?.file) return target.origin.file;
  return typeof edit.file === "string" ? edit.file : null;
}

function absOfWorkspace(workspace: string, file: string): string {
  const norm = file.replace(/\\/g, "/");
  if (/^[A-Za-z]:\//.test(norm) || norm.startsWith("/")) return norm.replace(/\//g, "\\");
  return `${workspace.replace(/\\/g, "/").replace(/\/+$/, "")}/${norm}`.replace(/\//g, "\\");
}

function backgroundFromFlowNode(flowNode: FlowGraphNode | undefined): string[] {
  const out: string[] = [];
  const raw = flowNode?.on_enter_does;
  if (!Array.isArray(raw)) return out;
  for (const st of raw as Array<{ op?: string; args?: string[] }>) {
    if (st && st.op === "set_background_mesh" && st.args && st.args[0]) out.push(meshDisplayName(st.args[0]));
  }
  return out;
}

function backgroundFromHooks(hooks: Array<{ body: string; file: string; line: number }>): string | null {
  let found: string | null = null;
  for (const h of hooks) {
    for (const line of h.body.split(/\r?\n/)) {
      const m = /game\.background_mesh\s*=\s*mesh\.([A-Za-z0-9_]+)/.exec(line);
      if (m) found = m[1] as string;
    }
  }
  return found;
}

function buildMenuEntries(
  index: StoryIndex | null,
  doc: FlowGraphDoc | null,
  nativeMenus: Record<string, NativeMenuMeta>,
): MenuEntry[] {
  const out: MenuEntry[] = [];
  const flowMenus = (doc?.nodes ?? []).filter((n) => n.kind === "menu");
  const unreachable = new Set(doc?.unreachable ?? []);
  const extendsAll = index?.extends ?? [];
  const ovrMenus = index?.overrideMenus ?? [];
  const ovrOpts = index?.overrideMenuOptions ?? [];
  const hooks = index?.menuEnterHooks ?? [];
  const usedExt = new Set<StoryExtendDecl>();
  const usedNames = new Set<string>();

  const nativeNodes = flowMenus.filter((n) => n.id.startsWith("menu_") && !n.id.includes("#"));
  for (const node of nativeNodes) {
    const name = node.id.slice(6);
    usedNames.add(`native:${name}`);
    const meta = nativeMenus[name];
    const ov = ovrMenus.find((o) => o.menu === name);
    const menuHooks = hooks.filter((h) => h.menu === name);
    const bgOps = backgroundFromFlowNode(node);
    const hookMesh = backgroundFromHooks(menuHooks);
    const effectiveMesh = hookMesh ?? (bgOps.length ? bgOps[0] : null) ?? null;
    const options: MenuOptionRow[] = [];
    const flowOpts = node.options ?? [];
    let optIdx = 0;
    for (const opt of flowOpts) {
      const rawOptId = opt.id.replace(/^mno_/, "");
      const ext = extendsAll.find(
        (e) =>
          e.menu === name &&
          (rawOptId === e.id || rawOptId.endsWith(`_${e.id}`) || opt.id === `mno_${e.id}` || opt.id.endsWith(`_${e.id}`)),
      );
      const nativeId = ext ? ext.id : rawOptId;
      const override = ext ? undefined : ovrOpts.find((o) => o.menu === name && o.optionId === nativeId);
      if (ext) usedExt.add(ext);
      const when = override?.when ?? (ext ? ext.when ?? null : null);
      const condOps = (opt.condition as NativeOp[] | undefined) ?? [];
      options.push({
        key: `opt:${node.id}:${opt.id}:${optIdx++}`,
        id: nativeId,
        flowId: opt.id,
        text: override?.text ?? (ext ? ext.text : opt.text),
        when,
        body: override?.body ?? (ext ? ext.body : ""),
        conditionSummary: (ext ? ext.when : null) ?? (override ? override.when : null) ?? opsSummary(condOps),
        goesTo: (opt.goes_to ?? []) as Array<{ op: string; to: string }>,
        kind: ext ? "new" : override ? "override" : "native",
        edited: !!override || !!ext,
        hidden: !!override?.disable,
        conditional: !!override?.when || !!ext?.when || !!opt.conditional,
        originFile: override?.file ?? ext?.file,
        originLine: override?.line ?? ext?.line,
        expected: override
          ? { menu: name, optionId: override.optionId ?? nativeId }
          : ext
            ? { menu: name, optionId: ext.id }
            : undefined,
        override,
        extend: ext,
        source: override ? `${override.file}:${override.line}` : ext ? `${ext.file}:${ext.line}` : meta?.source,
      });
    }
    for (const ext of extendsAll.filter((e) => e.menu === name && !usedExt.has(e))) {
      usedExt.add(ext);
      options.push({
        key: `ext:${ext.file}:${ext.line}:${ext.id}`,
        id: ext.id,
        text: ext.text,
        when: ext.when,
        body: ext.body,
        conditionSummary: ext.when ?? "",
        goesTo: [],
        kind: "new",
        edited: true,
        hidden: false,
        conditional: !!ext.when,
        originFile: ext.file,
        originLine: ext.line,
        expected: { menu: name, optionId: ext.id },
        extend: ext,
        source: `${ext.file}:${ext.line}`,
      });
    }
    out.push({
      key: `native:${name}`,
      name,
      native: true,
      text: node.text ?? "",
      flags: meta?.flags ?? [],
      textColor: meta?.text_color ?? null,
      meshName: meta?.mesh_name ?? null,
      backgroundMesh: effectiveMesh,
      backgroundConditional: bgOps.length > 1,
      source: meta?.source ?? node.source,
      flowNode: node,
      options,
      overrideMenu: ov,
      enterHooks: menuHooks,
      reachable: unreachable.has(node.id) ? false : true,
    });
  }

  for (const decl of index?.menus ?? []) {
    usedNames.add(`project:${decl.name}`);
    const flowNode = flowMenus.find((n) => n.id === `mnu_${decl.name}` || n.id.endsWith(`_${decl.name}`));
    const menuHooks = hooks.filter((h) => h.menu === decl.name);
    const bgOps = backgroundFromFlowNode(flowNode);
    const hookMesh = backgroundFromHooks(menuHooks);
    const bodyMeshCount = (decl.enter_body?.match(/game\.background_mesh/g) ?? []).length;
    const effectiveMesh = decl.background_mesh ?? hookMesh ?? (bgOps.length ? bgOps[0] : null) ?? null;
    const flowOpts = flowNode?.options ?? [];
    const options: MenuOptionRow[] = decl.options.map((o, idx) => {
      const fo = flowOpts.find(
        (f) => f.id.replace(/^mno_/, "") === o.id || f.id.replace(/^mno_/, "").endsWith(`_${o.id}`) || f.id.endsWith(`_${o.id}`),
      );
      return {
        key: `popt:${decl.file}:${decl.line}:${o.id}:${idx}`,
        id: o.id,
        flowId: fo?.id,
        text: o.text,
        when: o.when,
        body: o.body,
        conditionSummary: o.when ?? opsSummary((fo?.condition as NativeOp[] | undefined) ?? []),
        goesTo: (fo?.goes_to ?? []) as Array<{ op: string; to: string }>,
        kind: "uw",
        edited: false,
        hidden: false,
        conditional: !!o.when || !!fo?.conditional,
        originFile: decl.file,
        originLine: o.line,
        expected: { menu: decl.name, optionId: o.id },
        projectOption: o,
        source: `${decl.file}:${o.line}`,
      };
    });
    for (const ext of extendsAll.filter((e) => e.menu === decl.name && !usedExt.has(e))) {
      usedExt.add(ext);
      options.push({
        key: `ext:${ext.file}:${ext.line}:${ext.id}`,
        id: ext.id,
        text: ext.text,
        when: ext.when,
        body: ext.body,
        conditionSummary: ext.when ?? "",
        goesTo: [],
        kind: "new",
        edited: true,
        hidden: false,
        conditional: !!ext.when,
        originFile: ext.file,
        originLine: ext.line,
        expected: { menu: decl.name, optionId: ext.id },
        extend: ext,
        source: `${ext.file}:${ext.line}`,
      });
    }
    out.push({
      key: `project:${decl.name}`,
      name: decl.name,
      native: false,
      text: decl.text || flowNode?.text || "",
      flags: decl.flags,
      textColor: decl.text_color,
      meshName: decl.mesh_name,
      backgroundMesh: effectiveMesh,
      backgroundConditional: bgOps.length > 1 || bodyMeshCount > 1,
      source: `${decl.file}:${decl.line}`,
      file: decl.file,
      line: decl.line,
      decl,
      flowNode,
      options,
      enterHooks: menuHooks,
      reachable: flowNode ? !unreachable.has(flowNode.id) : null,
    });
  }
  return out;
}

/** Story Atelier main panel (registered under the legacy `dialog` panel kind). */
function StoryAtelierInner(_props: IDockviewPanelProps) {
  const { workspace, workspaceMode, mod, pushConsole, openEditor, openPanel, runCheck } = useStudio();
  const ready = inTauri && !!workspace;

  const [index, setIndex] = useState<StoryIndex | null>(null);
  const [doc, setDoc] = useState<FlowGraphDoc | null>(null);
  const [decompDoc, setDecompDoc] = useState<FlowGraphDoc | null>(null);
  const [nativeList, setNativeList] = useState<NativeStateList | null>(null);
  const [nativeMenus, setNativeMenus] = useState<Record<string, NativeMenuMeta>>({});
  const [nativeLines, setNativeLines] = useState<Record<string, NativeDialogLine[]>>({});
  const [loading, setLoading] = useState(false);
  const [flowLoading, setFlowLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [flowError, setFlowError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [translateNotice, setTranslateNotice] = useState(false);

  const [tab, setTab] = useState<Tab>(() => {
    try {
      const t = localStorage.getItem("uw-story-tab");
      if (t === "dialog" || t === "menu" || t === "flow" || t === "preview") return t;
    } catch { /* ignore */ }
    return "dialog";
  });
  const [mode, setMode] = useState<SourceMode>("project");
  const [previewPinned, setPreviewPinned] = useState<boolean>(() => {
    try {
      return localStorage.getItem("uw-story-pinned") === "1";
    } catch {
      return false;
    }
  });

  const [dialogQuery, setDialogQuery] = useState("");
  const [menuQuery, setMenuQuery] = useState("");
  const [dialogFilter, setDialogFilter] = useState<"all" | "native" | "uw" | "changed" | "unreachable">("all");
  const [menuFilter, setMenuFilter] = useState<"all" | "native" | "uw" | "changed">("all");
  const [showNativeLines, setShowNativeLines] = useState(true);

  const [selectedState, setSelectedState] = useState<string | null>(null);
  const [selectedLineKey, setSelectedLineKey] = useState<string | null>(null);
  const [selectedNewDialog, setSelectedNewDialog] = useState<StoryNewDialog | null>(null);
  const [selectedMenuKey, setSelectedMenuKey] = useState<string | null>(null);
  const [selectedOptionKey, setSelectedOptionKey] = useState<string | null>(null);
  const [inspectorSection, setInspectorSection] = useState<"menu" | "option" | "addoption" | "newmenu">("menu");
  const [addLine, setAddLine] = useState<{ player: boolean; to: string; text: string; when: string; body: string; file?: string } | null>(null);
  const [addOptionInit, setAddOptionInit] = useState<{ optionId: string; text: string; when: string; body: string } | null>(null);
  const [writeFile, setWriteFile] = useState("main.uw");
  const [meshes, setMeshes] = useState<string[] | null>(null);
  const [nativeCodeView, setNativeCodeView] = useState<{ target: string; code: string } | null>(null);
  const [backupToken, setBackupToken] = useState(0);

  const [previewMode, setPreviewMode] = useState<"dialog" | "menu">("dialog");
  const [previewTargetState, setPreviewTargetState] = useState<string | null>(null);
  const [previewTargetMenuKey, setPreviewTargetMenuKey] = useState<string | null>(null);
  const [assumptions, setAssumptions] = useState<AssumptionMap>({});
  const [draft, setDraft] = useState<PreviewDraft | null>(null);

  const loadSeq = useRef(0);
  const stateRef = useRef<{ index: StoryIndex | null; writeFile: string; nativeList: NativeStateList | null }>({
    index: null,
    writeFile: "main.uw",
    nativeList: null,
  });
  stateRef.current = { index, writeFile, nativeList };
  const nativeLinesRef = useRef(nativeLines);
  nativeLinesRef.current = nativeLines;
  const inflightRef = useRef<Map<string, Promise<NativeDialogLine[]>>>(new Map());
  const searchRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    try {
      localStorage.setItem("uw-story-tab", tab);
    } catch { /* ignore */ }
  }, [tab]);
  useEffect(() => {
    try {
      localStorage.setItem("uw-story-pinned", previewPinned ? "1" : "0");
    } catch { /* ignore */ }
  }, [previewPinned]);

  const ensureNativeLines = useCallback(async (state: string): Promise<NativeDialogLine[]> => {
    if (!workspace || !state) return [];
    const cached = nativeLinesRef.current[state];
    if (cached) return cached;
    const known = stateRef.current.nativeList?.states.some((s) => s.state === state) ?? false;
    if (!known) return [];
    const pending = inflightRef.current.get(state);
    if (pending) return pending;
    const p = storyApi
      .nativeDialogs(workspace, state)
      .then((res) => {
        if (isNativeDialogState(res)) {
          setNativeLines((prev) => ({ ...prev, [state]: res.lines }));
          return res.lines;
        }
        return [];
      })
      .catch((e) => {
        pushConsole(`Native diyalog satırları okunamadı (${state}): ${e instanceof Error ? e.message : String(e)}`);
        return [];
      })
      .finally(() => {
        inflightRef.current.delete(state);
      });
    inflightRef.current.set(state, p);
    return p;
  }, [workspace, pushConsole]);

  const reload = useCallback(async () => {
    if (!inTauri || !workspace) return;
    const seq = ++loadSeq.current;
    setLoading(true);
    const errors: string[] = [];
    try {
      const [idxRes, docRes, natRes, nmRes] = await Promise.allSettled([
        storyApi.projectIndex(workspace),
        api.graphFlowJson(workspace),
        storyApi.nativeDialogs(workspace),
        storyApi.nativeMenus(workspace),
      ]);
      if (seq !== loadSeq.current) return;
      if (idxRes.status === "fulfilled") setIndex(idxRes.value);
      else errors.push(`dizin: ${String(idxRes.reason)}`);
      if (docRes.status === "fulfilled") setDoc(docRes.value);
      else {
        setDoc(null);
        errors.push(`graf: ${String(docRes.reason)}`);
      }
      if (natRes.status === "fulfilled" && isNativeStateList(natRes.value)) setNativeList(natRes.value);
      else {
        setNativeList(null);
        if (natRes.status === "rejected") errors.push(`Native diyalog kataloğu: ${String(natRes.reason)}`);
      }
      if (nmRes.status === "fulfilled") setNativeMenus(nmRes.value.menus ?? {});
      else setNativeMenus({});
      setError(errors.length ? errors.join(" · ") : null);
      setBackupToken((t) => t + 1);
      const idx = idxRes.status === "fulfilled" ? idxRes.value : null;
      setWriteFile((prev) => {
        if (idx && prev && idx.files[prev]) return prev;
        return defaultStoryFile(idx, prev || null);
      });
    } finally {
      if (seq === loadSeq.current) setLoading(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspace]);

  useEffect(() => {
    loadSeq.current += 1;
    inflightRef.current.clear();
    nativeLinesRef.current = {};
    setIndex(null);
    setDoc(null);
    setDecompDoc(null);
    setNativeList(null);
    setNativeMenus({});
    setNativeLines({});
    setSelectedState(null);
    setSelectedLineKey(null);
    setSelectedNewDialog(null);
    setSelectedMenuKey(null);
    setSelectedOptionKey(null);
    setSelectedNewDialog(null);
    setAddLine(null);
    setAddOptionInit(null);
    setDraft(null);
    setAssumptions({});
    setError(null);
    setNotice(null);
    setTranslateNotice(false);
    setNativeCodeView(null);
    setMeshes(null);
    setPreviewTargetState(null);
    setPreviewTargetMenuKey(null);
    setMode(workspaceMode === "decompile" && mod ? "decompile" : "project");
    if (inTauri && workspace) void reload();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspace]);

  // Decompile graph is loaded only when the user asks for it.
  useEffect(() => {
    if (mode !== "decompile") return;
    let alive = true;
    setFlowLoading(true);
    setFlowError(null);
    loadFlowDoc("decompile", workspace, !!mod)
      .then((d) => {
        if (alive) setDecompDoc(d);
      })
      .catch((e) => {
        if (alive) {
          setDecompDoc(null);
          setFlowError(e instanceof Error ? e.message : String(e));
        }
      })
      .finally(() => {
        if (alive) setFlowLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [mode, mod, workspace, tab]);

  // Native lines for the selected state (lazy cache).
  useEffect(() => {
    if (tab === "dialog" && selectedState) void ensureNativeLines(selectedState);
  }, [tab, selectedState, ensureNativeLines, index]);

  // Mesh list for the background picker (lazy, only when the Menu tab opens).
  useEffect(() => {
    if (tab !== "menu" || meshes !== null || !workspace) return;
    let alive = true;
    api
      .atlasTableEntries("meshes", workspace)
      .then((entries) => {
        if (alive) setMeshes([...new Set(entries.map((e) => e.id || e.label))].filter(Boolean).sort());
      })
      .catch(() => {
        if (alive) setMeshes([]);
      });
    return () => {
      alive = false;
    };
  }, [tab, meshes, workspace]);

  const states = useMemo(() => buildDialogStates(index, doc, nativeList?.states ?? []), [index, doc, nativeList]);
  const menus = useMemo(() => buildMenuEntries(index, doc, nativeMenus), [index, doc, nativeMenus]);
  const files = useMemo(() => projectFiles(index), [index]);

  useEffect(() => {
    if (!selectedState && states.length > 0) {
      const def = states.find((s) => s.state === "start") ?? states[0];
      if (def) {
        setSelectedState(def.state);
        setPreviewTargetState((prev) => prev ?? def.state);
      }
    }
  }, [states, selectedState]);
  useEffect(() => {
    if (!selectedMenuKey && menus.length > 0) {
      const def = menus.find((m) => m.key === "native:camp") ?? menus[0];
      if (def) {
        setSelectedMenuKey(def.key);
        setPreviewTargetMenuKey((prev) => prev ?? def.key);
      }
    }
  }, [menus, selectedMenuKey]);
  useEffect(() => {
    if (writeFile && files.length > 0 && !files.includes(writeFile) && !index?.files[writeFile]) {
      setWriteFile(defaultStoryFile(index, null));
    }
  }, [files, writeFile, index]);

  const openSource = useCallback(
    (file: string, line: number) => {
      if (!workspace) return;
      openEditor(absOfWorkspace(workspace, file), line);
    },
    [workspace, openEditor],
  );

  const saveEdit: SaveFn = useCallback(
    async (edit, opts) => {
      if (!workspace) return "Proje klasörü açık değil.";
      if (opts?.confirm) {
        const ok = await confirmDialog(opts.confirm);
        if (!ok) return "İptal edildi; dosyaya dokunulmadı.";
      }
      const targetFile = opts?.expectedFile ?? fileOfEdit(edit) ?? stateRef.current.writeFile;
      const sha = stateRef.current.index?.files[targetFile]?.sha256;
      const expected: StoryExpected[] | undefined = sha ? [{ file: targetFile, sha256: sha }] : undefined;
      try {
        const res: StoryApplyResult = await storyApi.apply(workspace, [edit], expected);
        const backupName = res.backup && typeof res.backup === "object" && "backup" in res.backup ? String((res.backup as { backup?: unknown }).backup ?? "") : "";
        pushConsole(`Hikâye kaydedildi: ${res.file} (${res.bytesBefore}→${res.bytesAfter} bayt)${backupName ? ` · yedek: ${backupName}` : ""}`);
        setNotice(`${opts?.successMsg ?? `Kaydedildi: ${res.file}`}${backupName ? ` · yedek ${backupName}` : ""}`);
        setError(null);
        if (opts?.translate) setTranslateNotice(true);
        setDraft(null);
        const kind = edit.kind;
        if (kind === "dialog.add_line" || kind === "dialog.delete_line" || kind === "dialog.move_line") {
          setSelectedLineKey(null);
          setAddLine(null);
          setShowNativeLines(true);
        }
        if (kind === "menu.add_option" || kind === "menu.delete_option") {
          setSelectedOptionKey(null);
          setAddOptionInit(null);
        }
        if (kind === "menu.create") {
          const newName = typeof edit.name === "string" ? edit.name : null;
          if (newName) {
            setSelectedMenuKey(`project:${newName}`);
            setPreviewTargetMenuKey(`project:${newName}`);
            setPreviewMode("menu");
            setInspectorSection("menu");
          }
        }
        await reload();
        try {
          void runCheck();
        } catch { /* diagnostics refresh is best effort */ }
        return null;
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        pushConsole(`Hikâye kaydı başarısız: ${msg}`);
        return msg;
      }
    },
    [workspace, pushConsole, reload, runCheck],
  );

  const refreshAll = useCallback(() => {
    void reload();
    if (mode === "decompile") {
      setFlowLoading(true);
      loadFlowDoc("decompile", workspace, !!mod)
        .then((d) => setDecompDoc(d))
        .catch((e) => setFlowError(e instanceof Error ? e.message : String(e)))
        .finally(() => setFlowLoading(false));
    }
  }, [reload, mode, workspace, mod]);

  // --- selection helpers ---------------------------------------------------
  const selectState = (state: string) => {
    setSelectedState(state);
    setSelectedLineKey(null);
    setSelectedNewDialog(null);
    setAddLine(null);
    setDraft(null);
    setInspectorSection("menu");
    setPreviewMode("dialog");
    setPreviewTargetState(state);
  };

  const selectMenu = (key: string) => {
    setSelectedMenuKey(key);
    setSelectedOptionKey(null);
    setAddOptionInit(null);
    setAddOptionInit(null);
    setInspectorSection("menu");
    setPreviewMode("menu");
    setPreviewTargetMenuKey(key);
    setDraft(null);
  };

  const selectedMenu = useMemo(() => menus.find((m) => m.key === selectedMenuKey) ?? null, [menus, selectedMenuKey]);
  const selectedOption = useMemo(
    () => selectedMenu?.options.find((o) => o.key === selectedOptionKey) ?? null,
    [selectedMenu, selectedOptionKey],
  );

  const selectedStateMeta = useMemo(
    () => states.find((s) => s.state === selectedState) ?? null,
    [states, selectedState],
  );

  const uwLines = useMemo(
    () => (selectedState ? (index?.dialogs ?? []).filter((l) => l.state === selectedState) : []),
    [index, selectedState],
  );

  // Selected dialog line (UW or Native) derived from the key.
  const selectedUwLine = useMemo(() => {
    if (!selectedLineKey || !selectedLineKey.startsWith("uw:")) return null;
    return uwLines.find((l) => `uw:${l.file}:${l.line}` === selectedLineKey) ?? null;
  }, [selectedLineKey, uwLines]);

  const cachedNative = selectedState ? nativeLines[selectedState] ?? [] : [];
  const selectedNative = useMemo(() => {
    if (!selectedLineKey || !selectedState || !selectedLineKey.startsWith("native:")) return null;
    const idxMatch = /^native:.*:(\d+)$/.exec(selectedLineKey);
    if (!idxMatch) return null;
    const n = Number.parseInt(idxMatch[1] as string, 10);
    const line = cachedNative.find((l) => l.native_index === n);
    if (!line) return null;
    const override = index?.overrideDialogs.find((o) => o.state === selectedState && o.index === n);
    return { line, override };
  }, [selectedLineKey, selectedState, cachedNative, index]);

  const nativeNpcCount = useMemo(() => {
    if (!selectedState) return null;
    if (!(selectedState in nativeLines)) return null;
    return cachedNative.filter((l) => {
      if (l.speaker.flags.includes("plyr")) return false;
      const ov = index?.overrideDialogs.find((o) => o.state === selectedState && o.index === l.native_index);
      return !ov?.disable;
    }).length;
  }, [selectedState, nativeLines, cachedNative, index]);

  // --- dialog actions ------------------------------------------------------
  const deleteLine = useCallback(
    async (line: StoryDialogLine) => {
      const edit: StoryEdit = {
        kind: "dialog.delete_line",
        origin: { file: line.file, line: line.line },
        expected: { from: line.state, to: line.to, player: line.player },
      };
      await saveEdit(edit, {
        confirm:
          `"${line.state}" durumundaki UW satırı silinecek (yedek alınır):\n"${clip(line.text, 80)}"\n\n` +
          "Satır silmek çeviri dlga_<giriş>:<çıkış>.<N> anahtarlarının .N sırasını kaydırabilir; Çeviri panelinden kontrol edin.\nDevam edilsin mi?",
        translate: true,
        successMsg: `Satır silindi: ${line.file}:${line.line}`,
      });
      setSelectedLineKey(null);
    },
    [saveEdit],
  );

  const moveLine = useCallback(
    async (line: StoryDialogLine, dir: "up" | "down") => {
      const edit: StoryEdit = {
        kind: "dialog.move_line",
        origin: { file: line.file, line: line.line },
        expected: { from: line.state, to: line.to, player: line.player },
        direction: dir,
      };
      await saveEdit(edit, {
        confirm:
          `UW satırı ${dir === "up" ? "yukarı" : "aşağı"} taşınacak.\n` +
          "Sıra değişikliği çeviri dlga_<giriş>:<çıkış>.<N> anahtarlarının .N sırasını kaydırabilir; Çeviri panelinden kontrol edin.\nDevam edilsin mi?",
        translate: true,
        successMsg: `Satır taşındı: ${line.file}:${line.line}`,
      });
      setSelectedLineKey(null);
    },
    [saveEdit],
  );

  const duplicateLine = useCallback(
    (line: StoryDialogLine) => {
      setAddLine({
        player: line.player,
        to: line.to,
        text: line.text,
        when: line.when ?? "",
        body: line.body,
        file: line.file,
      });
      setWriteFile(line.file);
      setSelectedLineKey(null);
      setSelectedNewDialog(null);
      setDraft(null);
    },
    [],
  );

  // --- menu actions --------------------------------------------------------
  const deleteOption = useCallback(
    async (entry: MenuEntry, option: MenuOptionRow) => {
      if (option.kind === "native") return;
      if (option.kind === "override" && option.override) {
        await saveEdit(
          { kind: "menu.override_native_option", file: option.override.file, menu: entry.name, optionId: option.override.optionId ?? option.id, mode: "remove" },
          { confirm: `menu.${entry.name}.${option.id} Native override'ı kaldırılacak; özgün seçenek dönecek. Devam edilsin mi?`, successMsg: `Override kaldırıldı: ${entry.name}.${option.id}` },
        );
        setSelectedOptionKey(null);
        return;
      }
      const edit: StoryEdit = {
        kind: "menu.delete_option",
        origin: { file: option.originFile, line: option.originLine },
        expected: { menu: entry.name, optionId: option.id },
      };
      await saveEdit(edit, {
        confirm: `"${entry.name}" menüsündeki "${option.id}" seçeneği silinecek (yedek alınır). Devam edilsin mi?`,
        successMsg: `Seçenek silindi: ${entry.name}.${option.id}`,
      });
      setSelectedOptionKey(null);
    },
    [saveEdit],
  );

  const moveOption = useCallback(
    async (entry: MenuEntry, option: MenuOptionRow, dir: "up" | "down") => {
      if (option.kind === "native" || option.kind === "override") {
        pushConsole("Native seçenek sırası çapa ile belirlenir; mevcut Native seçenek taşınamaz.");
        return;
      }
      if (option.extend && option.extend.syntax === "extend") {
        pushConsole("extend sözdiziminde sıra çapası desteklenmez; before/after için new menu… sözdizimi gerekir.");
        return;
      }
      const idx = entry.options.findIndex((o) => o.key === option.key);
      const neighbor = entry.options[idx + (dir === "up" ? -1 : 1)];
      if (!neighbor) return;
      const place = dir === "up" ? { kind: "before", anchor: neighbor.id } : { kind: "after", anchor: neighbor.id };
      const edit: StoryEdit = {
        kind: "menu.edit_option",
        origin: { file: option.originFile, line: option.originLine },
        expected: { menu: entry.name, optionId: option.id },
        text: option.text,
        when: option.when ?? null,
        body: option.body,
        place,
      };
      await saveEdit(edit, { successMsg: `Seçenek taşındı: ${entry.name}.${option.id}` });
    },
    [saveEdit, pushConsole],
  );

  const duplicateOption = useCallback((entry: MenuEntry, option: MenuOptionRow) => {
    setAddOptionInit({ optionId: `${option.id}_copy`, text: option.text, when: option.when ?? "", body: option.body });
    setSelectedOptionKey(null);
    setInspectorSection("addoption");
    setDraft(null);
    void entry;
  }, []);

  const viewNative = useCallback(
    async (state: string, line: NativeDialogLine) => {
      if (!workspace) return;
      try {
        const res = await api.viewNativeRecord(`dialog.${state}[${line.native_index}]`, workspace);
        setNativeCodeView({ target: `dialog.${state}[${line.native_index}]`, code: res.code });
      } catch (e) {
        pushConsole(`Native kod görüntülenemedi: ${e instanceof Error ? e.message : String(e)}`);
      }
    },
    [workspace, pushConsole],
  );

  // --- shortcut handling ---------------------------------------------------
  useEffect(() => {
    const onKey = (ev: globalThis.KeyboardEvent) => {
      const target = ev.target as HTMLElement | null;
      const typing = !!target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT" || target.isContentEditable);
      if ((ev.ctrlKey || ev.metaKey) && ev.shiftKey && ev.key.toLowerCase() === "v") {
        ev.preventDefault();
        setPreviewPinned((v) => !v);
        return;
      }
      if (ev.key === "F5") {
        ev.preventDefault();
        refreshAll();
        return;
      }
      if (typing) return;
      if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "f") {
        ev.preventDefault();
        searchRef.current?.focus();
        return;
      }
      if (ev.key === "Escape") {
        if (addLine) setAddLine(null);
        else if (addOptionInit !== null || inspectorSection === "addoption") { setAddOptionInit(null); setInspectorSection("menu"); }
        else if (inspectorSection === "newmenu") setInspectorSection("menu");
        else if (draft) setDraft(null);
        return;
      }
      if (tab === "dialog" && selectedUwLine) {
        if (ev.key === "Delete") {
          ev.preventDefault();
          void deleteLine(selectedUwLine);
          return;
        }
        if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "d") {
          ev.preventDefault();
          duplicateLine(selectedUwLine);
          return;
        }
        if (ev.altKey && ev.key === "ArrowUp") {
          ev.preventDefault();
          void moveLine(selectedUwLine, "up");
          return;
        }
        if (ev.altKey && ev.key === "ArrowDown") {
          ev.preventDefault();
          void moveLine(selectedUwLine, "down");
          return;
        }
      }
      if (tab === "menu" && selectedMenu && selectedOption) {
        if (selectedOption.kind !== "native" && selectedOption.kind !== "override") {
          if (ev.key === "Delete") {
            ev.preventDefault();
            void deleteOption(selectedMenu, selectedOption);
            return;
          }
          if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "d") {
            ev.preventDefault();
            duplicateOption(selectedMenu, selectedOption);
            return;
          }
          if (ev.altKey && ev.key === "ArrowUp") {
            ev.preventDefault();
            void moveOption(selectedMenu, selectedOption, "up");
            return;
          }
          if (ev.altKey && ev.key === "ArrowDown") {
            ev.preventDefault();
            void moveOption(selectedMenu, selectedOption, "down");
            return;
          }
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [tab, addLine, addOptionInit, inspectorSection, draft, selectedUwLine, selectedMenu, selectedOption, refreshAll, deleteLine, duplicateLine, moveLine, deleteOption, duplicateOption, moveOption]);

  // --- filtered lists ------------------------------------------------------
  const filteredStates = useMemo(() => {
    return states.filter((s) => {
      if (dialogFilter === "native" && !s.hasNative) return false;
      if (dialogFilter === "uw" && !s.hasUw) return false;
      if (dialogFilter === "changed" && !s.hasChanged) return false;
      if (dialogFilter === "unreachable" && s.reachable !== false) return false;
      if (!dialogQuery.trim()) return true;
      if (includesTr(s.state, dialogQuery)) return true;
      return (index?.dialogs ?? []).some((l) => l.state === s.state && includesTr(l.text, dialogQuery));
    });
  }, [states, dialogFilter, dialogQuery, index]);

  const filteredMenus = useMemo(() => {
    return menus.filter((m) => {
      if (menuFilter === "native" && !m.native) return false;
      if (menuFilter === "uw" && m.native) return false;
      if (menuFilter === "changed" && !(m.overrideMenu || m.options.some((o) => o.edited) || m.enterHooks.length > 0)) return false;
      if (!menuQuery.trim()) return true;
      return includesTr(m.name, menuQuery) || includesTr(m.text, menuQuery) || m.options.some((o) => includesTr(o.id, menuQuery) || includesTr(o.text, menuQuery));
    });
  }, [menus, menuFilter, menuQuery]);

  const activeFlowDoc = mode === "project" ? doc : decompDoc;
  const activeFlowError = mode === "project" ? (error ? error.split(" · ").find((p) => p.startsWith("graf:"))?.replace(/^graf:\s*/, "") ?? null : null) : flowError;

  // --- render --------------------------------------------------------------
  if (!ready) {
    return (
      <div style={{ height: "100%", background: "var(--bg)" }}>
        <CenterNote
          icon="info"
          title="Hikâye Atölyesi"
          body={inTauri ? "Bir UW proje klasörü açın: diyalog, menü, akış ve statik önizleme burada çalışır." : "Hikâye Atölyesi masaüstü (Tauri) penceresinde çalışır."}
        />
      </div>
    );
  }

  const tabBtn = (t: Tab, label: string, icon: ReactNode) => (
    <button
      key={t}
      type="button"
      className="uw-btn"
      aria-pressed={tab === t}
      onClick={() => setTab(t)}
      style={{ height: 25, fontWeight: tab === t ? 600 : 500, borderColor: tab === t ? "var(--accent)" : undefined, background: tab === t ? "var(--accent-soft)" : undefined }}
    >
      {icon} {label}
    </button>
  );

  const inspectorWidth = previewPinned && tab !== "flow" && tab !== "preview" ? 370 : 330;

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, background: "var(--bg)", color: "var(--text)" }}>
      {/* Top toolbar */}
      <div className="uw-toolbar" style={{ flexWrap: "wrap", gap: 5 }}>
        {tabBtn("dialog", "Diyalog", <MessageSquare size={12} />)}
        {tabBtn("menu", "Menü", <Table2 size={12} />)}
        {tabBtn("flow", "Akış", <Code2 size={12} />)}
        {tabBtn("preview", "Önizleme", <Eye size={12} />)}
        <span className="uw-dev" style={{ width: 1, height: 18, background: "var(--border)", margin: "0 2px" }} />
        <button type="button" className="uw-btn uw-dev" aria-pressed={mode === "project"} style={{ height: 25, fontWeight: mode === "project" ? 600 : 500 }} onClick={() => setMode("project")}>Proje</button>
        <button type="button" className="uw-btn uw-dev" aria-pressed={mode === "decompile"} style={{ height: 25, fontWeight: mode === "decompile" ? 600 : 500 }} onClick={() => setMode("decompile")} title="Eski Flow paritesi: decompile edilmiş mod grafiği">Decompile</button>
        {tab === "dialog" || tab === "menu" ? (
          <div style={{ display: "flex", alignItems: "center", gap: 3, flex: "1 1 150px", minWidth: 130, maxWidth: 280 }}>
            <Search size={12} color="var(--muted)" />
            <input
              ref={searchRef}
              value={tab === "dialog" ? dialogQuery : menuQuery}
              onChange={(e) => (tab === "dialog" ? setDialogQuery(e.target.value) : setMenuQuery(e.target.value))}
              onKeyDown={(e) => e.stopPropagation()}
              placeholder={tab === "dialog" ? "Durum / metin ara (Ctrl+F)…" : "Menü / seçenek ara (Ctrl+F)…"}
              aria-label="Hikâye atölyesi arama"
              style={{ flex: 1, minWidth: 0, height: 24, border: "1px solid var(--border-strong)", borderRadius: 2, background: "var(--bg)", color: "var(--text)", fontSize: "var(--fs-sm)", padding: "0 6px" }}
            />
          </div>
        ) : (
          <span style={{ flex: 1 }} />
        )}
        <button type="button" className="uw-btn" aria-pressed={previewPinned} onClick={() => setPreviewPinned((v) => !v)} title="Önizlemeyi sağ panel olarak sabitle (Ctrl+Shift+V)">
          <Eye size={12} /> Önizleme paneli
        </button>
        <button type="button" className="uw-btn uw-dev" onClick={refreshAll} disabled={loading} title="Yenile (F5)">
          {loading ? <Loader2 size={12} className="spin" /> : <RefreshCw size={12} />} Yenile
        </button>
        <span className="uw-dev" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
          {draft ? "taslak: 1" : "taslak: 0"}{selectedStateMeta ? ` · ${selectedStateMeta.state}` : ""}
        </span>
      </div>

      {/* Notices */}
      {error ? (
        <div style={{ display: "flex", alignItems: "center", gap: 6, padding: "4px 8px", background: "var(--error-soft)", borderBottom: "1px solid var(--error)", color: "var(--error)", fontSize: "var(--fs-sm)" }}>
          <AlertTriangle size={12} /> {error}
          <button type="button" className="uw-btn" style={{ marginLeft: "auto", height: 21, fontSize: "var(--fs-xs)" }} onClick={() => setError(null)}>Kapat</button>
        </div>
      ) : null}
      {notice ? (
        <div style={{ display: "flex", alignItems: "center", gap: 6, padding: "3px 8px", background: "var(--success-soft)", borderBottom: "1px solid var(--border)", color: "var(--success)", fontSize: "var(--fs-sm)" }}>
          {notice}
          <button type="button" className="uw-btn" style={{ marginLeft: "auto", height: 21, fontSize: "var(--fs-xs)" }} onClick={() => setNotice(null)}>Kapat</button>
        </div>
      ) : null}
      {translateNotice ? (
        <div style={{ display: "flex", alignItems: "center", gap: 6, padding: "4px 8px", background: "var(--warning-soft)", borderBottom: "1px solid var(--warning)", color: "var(--warning)", fontSize: "var(--fs-sm)" }}>
          <ShieldAlert size={12} /> Satır sırası değişti: çeviri <span className="mono">dlga_…&lt;N&gt;</span> anahtarlarının .N sırası kaymış olabilir. Çeviri panelinden kontrol edin.
          <button type="button" className="uw-btn" style={{ height: 21, fontSize: "var(--fs-xs)" }} onClick={() => { openPanel("translate"); }}>Çeviri panelini aç</button>
          <button type="button" className="uw-btn" style={{ height: 21, fontSize: "var(--fs-xs)", marginLeft: "auto" }} onClick={() => setTranslateNotice(false)}>Kapat</button>
        </div>
      ) : null}
      {index?.parseErrors?.length ? (
        <div style={{ padding: "3px 8px", background: "var(--warning-soft)", borderBottom: "1px solid var(--border)", fontSize: "var(--fs-xs)", color: "var(--warning)" }}>
          {index.parseErrors.length} dosya ayrıştırılamadı (dizin dışında bırakıldı): {index.parseErrors.slice(0, 3).map((e) => e.file).join(", ")}{index.parseErrors.length > 3 ? "…" : ""}
        </div>
      ) : null}

      {/* Body */}
      {tab === "flow" ? (
        <div style={{ flex: 1, minHeight: 0 }}>
          {mode === "decompile" && !mod && !decompDoc && flowError ? (
            <div style={{ padding: 12, color: "var(--error)", fontSize: "var(--fs-md)" }}>Decompile grafiği yüklenemedi: {flowError}</div>
          ) : null}
          <StoryFlow
            doc={activeFlowDoc}
            loading={flowLoading || (mode === "project" && loading && !doc)}
            error={activeFlowError}
            mode={mode}
            index={index}
            nativeStates={nativeList?.states ?? []}
            nativeMenuNames={new Set(menus.filter((m) => m.native).map((m) => m.name))}
            onOpenDialog={(state) => {
              setTab("dialog");
              selectState(state);
            }}
            onOpenMenu={(key) => {
              setTab("menu");
              selectMenu(key);
            }}
            onRefresh={refreshAll}
          />
        </div>
      ) : tab === "preview" ? (
        <div style={{ flex: 1, minHeight: 0 }}>
          <PreviewTab
            compact={false}
            index={index}
            doc={doc}
            states={states}
            menus={menus}
            nativeLines={nativeLines}
            ensureNativeLines={ensureNativeLines}
            previewMode={previewMode}
            setPreviewMode={setPreviewMode}
            targetState={previewTargetState ?? selectedState}
            setTargetState={(s) => {
              setPreviewTargetState(s);
              if (s) setSelectedState(s);
            }}
            targetMenuKey={previewTargetMenuKey ?? selectedMenuKey}
            setTargetMenuKey={(k) => {
              setPreviewTargetMenuKey(k);
              if (k) setSelectedMenuKey(k);
            }}
            assumptions={assumptions}
            setAssumption={(key, value) =>
              setAssumptions((prev) => {
                const next = { ...prev };
                if (value === undefined) delete next[key];
                else next[key] = value;
                return next;
              })
            }
            draft={draft}
            onRefresh={refreshAll}
          />
        </div>
      ) : (
        <div style={{ display: "flex", flex: 1, minHeight: 0, minWidth: 0 }}>
          {/* Left list */}
          <div style={{ width: 260, flexShrink: 0, borderRight: "1px solid var(--border)", background: "var(--surface)", display: "flex", flexDirection: "column", minHeight: 0 }}>
            {tab === "dialog" ? (
              <>
                <div style={{ padding: "6px 7px", borderBottom: "1px solid var(--border)", display: "flex", flexWrap: "wrap", gap: 3 }}>
                  {([
                    ["all", "Tümü"],
                    ["native", "Native"],
                    ["uw", "UW"],
                    ["changed", "Değişen"],
                    ["unreachable", "Ulaşılamaz"],
                  ] as const).map(([k, label]) => (
                    <button key={k} type="button" className="uw-pill" aria-pressed={dialogFilter === k} style={pillBtn(dialogFilter === k)} onClick={() => setDialogFilter(k)}>
                      {label}
                    </button>
                  ))}
                </div>
                <div className="uw-scroll uw-pane-list" style={{ flex: 1 }}>
                  {filteredStates.length === 0 ? <div style={{ padding: 10, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Eşleşen diyalog durumu yok.</div> : null}
                  {filteredStates.map((s) => (
                    <button
                      key={s.state}
                      type="button"
                      onClick={() => selectState(s.state)}
                      aria-pressed={selectedState === s.state && !selectedNewDialog}
                      style={listRowStyle(selectedState === s.state && !selectedNewDialog)}
                    >
                      <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                        <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", flex: 1 }}>{s.state}</span>
                        {s.isInitial ? <span style={miniBadge("var(--link)")} title="Başlangıç durumu (kit)">başlangıç</span> : null}
                        {s.reachable === false ? <span style={miniBadge("var(--error)")}>ulaşılamaz</span> : null}
                        {s.hasChanged ? <span style={miniBadge("var(--warning)")}>değişti</span> : null}
                      </div>
                      <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 1 }}>
                        {s.uwCount} UW · {s.nativeCount} Native{s.overrideCount ? ` · ${s.overrideCount} ezik` : ""}
                      </div>
                    </button>
                  ))}
                  {index?.newDialogs?.length ? (
                    <>
                      <div style={{ padding: "6px 8px 3px", fontSize: "var(--fs-xs)", color: "var(--muted)", borderTop: "1px solid var(--border)", marginTop: 4 }}>UW diyalog kayıtları (ham)</div>
                      {index.newDialogs.map((nd) => (
                        <button
                          key={`${nd.file}:${nd.line}:${nd.id}`}
                          type="button"
                          aria-pressed={selectedNewDialog?.id === nd.id && selectedNewDialog?.line === nd.line}
                          onClick={() => {
                            setSelectedNewDialog(nd);
                            setSelectedState(null);
                            setSelectedLineKey(null);
                            setAddLine(null);
                            setDraft(null);
                          }}
                          style={listRowStyle(selectedNewDialog?.id === nd.id && selectedNewDialog?.line === nd.line)}
                        >
                          <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)" }}>new dialog.{nd.id}</div>
                          <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>ham kayıt · {nd.file}:{nd.line}</div>
                        </button>
                      ))}
                    </>
                  ) : null}
                </div>
                <div style={{ padding: 6, borderTop: "1px solid var(--border)", display: "flex", gap: 4, flexWrap: "wrap" }}>
                  <button type="button" className="uw-btn" style={{ flex: 1, height: 24, fontSize: "var(--fs-sm)" }} disabled={!selectedState} onClick={() => { setAddLine({ player: false, to: "close_window", text: "", when: "", body: "" }); setSelectedLineKey(null); setSelectedNewDialog(null); setDraft(null); }}>
                    <Plus size={11} /> Yeni satır
                  </button>
                  <button type="button" className="uw-btn" style={{ flex: 1, height: 24, fontSize: "var(--fs-sm)" }} disabled={!selectedState} onClick={() => { setAddLine({ player: true, to: "close_window", text: "", when: "", body: "" }); setSelectedLineKey(null); setSelectedNewDialog(null); setDraft(null); }}>
                    <Plus size={11} /> Yeni seçenek
                  </button>
                  <button type="button" className="uw-btn" style={{ flex: "1 1 100%", height: 24, fontSize: "var(--fs-sm)" }} onClick={() => { setTab("menu"); setInspectorSection("newmenu"); setSelectedOptionKey(null); setAddOptionInit(null); setDraft(null); }}>
                    <Plus size={11} /> Yeni menü
                  </button>
                </div>
              </>
            ) : (
              <>
                <div style={{ padding: "6px 7px", borderBottom: "1px solid var(--border)", display: "flex", flexWrap: "wrap", gap: 3 }}>
                  {([["all", "Tümü"], ["native", "Native"], ["uw", "UW"], ["changed", "Değişen"]] as const).map(([k, label]) => (
                    <button key={k} type="button" className="uw-pill" aria-pressed={menuFilter === k} style={pillBtn(menuFilter === k)} onClick={() => setMenuFilter(k)}>
                      {label}
                    </button>
                  ))}
                </div>
                <div className="uw-scroll uw-pane-list" style={{ flex: 1 }}>
                  {filteredMenus.length === 0 ? <div style={{ padding: 10, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Eşleşen menü yok.</div> : null}
                  {filteredMenus.map((m) => {
                    const changed = !!(m.overrideMenu || m.enterHooks.length || m.options.some((o) => o.edited || o.hidden));
                    return (
                      <button key={m.key} type="button" onClick={() => selectMenu(m.key)} aria-pressed={selectedMenuKey === m.key} style={listRowStyle(selectedMenuKey === m.key)}>
                        <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                          <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", flex: 1 }}>{m.name}</span>
                          <span style={miniBadge(m.native ? "var(--muted)" : "var(--link)")}>{m.native ? "Native" : "UW"}</span>
                          {changed ? <span style={miniBadge("var(--warning)")}>değişti</span> : null}
                          {m.reachable === false ? <span style={miniBadge("var(--error)")}>ulaşılamaz</span> : null}
                        </div>
                        <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 1, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{clip(m.text || "(metin yok)", 42)}</div>
                        <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 1 }}>{m.options.length} seçenek{m.backgroundMesh ? ` · mesh.${meshDisplayName(m.backgroundMesh)}` : ""}</div>
                      </button>
                    );
                  })}
                </div>
                <div style={{ padding: 6, borderTop: "1px solid var(--border)", display: "flex", gap: 4, flexWrap: "wrap" }}>
                  <button type="button" className="uw-btn" style={{ flex: 1, height: 24, fontSize: "var(--fs-sm)" }} disabled={!selectedMenu} onClick={() => { setAddOptionInit(null); setSelectedOptionKey(null); setInspectorSection("addoption"); setDraft(null); }}>
                    <Plus size={11} /> Yeni seçenek
                  </button>
                  <button type="button" className="uw-btn" style={{ flex: 1, height: 24, fontSize: "var(--fs-sm)" }} onClick={() => { setInspectorSection("newmenu"); setSelectedOptionKey(null); setAddOptionInit(null); setDraft(null); }}>
                    <Plus size={11} /> Yeni menü
                  </button>
                </div>
              </>
            )}
          </div>

          {/* Center */}
          <div style={{ flex: 1, minWidth: 0, minHeight: 0, display: "flex", flexDirection: "column" }}>
            {nativeCodeView ? (
              <div style={{ borderBottom: "1px solid var(--border)", background: "var(--surface)", padding: "5px 8px" }}>
                <div style={{ display: "flex", alignItems: "center", gap: 6, fontSize: "var(--fs-sm)", color: "var(--text-strong)" }}>
                  <Code2 size={12} /> Native kaynak — <span className="mono">{nativeCodeView.target}</span>
                  <button type="button" className="uw-btn" style={{ marginLeft: "auto", height: 20, fontSize: "var(--fs-xs)" }} onClick={() => setNativeCodeView(null)}><X size={10} /> Kapat</button>
                </div>
                <pre className="mono uw-scroll" style={{ margin: "4px 0 0", maxHeight: 140, overflow: "auto", fontSize: "var(--fs-xs)", color: "var(--text)", whiteSpace: "pre-wrap" }}>{nativeCodeView.code}</pre>
              </div>
            ) : null}

            {tab === "dialog" ? (
              selectedNewDialog ? (
                <div className="uw-scroll" style={{ flex: 1 }}>
                  <NewDialogCard decl={selectedNewDialog} onOpenTables={() => openPanel("tables")} />
                </div>
              ) : !selectedState ? (
                <div style={{ flex: 1, display: "flex", alignItems: "center", justifyContent: "center", color: "var(--muted)", fontSize: "var(--fs-md)" }}>Soldan bir diyalog durumu seçin.</div>
              ) : (
                <>
                  <div style={{ padding: "6px 10px", borderBottom: "1px solid var(--border)", background: "var(--surface)", display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                    <span className="mono" style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>dialog.{selectedState}</span>
                    <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>{selectedStateMeta ? `${selectedStateMeta.uwCount} UW · ${selectedStateMeta.nativeCount} Native · ${selectedStateMeta.overrideCount} override` : ""}</span>
                    {selectedStateMeta?.isInitial ? <span className="uw-pill">başlangıç durumu</span> : null}
                    {selectedStateMeta?.reachable === false ? <span className="uw-pill" style={{ color: "var(--error)", borderColor: "var(--error)" }}>ulaşılamaz</span> : null}
                    <span style={{ marginLeft: "auto", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                      Okuma sırası: yukarıdan aşağı; NPC'de ilk eşleşen satır, oyuncu reply satırlarında eşleşenlerin hepsi seçenek olur.
                    </span>
                  </div>
                  <div className="uw-scroll" style={{ flex: 1, padding: 8, display: "flex", flexDirection: "column", gap: 5 }}>
                    {uwLines.length === 0 && cachedNative.length === 0 ? (
                      <div style={{ fontSize: "var(--fs-md)", color: "var(--muted)", padding: 8 }}>
                        Bu durumda henüz satır yok. Sağdaki “Yeni satır” formuyla ilk UW satırını ekleyebilirsiniz (hedef durum ör. close_window ya da yeni bir durum adı).
                      </div>
                    ) : null}
                    {uwLines.map((line, i) => {
                      const key = `uw:${line.file}:${line.line}`;
                      const active = selectedLineKey === key;
                      return (
                        <div
                          key={key}
                          onClick={() => { setSelectedLineKey(key); setSelectedNewDialog(null); setAddLine(null); setDraft(null); }}
                          onDoubleClick={() => openSource(line.file, line.line)}
                          className="uw-story-card"
                          style={lineCardStyle(active, wakeKind(line.player))}
                        >
                          <div style={{ display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
                            <span className="uw-dev" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", width: 16 }}>{i + 1}</span>
                            <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: line.player ? "var(--accent)" : "var(--text-strong)" }}>{line.player ? "Oyuncu" : "Kişi"}</span>
                            <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>→ {line.to}</span>
                            {line.when ? <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>· koşullu</span> : null}
                            <button type="button" className="mono uw-dev" style={{ ...linkInline, marginLeft: "auto" }} onClick={(e) => { e.stopPropagation(); openSource(line.file, line.line); }}>{line.file}:{line.line}</button>
                          </div>
                          <div style={{ fontSize: "var(--fs-md)", color: "var(--text)", marginTop: 3, lineHeight: 1.45, whiteSpace: "pre-wrap" }}>{line.text || "(boş metin)"}</div>
                          {line.when ? <div className="mono uw-dev" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 2 }}>when: {line.when}</div> : null}
                          {line.body.trim() ? <div className="mono uw-dev" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 2 }}>gövde: {clip(line.body.replace(/\s+/g, " "), 110)}</div> : null}
                          <div className="uw-story-actions" style={{ display: "flex", gap: 3, marginTop: 4, flexWrap: "wrap" }}>
                            <button type="button" className="uw-btn" style={tinyBtn} onClick={(e) => { e.stopPropagation(); setSelectedLineKey(key); setAddLine(null); }}>Düzenle</button>
                            <button type="button" className="uw-btn" style={tinyBtn} onClick={(e) => { e.stopPropagation(); void deleteLine(line); }}>Sil</button>
                            <button type="button" className="uw-btn" style={tinyBtn} onClick={(e) => { e.stopPropagation(); duplicateLine(line); }}>Kopyala</button>
                            <button type="button" className="uw-btn" style={tinyBtn} title="Yukarı taşı (Alt+↑)" onClick={(e) => { e.stopPropagation(); void moveLine(line, "up"); }}>↑</button>
                            <button type="button" className="uw-btn" style={tinyBtn} title="Aşağı taşı (Alt+↓)" onClick={(e) => { e.stopPropagation(); void moveLine(line, "down"); }}>↓</button>
                          </div>
                        </div>
                      );
                    })}

                    {/* Native lines section */}
                    <div style={{ marginTop: 4, borderTop: "1px solid var(--border)", paddingTop: 5 }}>
                      <button type="button" className="uw-btn" style={{ height: 23, fontSize: "var(--fs-sm)" }} aria-pressed={showNativeLines} onClick={() => setShowNativeLines((v) => !v)}>
                        {showNativeLines ? <ChevronDown size={12} /> : <ChevronRight size={12} />} Native satırları ({selectedStateMeta?.nativeCount ?? cachedNative.length})
                      </button>
                      {showNativeLines ? (
                        !(selectedState in nativeLines) ? (
                          <div style={{ padding: "8px 4px", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                            {selectedStateMeta?.hasNative
                              ? "Native satırları yükleniyor…"
                              : "Bu durum kitte (Native) yok; yalnız proje UW satırları var."}
                            {selectedStateMeta?.hasNative ? (
                              <button type="button" className="uw-btn" style={{ marginLeft: 8, height: 21, fontSize: "var(--fs-xs)" }} onClick={() => void ensureNativeLines(selectedState)}>Yükle</button>
                            ) : null}
                          </div>
                        ) : cachedNative.length === 0 ? (
                          <div style={{ padding: "8px 4px", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Bu durumda Native satırı yok.</div>
                        ) : (
                          cachedNative.map((line) => {
                            const key = `native:${selectedState}:${line.native_index}`;
                            const ov = index?.overrideDialogs.find((o) => o.state === selectedState && o.index === line.native_index);
                            const active = selectedLineKey === key;
                            const hidden = !!ov?.disable;
                            return (
                              <div
                                key={key}
                                onClick={() => { setSelectedLineKey(key); setSelectedNewDialog(null); setAddLine(null); setDraft(null); }}
                                style={{ ...lineCardStyle(active, "var(--border-strong)"), marginTop: 4, opacity: hidden ? 0.65 : 1 }}
                              >
                                <div style={{ display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
                                  <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", width: 22 }}>#{line.native_index}</span>
                                  <span style={miniBadge("var(--muted)")}>NATIVE</span>
                                  {ov ? <span style={miniBadge(hidden ? "var(--error)" : "var(--warning)")}>{hidden ? "GİZLİ" : "EZİLDİ"}</span> : null}
                                  <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>{nativeSpeakerLabel(line.speaker)}</span>
                                  <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)" }}>{selectedState} → {line.to}</span>
                                  {ov?.when ? <span style={miniBadge("var(--warning)")}>koşullu</span> : null}
                                  <span style={{ marginLeft: "auto", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>{line.source}</span>
                                </div>
                                {ov?.text && ov.text !== line.text ? (
                                  <div style={{ marginTop: 3 }}>
                                    <div style={{ fontSize: "var(--fs-md)", color: "var(--text)", textDecoration: hidden ? "line-through" : undefined }}>{ov.text}</div>
                                    <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", marginTop: 1 }}>özgün: {clip(line.text, 110)}</div>
                                  </div>
                                ) : (
                                  <div style={{ fontSize: "var(--fs-md)", color: "var(--text)", marginTop: 3, textDecoration: hidden ? "line-through" : undefined, lineHeight: 1.45 }}>{line.text}</div>
                                )}
                                {line.condition.length > 0 || ov?.when ? (
                                  <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 2 }}>when: {ov?.when ?? opsSummary(line.condition)}</div>
                                ) : null}
                                {ov?.body ? <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 1 }}>gövde: {clip(ov.body.replace(/\s+/g, " "), 100)}</div> : null}
                                <div style={{ display: "flex", gap: 3, marginTop: 4, flexWrap: "wrap" }}>
                                  <button type="button" className="uw-btn" style={tinyBtn} onClick={(e) => { e.stopPropagation(); setSelectedLineKey(key); setAddLine(null); }}>{hidden ? "İncele / geri aç" : ov ? "Düzenle" : "Ez / düzenle"}</button>
                                  {!hidden ? (
                                    <button
                                      type="button"
                                      className="uw-btn"
                                      style={tinyBtn}
                                      onClick={async (e) => {
                                        e.stopPropagation();
                                        await saveEdit(
                                          { kind: "dialog.override_native", file: ov?.file ?? writeFile, state: selectedState, index: line.native_index, mode: "disable" },
                                          { successMsg: `Native satır gizlendi: dialog.${selectedState}[${line.native_index}]` },
                                        );
                                      }}
                                    >
                                      Gizle
                                    </button>
                                  ) : null}
                                  <button type="button" className="uw-btn" style={tinyBtn} onClick={(e) => { e.stopPropagation(); void viewNative(selectedState, line); }}>Kaynağı aç</button>
                                </div>
                              </div>
                            );
                          })
                        )
                      ) : null}
                    </div>
                  </div>
                </>
              )
            ) : (
              /* Menu tab center */
              inspectorSection === "newmenu" && !selectedMenu ? null : !selectedMenu ? (
                <div style={{ flex: 1, display: "flex", alignItems: "center", justifyContent: "center", color: "var(--muted)", fontSize: "var(--fs-md)" }}>Soldan bir menü seçin ya da “Yeni menü” oluşturun.</div>
              ) : (
                <>
                  <div style={{ padding: "6px 10px", borderBottom: "1px solid var(--border)", background: "var(--surface)", display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                    <span className="mono" style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>menu.{selectedMenu.name}</span>
                    <span style={miniBadge(selectedMenu.native ? "var(--muted)" : "var(--link)")}>{selectedMenu.native ? "Native" : "UW"}</span>
                    {selectedMenu.overrideMenu ? <span style={miniBadge("var(--warning)")}>başlık ezik</span> : null}
                    {selectedMenu.reachable === false ? <span style={miniBadge("var(--error)")}>ulaşılamaz</span> : null}
                    <span style={{ marginLeft: "auto", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>{selectedMenu.source ?? ""}</span>
                  </div>
                  <div className="uw-scroll" style={{ flex: 1, padding: 8, display: "flex", flexDirection: "column", gap: 8 }}>
                    {/* Background / flags strip */}
                    <div style={{ background: "var(--surface)", border: "1px solid var(--border)", borderRadius: 2, padding: "7px 9px" }}>
                      <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                        <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>Arka Plan</span>
                        {selectedMenu.backgroundMesh ? (
                          <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text)" }}>mesh.{meshDisplayName(selectedMenu.backgroundMesh)}</span>
                        ) : (
                          <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>{selectedMenu.native ? "Native / tanımsız" : "yok"}</span>
                        )}
                        {selectedMenu.backgroundConditional ? (
                          <span title="Native menüde koşullu/birden çok arka plan olabilir; tek mesh yazmak hepsini ezebilir." style={{ color: "var(--warning)", fontSize: "var(--fs-xs)" }}>
                            ⚠ koşullu/çoklu arka plan olabilir
                          </span>
                        ) : null}
                        <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>· set_background_mesh (mesh_name kullanılmaz: {selectedMenu.meshName ?? "none"})</span>
                      </div>
                      <div style={{ display: "flex", alignItems: "center", gap: 4, marginTop: 6, flexWrap: "wrap" }}>
                        {selectedMenu.flags.length === 0 ? <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>bayrak yok</span> : null}
                        {selectedMenu.flags.map((f) => <span key={f} className="uw-pill" title={f}>{f}</span>)}
                        {selectedMenu.textColor ? (
                          <span style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                            <span style={{ width: 11, height: 11, background: selectedMenu.textColor, border: "1px solid var(--border-strong)" }} />
                            <span className="mono">{selectedMenu.textColor}</span>
                          </span>
                        ) : null}
                      </div>
                      <div style={{ fontSize: "var(--fs-md)", color: "var(--text)", marginTop: 6, whiteSpace: "pre-wrap" }}>
                        {selectedMenu.text ? selectedMenu.text.replace(/\^/g, "\n") : <span style={{ color: "var(--muted)" }}>(menü metni yok)</span>}
                      </div>
                    </div>

                    {/* Options table */}
                    <div>
                      <div style={{ display: "flex", alignItems: "center", gap: 6, marginBottom: 4 }}>
                        <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>Seçenekler ({selectedMenu.options.length})</span>
                        <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>sıra · tür · id · metin · koşul özeti · sonuç atlaması</span>
                        <button type="button" className="uw-btn" style={{ marginLeft: "auto", height: 22, fontSize: "var(--fs-xs)" }} onClick={() => { setAddOptionInit(null); setSelectedOptionKey(null); setInspectorSection("addoption"); }}>
                          <Plus size={11} /> Seçenek ekle
                        </button>
                      </div>
                      {selectedMenu.options.length === 0 ? (
                        <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", padding: "6px 2px" }}>Bu menüde seçenek yok.</div>
                      ) : (
                        <div style={{ border: "1px solid var(--border)", borderRadius: 2 }}>
                          {selectedMenu.options.map((opt, idx) => {
                            const active = selectedOptionKey === opt.key;
                            const kindLabel = opt.kind === "native" ? "Native" : opt.kind === "override" ? "Ezildi" : opt.extend ? (opt.extend.syntax === "new" ? "Yeni" : "Extend") : "UW";
                            const kindColor = opt.hidden ? "var(--error)" : opt.kind === "native" ? "var(--muted)" : opt.kind === "override" ? "var(--warning)" : opt.kind === "new" ? "var(--link)" : "var(--link)";
                            return (
                              <div
                                key={opt.key}
                                onClick={() => { setSelectedOptionKey(opt.key); setInspectorSection("option"); setAddOptionInit(null); setDraft(null); setPreviewMode("menu"); setPreviewTargetMenuKey(selectedMenu.key); }}
                                className="uw-story-card"
                                style={{
                                  display: "grid",
                                  gridTemplateColumns: "26px 62px 1fr 1.3fr",
                                  gap: 6,
                                  alignItems: "start",
                                  padding: "5px 6px",
                                  borderBottom: "1px solid var(--border)",
                                  background: active ? "var(--accent-soft)" : idx % 2 ? "var(--surface)" : "transparent",
                                  cursor: "pointer",
                                  opacity: opt.hidden ? 0.65 : 1,
                                  borderLeft: active ? "2px solid var(--accent)" : "2px solid transparent",
                                }}
                              >
                                <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>{idx + 1}</span>
                                <span style={miniBadge(kindColor)}>{kindLabel}{opt.hidden ? " · gizli" : ""}</span>
                                <div style={{ minWidth: 0 }}>
                                  <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={opt.id}>{opt.id}</div>
                                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--text)", textDecoration: opt.hidden ? "line-through" : undefined, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={opt.text}>{opt.text || "(boş)"}</div>
                                  {opt.when || opt.conditional ? (
                                    <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={opt.when ?? opt.conditionSummary}>
                                      when: {clip(opt.when ?? opt.conditionSummary, 70)}
                                    </div>
                                  ) : null}
                                  {opt.body.trim() ? <div className="mono uw-dev" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>gövde: {clip(opt.body.replace(/\s+/g, " "), 70)}</div> : null}
                                </div>
                                <div style={{ minWidth: 0 }}>
                                  {opt.goesTo.length ? (
                                    <div style={{ display: "flex", flexWrap: "wrap", gap: 3 }}>
                                      {opt.goesTo.slice(0, 4).map((g, gi) => (
                                        <span key={`${g.to}-${gi}`} className="mono" title={`${g.op} → ${g.to}`} style={{ fontSize: "var(--fs-xs)", color: "var(--link)", border: "1px solid var(--border)", borderRadius: 2, padding: "0 4px", maxWidth: "100%", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                                          {g.op === "jump_to_menu" ? "→ " : ""}{g.to}
                                        </span>
                                      ))}
                                    </div>
                                  ) : (
                                    <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>—</span>
                                  )}
                                  <div className="uw-story-actions" style={{ display: "flex", gap: 3, marginTop: 3, flexWrap: "wrap" }}>
                                    <button type="button" className="uw-btn" style={tinyBtn} onClick={(e) => { e.stopPropagation(); setSelectedOptionKey(opt.key); setInspectorSection("option"); setAddOptionInit(null); }}>Düzenle</button>
                                    {opt.kind === "native" ? (
                                      <button
                                        type="button"
                                        className="uw-btn"
                                        style={tinyBtn}
                                        onClick={async (e) => {
                                          e.stopPropagation();
                                          await saveEdit(
                                            { kind: "menu.override_native_option", file: writeFile, menu: selectedMenu.name, optionId: opt.id, mode: "disable" },
                                            { successMsg: `Native seçenek gizlendi: ${selectedMenu.name}.${opt.id}` },
                                          );
                                        }}
                                      >
                                        Gizle
                                      </button>
                                    ) : (
                                      <button type="button" className="uw-btn" style={tinyBtn} onClick={(e) => { e.stopPropagation(); void deleteOption(selectedMenu, opt); }}>Sil</button>
                                    )}
                                  </div>
                                </div>
                              </div>
                            );
                          })}
                        </div>
                      )}
                    </div>
                  </div>
                </>
              )
            )}
          </div>

          {/* Right inspector / pinned preview */}
          <div style={{ width: inspectorWidth, flexShrink: 0, borderLeft: "1px solid var(--border)", background: "var(--surface)", display: "flex", flexDirection: "column", minHeight: 0 }}>
            {previewPinned ? (
              <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
                <PreviewTab
                  compact
                  index={index}
                  doc={doc}
                  states={states}
                  menus={menus}
                  nativeLines={nativeLines}
                  ensureNativeLines={ensureNativeLines}
                  previewMode={previewMode}
                  setPreviewMode={setPreviewMode}
                  targetState={previewTargetState ?? selectedState}
                  setTargetState={(s) => {
                    setPreviewTargetState(s);
                    if (s) setSelectedState(s);
                  }}
                  targetMenuKey={previewTargetMenuKey ?? selectedMenuKey}
                  setTargetMenuKey={(k) => {
                    setPreviewTargetMenuKey(k);
                    if (k) setSelectedMenuKey(k);
                  }}
                  assumptions={assumptions}
                  setAssumption={(key, value) =>
                    setAssumptions((prev) => {
                      const next = { ...prev };
                      if (value === undefined) delete next[key];
                      else next[key] = value;
                      return next;
                    })
                  }
                  draft={draft}
                  onRefresh={refreshAll}
                />
              </div>
            ) : (
              <div className="uw-scroll" style={{ flex: 1, padding: 9, minHeight: 0 }}>
                {tab === "dialog" ? (
                  addLine && selectedState ? (
                    <AddLineForm
                      key={`add:${selectedState}:${addLine.player}:${addLine.file ?? ""}`}
                      state={selectedState}
                      initial={addLine}
                      nativeLoaded={selectedState in nativeLines}
                      nativeNpcCount={nativeNpcCount}
                      ensureNativeLines={ensureNativeLines}
                      files={files}
                      writeFile={writeFile}
                      setWriteFile={setWriteFile}
                      onSave={saveEdit}
                      onDraft={setDraft}
                      onDone={() => setAddLine(null)}
                      onCancel={() => { setAddLine(null); setDraft(null); }}
                    />
                  ) : selectedUwLine ? (
                    <LineInspector
                      key={`uw:${selectedUwLine.file}:${selectedUwLine.line}`}
                      line={selectedUwLine}
                      onSave={saveEdit}
                      onDelete={() => { void deleteLine(selectedUwLine); }}
                      onMove={(dir) => { void moveLine(selectedUwLine, dir); }}
                      onDuplicate={() => duplicateLine(selectedUwLine)}
                      onDraft={setDraft}
                      onOpenSource={openSource}
                    />
                  ) : selectedNative && selectedState ? (
                    <NativeLineInspector
                      key={`native:${selectedState}:${selectedNative.line.native_index}:${selectedNative.override?.line ?? "none"}`}
                      state={selectedState}
                      line={selectedNative.line}
                      override={selectedNative.override}
                      files={files}
                      writeFile={writeFile}
                      setWriteFile={setWriteFile}
                      onSave={saveEdit}
                      onViewNative={() => { void viewNative(selectedState, selectedNative.line); }}
                    />
                  ) : selectedNewDialog ? (
                    <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                      Ham <span className="mono">new dialog.{selectedNewDialog.id}</span> kaydı salt okur karttır. Kaynak: <span className="mono">{selectedNewDialog.file}:{selectedNewDialog.line}</span>.
                      <div style={{ marginTop: 6 }}>
                        <button type="button" className="uw-btn" onClick={() => openPanel("tables")}>Tablo Editörü'nde aç</button>
                      </div>
                    </div>
                  ) : selectedState ? (
                    <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.55 }}>
                      Bir satıra tıklayınca düzenleme formu burada açılır. Yeni satır için soldaki <strong>Yeni satır</strong> / <strong>Yeni seçenek</strong> düğmelerini kullanın.
                      <div className="uw-dev" style={{ marginTop: 8, fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
                        Kısayollar: Ctrl+F ara · Ctrl+Enter kaydet · Alt+↑/↓ taşı · Delete sil · Ctrl+D çoğalt · Ctrl+Shift+V önizleme paneli · F5 yenile
                      </div>
                      {selectedState ? (
                        <div style={{ marginTop: 8 }}>
                          <FileSelect value={writeFile} onChange={setWriteFile} files={files} label="Yeni kayıtların yazılacağı varsayılan dosya (.uw)" />
                        </div>
                      ) : null}
                    </div>
                  ) : null
                ) : inspectorSection === "newmenu" ? (
                  <NewMenuForm
                    files={files}
                    writeFile={writeFile}
                    setWriteFile={setWriteFile}
                    onSave={saveEdit}
                    meshes={meshes}
                    onDone={(name) => { setInspectorSection("menu"); setTab("menu"); selectMenu(`project:${name}`); }}
                    onCancel={() => setInspectorSection("menu")}
                  />
                ) : !selectedMenu ? (
                  <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Bir menü seçin ya da yeni menü oluşturun.</div>
                ) : inspectorSection === "addoption" ? (
                  <AddOptionForm
                    key={`addopt:${selectedMenu.key}:${addOptionInit?.optionId ?? "new"}`}
                    entry={selectedMenu}
                    initial={addOptionInit ?? undefined}
                    files={files}
                    writeFile={writeFile}
                    setWriteFile={setWriteFile}
                    onSave={saveEdit}
                    onDone={() => { setAddOptionInit(null); setInspectorSection("menu"); }}
                    onCancel={() => { setAddOptionInit(null); setInspectorSection("menu"); }}
                  />
                ) : selectedOption && inspectorSection === "option" ? (
                  <MenuOptionForm
                    key={`opt:${selectedOption.key}:${selectedOption.override?.line ?? selectedOption.extend?.line ?? selectedOption.projectOption?.line ?? "x"}`}
                    entry={selectedMenu}
                    option={selectedOption}
                    originalText={selectedOption.flowId ? selectedMenu.flowNode?.options?.find((f) => f.id === selectedOption.flowId)?.text : undefined}
                    siblingIds={selectedMenu.options.map((o) => o.id)}
                    files={files}
                    writeFile={writeFile}
                    setWriteFile={setWriteFile}
                    onSave={saveEdit}
                    onDelete={() => { void deleteOption(selectedMenu, selectedOption); }}
                    onDuplicate={() => duplicateOption(selectedMenu, selectedOption)}
                    onMove={(dir) => { void moveOption(selectedMenu, selectedOption, dir); }}
                    canMoveUp={
                      selectedOption.kind !== "native" &&
                      selectedOption.kind !== "override" &&
                      !(selectedOption.extend && selectedOption.extend.syntax === "extend") &&
                      selectedMenu.options.findIndex((o) => o.key === selectedOption.key) > 0
                    }
                    canMoveDown={
                      selectedOption.kind !== "native" &&
                      selectedOption.kind !== "override" &&
                      !(selectedOption.extend && selectedOption.extend.syntax === "extend") &&
                      selectedMenu.options.findIndex((o) => o.key === selectedOption.key) < selectedMenu.options.length - 1
                    }
                    onOpenSource={openSource}
                  />
                ) : (
                  <>
                    {selectedOption ? (
                      <button type="button" className="uw-btn" style={{ width: "100%", marginBottom: 6, height: 23, fontSize: "var(--fs-sm)" }} onClick={() => setInspectorSection("option")}>
                        Seçili seçeneğe dön: <span className="mono">{selectedOption.id}</span>
                      </button>
                    ) : null}
                    <MenuHeaderForm
                      key={`menu:${selectedMenu.key}:${selectedMenu.decl?.line ?? selectedMenu.overrideMenu?.line ?? "n"}`}
                      entry={selectedMenu}
                      files={files}
                      writeFile={writeFile}
                      setWriteFile={setWriteFile}
                      onSave={saveEdit}
                      meshes={meshes}
                      onOpenSource={openSource}
                    />
                    <div style={{ marginTop: 8 }}>
                      <FileSelect value={writeFile} onChange={setWriteFile} files={files} label="Native override/kanca için varsayılan yazım dosyası" />
                    </div>
                  </>
                )}
                <BackupSection
                  workspace={workspace}
                  file={tab === "dialog" && selectedUwLine ? selectedUwLine.file : tab === "menu" && selectedMenu?.decl ? selectedMenu.decl.file : writeFile}
                  refreshToken={backupToken}
                  onRestored={() => void reload()}
                  pushConsole={pushConsole}
                />
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

function wakeKind(player: boolean): string {
  return player ? "var(--accent)" : "var(--warning)";
}

function listRowStyle(active: boolean): CSSProperties {
  return {
    display: "block",
    width: "100%",
    textAlign: "left",
    padding: "5px 8px",
    border: "none",
    borderLeft: active ? "2px solid var(--accent)" : "2px solid transparent",
    borderBottom: "1px solid var(--border)",
    background: active ? "var(--accent-soft)" : "transparent",
    color: "var(--text)",
    cursor: "pointer",
  };
}

function lineCardStyle(active: boolean, accent: string): CSSProperties {
  return {
    border: `1px solid ${active ? "var(--accent)" : "var(--border)"}`,
    borderLeft: `3px solid ${accent}`,
    borderRadius: 2,
    padding: "6px 8px",
    background: active ? "var(--accent-soft)" : "var(--surface)",
    cursor: "pointer",
  };
}

function pillBtn(active: boolean): CSSProperties {
  return {
    cursor: "pointer",
    borderColor: active ? "var(--accent)" : undefined,
    background: active ? "var(--accent-soft)" : undefined,
    color: active ? "var(--text-strong)" : "var(--muted)",
    fontSize: "var(--fs-xs)",
    height: 21,
    padding: "0 6px",
  };
}

function miniBadge(color: string): CSSProperties {
  return {
    fontSize: "var(--fs-xs)",
    color,
    border: `1px solid ${color}`,
    borderRadius: 2,
    padding: "0 4px",
    lineHeight: "14px",
    whiteSpace: "nowrap",
    flexShrink: 0,
  };
}

const tinyBtn: CSSProperties = {
  height: 20,
  fontSize: "var(--fs-xs)",
  padding: "0 5px",
  gap: 3,
};

const linkInline: CSSProperties = {
  border: "none",
  background: "transparent",
  color: "var(--link)",
  fontSize: "var(--fs-xs)",
  cursor: "pointer",
  textDecoration: "underline",
  padding: 0,
};

export default function StoryAtelierPanel(props: IDockviewPanelProps) {
  return <StoryAtelierInner {...props} />;
}
