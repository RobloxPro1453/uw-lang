// UW Studio shell: TitleBar / ActivityBar + SideBar / Dockview / StatusBar.
// Panels talk to the shell only through the store + dockview api (store.tsx).

import { useCallback, useEffect, useState } from "react";
import { DockviewReact, type DockviewApi } from "dockview-react";
import { useStudio } from "./store";
import TitleBar from "./components/TitleBar";
import ActivityBar from "./components/ActivityBar";
import SideBar from "./components/SideBar";
import StatusBar from "./components/StatusBar";
import CommandPalette from "./components/CommandPalette";
import WelcomePanel from "./panels/Welcome";
import EditorPanel from "./panels/Editor";
import FlowPanel from "./panels/Flow";
import DecompilePanel from "./panels/Decompile";
import ConsolePanel from "./panels/Console";
import ProblemsPanel from "./panels/Problems";
import ForgePanel from "./panels/Forge";
import PhotoPanel from "./panels/Photo";
import Model3dPanel from "./panels/Model3d";

const components = {
  welcome: WelcomePanel,
  editor: EditorPanel,
  flow: FlowPanel,
  decompile: DecompilePanel,
  console: ConsolePanel,
  problems: ProblemsPanel,
  forge: ForgePanel,
  photo: PhotoPanel,
  model3d: Model3dPanel,
};

export default function App() {
  const { workspace, setDock } = useStudio();
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [paletteOpen, setPaletteOpen] = useState(false);

  // Opening a folder should reveal the file tree (manual close afterwards sticks).
  useEffect(() => {
    if (workspace) setSidebarOpen(true);
  }, [workspace]);

  // Ctrl+K / Ctrl+Shift+P toggles the command palette; Escape closes it.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      if (mod && !e.shiftKey && key === "k") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if (mod && e.shiftKey && key === "p") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if (e.key === "Escape") {
        setPaletteOpen(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const handleReady = useCallback(
    (event: { api: DockviewApi }) => {
      const api = event.api;
      setDock(api);
      try {
        const existing = api.getPanel("welcome");
        if (existing) {
          existing.focus();
          return;
        }
        const welcome = api.addPanel({
          id: "welcome",
          component: "welcome",
          title: "Hoş geldin",
        });
        welcome.focus();

        // Bottom group: console below welcome, problems tabbed next to it.
        // Positioning extras are best-effort; any failure falls back to a
        // plain addPanel so the dock always ends up usable.
        let consolePanel: ReturnType<DockviewApi["addPanel"]>;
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
        {sidebarOpen && <SideBar />}
        <main
          style={{
            flex: 1,
            minWidth: 0,
            display: "flex",
            flexDirection: "column",
            background: "var(--bg)",
          }}
        >
          <div style={{ position: "relative", flex: 1, minHeight: 0 }}>
            <div style={{ position: "absolute", inset: 0 }}>
              <DockviewReact
                components={components}
                theme={{ name: "uw", className: "dockview-theme-dark" }}
                onReady={handleReady}
              />
            </div>
          </div>
        </main>
      </div>
      <StatusBar />
      <CommandPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} />
    </div>
  );
}
