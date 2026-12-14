// Custom window chrome (Tauri decorations=false): drag region, command-center
// button, quick actions and window controls. Window calls are no-ops in a
// plain browser (vite dev) thanks to the inTauri guard.
// Below the traffic-light row sits a classic menu bar (Dosya / Düzen /
// Görünüm / Pencere / Yardım) whose items only run actions that already
// exist in the store / window API. The header keeps
// data-tauri-drag-region="deep" and every interactive element is a <button>
// (or a dialog that stops mousedown), so the manual-drag handler's
// closest("button") guard keeps the rest of the chrome draggable exactly
// as before.

import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { CheckCircle2, FolderOpen, Hammer, Loader2, Minus, Moon, Play, Search, Square, Sun, X } from "lucide-react";
import { api, inTauri, validateCreateName } from "../api";
import { PANEL_CATEGORIES, panelsByCategory } from "../lib/panels";
import { baseName, joinUnder, normalizePath } from "../lib/paths";
import { useStudio, type PanelKind } from "../store";
import sealUrl from "../assets/seal.png";
import pkg from "../../package.json";


/* Ad doğrulaması tek kaynaktan gelir (`api.validateCreateName`); klasör
   oluşturma doğrudan `api.createDir` çağırır (Explorer ile aynı yol). */

/** Explorer (panels/explorer) listens for this to reload after a menu-bar
 *  creation, since the menu and the tree are separate components. */
export const EXPLORER_REFRESH_EVENT = "uw-explorer-refresh";

function IconButton({
  title,
  onClick,
  danger,
  width,
  children,
}: {
  title: string;
  onClick: () => void;
  danger?: boolean;
  width?: number;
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
        width: width ?? 28,
        height: danger ? 35 : 28,
        flexShrink: 0,
        display: "grid",
        placeItems: "center",
        padding: 0,
        border: "none",
        borderRadius: danger ? 0 : 4,
        background: hover ? (danger ? "#e81123" : "var(--surface-hover)") : "transparent",
        color: hover && danger ? "#fff" : "var(--text)",
        cursor: "pointer",
      }}
    >
      {children}
    </button>
  );
}

function ActionPill({
  title,
  label,
  disabled,
  accent,
  onClick,
  children,
}: {
  title: string;
  label: string;
  disabled?: boolean;
  accent?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      title={title}
      aria-label={title}
      disabled={disabled}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        height: 24,
        padding: "0 8px",
        flexShrink: 0,
        display: "inline-flex",
        alignItems: "center",
        gap: 5,
        border: accent ? "none" : "1px solid var(--border-strong)",
        borderRadius: 4,
        background: accent
          ? hover && !disabled
            ? "var(--accent-hover)"
            : "var(--accent)"
          : hover && !disabled
            ? "var(--surface-hover)"
            : "var(--surface)",
        color: accent ? "#fff" : "var(--text-strong)",
        fontSize: 11.5,
        fontWeight: 500,
        opacity: disabled ? 0.45 : 1,
        cursor: disabled ? "not-allowed" : "pointer",
      }}
    >
      {children}
      <span>{label}</span>
    </button>
  );
}

interface MenuItem {
  label: string;
  shortcut?: string;
  onSelect: () => void;
}

type MenuEntry = MenuItem | { separator: true };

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
        height: 24,
        padding: "0 9px",
        border: "none",
        borderRadius: 4,
        background: active || hover ? "var(--surface-hover)" : "transparent",
        color: active ? "var(--text-strong)" : "var(--text)",
        fontSize: 12.5,
        fontWeight: active ? 600 : 400,
        cursor: "pointer",
        flexShrink: 0,
      }}
    >
      {label}
    </button>
  );
}

function MenuItemButton({ item, onRun }: { item: MenuItem; onRun: () => void }) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      role="menuitem"
      onMouseDown={(e) => e.stopPropagation()}
      onClick={onRun}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        width: "100%",
        display: "flex",
        alignItems: "center",
        gap: 10,
        padding: "5px 10px",
        border: "none",
        background: hover ? "var(--accent)" : "transparent",
        color: hover ? "#fff" : "var(--text)",
        fontSize: 12.5,
        textAlign: "left",
        cursor: "pointer",
        whiteSpace: "nowrap",
      }}
    >
      <span style={{ flex: 1, minWidth: 0 }}>{item.label}</span>
      {item.shortcut && (
        <span style={{ fontSize: 11, color: hover ? "#fff" : "var(--faint)", flexShrink: 0 }}>{item.shortcut}</span>
      )}
    </button>
  );
}

const overlayStyle: CSSProperties = {
  position: "fixed",
  inset: 0,
  zIndex: 120,
  display: "grid",
  placeItems: "center",
  background: "rgba(0, 0, 0, 0.45)",
};

const dialogCardStyle: CSSProperties = {
  width: "min(360px, calc(100vw - 32px))",
  background: "var(--surface)",
  border: "1px solid var(--border-strong)",
  borderRadius: 8,
  boxShadow: "0 16px 48px rgba(0, 0, 0, 0.45)",
  padding: 18,
  display: "flex",
  flexDirection: "column",
  gap: 10,
};

const primaryBtnStyle: CSSProperties = {
  padding: "6px 14px",
  border: "none",
  borderRadius: 4,
  background: "var(--accent)",
  color: "#fff",
  fontSize: 12.5,
  fontWeight: 600,
  cursor: "pointer",
};

const secondaryBtnStyle: CSSProperties = {
  padding: "6px 14px",
  border: "1px solid var(--border)",
  borderRadius: 4,
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12.5,
  cursor: "pointer",
};

export default function TitleBar({ onOpenPalette }: { onOpenPalette: () => void }) {
  const {
    workspace,
    jobLabel,
    theme,
    setTheme,
    runCheck,
    runBuild,
    openFolderDialog,
    openPanel,
    openPhoto,
    openEditor,
    setWorkMode,
    workMode,
    pushConsole,
  } = useStudio();
  const canRunProject = inTauri && workspace !== null && jobLabel === null;
  const [searchHover, setSearchHover] = useState(false);
  const [openMenu, setOpenMenu] = useState<string | null>(null);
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
      // No window handle outside Tauri (vite dev / browser): say so in the
      // console instead of letting the click look dead.
      if (!inTauri) {
        pushConsole("Pencere denetimi masaüstü uygulamasında çalışır — masaüstü uygulamasında açın.");
      }
      return;
    }
    void p.catch((e) => pushConsole(`✖ Pencere komutu başarısız: ${String(e)}`));
  };

  // Menu/dialog dismissal: click outside the menu bar closes the dropdown,
  // Escape closes dialog → dropdown (capture phase, so App's own Escape
  // handling — palette / photo-bench exit — does not also fire).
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
    // Capture phase: React synthetic stopPropagation (root listener) must
    // not be able to hide the event from the outside-click closer.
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
      setCreateError("Önce bir klasör açın (Dosya → Klasör aç…).");
      pushConsole("✖ Yeni öğe oluşturulamadı: önce bir klasör açın.");
      return;
    }
    if (!inTauri) {
      setCreateError("Dosya oluşturma masaüstü uygulamasında çalışır; tarayıcı önizlemesinde kullanılamaz.");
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
      // Refuse to clobber: a same-named entry under the root already exists.
      try {
        const list = await api.listFiles(workspace);
        if (list.entries.some((e) => normalizePath(e.path) === normalizePath(path))) {
          throw new Error(`“${name}” zaten var — başka bir ad deneyin.`);
        }
      } catch (e) {
        if (e instanceof Error && e.message.includes("zaten var")) throw e;
        /* listing failed: creation below surfaces its own real error */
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

  const menus: Array<{ id: string; label: string; items: MenuEntry[] }> = [
    {
      id: "dosya",
      label: "Dosya",
      items: [
        { label: "Klasör aç…", onSelect: () => void openFolderDialog() },
        { label: "Yeni klasör…", onSelect: () => startCreate("dir") },
        { label: "Yeni dosya…", onSelect: () => startCreate("file") },
        { separator: true },
        { label: "Çıkış", onSelect: () => act(win()?.close()) },
      ],
    },
    {
      id: "duzen",
      label: "Düzen",
      items: [{ label: "Komut paletini aç", shortcut: "Ctrl+K", onSelect: onOpenPalette }],
    },
    {
      id: "gorunum",
      label: "Görünüm",
      items: PANEL_CATEGORIES.flatMap((cat, idx): MenuEntry[] => {
        const items = panelsByCategory(cat.id);
        if (items.length === 0) return [];
        const entries: MenuEntry[] = items.map((p) => ({
          label: p.label,
          onSelect: () => (p.kind === "photo" ? openPhoto() : open(p.kind, p.title)),
        }));
        return idx > 0 ? [{ separator: true }, ...entries] : entries;
      }),
    },
    {
      id: "pencere",
      label: "Pencere",
      items: [
        { label: "Pencereyi büyüt / küçült", onSelect: () => act(win()?.toggleMaximize()) },
        ...(workMode === "photo"
          ? [
              {
                label: "Kod görünümüne dön",
                // Tek soru: setWorkMode kayıtlı koruyuculara (fotoğraf paneli
                // dahil) danışır; kirliyken sorulur, vazgeçilirse tezgâhta kalınır.
                onSelect: () => void setWorkMode("code"),
              } satisfies MenuItem,
            ]
          : []),
      ],
    },
    {
      id: "yardim",
      label: "Yardım",
      items: [
        { label: "Kısayollar", onSelect: () => setHelpDialog("shortcuts") },
        { label: "UW Studio hakkında", onSelect: () => setHelpDialog("about") },
      ],
    },
  ];

  return (
    <header
      data-tauri-drag-region="deep"
      onMouseDown={(e) => {
        // Elle sürükleme (data-attr yoluna ek olarak): düğmelerin dışı boş alan.
        if (e.button !== 0) return;
        if ((e.target as HTMLElement).closest("button")) return;
        act(win()?.startDragging());
      }}
      onDoubleClick={(e) => {
        if ((e.target as HTMLElement).closest("button")) return;
        act(win()?.toggleMaximize());
      }}
      style={{
        flexShrink: 0,
        display: "flex",
        flexDirection: "column",
        background: "var(--chrome)",
        borderBottom: "1px solid var(--border)",
        position: "relative",
        zIndex: 50,
      }}
    >
      {/* traffic-light row (unchanged layout, now the header's first row) */}
      <div
        style={{
          height: 35,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 10,
          paddingLeft: 10,
          width: "100%",
          boxSizing: "border-box",
        }}
      >
        {/* left: brand + workspace */}
        <div style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0, flexShrink: 0 }}>
          <img
            src={sealUrl}
            alt="UW"
            width={22}
            height={22}
            style={{
              borderRadius: "50%",
              objectFit: "cover",
              flexShrink: 0,
              boxShadow: "0 0 0 1px var(--border-strong)",
            }}
          />
          <span style={{ fontWeight: 600, fontSize: 13, color: "var(--text-strong)", whiteSpace: "nowrap" }}>
            UW Studio
          </span>
          <button
            type="button"
            title={workspace ? `${workspace} — klasör değiştirmek için tıklayın` : "Mod klasörü aç"}
            onMouseDown={(e) => e.stopPropagation()}
            onClick={() => void openFolderDialog()}
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: 5,
              height: 22,
              maxWidth: "20vw",
              padding: "0 7px",
              borderRadius: 4,
              border: "1px solid var(--border)",
              background: "var(--surface)",
              color: workspace ? "var(--text)" : "var(--muted)",
              fontSize: 11.5,
              cursor: "pointer",
            }}
          >
            <FolderOpen size={12} style={{ flexShrink: 0, color: "var(--link)" }} />
            <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
              {workspace ? baseName(workspace) : "Klasör aç…"}
            </span>
          </button>
        </div>

        {/* center: VS Code style command-center input */}
        <div style={{ flex: 1, display: "flex", justifyContent: "center", minWidth: 0 }}>
          <button
            type="button"
            onMouseDown={(e) => e.stopPropagation()}
            onClick={onOpenPalette}
            onMouseEnter={() => setSearchHover(true)}
            onMouseLeave={() => setSearchHover(false)}
            title="Komut ara (Ctrl+K)"
            style={{
              width: "min(420px, 40vw)",
              minWidth: 120,
              height: 24,
              display: "flex",
              alignItems: "center",
              gap: 6,
              padding: "0 8px",
              background: searchHover ? "var(--btn-secondary-hover)" : "var(--input-bg)",
              border: "1px solid var(--input-border)",
              borderRadius: 4,
              color: "var(--muted)",
              fontSize: 12,
              cursor: "pointer",
            }}
          >
            <Search size={13} style={{ flexShrink: 0 }} />
            <span style={{ flex: 1, textAlign: "left", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
              Komut ara...
            </span>
            <kbd
              style={{
                fontFamily: "inherit",
                fontSize: 10,
                lineHeight: "16px",
                color: "var(--muted)",
                background: "var(--surface)",
                border: "1px solid var(--input-border)",
                borderRadius: 3,
                padding: "0 4px",
                flexShrink: 0,
              }}
            >
              Ctrl+K
            </kbd>
          </button>
        </div>

        {/* right: quick actions + window controls */}
        <div style={{ display: "flex", alignItems: "center", gap: 4, flexShrink: 0 }}>
          <ActionPill
            title={canRunProject ? "Kontrol et (uw check)" : "Önce bir mod klasörü açın"}
            label="Kontrol"
            disabled={!canRunProject}
            onClick={() => void runCheck()}
          >
            {jobLabel ? <Loader2 size={13} className="uw-spin" /> : <CheckCircle2 size={13} />}
          </ActionPill>
          <ActionPill
            title={canRunProject ? "Derle (uw build · Ctrl+Shift+B)" : "Önce bir mod klasörü açın"}
            label="Derle"
            accent
            disabled={!canRunProject}
            onClick={() => void runBuild()}
          >
            <Hammer size={13} />
          </ActionPill>
          <ActionPill
            title="Oyna panelini aç (Warband + rgl_log)"
            label="Oyna"
            onClick={() => open("play", "Oyna")}
          >
            <Play size={13} />
          </ActionPill>
          <IconButton
            title={theme === "dark" ? "Açık temaya geç" : "Koyu temaya geç"}
            onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
          >
            {theme === "dark" ? <Sun size={15} /> : <Moon size={15} />}
          </IconButton>
          <span aria-hidden style={{ width: 1, height: 16, background: "var(--border)", margin: "0 4px", flexShrink: 0 }} />
          <IconButton title="Simge durumuna küçült" onClick={() => act(win()?.minimize())}>
            <Minus size={16} />
          </IconButton>
          <IconButton title="Büyüt / geri yükle" width={46} onClick={() => act(win()?.toggleMaximize())}>
            <Square size={13} />
          </IconButton>
          <IconButton danger title="Kapat" width={46} onClick={() => act(win()?.close())}>
            <X size={17} />
          </IconButton>
        </div>
      </div>

      {/* menu bar */}
      <nav
        ref={menuBarRef}
        aria-label="Uygulama menüleri"
        style={{
          height: 28,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 2,
          padding: "0 8px",
          borderTop: "1px solid var(--border)",
          position: "relative",
        }}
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
                onMouseDown={(e) => e.stopPropagation()}
                style={{
                  position: "absolute",
                  top: "calc(100% + 3px)",
                  left: 0,
                  minWidth: 230,
                  maxHeight: "75vh",
                  overflowY: "auto",
                  zIndex: 130,
                  background: "var(--surface)",
                  border: "1px solid var(--border-strong)",
                  borderRadius: 6,
                  boxShadow: "0 10px 32px rgba(0, 0, 0, 0.4)",
                  padding: "4px 0",
                  display: "flex",
                  flexDirection: "column",
                }}
              >
                {menu.items.map((entry, i) =>
                  "separator" in entry ? (
                    <div
                      key={`sep-${i}`}
                      aria-hidden
                      style={{ height: 1, background: "var(--border)", margin: "4px 8px" }}
                    />
                  ) : (
                    <MenuItemButton
                      key={entry.label}
                      item={entry}
                      onRun={() => {
                        setOpenMenu(null);
                        entry.onSelect();
                      }}
                    />
                  ),
                )}
              </div>
            )}
          </div>
        ))}
      </nav>

      {/* create folder/file dialog (Dosya menu) */}
      {createKind && (
        <div
          style={overlayStyle}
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
            aria-label={createKind === "dir" ? "Yeni klasör" : "Yeni dosya"}
            onMouseDown={(e) => e.stopPropagation()}
            style={dialogCardStyle}
          >
            <div style={{ fontSize: 14, fontWeight: 600, color: "var(--text-strong)" }}>
              {createKind === "dir" ? "Yeni klasör" : "Yeni dosya"}
            </div>
            {workspace && (
              <div
                title={workspace}
                style={{
                  fontSize: 11.5,
                  color: "var(--faint)",
                  wordBreak: "break-all",
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                }}
              >
                Açık klasörün kökünde: {workspace}
              </div>
            )}
            <input
              ref={createInputRef}
              value={createName}
              aria-label={createKind === "dir" ? "Klasör adı" : "Dosya adı"}
              placeholder={createKind === "dir" ? "Klasör adı" : "yeni.uw"}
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
              style={{
                height: 30,
                padding: "0 8px",
                background: "var(--input-bg)",
                border: "1px solid var(--input-border)",
                borderRadius: 4,
                color: "var(--text)",
                fontSize: 13,
                outline: "none",
                userSelect: "text",
              }}
            />
            {createError && (
              <div role="alert" style={{ fontSize: 12, lineHeight: 1.5, color: "var(--error)", wordBreak: "break-word" }}>
                {createError}
              </div>
            )}
            <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 2 }}>
              <button
                type="button"
                style={secondaryBtnStyle}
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
                style={{ ...primaryBtnStyle, opacity: creating ? 0.6 : 1, cursor: creating ? "wait" : "pointer" }}
                disabled={creating}
                onClick={() => void submitCreate()}
              >
                {creating ? "Oluşturuluyor…" : "Oluştur"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* help dialogs */}
      {helpDialog && (
        <div
          style={overlayStyle}
          onDoubleClick={(e) => e.stopPropagation()}
          onMouseDown={(e) => {
            e.stopPropagation();
            if (e.target === e.currentTarget) setHelpDialog(null);
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-label={helpDialog === "shortcuts" ? "Kısayollar" : "UW Studio hakkında"}
            onMouseDown={(e) => e.stopPropagation()}
            style={dialogCardStyle}
          >
            {helpDialog === "shortcuts" ? (
              <>
                <div style={{ fontSize: 14, fontWeight: 600, color: "var(--text-strong)" }}>Kısayollar</div>
                <div style={{ display: "flex", flexDirection: "column", gap: 7, fontSize: 12.5, color: "var(--text)" }}>
                  <span>
                    <kbd>Ctrl+K</kbd> veya <kbd>Ctrl+Shift+P</kbd> — komut paletini aç/kapat
                  </span>
                  <span>
                    <kbd>Ctrl+B</kbd> — Gezgin kenar çubuğunu aç/kapat
                  </span>
                  <span>
                    <kbd>Ctrl+Shift+F</kbd> — Referanslar (projede ara) panelini aç
                  </span>
                  <span>
                    <kbd>Ctrl+Shift+B</kbd> — projeyi derle (uw build)
                  </span>
                  <span>
                    <kbd>Esc</kbd> — komut paletini, menüyü ya da bu pencereyi kapatır
                  </span>
                  <span>
                    <kbd>Enter</kbd> / <kbd>Esc</kbd> — Gezgin'de yeni öğe oluşturur / vazgeçer
                  </span>
                </div>
              </>
            ) : (
              <>
                <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                  <img
                    src={sealUrl}
                    alt="UW"
                    width={30}
                    height={30}
                    style={{ borderRadius: "50%", objectFit: "cover", boxShadow: "0 0 0 1px var(--border-strong)" }}
                  />
                  <div>
                    <div style={{ fontSize: 14, fontWeight: 600, color: "var(--text-strong)" }}>UW Studio</div>
                    <div style={{ fontSize: 11.5, color: "var(--muted)" }}>Sürüm {pkg.version}</div>
                  </div>
                </div>
                <p style={{ margin: 0, fontSize: 12.5, lineHeight: 1.55, color: "var(--muted)" }}>
                  Warband modları için kod, akış, decompile çıktısı ve kayıtları tek pencerede düzenleme
                  ortamı. Dosyalarınız bilgisayarınızda kalır.
                </p>
              </>
            )}
            <div style={{ display: "flex", justifyContent: "flex-end", marginTop: 2 }}>
              <button type="button" style={primaryBtnStyle} onClick={() => setHelpDialog(null)} autoFocus>
                Kapat
              </button>
            </div>
          </div>
        </div>
      )}
    </header>
  );
}
