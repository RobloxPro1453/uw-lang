// UW Studio shell: TitleBar / ActivityBar + SideBar / Dockview / StatusBar.
// Panels talk to the shell only through the store + dockview api (store.tsx).

import { lazy, Suspense, useCallback, useEffect, useRef, useState, type ComponentType } from "react";
import {
  DockviewDefaultTab,
  DockviewReact,
  type DockviewApi,
  type IDockviewPanelHeaderProps,
} from "dockview-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ask } from "@tauri-apps/plugin-dialog";
import { PHOTO_PANEL_HIDDEN, useStudio } from "./store";
import TitleBar from "./components/TitleBar";
import ActivityBar from "./components/ActivityBar";
import SideBar from "./components/SideBar";
import StatusBar from "./components/StatusBar";
import CommandPalette from "./components/CommandPalette";
import PanelErrorBoundary from "./components/ErrorBoundary";
import { api as tauriApi, inTauri } from "./api";
import WelcomePanel from "./panels/welcome";
// Polish (Tur16-V3): panels load on demand instead of bloating the first chunk
// (index was 1.377 MB after the vendor split; each panel is now its own chunk).
const EditorPanel = lazy(() => import("./panels/editor"));
const FlowPanel = lazy(() => import("./panels/flow"));
const DecompilePanel = lazy(() => import("./panels/decompile"));
const ConsolePanel = lazy(() => import("./panels/console"));
const ProblemsPanel = lazy(() => import("./panels/problems"));
const ForgePanel = lazy(() => import("./panels/forge"));
const PhotoPanel = lazy(() => import("./panels/photo"));
const Model3dPanel = lazy(() => import("./panels/model3d"));
const PlayPanel = lazy(() => import("./panels/play"));
const TranslatePanel = lazy(() => import("./panels/translate"));
const AtlasPanel = lazy(() => import("./panels/atlas"));
const TeamPanel = lazy(() => import("./panels/team"));
const AssetsPanel = lazy(() => import("./panels/assets"));
const CoveragePanel = lazy(() => import("./panels/coverage"));
const ReferencesPanel = lazy(() => import("./panels/references"));
const TablesPanel = lazy(() => import("./panels/tables"));
const CharacterPanel = lazy(() => import("./panels/character"));
const DialogPanel = lazy(() => import("./panels/dialog"));
const MapPanel = lazy(() => import("./panels/map"));
const AuditPanel = lazy(() => import("./panels/audit"));
const WatchPanel = lazy(() => import("./panels/watch"));
const PackagePanel = lazy(() => import("./panels/package"));
const AcademyPanel = lazy(() => import("./panels/academy"));
const ScenePropPanel = lazy(() => import("./panels/sceneprop"));
const SimPanel = lazy(() => import("./panels/sim"));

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
        <Suspense fallback={<div style={{ padding: 16, color: "var(--muted)", fontSize: 13 }}>Yükleniyor…</div>}>
          <Panel {...props} />
        </Suspense>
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
  coverage: wrapped("Kapsam", CoveragePanel),
  references: wrapped("Referanslar", ReferencesPanel),
  tables: wrapped("Tablo Editörü", TablesPanel),
  character: wrapped("Karakter Stüdyosu", CharacterPanel),
  dialog: wrapped("Diyalog Grafı", DialogPanel),
  map: wrapped("Harita Editörü", MapPanel),
  audit: wrapped("Varlık Denetimi", AuditPanel),
  watch: wrapped("Watch", WatchPanel),
  package: wrapped("Paketleme", PackagePanel),
  academy: wrapped("Akademi", AcademyPanel),
  sceneprop: wrapped("Sahne / Prop", ScenePropPanel),
  sim: wrapped("Simülasyon", SimPanel),
};

const PhotoStandalone = PhotoPanel as unknown as ComponentType<{ params: { path?: string } }>;

/** Kayıtlı dock düzeninden gizli fotoğraf panellerini ayıklar (dockview
 *  JSON ağacını bileşen adına göre süpürür; düzenin geri kalanı aynen kalır). */
function stripHiddenPhotoPanels(node: unknown): unknown {
  if (Array.isArray(node)) {
    return node
      .filter((item) => !(item !== null && typeof item === "object" && (item as { component?: unknown }).component === "photo"))
      .map(stripHiddenPhotoPanels);
  }
  if (node !== null && typeof node === "object") {
    const out: Record<string, unknown> = {};
    for (const [key, value] of Object.entries(node)) {
      out[key] = stripHiddenPhotoPanels(value);
    }
    return out;
  }
  return node;
}

/** Sekme kapatma vetosu: dockview'de panel kapatmayı engelleyen olay yoktur;
 *  tek gerçek veto noktası, varsayılan sekmenin kapatma düğmesini (ve orta
 *  tıkla kapatmayı) kendi denetimimizden geçirmektir. Kurulu dockview-react
 *  (4.13.1) `DockviewDefaultTab`'in `closeActionOverride` desteğini veriyor:
 *  görünüm/sürükleme bire bir varsayılanla aynı kalır, yalnızca ×/orta-tık
 *  davranışı değişir. Bu panelin dosyası kirliyse önce sorulur; kayıtlı çıkış
 *  koruyucuları da ("tab-close") sorulur. Fotoğraf koruyucusu burada
 *  BİLEREK sormaz (tezgâh dock'ta değildir, sekme kapatmak onu silmez).
 *
 *  Kalan kaçışlar (dürüst sınır): programatik panel kaldırma
 *  (removePanel/fromJSON düzen geri yükleme) ve popout kapatma bu vetodan
 *  geçmez — uygulamada bu yollar kullanılmıyor. */
function GuardedTab(props: IDockviewPanelHeaderProps) {
  const { dirtyPaths, consultGuards, pushConsole } = useStudio();
  const closeActionOverride = useCallback(() => {
    void (async () => {
      const paramsPath = (props.params as { path?: unknown } | undefined)?.path;
      const fromId = props.api.id.startsWith("editor:") ? props.api.id.slice("editor:".length) : undefined;
      const path = typeof paramsPath === "string" ? paramsPath : fromId;
      if (path && dirtyPaths.includes(path)) {
        const name = path.split(/[\\/]/).filter(Boolean).pop() ?? path;
        const ok = await ask(
          `“${name}” dosyasında kaydedilmemiş değişiklikler var.\nSekme kapatılırsa bu değişiklikler silinecek. Yine de kapatmak istiyor musun?`,
          { title: "UW Studio", kind: "warning" },
        );
        if (!ok) return;
      }
      if (!(await consultGuards("tab-close"))) return;
      props.api.close();
    })().catch((e) => pushConsole(`✖ Sekme kapatılamadı: ${String(e)}`));
  }, [props.api, props.params, dirtyPaths, consultGuards, pushConsole]);
  return <DockviewDefaultTab {...props} closeActionOverride={closeActionOverride} />;
}

export default function App() {
  const {
    workspace,
    setDock,
    openFolder,
    openPanel,
    runBuild,
    pushConsole,
    workMode,
    photoPath,
    setWorkMode,
    dirtyPaths,
    consultGuards,
  } = useStudio();
  // Sidebar visibility persists across sessions (VS Code keeps it; ours
  // reset to open every launch, which read as "ayarlarım tutulmuyo").
  const [sidebarOpen, setSidebarOpen] = useState<boolean>(() => {
    try {
      return window.localStorage.getItem("uw-sidebar-open") !== "0";
    } catch {
      return true;
    }
  });
  useEffect(() => {
    try {
      window.localStorage.setItem("uw-sidebar-open", sidebarOpen ? "1" : "0");
    } catch {
      /* best-effort */
    }
    // Let the dock re-measure once the width transition settles (closing
    // the sidebar used to leave a grey gap until the next manual resize).
    const id = window.setTimeout(() => window.dispatchEvent(new Event("resize")), 210);
    return () => window.clearTimeout(id);
  }, [sidebarOpen]);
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
  // Latest workspace for the (once-only) dock-ready restore prune below.
  const workspaceRef = useRef(workspace);
  workspaceRef.current = workspace;
  useEffect(() => {
    if (!inTauri || initialFolderStartedRef.current) return;
    initialFolderStartedRef.current = true;
    tauriApi
      .initialFolder()
      .then((f) => {
        if (f) void openFolder(f);
      })
      .catch((e) => pushConsole(`✖ Komut satırındaki klasör okunamadı: ${String(e)}`));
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

  // Global IDE shortcuts: Ctrl+K / Ctrl+Shift+P (palette), Ctrl+B (sidebar),
  // Ctrl+Shift+F (global references search), Ctrl+Shift+B (build), Escape.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      if (e.repeat) return;
      if (mod && !e.shiftKey && key === "k") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if (mod && e.shiftKey && key === "p") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if (mod && !e.shiftKey && key === "b") {
        e.preventDefault();
        setSidebarOpen((v) => !v);
      } else if (mod && e.shiftKey && key === "f") {
        e.preventDefault();
        openPanel("references", { title: "Referanslar" });
      } else if (mod && e.shiftKey && key === "b") {
        e.preventDefault();
        void runBuild();
      } else if (e.key === "Escape") {
        if (paletteOpen) return;
        setPaletteOpen(false);
        if (workMode === "photo") {
          void setWorkMode("code");
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [paletteOpen, workMode, setWorkMode, openPanel, runBuild]);

  // Tauri pencere kapatma koruması: × düğmesi ve Dosya → Çıkış, webview
  // dışından pencereyi kapatmaya çalışır; beforeunload bunu göremez.
  // onCloseRequested'ta önce çıkış koruyucuları (fotoğraf koruyucusu
  // dahil) sorulur, sonra kirli editör dosyaları tek onayda listelenir.
  // İki taraf da kirliyse kullanıcı en fazla iki onay görür (güvenli yön).
  // Tarayıcı modunda bu etki yoktur; orada editör panelinin kendi
  // beforeunload koruyucusu sekme/yoklama kapatmayı korur.
  const dirtyPathsRef = useRef(dirtyPaths);
  dirtyPathsRef.current = dirtyPaths;
  const closingRef = useRef(false);
  // async: onay WebView'ın window.confirm'ine değil dialog eklentisine sorulur —
  // window.confirm bu kabukta görünmeden false dönebiliyor, o da her kapatmayı
  // sessizce engelliyordu (sahip bulgusu, 2026-12-11). Her deneme konsola yazılır.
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
        if (closingRef.current) return; // destroy() ikinci kez tetiklerse bırak geçsin
        event.preventDefault();
        if (await canCloseWindow()) {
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
        if (!cancelled) pushConsole(`✖ Pencere kapatma koruyucusu kurulamadı (kayıtsız değişiklik uyarısı çalışmayabilir): ${String(e)}`);
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [canCloseWindow, pushConsole]);

  const handleReady = useCallback(
    (event: { api: DockviewApi }) => {
      const api = event.api;
      setDock(api);
      try {
        // Session focus (Tur21-AA2): restore last session's dock layout when present;
        // the ensure-block below still guarantees welcome/console/problems exist.
        // A stale/corrupt layout falls through to the defaults.
        let restored = false;
        try {
          const saved = window.localStorage.getItem("uw-dock-layout-v1");
          if (saved) {
            const layout: unknown = JSON.parse(saved);
            // Gizli fotoğraf paneli kayıtlı düzenden geri dirilemez: bayrak
            // kapalıyken "photo" bileşenli paneller yüklemeden önce ayıklanır
            // (eski düzenlerdeki fotoğraf sekmesi sessizce düşer).
            const pruned = PHOTO_PANEL_HIDDEN ? stripHiddenPhotoPanels(layout) : layout;
            api.fromJSON(pruned as never);
            restored = true;
          }
        } catch {
          /* bozuk/eski düzen: varsayılanlarla devam */
          restored = false;
        }
        // Restored editor tabs from a previous session point at files of
        // whatever folder was open then. With no workspace (or a different
        // one) they open as dead tabs over the welcome screen — prune them.
        try {
          const ws = workspaceRef.current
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
                /* tek panel hatası süpürmeyi durdurmaz */
              }
            }
          }
        } catch {
          /* budama best-effort */
        }
        // Save layout on changes (throttled): panel open/close, moves, resizes.
        // Also flush synchronously on window close — the throttle timer
        // alone lost the last change when the app was closed quickly
        // ("ayarlarım tutulmuyo" half of it).
        const saveLayoutNow = () => {
          try {
            window.localStorage.setItem("uw-dock-layout-v1", JSON.stringify(api.toJSON()));
          } catch {
            /* storage full/unavailable: layout just does not persist */
          }
        };
        // Write immediately on every layout change: the throttled version
        // lost closes made right before exit (console kept resurrecting at
        // half height). toJSON on this dock is small; beforeunload is a
        // second belt, not the only one.
        api.onDidLayoutChange(saveLayoutNow);
        window.addEventListener("beforeunload", saveLayoutNow);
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
        if (!restored) welcome.focus();

        // Bottom group: console below welcome, problems tabbed next to it.
        // Positioning extras are best-effort; any failure falls back to a
        // plain addPanel so the dock always ends up usable.
        let consolePanel = api.getPanel("console");
        // A restored layout is respected as-is: if the user closed the
        // console last session it stays closed (re-adding it every launch
        // was the "ayarlarım tutulmuyo" bug's other half).
        if (!consolePanel && !restored) {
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

        if (!restored && !api.getPanel("problems")) {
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

        // A restored bottom group from an older layout can come back at
        // half the window height; clamp it to a slim panel once.
        try {
          const bottom = api.getPanel("console") ?? api.getPanel("problems");
          const grp = bottom?.group?.api as { height?: number; setSize?: (s: { height: number }) => void } | undefined;
          if (grp && typeof grp.height === "number" && grp.height > 260) {
            grp.setSize?.({ height: 200 });
          }
        } catch {
          /* best-effort */
        }

        // Bottom group should start as a slim panel (~190px), not half the window.
        // Only on first-run defaults: a restored layout keeps its own height (CR fix).
        if (!restored) {
          try {
            (consolePanel as unknown as { group?: { api?: { setSize?: (e: { height: number }) => void } } })
              .group?.api?.setSize?.({ height: 190 });
          } catch {
            /* user can drag the sash */
          }
        }

        if (!restored) welcome.focus();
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
      <div style={{ display: "flex", flex: 1, minHeight: 0, background: "var(--chrome)" }}>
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
            margin: "4px 6px 4px 6px",
            borderRadius: 8,
            border: "1px solid var(--border)",
            boxShadow: "var(--shadow-pane)",
            overflow: "hidden",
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
                defaultTabComponent={GuardedTab}
                theme={{ name: "uw", className: "dockview-theme-dark" }}
                onReady={handleReady}
              />
            </div>
          </div>
          {workMode === "photo" && (
            <div style={{ flex: 1, minHeight: 0, minWidth: 0 }}>
              <PanelErrorBoundary panelLabel="Fotoğraf tezgâhı" resetKey={photoPath ?? ""}>
                <Suspense fallback={<div style={{ padding: 16, color: "var(--muted)", fontSize: 13 }}>Yükleniyor…</div>}>
                  <PhotoStandalone params={{ path: photoPath ?? undefined }} />
                </Suspense>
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
