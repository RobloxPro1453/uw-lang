// Ctrl+K / Ctrl+Shift+P Minimalist Command Palette with direct Theme & Settings access.

import { useEffect, useRef } from "react";
import { Command, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList } from "cmdk";
import { inTauri } from "../api";
import { MODDER_DOMAINS } from "../lib/domains";
import { useStudio } from "../store";

function CmdItem({
  value,
  label,
  hint,
  onSelect,
}: {
  value: string;
  label: string;
  hint?: string;
  onSelect: () => void;
}) {
  return (
    <CommandItem value={value} onSelect={onSelect}>
      <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{label}</span>
      {hint && <span className="hint">{hint}</span>}
    </CommandItem>
  );
}

export default function CommandPalette({
  open,
  onClose,
  onOpenSettings,
}: {
  open: boolean;
  onClose: () => void;
  onOpenSettings: () => void;
}) {
  const { workspace, workspaceMode, jobLabel, openFolderDialog, runDecompile, runCheck, runBuild, openPanel, themePref, setTheme } =
    useStudio();
  const jobHint = !inTauri
    ? "masaüstü"
    : jobLabel !== null
      ? `çalışıyor: ${jobLabel}`
      : !workspace
        ? "klasör yok"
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
          <div className="uw-cmdk-header">
            <span>Komut Paleti</span>
            <span style={{ fontSize: 10.5, fontWeight: 400 }}>
              <kbd>Esc</kbd>
            </span>
          </div>
          <CommandInput ref={inputRef} autoFocus placeholder="Araç, panel, tema veya komut yazın…" />
          <CommandList>
            <CommandEmpty>Eşleşen sonuç yok.</CommandEmpty>

            <CommandGroup heading="Proje">
              <CmdItem value="Klasör aç" label="Klasör Aç…" onSelect={run(() => void openFolderDialog())} />
              <CmdItem
                value="Başlangıç yeni proje"
                label="Başlangıç / Yeni Proje"
                onSelect={run(() => openPanel("welcome", { title: "Başlangıç" }))}
              />
              {workspaceMode !== "decompile" && workspaceMode !== "compiled" && (
                <>
                  <CmdItem value="Kontrol et uw check" label="Kontrol Et (uw check)" hint={jobHint} onSelect={run(() => void runCheck())} />
                  <CmdItem value="Derle uw build" label="Derle (uw build)" hint={jobHint ?? "Ctrl+Shift+B"} onSelect={run(() => void runBuild())} />
                </>
              )}
              {workspaceMode !== "uw" && (
                <CmdItem value="Decompile çalıştır uw decompile" label="Decompile Et" hint={jobHint} onSelect={run(() => void runDecompile())} />
              )}
            </CommandGroup>

            {MODDER_DOMAINS.map((domain) => (
              <CommandGroup key={domain.id} heading={domain.label}>
                {domain.tools.map((t) => (
                  <CmdItem
                    key={t.kind}
                    value={`${domain.label} ${t.label} ${t.panelTitle} ${t.kind}`}
                    label={t.panelTitle}
                    hint={domain.label}
                    onSelect={run(() => openPanel(t.kind, { title: t.panelTitle }))}
                  />
                ))}
              </CommandGroup>
            ))}

            <CommandGroup heading="Ayarlar ve Tema">
              <CmdItem value="Ayarlar tema seçimi" label="Ayarlar ve Tema Seçimi…" onSelect={run(onOpenSettings)} />
              <CmdItem
                value="Tema Koyu dark"
                label="Tema: Koyu"
                hint={themePref === "dark" ? "aktif" : undefined}
                onSelect={run(() => setTheme("dark"))}
              />
              <CmdItem
                value="Tema Açık light"
                label="Tema: Açık"
                hint={themePref === "light" ? "aktif" : undefined}
                onSelect={run(() => setTheme("light"))}
              />
              <CmdItem
                value="Tema UWLang warband ortaçağ parşömen"
                label="Tema: UWLang"
                hint={themePref === "warband" ? "aktif" : undefined}
                onSelect={run(() => setTheme("warband"))}
              />
              <CmdItem
                value="Tema Sistem otomatik system"
                label="Tema: Sistem"
                hint={themePref === "system" ? "aktif" : undefined}
                onSelect={run(() => setTheme("system"))}
              />
              <CmdItem value="Sorunlar" label="Sorunlar" onSelect={run(() => openPanel("problems", { title: "Sorunlar" }))} />
              <CmdItem value="Konsol" label="Konsol" onSelect={run(() => openPanel("console", { title: "Konsol" }))} />
            </CommandGroup>
          </CommandList>
        </Command>
      </div>
    </div>
  );
}
