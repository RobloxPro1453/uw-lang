// Ctrl+K / Ctrl+Shift+P command palette (cmdk). Overlay click or Escape
// closes; every item runs its store action and then closes.

import { useEffect, useRef } from "react";
import { Command, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList } from "cmdk";
import {
  Anvil,
  BookOpen,
  Box,
  Boxes,
  Bug,
  ClipboardCheck,
  Eye,
  FlaskConical,
  FolderOpen,
  Gauge,
  GraduationCap,
  Hammer,
  Image as ImageIcon,
  Languages,
  Layers,
  Map as MapIcon,
  MessageSquare,
  Package,
  Play,
  Search,
  Shapes,
  Sparkles,
  Table,
  Sun,
  Terminal,
  User,
  Users,
  Workflow,
  type LucideIcon,
} from "lucide-react";
import { inTauri } from "../api";
import { PHOTO_PANEL_HIDDEN, useStudio } from "../store";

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
  const { workspace, jobLabel, openFolderDialog, runDecompile, runCheck, runBuild, openPanel, theme, setTheme } =
    useStudio();
  // Same reason ladder as the welcome cards (browser -> running job -> no workspace):
  // the run commands show WHY they are inert instead of silently no-op'ing.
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
      // Kronolojik: kapanışta odağı geldiği elemana geri ver.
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
        // Capture phase: also stop App's bubble-phase Esc handler, which
        // would otherwise exit photo mode on the same keypress.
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
          <CommandInput ref={inputRef} autoFocus placeholder="Bir komut yazın..." />
          <CommandList>
            <CommandEmpty>Sonuç yok</CommandEmpty>

            <CommandGroup heading="Dosya">
              <CmdItem value="Klasör aç" icon={FolderOpen} label="Klasör aç" onSelect={run(() => void openFolderDialog())} />
              <CmdItem
                value="Boş proje oluştur"
                icon={Sparkles}
                label="Boş proje oluştur"
                hint="hoş geldin kartı"
                onSelect={run(() => openPanel("welcome", { title: "Hoş geldin" }))}
              />
            </CommandGroup>

            <CommandGroup heading="Çalıştır">
              <CmdItem value="Decompile çalıştır" icon={Layers} label="Decompile çalıştır" hint={jobHint ?? "uw decompile"} onSelect={run(() => void runDecompile())} />
              <CmdItem value="Kontrol et (uw check)" icon={Play} label="Kontrol et (uw check)" hint={jobHint} onSelect={run(() => void runCheck())} />
              <CmdItem value="Derle (uw build)" icon={Hammer} label="Derle (uw build)" hint={jobHint} onSelect={run(() => void runBuild())} />
            </CommandGroup>

            <CommandGroup heading="Paneller">
              <CmdItem value="Flow panelini aç" icon={Workflow} label="Flow panelini aç" onSelect={run(() => openPanel("flow", { title: "Flow" }))} />
              <CmdItem value="Flow demosunu aç" icon={Sparkles} label="Flow demosunu aç" hint="demo" onSelect={run(() => openPanel("flow", { title: "Flow", params: { demo: true } }))} />
              <CmdItem value="Decompile panelini aç" icon={Layers} label="Decompile panelini aç" onSelect={run(() => openPanel("decompile", { title: "Decompile" }))} />
              <CmdItem value="Forge (kayıt ızgarası) aç" icon={Anvil} label="Forge (kayıt ızgarası) aç" onSelect={run(() => openPanel("forge", { title: "Forge" }))} />
              {!PHOTO_PANEL_HIDDEN && (
                <CmdItem value="Fotoğraf tezgâhı aç" icon={ImageIcon} label="Fotoğraf tezgâhı aç" onSelect={run(() => openPanel("photo", { title: "Fotoğraf" }))} />
              )}
              <CmdItem value="3B model paneli aç" icon={Box} label="3B model paneli aç" onSelect={run(() => openPanel("model3d", { title: "3B Model" }))} />
              <CmdItem value="Oyna paneli aç" icon={Play} label="Oyna paneli aç" hint="oyun + log" onSelect={run(() => openPanel("play", { title: "Oyna" }))} />
              <CmdItem value="Çeviri paneli aç" icon={Languages} label="Çeviri paneli aç" onSelect={run(() => openPanel("translate", { title: "Çeviri" }))} />
              <CmdItem value="Atlas paneli aç" icon={BookOpen} label="Atlas paneli aç" hint="sözlük" onSelect={run(() => openPanel("atlas", { title: "Atlas" }))} />
              <CmdItem value="Ekip paneli aç" icon={Users} label="Ekip paneli aç" onSelect={run(() => openPanel("team", { title: "Ekip" }))} />
              <CmdItem value="Varlıklar paneli aç" icon={Shapes} label="Varlıklar paneli aç" onSelect={run(() => openPanel("assets", { title: "Varlıklar" }))} />
              <CmdItem value="Kapsam paneli aç" icon={Gauge} label="Kapsam paneli aç" hint="kapsama durumu" onSelect={run(() => openPanel("coverage", { title: "Kapsam" }))} />
              <CmdItem value="Referanslar paneli aç" icon={Search} label="Referanslar paneli aç" hint="nerede kullanılıyor" onSelect={run(() => openPanel("references", { title: "Referanslar" }))} />
              <CmdItem value="Tablo Editörü paneli aç" icon={Table} label="Tablo Editörü paneli aç" hint="kayıtları düzenle" onSelect={run(() => openPanel("tables", { title: "Tablo Editörü" }))} />
              <CmdItem value="Karakter Stüdyosu paneli aç" icon={User} label="Karakter Stüdyosu paneli aç" hint="asker + ekipman" onSelect={run(() => openPanel("character", { title: "Karakter Stüdyosu" }))} />
              <CmdItem value="Diyalog Grafı paneli aç" icon={MessageSquare} label="Diyalog Grafı paneli aç" hint="konuşma akışı" onSelect={run(() => openPanel("dialog", { title: "Diyalog Grafı" }))} />
              <CmdItem value="Harita Editörü paneli aç" icon={MapIcon} label="Harita Editörü paneli aç" hint="parti konumları" onSelect={run(() => openPanel("map", { title: "Harita Editörü" }))} />
              <CmdItem value="Varlık Denetimi paneli aç" icon={ClipboardCheck} label="Varlık Denetimi paneli aç" hint="eksik mesh/doku/ses" onSelect={run(() => openPanel("audit", { title: "Varlık Denetimi" }))} />
              <CmdItem value="Watch paneli aç" icon={Eye} label="Watch paneli aç" hint="otomatik kontrol" onSelect={run(() => openPanel("watch", { title: "Watch" }))} />
              <CmdItem value="Paketleme paneli aç" icon={Package} label="Paketleme paneli aç" hint="yayın zip'i" onSelect={run(() => openPanel("package", { title: "Paketleme" }))} />
              <CmdItem value="Akademi paneli aç" icon={GraduationCap} label="Akademi paneli aç" hint="öğrenme yolu" onSelect={run(() => openPanel("academy", { title: "Akademi" }))} />
              <CmdItem value="Sahne Prop paneli aç" icon={Boxes} label="Sahne / Prop paneli aç" hint="sahne kayıtları" onSelect={run(() => openPanel("sceneprop", { title: "Sahne / Prop" }))} />
              <CmdItem value="Simülasyon paneli aç" icon={FlaskConical} label="Simülasyon paneli aç" hint="betiği Vm'de koş" onSelect={run(() => openPanel("sim", { title: "Simülasyon" }))} />
              <CmdItem value="Sorunlar paneli" icon={Bug} label="Sorunlar paneli" onSelect={run(() => openPanel("problems", { title: "Sorunlar" }))} />
              <CmdItem value="Konsol paneli" icon={Terminal} label="Konsol paneli" onSelect={run(() => openPanel("console", { title: "Konsol" }))} />
              <CmdItem value="Hoş geldin paneli" icon={Sparkles} label="Hoş geldin paneli" onSelect={run(() => openPanel("welcome", { title: "Hoş geldin" }))} />
              <CmdItem
                value="Temayı değiştir"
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
