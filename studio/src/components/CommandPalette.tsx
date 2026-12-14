// Ctrl+K / Ctrl+Shift+P command palette (cmdk). Overlay click or Escape
// closes; every item runs its store action and then closes.
// Panel entries come from the single registry (lib/panels.ts) grouped by workflow.

import { useEffect, useRef } from "react";
import { Command, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList } from "cmdk";
import { FolderOpen, Hammer, Layers, Play, Sparkles, Sun, type LucideIcon } from "lucide-react";
import { inTauri } from "../api";
import { PANEL_CATEGORIES, panelsByCategory } from "../lib/panels";
import { useStudio } from "../store";

function CmdItem({
  value,
  icon: Icon,
  label,
  hint,
  onSelect,
}: {
  value: string;
  icon: LucideIcon;
  label: string;
  hint?: string;
  onSelect: () => void;
}) {
  return (
    <CommandItem value={value} onSelect={onSelect}>
      <span style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}>
        <Icon size={14} style={{ flexShrink: 0 }} />
        <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{label}</span>
      </span>
      {hint && <span className="hint">{hint}</span>}
    </CommandItem>
  );
}

export default function CommandPalette({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { workspace, workspaceMode, jobLabel, openFolderDialog, runDecompile, runCheck, runBuild, openPanel, openPhoto, theme, setTheme } =
    useStudio();
  const jobHint = !inTauri
    ? "tarayıcıda çalışmaz"
    : jobLabel !== null
      ? `çalışıyor: ${jobLabel}`
      : !workspace
        ? "önce klasör açın"
        : undefined;
  const inputRef = useRef<HTMLInputElement | null>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!open) return;
    prevFocusRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const t = window.setTimeout(() => inputRef.current?.focus(), 0);
    return () => {
      window.clearTimeout(t);
      const prev = prevFocusRef.current;
      if (prev && prev.isConnected) prev.focus();
      prevFocusRef.current = null;
    };
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [open, onClose]);

  if (!open) return null;

  const run = (fn: () => void) => () => {
    try {
      fn();
    } finally {
      onClose();
    }
  };

  return (
    <div
      className="uw-palette-overlay"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="uw-palette-box" role="dialog" aria-modal="true" aria-label="Komut paleti">
        <Command className="uw-cmdk" label="Komutlar">
          <CommandInput ref={inputRef} autoFocus placeholder="Araç, panel veya komut ara…" />
          <CommandList>
            <CommandEmpty>Sonuç yok</CommandEmpty>

            <CommandGroup heading="Dosya ve Proje">
              <CmdItem value="Klasör aç" icon={FolderOpen} label="Klasör aç" onSelect={run(() => void openFolderDialog())} />
              <CmdItem
                value="Boş proje oluştur hoş geldin"
                icon={Sparkles}
                label="Boş proje oluştur"
                hint="hoş geldin"
                onSelect={run(() => openPanel("welcome", { title: "Hoş geldin" }))}
              />
              {workspaceMode !== "decompile" && workspaceMode !== "compiled" && (
                <>
                  <CmdItem value="Kontrol et uw check" icon={Play} label="Kontrol et (uw check)" hint={jobHint} onSelect={run(() => void runCheck())} />
                  <CmdItem value="Derle uw build" icon={Hammer} label="Derle (uw build)" hint={jobHint} onSelect={run(() => void runBuild())} />
                </>
              )}
              {workspaceMode !== "uw" && (
                <CmdItem value="Decompile çalıştır uw decompile" icon={Layers} label="Decompile çalıştır" hint={jobHint ?? "uw decompile"} onSelect={run(() => void runDecompile())} />
              )}
            </CommandGroup>

            {PANEL_CATEGORIES.map((cat) => {
              const items = panelsByCategory(cat.id);
              if (items.length === 0) return null;
              return (
                <CommandGroup key={cat.id} heading={cat.label}>
                  {items.map((p) => (
                    <CmdItem
                      key={p.kind}
                      value={`${p.title} ${p.label} ${p.hint}`}
                      icon={p.icon}
                      label={p.title}
                      hint={p.hint}
                      onSelect={run(() => {
                        if (p.kind === "photo") openPhoto();
                        else openPanel(p.kind, { title: p.title });
                      })}
                    />
                  ))}
                </CommandGroup>
              );
            })}

            <CommandGroup heading="Görünüm">
              <CmdItem
                value="Hoş geldin ekranı"
                icon={Sparkles}
                label="Hoş geldin ekranı"
                onSelect={run(() => openPanel("welcome", { title: "Hoş geldin" }))}
              />
              <CmdItem
                value="Flow demosunu aç"
                icon={Sparkles}
                label="Flow demosunu aç"
                hint="demo"
                onSelect={run(() => openPanel("flow", { title: "Flow", params: { demo: true } }))}
              />
              <CmdItem
                value="Temayı değiştir koyu açık"
                icon={Sun}
                label="Temayı değiştir"
                hint={theme === "dark" ? "koyu" : "açık"}
                onSelect={run(() => setTheme(theme === "dark" ? "light" : "dark"))}
              />
            </CommandGroup>
          </CommandList>
        </Command>
      </div>
    </div>
  );
}
