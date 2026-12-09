// Central app state (React context). Panels talk to the shell only through
// this store and the dockview handle — never panel-to-panel directly.

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { DockviewApi } from "dockview-react";
import { api, dialogs, inTauri, type Diagnostic, type ModSummary } from "./api";

export type PanelKind =
  | "welcome"
  | "editor"
  | "flow"
  | "decompile"
  | "console"
  | "problems"
  | "forge"
  | "photo"
  | "model3d"
  | "play"
  | "translate"
  | "atlas"
  | "team"
  | "assets";

export interface OpenPanelOpts {
  id?: string;
  title?: string;
  params?: Record<string, unknown>;
}

export type WorkMode = "code" | "photo";

export interface StudioStore {
  /** Top-level mode: code workspace (dockview) vs photo bench (fullscreen-ish). */
  workMode: WorkMode;
  setWorkMode(m: WorkMode): void;
  /** Last photo opened in the bench (kept across mode switches). */
  photoPath: string | null;
  /** Enter the photo bench (optionally on a file). Code layout stays untouched. */
  openPhoto(path?: string): void;
  workspace: string | null;
  mod: ModSummary | null;
  diagnostics: Diagnostic[];
  consoleLines: string[];
  jobLabel: string | null;
  theme: "dark" | "light";
  selectedBlock: string | null;
  dock: DockviewApi | null;
  setDock(api: DockviewApi | null): void;
  setWorkspace(path: string | null): void;
  setMod(mod: ModSummary | null): void;
  setDiagnostics(d: Diagnostic[]): void;
  pushConsole(line: string): void;
  clearConsole(): void;
  setJobLabel(label: string | null): void;
  setTheme(t: "dark" | "light"): void;
  setSelectedBlock(label: string | null): void;
  openPanel(kind: PanelKind, opts?: OpenPanelOpts): void;
  openEditor(path: string, line?: number): void;
  openDecompileBlock(label: string): void;
  /** Pick a folder, set it as workspace, and (when it is a compiled mod)
   *  load its decompile output into the Decompile + Flow panels. */
  openFolderDialog(): Promise<void>;
  openFolder(path: string): Promise<void>;
  runCheck(): Promise<void>;
  runBuild(): Promise<void>;
  runDecompile(): Promise<void>;
}

const Ctx = createContext<StudioStore | null>(null);

/** Bottom-dock panels (Konsol/Sorunlar). Every other kind is a center panel:
 *  dockview's plain addPanel lands in the *active* group, so when the bottom
 *  group has focus a new editor used to open inside the slim bottom strip
 *  instead of the center. openPanel therefore always names a reference
 *  panel in the target area ("within" = a tab in that panel's group). */
const BOTTOM_KINDS = new Set<string>(["console", "problems"]);

/** Center reference preference, most stable anchor first. */
const CENTER_PREFERENCE = [
  "welcome",
  "editor",
  "decompile",
  "flow",
  "forge",
  "play",
  "translate",
  "atlas",
  "team",
  "assets",
  "model3d",
];

function basePanelId(id: string): string {
  return id.split(":")[0] ?? id;
}

export function useStudio(): StudioStore {
  const s = useContext(Ctx);
  if (!s) throw new Error("useStudio outside StoreProvider");
  return s;
}

export function StoreProvider({ children }: { children: React.ReactNode }) {
  const [workMode, setWorkMode] = useState<WorkMode>("code");
  const [photoPath, setPhotoPath] = useState<string | null>(null);
  const [workspace, setWorkspace] = useState<string | null>(null);
  const [mod, setMod] = useState<ModSummary | null>(null);
  const [diagnostics, setDiagnostics] = useState<Diagnostic[]>([]);
  const [consoleLines, setConsoleLines] = useState<string[]>([]);
  const [jobLabel, setJobLabel] = useState<string | null>(null);
  const [theme, setTheme] = useState<"dark" | "light">("dark");
  const [selectedBlock, setSelectedBlock] = useState<string | null>(null);
  const [dock, setDock] = useState<DockviewApi | null>(null);
  const jobRef = useRef(false);
  // Sequence tokens: only the latest openFolder / runCheck may write its
  // result. Without these, a slow load for folder A (or an older check)
  // finishing after folder B was opened would overwrite B's mod/diagnostics.
  const folderSeqRef = useRef(0);
  const checkSeqRef = useRef(0);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  const pushConsole = useCallback((line: string) => {
    setConsoleLines((prev) => {
      const next = [...prev, line];
      return next.length > 4000 ? next.slice(next.length - 4000) : next;
    });
  }, []);
  const clearConsole = useCallback(() => setConsoleLines([]), []);

  useEffect(() => {
    if (!inTauri) return;
    let unlisten: (() => void) | undefined;
    // StrictMode: cleanup can run before onLog's promise resolves. Without
    // the flag the late listener would leak and double every log line.
    let cancelled = false;
    api
      .onLog(pushConsole)
      .then((u) => {
        if (cancelled) u();
        else unlisten = u;
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [pushConsole]);

  const openPhoto = useCallback((path?: string) => {
    if (path) setPhotoPath(path);
    setWorkMode("photo");
  }, []);

  const openPanel = useCallback(
    (kind: PanelKind, opts?: OpenPanelOpts) => {
      if (kind !== "photo") setWorkMode("code");
      else {
        const p = opts?.params?.path;
        if (typeof p === "string") setPhotoPath(p);
        setWorkMode("photo");
        return;
      }
      if (!dock) return;
      const id = opts?.id ?? kind;
      const applyParams = (panel: NonNullable<ReturnType<DockviewApi["getPanel"]>>) => {
        if (!opts?.params) return;
        try {
          panel.api.updateParameters(opts.params);
        } catch {
          /* dockview <4 setParameters best-effort */
        }
      };
      let existing: ReturnType<DockviewApi["getPanel"]>;
      try {
        existing = dock.getPanel(id);
      } catch {
        existing = undefined; // stale dock handle (unmounted DockviewReact)
        return;
      }
      if (existing) {
        existing.focus();
        applyParams(existing);
        return;
      }

      // Target the right dock area explicitly — a plain addPanel would open
      // a tab in whichever group is active (the bottom strip when Konsol /
      // Sorunlar has focus). "within" a center reference panel puts the new
      // tab in the center group; "right" would instead split off a new
      // column on every open, so it is deliberately not used here.
      const isBottom = BOTTOM_KINDS.has(kind);
      let panels: NonNullable<ReturnType<DockviewApi["getPanel"]>>[] = [];
      try {
        panels = (dock.panels ?? []).filter(Boolean);
      } catch {
        panels = [];
      }
      const bottomGroupIds = new Set<string>();
      for (const p of panels) {
        if (BOTTOM_KINDS.has(basePanelId(p.id))) {
          const gid = p.api?.group?.id;
          if (gid) bottomGroupIds.add(gid);
        }
      }
      const inBottomGroup = (p: (typeof panels)[number]) => {
        if (BOTTOM_KINDS.has(basePanelId(p.id))) return true;
        const gid = p.api?.group?.id;
        return gid != null && bottomGroupIds.has(gid);
      };
      const centerRef =
        CENTER_PREFERENCE.map((pref) => panels.find((p) => basePanelId(p.id) === pref && !inBottomGroup(p))).find(Boolean) ??
        panels.find((p) => !inBottomGroup(p));
      const bottomRef = panels.find((p) => BOTTOM_KINDS.has(basePanelId(p.id)));

      const position = isBottom
        ? bottomRef
          ? { direction: "within" as const, referencePanel: bottomRef }
          : centerRef
            ? { direction: "below" as const, referencePanel: centerRef }
            : undefined
        : centerRef
          ? { direction: "within" as const, referencePanel: centerRef }
          : undefined;

      try {
        dock.addPanel({
          id,
          component: kind,
          title: opts?.title ?? kind,
          params: opts?.params ?? {},
          ...(position ? { position } : {}),
        });
      } catch {
        // Reference went stale between lookup and add (double-mount / rapid
        // open+close): focus the panel if it now exists, else plain add.
        const raced = (() => {
          try {
            return dock.getPanel(id);
          } catch {
            return undefined;
          }
        })();
        if (raced) {
          raced.focus();
          applyParams(raced);
          return;
        }
        try {
          dock.addPanel({
            id,
            component: kind,
            title: opts?.title ?? kind,
            params: opts?.params ?? {},
          });
        } catch {
          /* dock gone — a later openPanel call can retry */
        }
      }
    },
    [dock],
  );

  const openEditor = useCallback(
    (path: string, line?: number) => {
      openPanel("editor", {
        id: `editor:${path}`,
        title: path.split(/[\\/]/).pop() ?? path,
        params: { path, line },
      });
    },
    [openPanel],
  );

  const openDecompileBlock = useCallback(
    (label: string) => {
      // Store first so the panel (already open or just opened) picks it up.
      setSelectedBlock(label);
      openPanel("decompile", { params: { select: label } });
    },
    [openPanel],
  );

  const runJobWrapped = useCallback(
    async (label: string, args: string[], cwd?: string): Promise<boolean> => {
      if (!inTauri) {
        pushConsole(`(${label}) Tarayıcı modunda komutlar çalışmaz — masaüstü uygulamasında açın.`);
        return false;
      }
      if (jobRef.current) {
        pushConsole("Zaten bir iş çalışıyor; bitmesini bekleyin.");
        return false;
      }
      jobRef.current = true;
      setJobLabel(label);
      pushConsole(`▶ ${label}: uw ${args.join(" ")}`);
      try {
        const code = await api.runJob(args, cwd);
        pushConsole(code === 0 ? `✔ ${label} bitti` : `✖ ${label} bitti (çıkış ${code})`);
        return code === 0;
      } catch (e) {
        pushConsole(`✖ ${label} başlatılamadı: ${String(e)}`);
        return false;
      } finally {
        jobRef.current = false;
        setJobLabel(null);
      }
    },
    [pushConsole],
  );

  const openFolder = useCallback(
    async (path: string) => {
      const seq = ++folderSeqRef.current;
      setWorkspace(path);
      setMod(null);
      // Diagnostics/selection belong to the previous folder; showing them
      // under the new one (status bar counts, Decompile selection) is stale.
      setDiagnostics([]);
      setSelectedBlock(null);
      if (!inTauri) return;
      // A compiled mod has <folder>/uw/rawops.json next to its .txt files.
      // load_mod fails cleanly for plain UW projects; then just show files.
      try {
        const summary = await api.loadMod(path);
        if (folderSeqRef.current !== seq) return; // a newer folder won
        // An empty shell (uw/rawops.json exists but holds no blocks or
        // records — e.g. a UW project that once hosted a decompile) must
        // not be treated as the record source: Forge/Translate would
        // dead-end on zero tables instead of reading the .uw sources.
        if (summary.blockCount === 0 && summary.recordCount === 0) {
          pushConsole(`Klasör açıldı (decompile çıktısı boş): ${path}`);
          return;
        }
        setMod(summary);
        pushConsole(
          `Decompile çıktısı yüklendi: ${summary.blockCount} blok, ${summary.recordCount} kayıt`,
        );
        openPanel("decompile", { params: {} });
        openPanel("flow", { params: {} });
      } catch {
        if (folderSeqRef.current !== seq) return;
        pushConsole(`Klasör açıldı (decompile çıktısı yok): ${path}`);
      }
    },
    [openPanel, pushConsole],
  );

  const openFolderDialog = useCallback(async () => {
    if (!inTauri) return;
    const picked = await dialogs.pickFolder();
    if (picked) await openFolder(picked);
  }, [openFolder]);

  const runCheck = useCallback(async () => {
    if (!workspace) {
      pushConsole("Önce bir klasör açın (kontrol için proje kökü gerekir).");
      return;
    }
    openPanel("problems");
    if (!inTauri) return;
    const seq = ++checkSeqRef.current;
    const folderSeq = folderSeqRef.current;
    const root = workspace;
    setDiagnostics([]);
    try {
      const diags = await api.runCheck(root);
      // Discard if a newer check started, or the user switched folder while
      // this check was running — its diagnostics belong to the old root.
      if (checkSeqRef.current !== seq || folderSeqRef.current !== folderSeq) return;
      setDiagnostics(diags);
      pushConsole(`Kontrol bitti: ${diags.length} sorun`);
    } catch (e) {
      if (checkSeqRef.current !== seq || folderSeqRef.current !== folderSeq) return;
      pushConsole(`Kontrol başlatılamadı: ${String(e)}`);
    }
  }, [workspace, openPanel, pushConsole]);

  const runBuild = useCallback(async () => {
    if (!workspace) {
      pushConsole("Önce bir klasör açın.");
      return;
    }
    openPanel("console");
    await runJobWrapped("Derle", ["build", workspace], workspace);
  }, [workspace, openPanel, runJobWrapped, pushConsole]);

  const runDecompile = useCallback(async () => {
    if (!workspace) {
      pushConsole("Önce bir klasör açın.");
      return;
    }
    openPanel("console");
    const root = workspace;
    const folderSeq = folderSeqRef.current;
    const ok = await runJobWrapped("Decompile", ["decompile", root], root);
    // Only reload on a successful run, and only if the user has not opened
    // another folder meanwhile — otherwise (earlier behaviour) a rejected /
    // failed job still "reloaded" stale output, and a mid-job folder
    // switch got reverted to the folder the job started on.
    if (ok && inTauri && folderSeqRef.current === folderSeq) await openFolder(root);
  }, [workspace, openPanel, runJobWrapped, pushConsole, openFolder]);

  const value = useMemo<StudioStore>(
    () => ({
      workMode,
      setWorkMode,
      photoPath,
      openPhoto,
      workspace,
      mod,
      diagnostics,
      consoleLines,
      jobLabel,
      theme,
      selectedBlock,
      dock,
      setDock,
      setWorkspace,
      setMod,
      setDiagnostics,
      pushConsole,
      clearConsole,
      setJobLabel,
      setTheme,
      setSelectedBlock,
      openPanel,
      openEditor,
      openDecompileBlock,
      openFolderDialog,
      openFolder,
      runCheck,
      runBuild,
      runDecompile,
    }),
    [
      workMode,
      photoPath,
      openPhoto,
      workspace,
      mod,
      diagnostics,
      consoleLines,
      jobLabel,
      theme,
      selectedBlock,
      dock,
      pushConsole,
      clearConsole,
      openPanel,
      openEditor,
      openDecompileBlock,
      openFolderDialog,
      openFolder,
      runCheck,
      runBuild,
      runDecompile,
    ],
  );

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}
