// Custom window chrome (Tauri decorations=false): drag region, command-center
// button, quick actions and window controls. Window calls are no-ops in a
// plain browser (vite dev) thanks to the inTauri guard.

import { useState, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Hammer, Minus, Moon, Play, Search, Square, Sun, X } from "lucide-react";
import { inTauri } from "../api";
import { useStudio } from "../store";
import sealUrl from "../assets/seal.png";

function baseName(p: string): string {
  return p.split(/[\\/]/).filter(Boolean).pop() ?? p;
}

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

export default function TitleBar({ onOpenPalette }: { onOpenPalette: () => void }) {
  const { workspace, theme, setTheme, runCheck, runBuild } = useStudio();
  const [searchHover, setSearchHover] = useState(false);

  const win = () => (inTauri ? getCurrentWindow() : null);
  const act = (p: Promise<void> | undefined) => {
    void p?.catch((e) => console.error("pencere komutu başarısız:", e));
  };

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
        height: 35,
        flexShrink: 0,
        display: "flex",
        alignItems: "center",
        gap: 10,
        paddingLeft: 10,
        background: "var(--chrome)",
        borderBottom: "1px solid var(--border)",
        position: "relative",
        zIndex: 50,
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
        {workspace && (
          <span
            title={workspace}
            style={{
              color: "var(--muted)",
              fontSize: 12,
              whiteSpace: "nowrap",
              overflow: "hidden",
              textOverflow: "ellipsis",
              maxWidth: "20vw",
            }}
          >
            {baseName(workspace)}
          </span>
        )}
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
      <div style={{ display: "flex", alignItems: "center", flexShrink: 0 }}>
        <IconButton title="Kontrol (uw check)" onClick={() => void runCheck()}>
          <Play size={15} />
        </IconButton>
        <IconButton title="Derle (uw build)" onClick={() => void runBuild()}>
          <Hammer size={15} />
        </IconButton>
        <IconButton
          title={theme === "dark" ? "Açık temaya geç" : "Koyu temaya geç"}
          onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
        >
          {theme === "dark" ? <Sun size={15} /> : <Moon size={15} />}
        </IconButton>
        <span aria-hidden style={{ width: 1, height: 16, background: "var(--border)", margin: "0 6px", flexShrink: 0 }} />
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
    </header>
  );
}
