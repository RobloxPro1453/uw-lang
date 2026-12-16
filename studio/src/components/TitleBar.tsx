// Clean, centered-search 34px Enterprise Top Bar (VS Code integrated chrome):
// Left: real woodcut logo + 5 clean menus (Dosya · Kod · Mod · Çalıştır · Ayarlar)
// Center: VS Code Command Center search bar
// Right: cohesive monochrome action icons + Sidebar/Bottom layout toggles + Window controls

import { useEffect, useRef, useState, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlertCircle,
  BookOpen,
  Box,
  Check,
  CheckCircle2,
  Code2,
  Cpu,
  Eye,
  FileCode2,
  FilePlus2,
  FolderKanban,
  FolderOpen,
  FolderPlus,
  Gauge,
  GitBranch,
  GraduationCap,
  Hammer,
  Home,
  Info,
  Keyboard,
  Landmark,
  Languages,
  Layers,
  Loader2,
  LogOut,
  Map as MapIcon,
  MessagesSquare,
  Minus,
  Monitor,
  Moon,
  Package,
  PanelBottom,
  PanelLeft,
  Play,
  Scroll,
  Search,
  ShieldCheck,
  SlidersHorizontal,
  Square,
  Sun,
  Table2,
  Terminal,
  UserRound,
  Users,
  Wrench,
  X,
} from "lucide-react";
import { api, inTauri, validateCreateName } from "../api";
import { baseName, joinUnder, normalizePath } from "../lib/paths";
import { useStudio, type PanelKind } from "../store";
import BrandLogo from "./BrandLogo";
import pkg from "../../package.json";

export const EXPLORER_REFRESH_EVENT = "uw-explorer-refresh";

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

interface MenuItem {
  label: string;
  icon?: ReactNode;
  shortcut?: string;
  checked?: boolean;
  disabled?: boolean;
  onSelect: () => void;
}

type MenuEntry = MenuItem | { separator: true } | { heading: string };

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
        fontSize: 12,
        fontWeight: active ? 600 : 400,
        cursor: "pointer",
        flexShrink: 0,
      }}
    >
      {label}
    </button>
  );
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
  } = useStudio();

  const canRunProject = inTauri && workspace !== null && workspaceMode === "uw" && jobLabel === null;
  const canDecompile = inTauri && workspace !== null && workspaceMode !== "uw" && jobLabel === null;

  const [openMenu, setOpenMenu] = useState<string | null>(null);
  const [searchHover, setSearchHover] = useState(false);
  const [createKind, setCreateKind] = useState<"dir" | "file" | null>(null);
  const [createName, setCreateName] = useState("");
  const [createError, setCreateError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [helpDialog, setHelpDialog] = useState<"shortcuts" | "about" | null>(null);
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

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (menuBarRef.current && !menuBarRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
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

  const open = (kind: PanelKind, title: string) => {
    openPanel(kind, { title });
  };

  const mi = (el: ReactNode) => el;
  const menus: Array<{ id: string; label: string; items: MenuEntry[] }> = [
    {
      id: "dosya",
      label: "Dosya",
      items: [
        { label: "Klasör Aç…", icon: mi(<FolderOpen size={13.5} strokeWidth={1.65} />), disabled: !inTauri, onSelect: () => void openFolderDialog() },
        { label: "Başlangıç / Yeni Proje", icon: mi(<Home size={13.5} strokeWidth={1.65} />), onSelect: () => open("welcome", "Başlangıç") },
        { separator: true },
        { label: "Yeni Dosya…", icon: mi(<FilePlus2 size={13.5} strokeWidth={1.65} />), disabled: !workspace || !inTauri, onSelect: () => startCreate("file") },
        { label: "Yeni Klasör…", icon: mi(<FolderPlus size={13.5} strokeWidth={1.65} />), disabled: !workspace || !inTauri, onSelect: () => startCreate("dir") },
        { separator: true },
        { label: "Çıkış", icon: mi(<LogOut size={13.5} strokeWidth={1.65} />), shortcut: "Alt+F4", onSelect: () => act(win()?.close()) },
      ],
    },
    {
      id: "kod",
      label: "Kod",
      items: [
        { label: "Dosya Gezgini", icon: mi(<PanelLeft size={13.5} strokeWidth={1.65} />), shortcut: "Ctrl+B", checked: sidebarOpen, onSelect: onToggleSidebar },
        { label: "Projede Ara (Referanslar)", icon: mi(<Search size={13.5} strokeWidth={1.65} />), shortcut: "Ctrl+Shift+F", onSelect: () => open("references", "Referanslar") },
        { label: "Sözlük (Atlas)", icon: mi(<BookOpen size={13.5} strokeWidth={1.65} />), onSelect: () => open("atlas", "Atlas") },
        { separator: true },
        { label: "Simülasyon", icon: mi(<Cpu size={13.5} strokeWidth={1.65} />), onSelect: () => open("sim", "Simülasyon") },
        { label: "Watch (Otomatik Kontrol)", icon: mi(<Eye size={13.5} strokeWidth={1.65} />), onSelect: () => open("watch", "Watch") },
        { label: "Kapsam Ölçümü", icon: mi(<Gauge size={13.5} strokeWidth={1.65} />), onSelect: () => open("coverage", "Kapsam") },
        { separator: true },
        { label: "Sorunlar", icon: mi(<AlertCircle size={13.5} strokeWidth={1.65} />), onSelect: () => open("problems", "Sorunlar") },
        { label: "Konsol", icon: mi(<Terminal size={13.5} strokeWidth={1.65} />), onSelect: () => open("console", "Konsol") },
        { separator: true },
        { heading: "Öğrenme ve Ekip" },
        { label: "UW Akademi", icon: mi(<GraduationCap size={13.5} strokeWidth={1.65} />), onSelect: () => open("academy", "Akademi") },
        { label: "Ekip Notları", icon: mi(<Users size={13.5} strokeWidth={1.65} />), onSelect: () => open("team", "Ekip") },
      ],
    },
    {
      id: "mod",
      label: "Mod",
      items: [
        { heading: "Veri ve Dünya" },
        { label: "Tablo Editörü", icon: mi(<Table2 size={13.5} strokeWidth={1.65} />), onSelect: () => open("tables", "Tablo Editörü") },
        { label: "Karakter Stüdyosu", icon: mi(<UserRound size={13.5} strokeWidth={1.65} />), onSelect: () => open("character", "Karakter Stüdyosu") },
        { label: "Harita Editörü", icon: mi(<MapIcon size={13.5} strokeWidth={1.65} />), onSelect: () => open("map", "Harita Editörü") },
        { label: "Diyalog Grafı", icon: mi(<MessagesSquare size={13.5} strokeWidth={1.65} />), onSelect: () => open("dialog", "Diyalog Grafı") },
        { label: "Çeviri", icon: mi(<Languages size={13.5} strokeWidth={1.65} />), onSelect: () => open("translate", "Çeviri") },
        { label: "Sahne / Prop", icon: mi(<Landmark size={13.5} strokeWidth={1.65} />), onSelect: () => open("sceneprop", "Sahne / Prop") },
        { separator: true },
        { heading: "3B ve Varlıklar" },
        { label: "3B Model (BRF)", icon: mi(<Box size={13.5} strokeWidth={1.65} />), onSelect: () => open("model3d", "3B Model") },
        { label: "Varlık Tarayıcı", icon: mi(<FolderKanban size={13.5} strokeWidth={1.65} />), onSelect: () => open("assets", "Varlıklar") },
        { label: "Varlık Denetimi", icon: mi(<ShieldCheck size={13.5} strokeWidth={1.65} />), onSelect: () => open("audit", "Varlık Denetimi") },
        { separator: true },
        { heading: "Mod İnceleme" },
        { label: "Decompile", icon: mi(<FileCode2 size={13.5} strokeWidth={1.65} />), onSelect: () => open("decompile", "Decompile") },
        { label: "Menü Akışı (Flow)", icon: mi(<GitBranch size={13.5} strokeWidth={1.65} />), onSelect: () => open("flow", "Flow") },
        { label: "Forge", icon: mi(<Wrench size={13.5} strokeWidth={1.65} />), onSelect: () => open("forge", "Forge") },
      ],
    },
    {
      id: "calistir",
      label: "Çalıştır",
      items: [
        { label: "Kontrol Et (uw check)", icon: mi(<CheckCircle2 size={13.5} strokeWidth={1.65} />), disabled: !canRunProject, onSelect: () => void runCheck() },
        { label: "Derle (uw build)", icon: mi(<Hammer size={13.5} strokeWidth={1.65} />), shortcut: "Ctrl+Shift+B", disabled: !canRunProject, onSelect: () => void runBuild() },
        { label: "Decompile Et", icon: mi(<FileCode2 size={13.5} strokeWidth={1.65} />), disabled: !canDecompile, onSelect: () => void runDecompile() },
        { separator: true },
        { label: "Oyna ve Günlük İzle", icon: mi(<Play size={13.5} strokeWidth={1.65} />), onSelect: () => open("play", "Oyna") },
        { label: "Paketleme (.zip)", icon: mi(<Package size={13.5} strokeWidth={1.65} />), onSelect: () => open("package", "Paketleme") },
      ],
    },
    {
      id: "ayarlar",
      label: "Ayarlar",
      items: [
        { label: "Ayarlar ve Tema…", icon: mi(<SlidersHorizontal size={13.5} strokeWidth={1.65} />), onSelect: onOpenSettings },
        { separator: true },
        { heading: "Tema" },
        { label: "Koyu", icon: mi(<Moon size={13.5} strokeWidth={1.65} />), checked: themePref === "dark", onSelect: () => setTheme("dark") },
        { label: "Açık", icon: mi(<Sun size={13.5} strokeWidth={1.65} />), checked: themePref === "light", onSelect: () => setTheme("light") },
        { label: "UWLang", icon: mi(<Scroll size={13.5} strokeWidth={1.65} />), checked: themePref === "warband", onSelect: () => setTheme("warband") },
        { label: "Sistem", icon: mi(<Monitor size={13.5} strokeWidth={1.65} />), checked: themePref === "system", onSelect: () => setTheme("system") },
        ...(workMode === "photo"
          ? [{ separator: true } as const, { label: "Kod Görünümüne Dön", icon: mi(<Code2 size={13.5} strokeWidth={1.65} />), onSelect: () => void setWorkMode("code") }]
          : []),
        { separator: true },
        { label: "Klavye Kısayolları", icon: mi(<Keyboard size={13.5} strokeWidth={1.65} />), onSelect: () => setHelpDialog("shortcuts") },
        { label: "UW Studio Hakkında", icon: mi(<Info size={13.5} strokeWidth={1.65} />), onSelect: () => setHelpDialog("about") },
      ],
    },
  ];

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
      {/* Left: Real Woodcut Logo + 5 Clean Menus */}
      <button
        type="button"
        title="Başlangıç ekranına dön"
        onClick={() => open("welcome", "Başlangıç")}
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
            fontSize: 12.5,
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
              onClick={() => setOpenMenu((cur) => (cur === menu.id ? null : menu.id))}
              onEnter={() => {
                if (openMenu && openMenu !== menu.id) setOpenMenu(menu.id);
              }}
            />
            {openMenu === menu.id && (
              <div
                role="menu"
                aria-label={menu.label}
                className="uw-menu-dropdown"
                onMouseDown={(e) => e.stopPropagation()}
              >
                {menu.items.map((entry, i) =>
                  "separator" in entry ? (
                    <div key={`sep-${i}`} aria-hidden className="uw-menu-sep" />
                  ) : "heading" in entry ? (
                    <div
                      key={`hdr-${i}`}
                      style={{
                        padding: "5px 12px 2px",
                        fontSize: 10,
                        fontWeight: 600,
                        letterSpacing: "0.05em",
                        textTransform: "uppercase",
                        color: "var(--faint)",
                      }}
                    >
                      {entry.heading}
                    </div>
                  ) : (
                    <button
                      key={`${menu.id}-${entry.label}-${i}`}
                      type="button"
                      role="menuitem"
                      disabled={entry.disabled}
                      className="uw-menu-item"
                      onMouseDown={(e) => e.stopPropagation()}
                      onClick={() => {
                        if (entry.disabled) return;
                        setOpenMenu(null);
                        entry.onSelect();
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
                  ),
                )}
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
            fontSize: 11.5,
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
            <ChromeIconBtn title="Oyna ve rgl_log izle" onClick={() => open("play", "Oyna")}>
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
            <ChromeIconBtn title="Oyna" onClick={() => open("play", "Oyna")}>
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
          onClick={() => open("console", "Konsol")}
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
                <div className="mono" style={{ fontSize: 11, color: "var(--muted)", wordBreak: "break-all" }}>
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
                <div role="alert" style={{ fontSize: 12, color: "var(--error)" }}>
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
            <div className="uw-dialog-body" style={{ padding: helpDialog === "shortcuts" ? 0 : "14px 16px" }}>
              {helpDialog === "shortcuts" ? (
                <table className="uw-table">
                  <tbody>
                    <tr>
                      <td style={{ width: 140 }}>
                        <kbd>Ctrl+K</kbd>
                      </td>
                      <td>Komut paletini aç / kapat</td>
                    </tr>
                    <tr>
                      <td>
                        <kbd>Ctrl+B</kbd>
                      </td>
                      <td>Dosya gezginini aç / kapat</td>
                    </tr>
                    <tr>
                      <td>
                        <kbd>Ctrl+Shift+F</kbd>
                      </td>
                      <td>Projede referans ara</td>
                    </tr>
                    <tr>
                      <td>
                        <kbd>Ctrl+Shift+B</kbd>
                      </td>
                      <td>Aktif UW projesini derle</td>
                    </tr>
                    <tr>
                      <td>
                        <kbd>Esc</kbd>
                      </td>
                      <td>Açık menüyü veya diyalogu kapat</td>
                    </tr>
                  </tbody>
                </table>
              ) : (
                <>
                  <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                    <BrandLogo theme={theme} size={44} />
                    <div>
                      <div className="uw-display-title" style={{ fontSize: 15, fontWeight: 600, color: "var(--text-strong)" }}>
                        UW Studio
                      </div>
                      <div style={{ fontSize: 11.5, color: "var(--muted)" }}>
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
