// Clean, centered-search 34px Enterprise Top Bar (VS Code integrated chrome):
// Left: real woodcut logo + registry-driven menus (Dosya · Kod · Mod · Görünüm ·
// Çalıştır · Ayarlar · Yardım). Panel entries are generated from the single
// panel registry (lib/panels.ts) through lib/commands.ts.
// Center: VS Code Command Center search bar
// Right: cohesive monochrome action icons + Sidebar/Bottom layout toggles + Window controls

import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Check,
  CheckCircle2,
  ChevronRight,
  Code2,
  FileCode2,
  FilePlus2,
  FolderOpen,
  FolderPlus,
  Hammer,
  Info,
  Keyboard,
  Layers,
  Loader2,
  LogOut,
  Minus,
  Monitor,
  Moon,
  PanelBottom,
  PanelLeft,
  Play,
  Redo2,
  Scroll,
  Search,
  SlidersHorizontal,
  Square,
  Sun,
  Undo2,
  X,
  type LucideIcon,
} from "lucide-react";
import { api, inTauri, validateCreateName } from "../api";
import { baseName, joinUnder, normalizePath } from "../lib/paths";
import { PANEL_REGISTRY, panelByKind, panelTitle, type PanelKind } from "../lib/panels";
import {
  CONTINUATION_LABEL,
  LOCAL_ACTION_LABELS,
  MAX_MENU_OPTIONS,
  buildTitleMenus,
  requestOpenSettings,
  shortcutHelpRows,
  type LocalActionId,
  type MenuEntry as RegistryMenuEntry,
} from "../lib/commands";
import { COMMANDS, COMMAND_BY_ID, chordsOf, useKeybindings } from "../keybindings";
import { useStudio } from "../store";
import BrandLogo from "./BrandLogo";
import pkg from "../../package.json";

export const EXPLORER_REFRESH_EVENT = "uw-explorer-refresh";

const TITLE_MENUS = buildTitleMenus(PANEL_REGISTRY);

const COMMAND_ICONS: Readonly<Record<string, LucideIcon>> = {
  "project.openFolder": FolderOpen,
  "project.check": CheckCircle2,
  "project.build": Hammer,
  "project.decompile": FileCode2,
  "edit.undo": Undo2,
  "edit.redo": Redo2,
  "view.commandPalette": Search,
  "view.toggleSidebar": PanelLeft,
  "view.toggleBottomPanel": PanelBottom,
  "view.openSettings": SlidersHorizontal,
  "view.editKeybindings": Keyboard,
  "theme.dark": Moon,
  "theme.light": Sun,
  "theme.warband": Scroll,
  "theme.system": Monitor,
  "help.shortcuts": Keyboard,
};

const LOCAL_ACTION_ICONS: Readonly<Record<LocalActionId, LucideIcon>> = {
  newFile: FilePlus2,
  newFolder: FolderPlus,
  exit: LogOut,
  shortcutReference: Keyboard,
  about: Info,
  photoToCode: Code2,
};

function CaptionButton({
  title,
  onClick,
  danger,
  children,
}: {
  title: string;
  onClick: () => void;
  danger?: boolean;
  children: ReactNode;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      title={title}
      aria-label={title}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        width: 44,
        height: 34,
        flexShrink: 0,
        display: "grid",
        placeItems: "center",
        padding: 0,
        border: "none",
        borderRadius: 0,
        background: hover ? (danger ? "#c42b1c" : "var(--surface-hover)") : "transparent",
        color: hover && danger ? "#ffffff" : hover ? "var(--text-strong)" : "var(--muted)",
        cursor: "pointer",
      }}
    >
      {children}
    </button>
  );
}

function ChromeIconBtn({
  title,
  active,
  disabled,
  onClick,
  children,
}: {
  title: string;
  active?: boolean;
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      title={title}
      aria-label={title}
      aria-pressed={active}
      disabled={disabled}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        width: 26,
        height: 24,
        flexShrink: 0,
        display: "grid",
        placeItems: "center",
        padding: 0,
        border: "none",
        borderRadius: 2,
        background:
          !disabled && (hover || active)
            ? active
              ? "var(--surface-hover)"
              : "var(--surface-hover)"
            : "transparent",
        color: disabled
          ? "var(--faint)"
          : active || hover
            ? "var(--text-strong)"
            : "var(--muted)",
        opacity: disabled ? 0.42 : 1,
        cursor: disabled ? "default" : "pointer",
      }}
    >
      {children}
    </button>
  );
}

interface ResolvedMenuItem {
  kind: "item";
  id: string;
  label: string;
  icon?: ReactNode;
  shortcut?: string;
  checked?: boolean;
  disabled?: boolean;
  onSelect?: () => void;
  children?: ResolvedMenuEntry[];
}

type ResolvedMenuEntry = ResolvedMenuItem | { kind: "separator" } | { kind: "heading"; heading: string };

function MenuTopButton({
  label,
  active,
  onClick,
  onEnter,
}: {
  label: string;
  active: boolean;
  onClick: () => void;
  onEnter: () => void;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      aria-haspopup="menu"
      aria-expanded={active}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={onClick}
      onMouseEnter={() => {
        setHover(true);
        onEnter();
      }}
      onMouseLeave={() => setHover(false)}
      style={{
        height: 34,
        padding: "0 8px",
        border: "none",
        borderRadius: 0,
        background: active ? "var(--surface-elevated)" : hover ? "var(--surface-hover)" : "transparent",
        color: active || hover ? "var(--text-strong)" : "var(--text)",
        fontSize: "var(--fs-md)",
        fontWeight: active ? 600 : 400,
        cursor: "pointer",
        flexShrink: 0,
      }}
    >
      {label}
    </button>
  );
}

function iconNode(Icon: LucideIcon): ReactNode {
  return <Icon size={13.5} strokeWidth={1.65} />;
}

export default function TitleBar({
  onOpenPalette,
  onOpenSettings,
  sidebarOpen,
  onToggleSidebar,
}: {
  onOpenPalette: () => void;
  onOpenSettings: () => void;
  sidebarOpen: boolean;
  onToggleSidebar: () => void;
}) {
  const {
    workspace,
    workspaceMode,
    jobLabel,
    theme,
    themePref,
    setTheme,
    runCheck,
    runBuild,
    runDecompile,
    openFolderDialog,
    openPanel,
    openEditor,
    setWorkMode,
    workMode,
    pushConsole,
    dock,
    historyState,
    historyUndo,
    historyRedo,
  } = useStudio();
  const keybindings = useKeybindings();

  const canRunProject = inTauri && workspace !== null && workspaceMode === "uw" && jobLabel === null;
  const canDecompile = inTauri && workspace !== null && workspaceMode !== "uw" && jobLabel === null;

  const [openMenu, setOpenMenu] = useState<string | null>(null);
  const [openSubmenu, setOpenSubmenu] = useState<string | null>(null);
  const [searchHover, setSearchHover] = useState(false);
  const [createKind, setCreateKind] = useState<"dir" | "file" | null>(null);
  const [createName, setCreateName] = useState("");
  const [createError, setCreateError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [helpDialog, setHelpDialog] = useState<"shortcuts" | "about" | null>(null);
  const [helpLimit, setHelpLimit] = useState(MAX_MENU_OPTIONS);
  const menuBarRef = useRef<HTMLElement | null>(null);
  const createInputRef = useRef<HTMLInputElement | null>(null);

  const win = () => (inTauri ? getCurrentWindow() : null);
  const act = (p: Promise<void> | undefined) => {
    if (!p) {
      if (!inTauri) pushConsole("Pencere denetimi masaüstü uygulamasında çalışır.");
      return;
    }
    void p.catch((e) => pushConsole(`✖ Pencere komutu başarısız: ${String(e)}`));
  };

  const closeMenus = () => {
    setOpenMenu(null);
    setOpenSubmenu(null);
  };

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (menuBarRef.current && !menuBarRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
        setOpenSubmenu(null);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (createKind || helpDialog) {
        e.stopPropagation();
        setCreateKind(null);
        setCreateError(null);
        setHelpDialog(null);
      } else if (openMenu) {
        e.stopPropagation();
        setOpenMenu(null);
        setOpenSubmenu(null);
      }
    };
    document.addEventListener("mousedown", onDown, true);
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("mousedown", onDown, true);
      document.removeEventListener("keydown", onKey, true);
    };
  }, [createKind, helpDialog, openMenu]);

  useEffect(() => {
    if (createKind) {
      createInputRef.current?.focus();
      createInputRef.current?.select();
    }
  }, [createKind]);

  useEffect(() => {
    if (helpDialog) setHelpLimit(MAX_MENU_OPTIONS);
  }, [helpDialog]);

  const startCreate = (kind: "dir" | "file") => {
    setCreateName(kind === "file" ? "yeni.uw" : "");
    setCreateError(null);
    setCreateKind(kind);
  };

  const submitCreate = async () => {
    if (creating) return;
    if (!workspace) {
      setCreateError("Önce bir klasör açın.");
      return;
    }
    if (!inTauri) {
      setCreateError("Masaüstü uygulamasında çalışır.");
      return;
    }
    const check = validateCreateName(createName);
    if (!check.ok) {
      setCreateError(check.error);
      return;
    }
    const name = check.name;
    const path = joinUnder(workspace, name);
    setCreating(true);
    setCreateError(null);
    try {
      try {
        const list = await api.listFiles(workspace);
        if (list.entries.some((e) => normalizePath(e.path) === normalizePath(path))) {
          throw new Error(`“${name}” zaten var.`);
        }
      } catch (e) {
        if (e instanceof Error && e.message.includes("zaten var")) throw e;
      }
      if (createKind === "dir") {
        await api.createDir(path);
        pushConsole(`✔ Klasör oluşturuldu: ${name}`);
      } else {
        await api.writeTextFile(path, "");
        pushConsole(`✔ Dosya oluşturuldu: ${name}`);
      }
      setCreateKind(null);
      setCreateName("");
      window.dispatchEvent(new Event(EXPLORER_REFRESH_EVENT));
      if (createKind === "file") openEditor(path);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setCreateError(msg);
      pushConsole(`✖ Oluşturulamadı: ${msg}`);
    } finally {
      setCreating(false);
    }
  };

  const open = (kind: PanelKind) => {
    openPanel(kind, { title: panelTitle(kind) });
  };

  const toggleBottomPanel = () => {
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
      for (const panel of bottom) {
        try {
          panel.api?.close?.();
        } catch {
          /* best effort */
        }
      }
    } else {
      open("console");
    }
  };

  const executeLocal = (action: LocalActionId) => {
    switch (action) {
      case "newFile":
        startCreate("file");
        return;
      case "newFolder":
        startCreate("dir");
        return;
      case "exit":
        act(win()?.close());
        return;
      case "shortcutReference":
        setHelpDialog("shortcuts");
        return;
      case "about":
        setHelpDialog("about");
        return;
      case "photoToCode":
        void setWorkMode("code");
        return;
    }
  };

  const executeCommand = (commandId: string, panelKind?: PanelKind) => {
    if (commandId.startsWith("panel.open.")) {
      const kind = panelKind ?? (commandId.slice("panel.open.".length) as PanelKind);
      open(kind);
      return;
    }
    switch (commandId) {
      case "project.openFolder":
        void openFolderDialog();
        return;
      case "project.welcome":
        open("welcome");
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
      case "edit.undo":
        void historyUndo();
        return;
      case "edit.redo":
        void historyRedo();
        return;
      case "view.commandPalette":
        onOpenPalette();
        return;
      case "view.toggleSidebar":
        onToggleSidebar();
        return;
      case "view.toggleBottomPanel":
        toggleBottomPanel();
        return;
      case "view.openSettings":
        onOpenSettings();
        return;
      case "view.editKeybindings":
      case "help.shortcuts":
        requestOpenSettings("shortcuts");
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
  };

  const commandDisabled = (commandId: string): boolean => {
    switch (commandId) {
      case "project.openFolder":
        return !inTauri;
      case "project.check":
      case "project.build":
        return !canRunProject;
      case "project.decompile":
        return !canDecompile;
      case "edit.undo":
        return !historyState.canUndo || historyState.busy;
      case "edit.redo":
        return !historyState.canRedo || historyState.busy;
      default:
        return false;
    }
  };

  const commandChecked = (commandId: string): boolean => {
    if (commandId === "view.toggleSidebar") return sidebarOpen;
    if (commandId.startsWith("theme.")) return themePref === commandId.slice("theme.".length);
    return false;
  };

  const commandIconNode = (commandId: string, panelKind?: PanelKind): ReactNode => {
    if (panelKind) {
      const panel = panelByKind(panelKind);
      if (panel) return iconNode(panel.icon);
    }
    const Icon = COMMAND_ICONS[commandId] ?? Keyboard;
    return iconNode(Icon);
  };

  const resolveEntry = (entry: RegistryMenuEntry): ResolvedMenuEntry | null => {
    if (entry.kind === "separator") return { kind: "separator" };
    if (entry.kind === "heading") return { kind: "heading", heading: entry.heading };
    if (entry.kind === "submenu") {
      const children = entry.entries
        .map(resolveEntry)
        .filter((child): child is ResolvedMenuEntry => child !== null);
      if (children.length === 0) return null;
      return { kind: "item", id: entry.id, label: entry.label, children };
    }
    if (entry.whenPhoto && workMode !== "photo") return null;
    if (entry.kind === "local") {
      const Icon = LOCAL_ACTION_ICONS[entry.action];
      const disabled =
        (entry.action === "newFile" || entry.action === "newFolder") && (!workspace || !inTauri);
      return {
        kind: "item",
        id: `local.${entry.action}`,
        label: LOCAL_ACTION_LABELS[entry.action],
        icon: iconNode(Icon),
        shortcut: entry.shortcut,
        disabled,
        onSelect: () => executeLocal(entry.action),
      };
    }
    const command = COMMAND_BY_ID[entry.commandId];
    const panel = entry.panelKind ? panelByKind(entry.panelKind) : undefined;
    const keys = chordsOf(keybindings.bindings, entry.commandId);
    return {
      kind: "item",
      id: entry.commandId,
      label: command?.title ?? panel?.title ?? entry.commandId,
      icon: commandIconNode(entry.commandId, entry.panelKind),
      shortcut: keys[0],
      checked: commandChecked(entry.commandId),
      disabled: commandDisabled(entry.commandId),
      onSelect: () => executeCommand(entry.commandId, entry.panelKind),
    };
  };

  const menus = TITLE_MENUS.map((menu) => ({
    id: menu.id,
    label: menu.label,
    items: menu.entries
      .map(resolveEntry)
      .filter((item): item is ResolvedMenuEntry => item !== null),
  }));

  const helpRows = useMemo(() => shortcutHelpRows(COMMANDS, keybindings.bindings), [keybindings.bindings]);
  const visibleHelpRows = helpRows.slice(0, helpLimit);

  const renderMenuEntries = (menuId: string, items: ResolvedMenuEntry[]): ReactNode =>
    items.map((entry, i) => {
      if (entry.kind === "separator") {
        return <div key={`sep-${i}`} aria-hidden className="uw-menu-sep" />;
      }
      if (entry.kind === "heading") {
        return (
          <div
            key={`hdr-${i}`}
            style={{
              padding: "5px 12px 2px",
              fontSize: "var(--fs-xs)",
              fontWeight: 600,
              letterSpacing: "0.05em",
              textTransform: "uppercase",
              color: "var(--faint)",
            }}
          >
            {entry.heading}
          </div>
        );
      }
      if (entry.children) {
        const submenuId = `${menuId}-${entry.id}-${i}`;
        const submenuOpen = openSubmenu === submenuId;
        return (
          <div key={submenuId} style={{ position: "relative" }}>
            <button
              type="button"
              role="menuitem"
              aria-haspopup="menu"
              aria-expanded={submenuOpen}
              className="uw-menu-item"
              onMouseDown={(e) => e.stopPropagation()}
              onMouseEnter={() => setOpenSubmenu(submenuId)}
              onClick={() => setOpenSubmenu((cur) => (cur === submenuId ? null : submenuId))}
            >
              <span
                style={{
                  width: 15,
                  height: 15,
                  display: "inline-flex",
                  alignItems: "center",
                  justifyContent: "center",
                  flexShrink: 0,
                  color: "var(--muted)",
                }}
              >
                {entry.icon ?? null}
              </span>
              <span style={{ flex: 1, minWidth: 0 }}>{entry.label}</span>
              <ChevronRight size={12} strokeWidth={2} style={{ color: "var(--muted)", flexShrink: 0, marginLeft: 8 }} />
            </button>
            {submenuOpen && (
              <div
                role="menu"
                aria-label={entry.label}
                className="uw-menu-dropdown"
                style={{ top: -4, left: "100%", minWidth: 210 }}
                onMouseDown={(e) => e.stopPropagation()}
              >
                {renderMenuEntries(submenuId, entry.children)}
              </div>
            )}
          </div>
        );
      }
      return (
        <button
          key={`${entry.id}-${i}`}
          type="button"
          role="menuitem"
          disabled={entry.disabled}
          className="uw-menu-item"
          onMouseDown={(e) => e.stopPropagation()}
          onClick={() => {
            if (entry.disabled) return;
            closeMenus();
            entry.onSelect?.();
          }}
        >
          <span
            style={{
              width: 15,
              height: 15,
              display: "inline-flex",
              alignItems: "center",
              justifyContent: "center",
              flexShrink: 0,
              color: entry.checked ? "var(--text-strong)" : "var(--muted)",
            }}
          >
            {entry.icon ?? (entry.checked ? <Check size={12} strokeWidth={2.2} /> : null)}
          </span>
          <span style={{ flex: 1, minWidth: 0 }}>{entry.label}</span>
          {entry.checked && entry.icon && (
            <Check
              size={12}
              strokeWidth={2.3}
              style={{ color: "var(--accent)", flexShrink: 0, marginLeft: 8 }}
            />
          )}
          {entry.shortcut && <span className="uw-menu-shortcut">{entry.shortcut}</span>}
        </button>
      );
    });

  const handleChromeMouseDown = (e: React.MouseEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    const target = e.target as HTMLElement;
    if (target.closest("button, a, input, [role='menu'], [role='dialog']")) return;
    if (e.detail === 2) {
      e.preventDefault();
      act(win()?.toggleMaximize());
    } else if (e.detail === 1) {
      act(win()?.startDragging());
    }
  };

  return (
    <header
      className="uw-topbar"
      onMouseDown={handleChromeMouseDown}
      style={{
        height: 34,
        flexShrink: 0,
        width: "100%",
        boxSizing: "border-box",
        display: "flex",
        alignItems: "center",
        paddingLeft: 8,
        background: "var(--chrome)",
        borderBottom: "1px solid var(--border)",
        position: "relative",
        zIndex: 50,
      }}
    >
      {/* Left: Real Woodcut Logo + Registry-driven Menus */}
      <button
        type="button"
        title="Başlangıç ekranına dön"
        onClick={() => open("welcome")}
        style={{
          display: "inline-flex",
          alignItems: "center",
          gap: 6,
          height: 28,
          padding: "0 6px 0 2px",
          marginRight: 4,
          border: "none",
          borderRadius: 2,
          background: "transparent",
          cursor: "pointer",
          flexShrink: 0,
        }}
      >
        <BrandLogo theme={theme} size={22} />
        <span
          className="uw-display-title"
          style={{
            fontSize: "var(--fs-md)",
            fontWeight: 600,
            color: "var(--text-strong)",
            whiteSpace: "nowrap",
          }}
        >
          UW Studio
        </span>
      </button>

      <nav
        ref={menuBarRef}
        aria-label="Ana menü"
        style={{ display: "flex", alignItems: "center", position: "relative", flexShrink: 0 }}
      >
        {menus.map((menu) => (
          <div key={menu.id} style={{ position: "relative", flexShrink: 0 }}>
            <MenuTopButton
              label={menu.label}
              active={openMenu === menu.id}
              onClick={() => {
                setOpenMenu(openMenu === menu.id ? null : menu.id);
                setOpenSubmenu(null);
              }}
              onEnter={() => {
                if (openMenu && openMenu !== menu.id) {
                  setOpenMenu(menu.id);
                  setOpenSubmenu(null);
                }
              }}
            />
            {openMenu === menu.id && (
              <div
                role="menu"
                aria-label={menu.label}
                className="uw-menu-dropdown"
                style={
                  menu.items.some((item) => item.kind === "item" && item.children)
                    ? { overflowY: "visible", maxHeight: "none" }
                    : undefined
                }
                onMouseDown={(e) => e.stopPropagation()}
              >
                {renderMenuEntries(menu.id, menu.items)}
              </div>
            )}
          </div>
        ))}
      </nav>

      {/* Center: VS Code Command Center Search Bar */}
      <div style={{ flex: 1, display: "flex", justifyContent: "center", minWidth: 0, padding: "0 14px" }}>
        <button
          type="button"
          className="uw-cmd-center"
          onMouseDown={(e) => e.stopPropagation()}
          onClick={onOpenPalette}
          onMouseEnter={() => setSearchHover(true)}
          onMouseLeave={() => setSearchHover(false)}
          title="Komut veya araç ara (Ctrl+K)"
          style={{
            width: "min(440px, 38vw)",
            minWidth: 160,
            height: 22,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            gap: 6,
            padding: "0 10px",
            background: searchHover ? "var(--surface-hover)" : "var(--input-bg)",
            border: "1px solid var(--border-strong)",
            borderRadius: "var(--radius-control)",
            color: "var(--muted)",
            fontSize: "var(--fs-sm)",
            cursor: "pointer",
          }}
        >
          <Search size={12} style={{ flexShrink: 0, opacity: 0.75 }} />
          <span
            style={{
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
              color: workspace ? "var(--text)" : "var(--muted)",
            }}
          >
            {workspace ? baseName(workspace) : "Komut veya araç ara…"}
          </span>
        </button>
      </div>

      {/* Right: Integrated VS Code-style Monochrome Action Icons + Layout Toggles */}
      <div style={{ display: "flex", alignItems: "center", gap: 2, flexShrink: 0 }}>
        {workspace && workspaceMode === "uw" && (
          <>
            <ChromeIconBtn
              title="Kontrol et (uw check)"
              disabled={!canRunProject}
              onClick={() => void runCheck()}
            >
              {jobLabel ? <Loader2 size={14} className="uw-spin" /> : <CheckCircle2 size={14} strokeWidth={1.6} />}
            </ChromeIconBtn>
            <ChromeIconBtn
              title="Derle (uw build · Ctrl+Shift+B)"
              disabled={!canRunProject}
              onClick={() => void runBuild()}
            >
              <Hammer size={14} strokeWidth={1.6} />
            </ChromeIconBtn>
            <ChromeIconBtn title="Oyna ve rgl_log izle" onClick={() => open("play")}>
              <Play size={14} strokeWidth={1.6} />
            </ChromeIconBtn>
            <span aria-hidden style={{ width: 1, height: 14, background: "var(--border)", margin: "0 3px" }} />
          </>
        )}
        {workspace && workspaceMode === "compiled" && (
          <>
            <ChromeIconBtn
              title="Decompile et (uw decompile)"
              disabled={!canDecompile}
              onClick={() => void runDecompile()}
            >
              {jobLabel ? <Loader2 size={14} className="uw-spin" /> : <Layers size={14} strokeWidth={1.6} />}
            </ChromeIconBtn>
            <ChromeIconBtn title="Oyna" onClick={() => open("play")}>
              <Play size={14} strokeWidth={1.6} />
            </ChromeIconBtn>
            <span aria-hidden style={{ width: 1, height: 14, background: "var(--border)", margin: "0 3px" }} />
          </>
        )}

        {/* VS Code-style Sidebar & Bottom Drawer toggles (never trapped!) */}
        <ChromeIconBtn
          title={sidebarOpen ? "Dosya gezginini gizle (Ctrl+B)" : "Dosya gezginini göster (Ctrl+B)"}
          active={sidebarOpen}
          onClick={onToggleSidebar}
        >
          <PanelLeft size={14} strokeWidth={1.6} />
        </ChromeIconBtn>
        <ChromeIconBtn
          title="Konsol / Sorunlar alt panelini aç"
          active={false}
          onClick={() => open("console")}
        >
          <PanelBottom size={14} strokeWidth={1.6} />
        </ChromeIconBtn>

        {inTauri && (
          <>
            <span aria-hidden style={{ width: 1, height: 14, background: "var(--border)", margin: "0 4px" }} />

            <CaptionButton title="Küçült" onClick={() => act(win()?.minimize())}>
              <Minus size={14} strokeWidth={1.5} />
            </CaptionButton>
            <CaptionButton title="Büyüt / Geri yükle" onClick={() => act(win()?.toggleMaximize())}>
              <Square size={10.5} strokeWidth={1.5} />
            </CaptionButton>
            <CaptionButton danger title="Kapat" onClick={() => act(win()?.close())}>
              <X size={15} strokeWidth={1.5} />
            </CaptionButton>
          </>
        )}
      </div>

      {/* Modal: Create File / Folder */}
      {createKind && (
        <div
          className="uw-dialog-overlay"
          onDoubleClick={(e) => e.stopPropagation()}
          onMouseDown={(e) => {
            e.stopPropagation();
            if (e.target === e.currentTarget) {
              setCreateKind(null);
              setCreateError(null);
            }
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-label={createKind === "dir" ? "Yeni Klasör" : "Yeni Dosya"}
            className="uw-dialog"
            onMouseDown={(e) => e.stopPropagation()}
          >
            <div className="uw-dialog-header">
              <span>{createKind === "dir" ? "Yeni Klasör" : "Yeni Dosya"}</span>
              <button
                type="button"
                className="uw-btn uw-btn-ghost uw-btn-sm"
                aria-label="Kapat"
                onClick={() => {
                  setCreateKind(null);
                  setCreateError(null);
                }}
              >
                <X size={13} />
              </button>
            </div>
            <div className="uw-dialog-body">
              {workspace && (
                <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", wordBreak: "break-all" }}>
                  {workspace}
                </div>
              )}
              <input
                ref={createInputRef}
                className="uw-input"
                value={createName}
                aria-label={createKind === "dir" ? "Klasör adı" : "Dosya adı"}
                placeholder={createKind === "dir" ? "klasor_adi" : "yeni.uw"}
                disabled={creating}
                onChange={(e) => {
                  setCreateName(e.target.value);
                  setCreateError(null);
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    void submitCreate();
                  } else if (e.key === "Escape") {
                    e.preventDefault();
                    setCreateKind(null);
                    setCreateError(null);
                  }
                }}
                style={{ userSelect: "text" }}
              />
              {createError && (
                <div role="alert" style={{ fontSize: "var(--fs-md)", color: "var(--error)" }}>
                  {createError}
                </div>
              )}
            </div>
            <div className="uw-dialog-footer">
              <button
                type="button"
                className="uw-btn"
                disabled={creating}
                onClick={() => {
                  setCreateKind(null);
                  setCreateError(null);
                }}
              >
                Vazgeç
              </button>
              <button
                type="button"
                className="uw-btn uw-btn-primary"
                disabled={creating}
                onClick={() => void submitCreate()}
              >
                {creating ? "Oluşturuluyor…" : "Oluştur"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Modal: Shortcuts / About */}
      {helpDialog && (
        <div
          className="uw-dialog-overlay"
          onDoubleClick={(e) => e.stopPropagation()}
          onMouseDown={(e) => {
            e.stopPropagation();
            if (e.target === e.currentTarget) setHelpDialog(null);
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-label={helpDialog === "shortcuts" ? "Kısayollar" : "Hakkında"}
            className="uw-dialog"
            style={{ width: helpDialog === "shortcuts" ? "min(560px, calc(100vw - 32px))" : undefined }}
            onMouseDown={(e) => e.stopPropagation()}
          >
            <div className="uw-dialog-header">
              <span>{helpDialog === "shortcuts" ? "Klavye Kısayolları" : "UW Studio Hakkında"}</span>
              <button
                type="button"
                className="uw-btn uw-btn-ghost uw-btn-sm"
                aria-label="Kapat"
                onClick={() => setHelpDialog(null)}
              >
                <X size={13} />
              </button>
            </div>
            <div
              className="uw-dialog-body"
              style={{
                padding: helpDialog === "shortcuts" ? 0 : "14px 16px",
                maxHeight: "min(70vh, 560px)",
                overflowY: "auto",
              }}
            >
              {helpDialog === "shortcuts" ? (
                <>
                  <table className="uw-table">
                    <tbody>
                      {visibleHelpRows.map((row) => (
                        <tr key={row.id}>
                          <td style={{ width: 180 }}>
                            {row.keys.map((chord) => (
                              <kbd key={chord} style={{ marginRight: 4 }}>
                                {chord}
                              </kbd>
                            ))}
                          </td>
                          <td>{row.title}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                  {helpRows.length > visibleHelpRows.length && (
                    <div style={{ padding: "8px 12px" }}>
                      <button
                        type="button"
                        className="uw-btn uw-btn-sm"
                        onClick={() => setHelpLimit((n) => n + MAX_MENU_OPTIONS)}
                      >
                        {CONTINUATION_LABEL} ({helpRows.length - visibleHelpRows.length})
                      </button>
                    </div>
                  )}
                </>
              ) : (
                <>
                  <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                    <BrandLogo theme={theme} size={44} />
                    <div>
                      <div className="uw-display-title" style={{ fontSize: "var(--fs-lg)", fontWeight: 600, color: "var(--text-strong)" }}>
                        UW Studio
                      </div>
                      <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                        Universal Warband Mod Geliştirme Ortamı
                      </div>
                    </div>
                  </div>
                  <table className="uw-table">
                    <tbody>
                      <tr>
                        <td style={{ width: 110, color: "var(--muted)" }}>Sürüm</td>
                        <td className="mono">{pkg.version}</td>
                      </tr>
                      <tr>
                        <td style={{ color: "var(--muted)" }}>Hedef Motor</td>
                        <td>Mount &amp; Blade: Warband 1.174</td>
                      </tr>
                      <tr>
                        <td style={{ color: "var(--muted)" }}>Lisans</td>
                        <td>PolyForm Noncommercial</td>
                      </tr>
                    </tbody>
                  </table>
                </>
              )}
            </div>
            <div className="uw-dialog-footer">
              {helpDialog === "shortcuts" && (
                <button
                  type="button"
                  className="uw-btn"
                  onClick={() => {
                    setHelpDialog(null);
                    requestOpenSettings("shortcuts");
                  }}
                >
                  Kısayolları Düzenle…
                </button>
              )}
              <button type="button" className="uw-btn uw-btn-primary" onClick={() => setHelpDialog(null)} autoFocus>
                Kapat
              </button>
            </div>
          </div>
        </div>
      )}
    </header>
  );
}
