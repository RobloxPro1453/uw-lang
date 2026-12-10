// UW Studio shell: TitleBar / ActivityBar + SideBar / Dockview / StatusBar.
// Panels talk to the shell only through the store + dockview api (store.tsx).

import { useCallback, useEffect, useRef, useState, type ComponentType } from "react";
import { DockviewReact, type DockviewApi } from "dockview-react";
import { useStudio } from "./store";
import TitleBar from "./components/TitleBar";
import ActivityBar from "./components/ActivityBar";
import SideBar from "./components/SideBar";
import StatusBar from "./components/StatusBar";
import CommandPalette from "./components/CommandPalette";
import PanelErrorBoundary from "./components/ErrorBoundary";
import { api as tauriApi, inTauri } from "./api";
import WelcomePanel from "./panels/welcome";
import EditorPanel from "./panels/editor";
import FlowPanel from "./panels/flow";
import DecompilePanel from "./panels/decompile";
import ConsolePanel from "./panels/console";
import ProblemsPanel from "./panels/problems";
import ForgePanel from "./panels/forge";
import PhotoPanel from "./panels/photo";
import Model3dPanel from "./panels/model3d";
import PlayPanel from "./panels/play";
import TranslatePanel from "./panels/translate";
import AtlasPanel from "./panels/atlas";
import TeamPanel from "./panels/team";
import AssetsPanel from "./panels/assets";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function wrapped(label: string, Panel: ComponentType<any>) {
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  return function WrappedPanel(props: any) {
    // New params (different file/block) retry a crashed panel automatically.
    let resetKey: string | undefined;
    try {
      resetKey = JSON.stringify(props?.params ?? {});
    } catch {
      resetKey = undefined;
    }
    return (
      <PanelErrorBoundary panelLabel={label} resetKey={resetKey}>
        <Panel {...props} />
      </PanelErrorBoundary>
    );
  };
}

const components = {
  welcome: wrapped("Hoş geldin", WelcomePanel),
  editor: wrapped("Editör", EditorPanel),
  flow: wrapped("Flow", FlowPanel),
  decompile: wrapped("Decompile", DecompilePanel),
  console: wrapped("Konsol", ConsolePanel),
  problems: wrapped("Sorunlar", ProblemsPanel),
  forge: wrapped("Forge", ForgePanel),
  photo: wrapped("Fotoğraf", PhotoPanel),
  model3d: wrapped("3B Model", Model3dPanel),
  play: wrapped("Oyna", PlayPanel),
  translate: wrapped("Çeviri", TranslatePanel),
  atlas: wrapped("Atlas", AtlasPanel),
  team: wrapped("Ekip", TeamPanel),
  assets: wrapped("Varlıklar", AssetsPanel),
};

const PhotoStandalone = PhotoPanel as unknown as ComponentType<{ params: { path?: string } }>;

export default function App() {
  const { workspace, setDock, openFolder, pushConsole, workMode, photoPath, setWorkMode } =
    useStudio();
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [paletteOpen, setPaletteOpen] = useState(false);

  // Photo bench unmounts nothing: when returning to code, re-measure the dock.
  useEffect(() => {
    if (workMode !== "code") return;
    const t = requestAnimationFrame(() => {
      try {
        // dockview measures its container; a relayout pass restores sizes.
        window.dispatchEvent(new Event("resize"));
      } catch {
        /* best effort */
      }
    });
    return () => cancelAnimationFrame(t);
  }, [workMode]);

  // Opening a folder should reveal the file tree (manual close afterwards sticks).
  useEffect(() => {
    if (workspace) setSidebarOpen(true);
  }, [workspace]);

  // CLI folder arg (`uw-studio.exe --folder <mod>`): open it on start.
  // Ref guard: StrictMode runs effects twice in dev — without it the same
  // folder would be loaded twice on startup.
  const initialFolderStartedRef = useRef(false);
  useEffect(() => {
    if (!inTauri || initialFolderStartedRef.current) return;
    initialFolderStartedRef.current = true;
    tauriApi
      .initialFolder()
      .then((f) => {
        if (f) void openFolder(f);
      })
      .catch(() => undefined);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Surface uncaught JS errors in the Console panel instead of a gray window.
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

  // Ctrl+K / Ctrl+Shift+P toggles the command palette; Escape closes it.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      if (e.repeat) return; // holding Ctrl+K must not flip the palette rapidly
      if (mod && !e.shiftKey && key === "k") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if (mod && e.shiftKey && key === "p") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if (e.key === "Escape") {
        // Palette open: Esc belongs to the palette only (it also stops
        // propagation) — do not also exit photo mode on the same press.
        if (paletteOpen) return;
        setPaletteOpen(false);
        if (workMode === "photo") {
          // photo bench'ten Esc ile koda dön; tezgâh kirliyken koruyucusu
          // sorar, vazgeçilirse burada kalınır (kaydedilmemiş iş silinmez).
          let allowed = true;
          try {
            const guard = (window as unknown as Record<string, unknown>).__uwPhotoExitGuard;
            if (typeof guard === "function") allowed = (guard as () => boolean)();
          } catch {
            allowed = true;
          }
          if (allowed) setWorkMode("code");
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [paletteOpen, workMode, setWorkMode]);

  const handleReady = useCallback(
    (event: { api: DockviewApi }) => {
      const api = event.api;
      setDock(api);
      try {
        // onReady can fire again on a remount (StrictMode dev): reuse what
        // exists, but still ensure the bottom panels — the old early return
        // left a welcome-only dock if the first attempt died halfway.
        let welcome = api.getPanel("welcome");
        if (!welcome) {
          welcome = api.addPanel({
            id: "welcome",
            component: "welcome",
            title: "Hoş geldin",
          });
        }
        welcome.focus();

        // Bottom group: console below welcome, problems tabbed next to it.
        // Positioning extras are best-effort; any failure falls back to a
        // plain addPanel so the dock always ends up usable.
        let consolePanel = api.getPanel("console");
        if (!consolePanel) {
          try {
            consolePanel = api.addPanel({
              id: "console",
              component: "console",
              title: "Konsol",
              inactive: true,
              position: { direction: "below", referencePanel: welcome },
            });
          } catch {
            consolePanel =
              api.getPanel("console") ??
              api.addPanel({ id: "console", component: "console", title: "Konsol", inactive: true });
          }
        }

        if (!api.getPanel("problems")) {
          try {
            api.addPanel({
              id: "problems",
              component: "problems",
              title: "Sorunlar",
              inactive: true,
              position: { direction: "within", referencePanel: consolePanel },
            });
          } catch {
            if (!api.getPanel("problems")) {
              try {
                api.addPanel({ id: "problems", component: "problems", title: "Sorunlar", inactive: true });
              } catch {
                /* store.openPanel can open it later */
              }
            }
          }
        }

        // Bottom group should start as a slim panel (~190px), not half the window.
        try {
          (consolePanel as unknown as { group?: { api?: { setSize?: (e: { height: number }) => void } } })
            .group?.api?.setSize?.({ height: 190 });
        } catch {
          /* user can drag the sash */
        }

        welcome.focus();
      } catch {
        /* dock still usable via store.openPanel */
      }
    },
    [setDock],
  );

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100vh",
        width: "100vw",
        background: "var(--bg)",
        color: "var(--text)",
        overflow: "hidden",
      }}
    >
      <TitleBar onOpenPalette={() => setPaletteOpen(true)} />
      <div style={{ display: "flex", flex: 1, minHeight: 0 }}>
        <ActivityBar
          sidebarOpen={sidebarOpen}
          onToggleSidebar={() => setSidebarOpen((v) => !v)}
        />
        {/* Always mounted (display:none when closed/photo) so Explorer
            state survives sidebar toggles and photo-mode round-trips. */}
        <SideBar hidden={!sidebarOpen || workMode !== "code"} />
        <main
          style={{
            flex: 1,
            minWidth: 0,
            display: "flex",
            flexDirection: "column",
            background: "var(--bg)",
          }}
        >
          {/* Dockview gizlenerek asılı kalır: photo moduna girip çıkmak
              kod düzenini (sekmeler, Monaco modelleri) sıfırlamaz. */}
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
                theme={{ name: "uw", className: "dockview-theme-dark" }}
                onReady={handleReady}
              />
            </div>
          </div>
          {workMode === "photo" && (
            <div style={{ flex: 1, minHeight: 0, minWidth: 0 }}>
              <PanelErrorBoundary panelLabel="Fotoğraf tezgâhı" resetKey={photoPath ?? ""}>
                <PhotoStandalone params={{ path: photoPath ?? undefined }} />
              </PanelErrorBoundary>
            </div>
          )}
        </main>
      </div>
      <StatusBar />
      <CommandPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} />
    </div>
  );
}
