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
    api
      .onLog(pushConsole)
      .then((u) => (unlisten = u))
      .catch(() => undefined);
    return () => unlisten?.();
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
      const existing = dock.getPanel(id);
      if (existing) {
        existing.focus();
        if (opts?.params) {
          try {
            existing.api.updateParameters(opts.params);
          } catch {
            /* dockview <4 setParameters best-effort */
          }
        }
        return;
      }
      dock.addPanel({
        id,
        component: kind,
        title: opts?.title ?? kind,
        params: opts?.params ?? {},
      });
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
    async (label: string, args: string[], cwd?: string) => {
      if (!inTauri) {
        pushConsole(`(${label}) Tarayıcı modunda komutlar çalışmaz — masaüstü uygulamasında açın.`);
        return;
      }
      if (jobRef.current) {
        pushConsole("Zaten bir iş çalışıyor; bitmesini bekleyin.");
        return;
      }
      jobRef.current = true;
      setJobLabel(label);
      pushConsole(`▶ ${label}: uw ${args.join(" ")}`);
      try {
        const code = await api.runJob(args, cwd);
        pushConsole(code === 0 ? `✔ ${label} bitti` : `✖ ${label} bitti (çıkış ${code})`);
      } catch (e) {
        pushConsole(`✖ ${label} başlatılamadı: ${String(e)}`);
      } finally {
        jobRef.current = false;
        setJobLabel(null);
      }
    },
    [pushConsole],
  );

  const openFolder = useCallback(
    async (path: string) => {
      setWorkspace(path);
      setMod(null);
      if (!inTauri) return;
      // A compiled mod has <folder>/uw/rawops.json next to its .txt files.
      // load_mod fails cleanly for plain UW projects; then just show files.
      try {
        const summary = await api.loadMod(path);
        setMod(summary);
        pushConsole(
          `Decompile çıktısı yüklendi: ${summary.blockCount} blok, ${summary.recordCount} kayıt`,
        );
        openPanel("decompile", { params: {} });
        openPanel("flow", { params: {} });
      } catch {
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
    setDiagnostics([]);
    try {
      const diags = await api.runCheck(workspace);
      setDiagnostics(diags);
      pushConsole(`Kontrol bitti: ${diags.length} sorun`);
    } catch (e) {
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
    await runJobWrapped("Decompile", ["decompile", workspace], workspace);
    if (inTauri) await openFolder(workspace);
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
