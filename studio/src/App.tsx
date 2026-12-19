// UW Studio Shell — Single Clean 34px Menu Bar + Smart Explorer + Edge-to-Edge Dockview + StatusBar.

import { Suspense, useCallback, useEffect, useMemo, useRef, useState, type ComponentType } from "react";
import {
  DockviewDefaultTab,
  DockviewReact,
  type DockviewApi,
  type IDockviewPanelHeaderProps,
} from "dockview-react";
import { getCurrentWindow, PhysicalPosition, PhysicalSize } from "@tauri-apps/api/window";
import { ask } from "@tauri-apps/plugin-dialog";
import { normalizePath, readLastWorkspace, saveBottomHeight, useStudio } from "./store";
import TitleBar from "./components/TitleBar";
import ActivityBar from "./components/ActivityBar";
import SideBar, { SIDEBAR_DEFAULT_WIDTH, SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH } from "./components/SideBar";
import StatusBar from "./components/StatusBar";
import CommandPalette, { type PaletteCommand, type PaletteMode } from "./components/CommandPalette";
import SettingsDialog from "./components/SettingsDialog";
import PanelErrorBoundary from "./components/ErrorBoundary";
import { ContextMenuProvider, copyToClipboard, useContextMenu, type ContextMenuEntry } from "./components/ContextMenu";
import { Copy, FolderOpen, X } from "lucide-react";
import { api as tauriApi, inTauri } from "./api";
import { PANEL_COMPONENTS, PANEL_REGISTRY, panelTitle, type PanelKind } from "./lib/panels";
import { loadLayoutFromStorage, writeLayoutToStorage } from "./lib/layout";
import {
  COMMANDS,
  chordFromEvent,
  chordsOf,
  findCommandByChord,
  isValidChord,
  useKeybindings,
} from "./keybindings";
import { isNativeUndoTarget } from "./history";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function wrapped(label: string, Panel: ComponentType<any>) {
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  return function WrappedPanel(props: any) {
    let resetKey: string | undefined;
    try {
      resetKey = JSON.stringify(props?.params ?? {});
    } catch {
      resetKey = undefined;
    }
    return (
      <PanelErrorBoundary panelLabel={label} resetKey={resetKey}>
        <Suspense fallback={<div style={{ padding: 16, color: "var(--muted)", fontSize: "var(--fs-md)" }}>Yükleniyor…</div>}>
          <Panel {...props} />
        </Suspense>
      </PanelErrorBoundary>
    );
  };
}

// Dockview component map is derived from the single panel registry (lib/panels.ts).
const components = Object.fromEntries(
  PANEL_REGISTRY.map((panel) => [panel.kind, wrapped(panel.title, panel.component)]),
) as Record<string, ReturnType<typeof wrapped>>;

// Photo bench is rendered standalone (workMode === "photo"), outside dockview.
const PhotoBench = wrapped("Fotoğraf tezgâhı", PANEL_COMPONENTS.photo);

// Dock panels that a saved layout may contain. Photo opens as a standalone
// bench, never as a dock tab, so legacy photo dock tabs are removed by the
// layout migration instead of resurrecting a second dock copy.
const DOCK_PANEL_KINDS: ReadonlySet<string> = new Set<string>(
  PANEL_REGISTRY.map((panel) => panel.kind as string).filter((kind) => kind !== "photo"),
);

function GuardedTab(props: IDockviewPanelHeaderProps) {
  const { dirtyPaths, consultGuards, pushConsole } = useStudio();
  const { openContextMenu } = useContextMenu();

  const resolvePath = useCallback((): string | undefined => {
    const paramsPath = (props.params as { path?: unknown } | undefined)?.path;
    const fromId = props.api.id.startsWith("editor:") ? props.api.id.slice("editor:".length) : undefined;
    return typeof paramsPath === "string" ? paramsPath : fromId;
  }, [props.api.id, props.params]);

  const closeActionOverride = useCallback(() => {
    void (async () => {
      const path = resolvePath();
      const normPath = path ? normalizePath(path) : null;
      if (normPath && dirtyPaths.some((p) => normalizePath(p) === normPath)) {
        const name = path!.split(/[\\/]/).filter(Boolean).pop() ?? path!;
        const ok = await ask(
          `“${name}” dosyasında kaydedilmemiş değişiklikler var.\nSekme kapatılırsa bu değişiklikler silinecek. Yine de kapatmak istiyor musun?`,
          { title: "UW Studio", kind: "warning" },
        );
        if (!ok) return;
      }
      if (!(await consultGuards("tab-close", props.api.id))) return;
      props.api.close();
    })().catch((e) => pushConsole(`✖ Sekme kapatılamadı: ${String(e)}`));
  }, [props.api, resolvePath, dirtyPaths, consultGuards, pushConsole]);

  const onTabContextMenu = useCallback(
    (e: React.MouseEvent) => {
      const panels = props.api.group.panels;
      const myIdx = panels.findIndex((p) => p.id === props.api.id);
      const others = panels.filter((p) => p.id !== props.api.id);
      const rightPanels = myIdx >= 0 ? panels.slice(myIdx + 1) : [];
      const path = resolvePath();

      const closeMany = (list: typeof panels) => {
        for (const p of [...list]) {
          try {
            p.api.close();
          } catch {
            /* ignore */
          }
        }
      };

      const items: ContextMenuEntry[] = [
        {
          label: "Sekmeyi Kapat",
          icon: <X size={13} />,
          onSelect: () => closeActionOverride(),
        },
        {
          label: "Diğer Sekmeleri Kapat",
          disabled: others.length === 0,
          onSelect: () => closeMany(others),
        },
        {
          label: "Sağdaki Sekmeleri Kapat",
          disabled: rightPanels.length === 0,
          onSelect: () => closeMany(rightPanels),
        },
        {
          label: "Tüm Sekmeleri Kapat",
          disabled: panels.length === 0,
          onSelect: () => closeMany(panels),
        },
      ];

      if (path) {
        items.push({ separator: true });
        items.push({
          label: "Dosya Yolunu Kopyala",
          icon: <Copy size={13} />,
          onSelect: async () => {
            await copyToClipboard(path);
          },
        });
        if (inTauri) {
          items.push({
            label: "Gezgin'de Göster",
            icon: <FolderOpen size={13} />,
            onSelect: async () => {
              try {
                await tauriApi.revealInExplorer(path);
              } catch (err) {
                pushConsole(`✖ Gezgin açılamadı: ${String(err)}`);
              }
            },
          });
        }
      }

      openContextMenu(e, items);
    },
    [props.api, resolvePath, closeActionOverride, openContextMenu, pushConsole],
  );

  return (
    <div
      onContextMenu={onTabContextMenu}
      style={{ display: "flex", alignItems: "center", width: "100%", height: "100%" }}
    >
      <DockviewDefaultTab {...props} closeActionOverride={closeActionOverride} />
    </div>
  );
}

export default function App() {
  const {
    workspace,
    workspaceMode,
    jobLabel,
    setDock,
    openFolder,
    openFolderDialog,
    openPanel,
    runCheck,
    runBuild,
    runDecompile,
    pushConsole,
    themePref,
    setTheme,
    dock,
    workMode,
    photoPath,
    setWorkMode,
    dirtyPaths,
    consultGuards,
    historyState,
    historyUndo,
    historyRedo,
  } = useStudio();

  const [sidebarOpen, setSidebarOpen] = useState<boolean>(() => {
    try {
      const saved = window.localStorage.getItem("uw-sidebar-open");
      if (saved === "1") return true;
      if (saved === "0") return false;
    } catch {
      /* ignore */
    }
    return Boolean(readLastWorkspace());
  });
  const setSidebarOpenPersisted = useCallback((next: boolean | ((prev: boolean) => boolean)) => {
    setSidebarOpen((prev) => {
      const val = typeof next === "function" ? next(prev) : next;
      try {
        window.localStorage.setItem("uw-sidebar-open", val ? "1" : "0");
      } catch {
        /* ignore */
      }
      return val;
    });
  }, []);
  const [sidebarWidth, setSidebarWidth] = useState<number>(() => {
    try {
      const saved = Number(window.localStorage.getItem("uw-sidebar-width"));
      if (Number.isFinite(saved) && saved >= SIDEBAR_MIN_WIDTH && saved <= SIDEBAR_MAX_WIDTH) {
        return saved;
      }
    } catch {
      /* ignore */
    }
    return SIDEBAR_DEFAULT_WIDTH;
  });
  const [palette, setPalette] = useState<{ open: boolean; mode: PaletteMode }>({
    open: false,
    mode: "commands",
  });
  const paletteOpen = palette.open;
  const [settingsOpen, setSettingsOpen] = useState(false);
  const keybindings = useKeybindings();

  const openPalette = useCallback((mode: PaletteMode = "commands") => {
    setPalette({ open: true, mode });
  }, []);
  const closePalette = useCallback(() => {
    setPalette((prev) => (prev.open ? { ...prev, open: false } : prev));
  }, []);
  const setPaletteMode = useCallback((mode: PaletteMode) => {
    setPalette((prev) => ({ ...prev, mode }));
  }, []);

  const handleSidebarResize = useCallback((nextWidth: number) => {
    setSidebarWidth(nextWidth);
    try {
      window.localStorage.setItem("uw-sidebar-width", String(Math.round(nextWidth)));
    } catch {
      /* ignore */
    }
  }, []);

  // Restore & persist Tauri window bounds (size, position, maximized) across restarts.
  const saveWindowBoundsNow = useCallback(async () => {
    if (!inTauri) return;
    try {
      const win = getCurrentWindow();
      const maximized = await win.isMaximized();
      const prevRaw = window.localStorage.getItem("uw-window-state");
      const prev = prevRaw ? (JSON.parse(prevRaw) as Record<string, unknown>) : {};
      if (maximized) {
        window.localStorage.setItem("uw-window-state", JSON.stringify({ ...prev, maximized: true }));
        return;
      }
      const [size, pos] = await Promise.all([win.innerSize(), win.outerPosition()]);
      if (size.width >= 640 && size.height >= 440) {
        window.localStorage.setItem(
          "uw-window-state",
          JSON.stringify({
            width: size.width,
            height: size.height,
            x: pos.x,
            y: pos.y,
            maximized: false,
          }),
        );
      }
    } catch {
      /* best effort */
    }
  }, []);

  useEffect(() => {
    if (!inTauri) return;
    const win = getCurrentWindow();
    // Restore saved window bounds once on launch.
    void (async () => {
      try {
        const raw = window.localStorage.getItem("uw-window-state");
        if (!raw) return;
        const st = JSON.parse(raw) as {
          width?: number;
          height?: number;
          x?: number;
          y?: number;
          maximized?: boolean;
        };
        if (st.maximized) {
          await win.maximize();
          return;
        }
        if (typeof st.width === "number" && typeof st.height === "number" && st.width >= 640 && st.height >= 440) {
          await win.setSize(new PhysicalSize(Math.round(st.width), Math.round(st.height)));
        }
        if (typeof st.x === "number" && typeof st.y === "number" && st.x > -2000 && st.y > -2000 && st.x < 10000 && st.y < 10000) {
          await win.setPosition(new PhysicalPosition(Math.round(st.x), Math.round(st.y)));
        }
      } catch {
        /* ignore invalid or off-screen bounds */
      }
    })();

    let timer: number | undefined;
    const scheduleSave = () => {
      if (timer) window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        void saveWindowBoundsNow();
      }, 350);
    };
    let unlistenResize: (() => void) | undefined;
    let unlistenMove: (() => void) | undefined;
    let cancelled = false;
    win.onResized(scheduleSave).then((u) => {
      if (cancelled) u();
      else unlistenResize = u;
    }).catch(() => {});
    win.onMoved(scheduleSave).then((u) => {
      if (cancelled) u();
      else unlistenMove = u;
    }).catch(() => {});
    return () => {
      cancelled = true;
      if (timer) window.clearTimeout(timer);
      unlistenResize?.();
      unlistenMove?.();
    };
  }, [saveWindowBoundsNow]);

  useEffect(() => {
    const id = window.setTimeout(() => window.dispatchEvent(new Event("resize")), 130);
    return () => window.clearTimeout(id);
  }, [sidebarOpen]);

  useEffect(() => {
    if (workMode !== "code") return;
    const t = requestAnimationFrame(() => {
      try {
        window.dispatchEvent(new Event("resize"));
      } catch {
        /* best effort */
      }
    });
    return () => cancelAnimationFrame(t);
  }, [workMode]);

  const initialFolderStartedRef = useRef(false);
  const workspaceRef = useRef(workspace);
  workspaceRef.current = workspace;
  const dockApiRef = useRef<DockviewApi | null>(null);
  const saveDockLayoutRef = useRef<() => void>(() => {});

  useEffect(() => {
    if (!inTauri || initialFolderStartedRef.current) return;
    initialFolderStartedRef.current = true;
    tauriApi
      .initialFolder()
      .then((f) => {
        const target = f || readLastWorkspace();
        if (target) void openFolder(target);
      })
      .catch((e) => pushConsole(`✖ Komut satırındaki klasör okunamadı: ${String(e)}`));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const onError = (e: ErrorEvent) => {
      pushConsole(`✖ JS hatası: ${e.message} (${e.filename}:${e.lineno})`);
    };
    const onRejection = (e: PromiseRejectionEvent) => {
      pushConsole(`✖ Yakalanmamış hata: ${String(e.reason)}`);
    };
    window.addEventListener("error", onError);
    window.addEventListener("unhandledrejection", onRejection);
    return () => {
      window.removeEventListener("error", onError);
      window.removeEventListener("unhandledrejection", onRejection);
    };
  }, [pushConsole]);

  // Escape keeps its bubble-phase behavior (photo bench -> code). Global
  // command chords are handled by the keybinding registry effect below.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.repeat) return;
      if (paletteOpen || settingsOpen) return;
      if (workMode === "photo") {
        void setWorkMode("code");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [paletteOpen, settingsOpen, workMode, setWorkMode]);

  const dirtyPathsRef = useRef(dirtyPaths);
  dirtyPathsRef.current = dirtyPaths;
  const closingRef = useRef(false);
  const canCloseWindow = useCallback(async (): Promise<boolean> => {
    if (!(await consultGuards("window-close"))) {
      pushConsole("Kapatma engellendi: açık bir panel kaydedilmemiş iş nedeniyle onay vermedi.");
      return false;
    }
    const dirty = dirtyPathsRef.current;
    if (dirty.length === 0) return true;
    const names = dirty.slice(0, 8).map((p) => {
      if (p.startsWith("inline:")) return "Başlıksız belge";
      return p.split(/[\\/]/).filter(Boolean).pop() ?? p;
    });
    const list = names.map((n) => `• ${n}`).join("\n");
    const extra = dirty.length > 8 ? `\n• …ve ${dirty.length - 8} dosya daha` : "";
    try {
      return await ask(
        `Kaydedilmemiş değişikliklerin var:\n${list}${extra}\nPencere kapatılırsa bu değişiklikler silinecek. Yine de kapatmak istiyor musun?`,
        { title: "UW Studio", kind: "warning" },
      );
    } catch (e) {
      pushConsole(`✖ Kapatma onayı sorulamadı: ${String(e)}`);
      return false;
    }
  }, [consultGuards, pushConsole]);

  useEffect(() => {
    if (!inTauri) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    getCurrentWindow()
      .onCloseRequested(async (event) => {
        if (closingRef.current) return;
        event.preventDefault();
        if (await canCloseWindow()) {
          saveDockLayoutRef.current();
          await saveWindowBoundsNow();
          closingRef.current = true;
          try {
            await getCurrentWindow().destroy();
          } catch (e) {
            closingRef.current = false;
            pushConsole(`✖ Pencere kapatılamadı: ${String(e)}`);
          }
        }
      })
      .then((u) => {
        if (cancelled) u();
        else unlisten = u;
      })
      .catch((e) => {
        if (!cancelled) pushConsole(`✖ Pencere kapatma koruyucusu kurulamadı: ${String(e)}`);
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [canCloseWindow, pushConsole, saveWindowBoundsNow]);

  const handleReady = useCallback(
    (event: { api: DockviewApi }) => {
      const api = event.api;
      dockApiRef.current = api;
      setDock(api);
      try {
        let restored = false;
        let loaded: ReturnType<typeof loadLayoutFromStorage> | null = null;
        try {
          loaded = loadLayoutFromStorage(window.localStorage, {
            allowedComponents: DOCK_PANEL_KINDS,
            blockedComponents: new Set(["photo"]),
          });
        } catch (e) {
          pushConsole(`✖ Kayıtlı yerleşim okunamadı: ${String(e)}`);
        }
        if (loaded?.layout) {
          try {
            api.fromJSON(loaded.layout as never);
            restored = api.panels.length > 0;
          } catch (e) {
            restored = false;
            pushConsole(`✖ Kayıtlı yerleşim yüklenemedi: ${String(e)}`);
          }
        }
        if (loaded?.notice) pushConsole(loaded.notice);
        const migratedNow = Boolean(loaded?.migrated) && restored;
        try {
          // Compare restored editor tabs against the active OR last-opened workspace
          // (so startup doesn't wipe editor tabs while last workspace is still loading!).
          const activeWs = workspaceRef.current ?? readLastWorkspace();
          const ws = activeWs
            ?.replace(/\\/g, "/")
            .replace(/\/+$/, "")
            .toLowerCase();
          for (const panel of [...api.panels]) {
            const paramsPath = (panel.params as { path?: unknown } | undefined)?.path;
            const path =
              typeof paramsPath === "string"
                ? paramsPath
                : panel.id.startsWith("editor:")
                  ? panel.id.slice("editor:".length)
                  : undefined;
            if (!path) continue;
            const norm = path.replace(/\\/g, "/").toLowerCase();
            if (!ws || !norm.startsWith(`${ws}/`)) {
              try {
                panel.api.close();
              } catch {
                /* best-effort */
              }
            }
          }
        } catch {
          /* best-effort */
        }

        const captureBottomHeight = () => {
          try {
            for (const p of api.panels) {
              const base = p.id.split(":")[0];
              if (base === "console" || base === "problems") {
                const h = p.api?.group?.api?.height ?? p.group?.api?.height;
                if (typeof h === "number" && h >= 96) {
                  saveBottomHeight(h);
                  break;
                }
              }
            }
          } catch {
            /* best effort */
          }
        };

        let saveErrorLogged = false;
        const saveLayoutNow = () => {
          captureBottomHeight();
          let result: { ok: boolean; error?: string };
          try {
            result = writeLayoutToStorage(window.localStorage, api.toJSON());
          } catch (e) {
            result = { ok: false, error: String(e) };
          }
          if (!result.ok) {
            if (!saveErrorLogged) {
              saveErrorLogged = true;
              pushConsole(`✖ Yerleşim kaydedilemedi: ${result.error ?? "bilinmeyen hata"}`);
            }
          } else {
            saveErrorLogged = false;
          }
        };
        saveDockLayoutRef.current = saveLayoutNow;

        let saveTimer: number | undefined;
        const scheduleLayoutSave = () => {
          if (saveTimer) window.clearTimeout(saveTimer);
          saveTimer = window.setTimeout(saveLayoutNow, 150);
        };

        api.onDidLayoutChange(scheduleLayoutSave);
        // Dockview sash drags resize groups without always emitting a layout-change event until mouseup.
        window.addEventListener("pointerup", scheduleLayoutSave);
        window.addEventListener("beforeunload", saveLayoutNow);

        let welcome = api.getPanel("welcome");
        if (!welcome && api.panels.length === 0) {
          welcome = api.addPanel({
            id: "welcome",
            component: "welcome",
            title: "Başlangıç",
          });
        }
        if (!restored && welcome) welcome.focus();
        // Complete the one-time legacy -> v4 migration after a successful restore.
        if (migratedNow) saveLayoutNow();
      } catch {
        /* dock still usable via store.openPanel */
      }
    },
    [setDock, pushConsole],
  );

  // Resolved command catalog for the palette: metadata from keybindings.ts
  // (static shell actions + one command per panel in lib/panels.ts), current
  // chords, and context-dependent enabled / hint / active state.
  const resolvedCommands = useMemo<PaletteCommand[]>(() => {
    const jobHint = !inTauri
      ? "masaüstü"
      : jobLabel !== null
        ? `çalışıyor: ${jobLabel}`
        : !workspace
          ? "klasör yok"
          : undefined;
    return COMMANDS.map((command) => {
      const keys = chordsOf(keybindings.bindings, command.id);
      let title = command.title;
      let enabled = true;
      let hint: string | undefined = command.hint;
      let active = false;
      if (command.id === "edit.undo") {
        title = historyState.canUndo && historyState.undoLabel ? `Geri Al: ${historyState.undoLabel}` : "Geri Al";
        enabled = historyState.canUndo && !historyState.busy;
        hint = historyState.busy
          ? "işlem sürüyor"
          : historyState.canUndo
            ? historyState.undoLabel ?? undefined
            : "geri alınacak adım yok";
      } else if (command.id === "edit.redo") {
        title = historyState.canRedo && historyState.redoLabel ? `Yinele: ${historyState.redoLabel}` : "Yinele";
        enabled = historyState.canRedo && !historyState.busy;
        hint = historyState.busy
          ? "işlem sürüyor"
          : historyState.canRedo
            ? historyState.redoLabel ?? undefined
            : "yinelenebilecek adım yok";
      } else if (command.id === "project.openFolder") {
        hint = inTauri ? undefined : "masaüstü uygulamasında çalışır";
      } else if (command.id === "project.check" || command.id === "project.build") {
        if (workspaceMode === "decompile" || workspaceMode === "compiled") {
          enabled = false;
          hint = "UW projesi gerekir";
        } else {
          hint = jobHint;
        }
      } else if (command.id === "project.decompile") {
        if (workspaceMode === "uw") {
          enabled = false;
          hint = "UW projesinde gerekmez";
        } else {
          hint = jobHint;
        }
      } else if (command.id === "view.toggleSidebar") {
        active = sidebarOpen;
      } else if (command.id.startsWith("theme.")) {
        const pref = command.id.slice("theme.".length);
        active = themePref === pref;
        hint = active ? "aktif" : command.hint;
      }
      return { ...command, title, keys, enabled, hint, active };
    });
  }, [
    keybindings.bindings,
    workspaceMode,
    jobLabel,
    workspace,
    themePref,
    sidebarOpen,
    historyState,
  ]);

  const toggleBottomPanel = useCallback(() => {
    const api = dock as unknown as {
      panels?: Array<{ id?: string; api?: { close?: () => void } }>;
    } | null;
    if (!api) return;
    let panels: Array<{ id?: string; api?: { close?: () => void } }> = [];
    try {
      panels = api.panels ?? [];
    } catch {
      panels = [];
    }
    const bottom = panels.filter((panel) => {
      const base = (panel.id ?? "").split(":")[0];
      return base === "console" || base === "problems";
    });
    if (bottom.length > 0) {
      // Console/Problems hold no unsaved edits (their state lives in the store),
      // so closing the bottom dock is lossless.
      for (const panel of bottom) {
        try {
          panel.api?.close?.();
        } catch {
          /* best effort */
        }
      }
    } else {
      openPanel("console", { title: "Konsol" });
    }
  }, [dock, openPanel]);

  const runCommand = useCallback(
    (id: string) => {
      if (id.startsWith("panel.open.")) {
        const kind = id.slice("panel.open.".length) as PanelKind;
        openPanel(kind, { title: panelTitle(kind) });
        return;
      }
      switch (id) {
        case "project.openFolder":
          void openFolderDialog();
          return;
        case "project.welcome":
          openPanel("welcome", { title: "Başlangıç" });
          return;
        case "project.check":
          void runCheck();
          return;
        case "project.build":
          void runBuild();
          return;
        case "project.decompile":
          void runDecompile();
          return;
        case "view.commandPalette":
          openPalette("commands");
          return;
        case "view.quickOpen":
          openPalette("files");
          return;
        case "view.quickRecords":
          openPalette("records");
          return;
        case "view.editKeybindings":
        case "help.shortcuts":
          openPalette("keybindings");
          return;
        case "view.openSettings":
          setSettingsOpen(true);
          return;
        case "view.toggleSidebar":
          setSidebarOpenPersisted((v) => !v);
          return;
        case "view.toggleBottomPanel":
          toggleBottomPanel();
          return;
        case "edit.undo":
          void historyUndo();
          return;
        case "edit.redo":
          void historyRedo();
          return;
        case "theme.dark":
          setTheme("dark");
          return;
        case "theme.light":
          setTheme("light");
          return;
        case "theme.warband":
          setTheme("warband");
          return;
        case "theme.system":
          setTheme("system");
          return;
        default:
          return;
      }
    },
    [
      openPanel,
      openFolderDialog,
      runCheck,
      runBuild,
      runDecompile,
      openPalette,
      setTheme,
      toggleBottomPanel,
      historyUndo,
      historyRedo,
    ],
  );

  // Latest values for the capture-phase chord listener (registered once).
  const paletteRef = useRef(palette);
  paletteRef.current = palette;
  const runCommandRef = useRef(runCommand);
  runCommandRef.current = runCommand;
  const bindingsRef = useRef(keybindings.bindings);
  bindingsRef.current = keybindings.bindings;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.repeat || e.isComposing) return;
      // The palette owns its keys while open (mode switches, capture, Esc).
      if (paletteRef.current.open) return;
      // Fast path for ordinary typing: only modifier combos and F-keys can
      // match a stored chord.
      if (!e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && !/^F([1-9]|1[0-2])$/.test(e.code || "")) {
        return;
      }
      const chord = chordFromEvent(e);
      if (!chord || !isValidChord(chord)) return;
      const commandId = findCommandByChord(bindingsRef.current, chord);
      if (!commandId) return;
      // Context priority (YERLESIM §7.3): text inputs, textareas,
      // contenteditable and Monaco keep their native undo/redo stack; the
      // shared history handles Ctrl+Z / Ctrl+Y everywhere else in the shell.
      if ((commandId === "edit.undo" || commandId === "edit.redo") && isNativeUndoTarget(e.target)) {
        return;
      }
      e.preventDefault();
      e.stopPropagation();
      runCommandRef.current(commandId);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  return (
    <ContextMenuProvider
      onOpenPalette={() => openPalette("commands")}
      onToggleSidebar={() => setSidebarOpenPersisted((v) => !v)}
      onOpenWelcome={() => openPanel("welcome", { title: "Başlangıç" })}
    >
      <div
        style={{
          display: "flex",
          flexDirection: "column",
          height: "100vh",
          width: "100vw",
          background: "var(--chrome)",
          color: "var(--text)",
          overflow: "hidden",
        }}
      >
        <TitleBar
          onOpenPalette={() => openPalette("commands")}
          onOpenSettings={() => setSettingsOpen(true)}
          sidebarOpen={sidebarOpen}
          onToggleSidebar={() => setSidebarOpenPersisted((v) => !v)}
        />
        <div
          className="uw-shell-body"
          style={{
            display: "flex",
            flex: 1,
            minHeight: 0,
            padding: "5px 0 4px 5px",
            background: "var(--chrome)",
          }}
        >
          <ActivityBar
            sidebarOpen={sidebarOpen}
            onToggleSidebar={() => setSidebarOpenPersisted((v) => !v)}
          />
          <SideBar
            hidden={!sidebarOpen}
            disableRail={workMode !== "code"}
            width={sidebarWidth}
            onResize={handleSidebarResize}
            onCollapse={() => setSidebarOpenPersisted(false)}
            onExpand={() => setSidebarOpenPersisted(true)}
          />
          <main
            className="uw-shell-pane uw-main-pane"
            style={{
              flex: 1,
              minWidth: 0,
              display: "flex",
              flexDirection: "column",
              background: "var(--bg)",
              borderRight: "none",
              borderTopRightRadius: 0,
              borderBottomRightRadius: 0,
              overflow: "hidden",
            }}
          >
            <div
              style={{
                position: "relative",
                flex: 1,
                minHeight: 0,
                display: workMode === "photo" ? "none" : "block",
              }}
            >
              <div style={{ position: "absolute", inset: 0 }}>
                <DockviewReact
                  components={components}
                  defaultTabComponent={GuardedTab}
                  theme={{ name: "uw", className: "dockview-theme-dark" }}
                  onReady={handleReady}
                />
              </div>
            </div>
            {workMode === "photo" && (
              <div style={{ flex: 1, minHeight: 0, minWidth: 0 }}>
                <PhotoBench params={{ path: photoPath ?? undefined }} />
              </div>
            )}
          </main>
        </div>
        <StatusBar onOpenSettings={() => setSettingsOpen(true)} />
        <CommandPalette
          open={palette.open}
          mode={palette.mode}
          onClose={closePalette}
          onModeChange={setPaletteMode}
          onRunCommand={runCommand}
          commands={resolvedCommands}
          keybindings={keybindings}
          paletteChordKeys={chordsOf(keybindings.bindings, "view.commandPalette")}
          quickOpenChordKeys={chordsOf(keybindings.bindings, "view.quickOpen")}
        />
        <SettingsDialog open={settingsOpen} onClose={() => setSettingsOpen(false)} />
      </div>
    </ContextMenuProvider>
  );
}
