// UW Studio command palette + quick open + keybinding editor.
//
// One overlay, three visible modes (VS Code layout):
//   • Komutlar  (Ctrl+Shift+P / Ctrl+K / F1) — every shell action and every
//     panel from the single registry, grouped, with current chords.
//   • Dosyalar  (Ctrl+P) — fuzzy quick open over workspace files, open editor
//     tabs and recent files; supports `path:line`; typing `>` jumps to
//     commands and `#` jumps to record search.
//   • Kayıtlar  — fuzzy search across project records (table · id + fields);
//     selecting opens the record's source file at its line.
// The "keybindings" mode is still accepted for App.tsx compatibility but
// redirects to the Settings dialog's Kısayollar tab (editor moved in S01b).

import { useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "cmdk";
import {
  Eye,
  FileSearch,
  FolderOpen,
  Keyboard,
  LayoutGrid,
  Play,
  Settings,
  Undo2,
  type LucideIcon,
} from "lucide-react";
import { api, inTauri, type FileEntry, type TableRecord } from "../api";
import { chordFromEvent, type CommandCategoryId, type CommandDef, type KeybindingsController } from "../keybindings";
import { requestOpenSettings } from "../lib/commands";
import { panelByKind } from "../lib/panels";
import { baseName } from "../lib/paths";
import { useStudio } from "../store";

export type PaletteMode = "commands" | "files" | "records" | "keybindings";

export interface PaletteCommand extends CommandDef {
  /** Current chords after user overrides (normalized). */
  keys: string[];
  enabled: boolean;
  hint?: string;
  active?: boolean;
}

const MODE_TABS: readonly { id: PaletteMode; label: string }[] = [
  { id: "commands", label: "Komutlar" },
  { id: "files", label: "Dosyalar" },
  { id: "records", label: "Kayıtlar" },
];

const CATEGORY_ICONS: Record<CommandCategoryId, LucideIcon> = {
  proje: FolderOpen,
  calistir: Play,
  dosya: FileSearch,
  duzenle: Undo2,
  gorunum: Eye,
  panel: LayoutGrid,
  ayarlar: Settings,
  yardim: Keyboard,
};

const RECENT_FILES_KEY = "uw-quickopen-recent-files";
const RECENT_FILES_MAX = 12;
const MAX_RESULTS = 80;

const ellipsis: CSSProperties = {
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
  minWidth: 0,
};

const iconStyle: CSSProperties = { flexShrink: 0, color: "var(--muted)" };

// ---------------------------------------------------------------------------
// Pure helpers: fuzzy matching, recent files, workspace paths
// ---------------------------------------------------------------------------

function matchToken(token: string, text: string): number | null {
  let ti = 0;
  let prev = -2;
  let score = 0;
  for (let qi = 0; qi < token.length; qi++) {
    const ch = token[qi];
    let found = -1;
    while (ti < text.length) {
      if (text[ti] === ch) {
        found = ti;
        break;
      }
      ti++;
    }
    if (found < 0) return null;
    if (found === prev + 1) score += 5;
    else score += 1;
    if (found === 0) score += 6;
    else {
      const before = text[found - 1];
      if (before === "/" || before === "\\" || before === "_" || before === "-" || before === "." || before === " ") {
        score += 4;
      }
    }
    prev = found;
    ti = found + 1;
  }
  return score;
}

/** Subsequence fuzzy score: every whitespace token must match; null = no match. */
export function fuzzyScore(query: string, text: string): number | null {
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  const t = text.toLowerCase();
  let total = 0;
  for (const token of q.split(/\s+/)) {
    const s = matchToken(token, t);
    if (s === null) return null;
    total += s;
  }
  return total;
}

function splitLineQuery(raw: string): { query: string; line?: number } {
  const trimmed = raw.trim();
  const m = /^(.*?):(\d+)$/.exec(trimmed);
  if (m && m[1].trim().length > 0) {
    const line = Number(m[2]);
    if (Number.isFinite(line) && line > 0) return { query: m[1].trim(), line };
  }
  return { query: trimmed };
}

function relativeToWorkspace(path: string, workspace: string | null): string {
  const normP = path.replace(/\\/g, "/");
  if (!workspace) return normP;
  const normW = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
  if (normP.toLowerCase().startsWith(`${normW.toLowerCase()}/`)) {
    return normP.slice(normW.length + 1);
  }
  return normP;
}

function resolveProjectFile(file: string, workspace: string | null): string {
  const norm = file.trim().replace(/\\/g, "/");
  if (norm === "" || !workspace) return norm;
  if (/^[a-zA-Z]:\//.test(norm) || norm.startsWith("/")) return norm;
  const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
  return norm.startsWith("./") ? `${ws}/${norm.slice(2)}` : `${ws}/${norm}`;
}

function pathKey(path: string): string {
  return path.replace(/\\/g, "/").toLowerCase();
}

function loadRecentFiles(): string[] {
  try {
    const raw = window.localStorage.getItem(RECENT_FILES_KEY);
    if (!raw) return [];
    const arr = JSON.parse(raw) as unknown;
    if (!Array.isArray(arr)) return [];
    const seen = new Set<string>();
    const out: string[] = [];
    for (const item of arr) {
      if (typeof item !== "string") continue;
      const path = item.trim();
      if (!path) continue;
      const key = pathKey(path);
      if (seen.has(key)) continue;
      seen.add(key);
      out.push(path);
      if (out.length >= RECENT_FILES_MAX) break;
    }
    return out;
  } catch {
    return [];
  }
}

function rememberRecentFile(path: string): string[] {
  const key = pathKey(path);
  const next = [path, ...loadRecentFiles().filter((p) => pathKey(p) !== key)].slice(0, RECENT_FILES_MAX);
  try {
    window.localStorage.setItem(RECENT_FILES_KEY, JSON.stringify(next));
  } catch {
    /* storage unavailable: recents still work for this session via state */
  }
  return next;
}

interface FileCandidate {
  path: string;
  rel: string;
  open: boolean;
  recent: boolean;
}

function rankFiles(candidates: readonly FileCandidate[], rawQuery: string): Array<{ item: FileCandidate; line?: number }> {
  const { query, line } = splitLineQuery(rawQuery);
  if (!query) {
    return candidates.slice(0, MAX_RESULTS).map((item) => ({ item, line }));
  }
  const scored: Array<{ item: FileCandidate; score: number }> = [];
  for (const item of candidates) {
    const relScore = fuzzyScore(query, item.rel);
    const baseScore = fuzzyScore(query, baseName(item.rel));
    if (relScore === null && baseScore === null) continue;
    const score =
      (relScore ?? -100) +
      (baseScore !== null ? baseScore + 25 : 0) +
      (item.open ? 2 : 0) +
      (item.recent ? 1 : 0);
    scored.push({ item, score });
  }
  scored.sort(
    (a, b) =>
      b.score - a.score ||
      a.item.rel.length - b.item.rel.length ||
      a.item.rel.localeCompare(b.item.rel),
  );
  return scored.slice(0, MAX_RESULTS).map(({ item }) => ({ item, line }));
}

interface FlatRecord {
  table: string;
  rec: TableRecord;
  searchText: string;
}

function recordFieldSummary(rec: TableRecord): string {
  const parts: string[] = [];
  for (const field of rec.fields) {
    let valueText: string;
    if (typeof field.value === "string") valueText = field.value;
    else if (typeof field.value === "number" || typeof field.value === "boolean") valueText = String(field.value);
    else valueText = field.text;
    if (!valueText) continue;
    parts.push(`${field.name} ${valueText}`);
  }
  return parts.join(" ");
}

// ---------------------------------------------------------------------------
// Component
// ---------------------------------------------------------------------------

export default function CommandPalette({
  open,
  mode,
  onClose,
  onModeChange,
  onRunCommand,
  commands,
  paletteChordKeys,
  quickOpenChordKeys,
}: {
  open: boolean;
  mode: PaletteMode;
  onClose: () => void;
  onModeChange: (mode: PaletteMode) => void;
  onRunCommand: (id: string) => void;
  commands: PaletteCommand[];
  keybindings: KeybindingsController;
  /** Current chords of view.commandPalette (switch/toggle inside the overlay). */
  paletteChordKeys: string[];
  /** Current chords of view.quickOpen (switch/toggle inside the overlay). */
  quickOpenChordKeys: string[];
}) {
  const { workspace, dock, openEditor } = useStudio();
  const [query, setQuery] = useState("");
  const [recentFiles, setRecentFiles] = useState<string[]>(() => loadRecentFiles());

  // File quick-open state (fresh per open; workspace changes cancel stale loads).
  const [filesFor, setFilesFor] = useState<{ workspace: string; entries: FileEntry[]; truncated: boolean } | null>(null);
  const [filesLoading, setFilesLoading] = useState(false);
  const [filesError, setFilesError] = useState<string | null>(null);

  // Record quick-open state.
  const [recordsFor, setRecordsFor] = useState<{ workspace: string; rows: FlatRecord[]; truncated: boolean } | null>(null);
  const [recordsLoading, setRecordsLoading] = useState(false);
  const [recordsError, setRecordsError] = useState<string | null>(null);

  const inputRef = useRef<HTMLInputElement | null>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);

  // Restore focus to the previously focused element when the palette closes.
  useEffect(() => {
    if (!open) return;
    prevFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    return () => {
      const prev = prevFocusRef.current;
      if (prev && prev.isConnected) prev.focus();
      prevFocusRef.current = null;
    };
  }, [open]);

  // Focus the input whenever the palette opens or switches mode.
  useEffect(() => {
    if (!open) return;
    const t = window.setTimeout(() => inputRef.current?.focus(), 0);
    return () => window.clearTimeout(t);
  }, [open, mode]);

  // Reset transient state on open/mode change.
  useEffect(() => {
    if (!open) return;
    setQuery("");
    setRecentFiles(loadRecentFiles());
  }, [open, mode]);

  // The keybinding editor lives in the Settings dialog; kept as a redirect
  // so legacy App.tsx command handlers still land on the right tab.
  useEffect(() => {
    if (!open || mode !== "keybindings") return;
    requestOpenSettings("shortcuts");
    onClose();
  }, [open, mode, onClose]);

  // Load workspace files for the Files tab.
  useEffect(() => {
    if (!open || mode !== "files") return;
    if (!inTauri || !workspace) {
      setFilesFor(null);
      setFilesLoading(false);
      setFilesError(null);
      return;
    }
    let cancelled = false;
    setFilesLoading(true);
    setFilesError(null);
    setFilesFor(null);
    api
      .listFiles(workspace)
      .then((res) => {
        if (cancelled) return;
        const entries = res.entries
          .filter((e) => e.kind === "file")
          .slice()
          .sort((a, b) => a.rel.localeCompare(b.rel, "tr"));
        setFilesFor({ workspace, entries, truncated: res.truncated });
      })
      .catch((e) => {
        if (!cancelled) {
          setFilesFor(null);
          setFilesError(e instanceof Error ? e.message : String(e));
        }
      })
      .finally(() => {
        if (!cancelled) setFilesLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open, mode, workspace]);

  // Load project records for the Records tab.
  useEffect(() => {
    if (!open || mode !== "records") return;
    if (!inTauri || !workspace) {
      setRecordsFor(null);
      setRecordsLoading(false);
      setRecordsError(null);
      return;
    }
    let cancelled = false;
    setRecordsLoading(true);
    setRecordsError(null);
    setRecordsFor(null);
    api
      .tableProjectRecords(workspace)
      .then((res) => {
        if (cancelled) return;
        const rows: FlatRecord[] = [];
        for (const [table, list] of Object.entries(res.tables)) {
          for (const rec of list) {
            const searchText = `${table} ${rec.kind} ${rec.id} ${rec.mode} ${rec.file} ${rec.like ?? ""} ${recordFieldSummary(rec)}`;
            rows.push({ table, rec, searchText });
          }
        }
        setRecordsFor({ workspace, rows, truncated: res.truncated });
      })
      .catch((e) => {
        if (!cancelled) {
          setRecordsFor(null);
          setRecordsError(e instanceof Error ? e.message : String(e));
        }
      })
      .finally(() => {
        if (!cancelled) setRecordsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open, mode, workspace]);

  // Palette key handling: Escape closes, palette/quick-open chords switch or
  // toggle modes (and never leak to the shell while the overlay is open).
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.isComposing) return;
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onClose();
        return;
      }
      if (e.repeat) return;
      const chord = chordFromEvent(e);
      if (!chord) return;
      if (paletteChordKeys.includes(chord)) {
        e.preventDefault();
        e.stopPropagation();
        if (mode === "commands") onClose();
        else onModeChange("commands");
        return;
      }
      if (quickOpenChordKeys.includes(chord)) {
        e.preventDefault();
        e.stopPropagation();
        if (mode === "files") onClose();
        else onModeChange("files");
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [open, mode, onClose, onModeChange, paletteChordKeys, quickOpenChordKeys]);

  // Group commands for the xy lists.
  const commandGroups = useMemo(() => {
    const map = new Map<string, { heading: string; order: number; items: PaletteCommand[] }>();
    for (const c of commands) {
      let entry = map.get(c.group);
      if (!entry) {
        entry = { heading: c.group, order: c.groupOrder, items: [] };
        map.set(c.group, entry);
      }
      entry.items.push(c);
    }
    return [...map.values()].sort((a, b) => a.order - b.order);
  }, [commands]);

  // File candidates: open editor tabs, recent files, then workspace files.
  const fileCandidates = useMemo<FileCandidate[]>(() => {
    if (!open) return [];
    const map = new Map<string, FileCandidate>();
    const add = (path: string, rel: string, flags: { open?: boolean; recent?: boolean }) => {
      const key = pathKey(path);
      const existing = map.get(key);
      if (existing) {
        if (flags.open) existing.open = true;
        if (flags.recent) existing.recent = true;
      } else {
        map.set(key, { path, rel, open: Boolean(flags.open), recent: Boolean(flags.recent) });
      }
    };
    try {
      const rawDock = dock as unknown as {
        panels?: Array<{ id?: string; params?: Record<string, unknown> }>;
      } | null;
      for (const panel of rawDock?.panels ?? []) {
        const p = panel?.params?.path;
        if (typeof p === "string" && p && typeof panel.id === "string" && panel.id.startsWith("editor:")) {
          add(p, relativeToWorkspace(p, workspace), { open: true });
        }
      }
    } catch {
      /* dock not mounted yet */
    }
    for (const p of recentFiles) {
      add(p, relativeToWorkspace(p, workspace), { recent: true });
    }
    if (filesFor && filesFor.workspace === workspace) {
      for (const entry of filesFor.entries) {
        add(entry.path, entry.rel.replace(/\\/g, "/"), {});
      }
    }
    return [...map.values()];
  }, [open, dock, workspace, recentFiles, filesFor]);

  const rankedFiles = useMemo(() => {
    if (mode !== "files") return [];
    return rankFiles(fileCandidates, query);
  }, [mode, fileCandidates, query]);

  const rankedRecords = useMemo(() => {
    if (mode !== "records") return { rows: [] as FlatRecord[], total: 0, truncated: false };
    const state = recordsFor && recordsFor.workspace === workspace ? recordsFor : null;
    const rows = state?.rows ?? [];
    const q = query.trim();
    if (!q) return { rows: rows.slice(0, MAX_RESULTS), total: rows.length, truncated: state?.truncated ?? false };
    const scored: Array<{ row: FlatRecord; score: number }> = [];
    for (const row of rows) {
      const s = fuzzyScore(q, row.searchText);
      if (s === null) continue;
      scored.push({ row, score: s });
    }
    scored.sort(
      (a, b) =>
        b.score - a.score ||
        a.row.table.localeCompare(b.row.table) ||
        a.row.rec.id.localeCompare(b.row.rec.id),
    );
    return {
      rows: scored.slice(0, MAX_RESULTS).map((s) => s.row),
      total: scored.length,
      truncated: state?.truncated ?? false,
    };
  }, [mode, recordsFor, workspace, query]);

  if (!open || mode === "keybindings") return null;

  const run = (fn: () => void) => () => {
    try {
      fn();
    } finally {
      onClose();
    }
  };

  const handleSelectCommand = (command: PaletteCommand) => {
    if (!command.enabled) return;
    // Navigation commands keep the palette open in their target mode.
    if (command.id === "view.commandPalette") {
      setQuery("");
      return;
    }
    if (command.id === "view.quickOpen") {
      onModeChange("files");
      return;
    }
    if (command.id === "view.quickRecords") {
      onModeChange("records");
      return;
    }
    if (command.id === "view.editKeybindings" || command.id === "help.shortcuts") {
      requestOpenSettings("shortcuts");
      onClose();
      return;
    }
    try {
      onRunCommand(command.id);
    } finally {
      onClose();
    }
  };

  const handleQueryChange = (next: string) => {
    if (mode === "files" && next.startsWith(">")) {
      setQuery("");
      onModeChange("commands");
      return;
    }
    if (mode === "files" && next.startsWith("#")) {
      setQuery("");
      onModeChange("records");
      return;
    }
    setQuery(next);
  };

  const openFileAt = (path: string, line?: number) => {
    setRecentFiles(rememberRecentFile(path));
    openEditor(path, line);
  };

  const openRecord = (row: FlatRecord) => {
    if (!row.rec.file) return;
    const path = resolveProjectFile(row.rec.file, workspace);
    openFileAt(path, row.rec.line > 0 ? row.rec.line : undefined);
  };

  const dialogLabel =
    mode === "commands" ? "Komut paleti" : mode === "files" ? "Dosya hızlı aç" : "Kayıt arama";

  const placeholder =
    mode === "commands"
      ? "Komut, panel veya tema yazın…"
      : mode === "files"
        ? "Dosya adı veya yolu yazın… ( › komutlar, # kayıtlar)"
        : "Kayıt ara: tablo, kimlik, alan veya dosya…";

  return (
    <div
      className="uw-palette-overlay"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="uw-palette-box" role="dialog" aria-modal="true" aria-label={dialogLabel}>
        <>
            <Command
              key={mode}
              className="uw-cmdk"
              label={dialogLabel}
              shouldFilter={mode === "commands"}
            >
              <div className="uw-cmdk-header">
                <ModeTabs mode={mode} onModeChange={onModeChange} />
                <span style={{ fontSize: "var(--fs-xs)", fontWeight: 400 }}>
                  <kbd>Esc</kbd>
                </span>
              </div>
              {/* cmdk controls the query through CommandInput's value prop
                  (Command's own value is the selected item id). */}
              <CommandInput
                ref={inputRef}
                autoFocus
                placeholder={placeholder}
                {...(mode !== "commands" ? { value: query, onValueChange: handleQueryChange } : {})}
              />
              {mode === "commands" && (
                <CommandList>
                  <CommandEmpty>Eşleşen komut yok.</CommandEmpty>
                  {commandGroups.map((group) => (
                    <CommandGroup key={group.heading} heading={group.heading}>
                      {group.items.map((command) => (
                        <CommandRow key={command.id} command={command} onSelect={() => handleSelectCommand(command)} />
                      ))}
                    </CommandGroup>
                  ))}
                </CommandList>
              )}
              {mode === "files" && (
                <>
                  <CommandList>
                    <CommandEmpty>
                      {filesLoading
                        ? "Dosyalar yükleniyor…"
                        : filesError
                          ? `Dosyalar listelenemedi: ${filesError}`
                          : !inTauri
                            ? "Tarayıcı modunda proje dosyaları taranamaz — masaüstü uygulamasında açın."
                            : !workspace
                              ? "Önce bir klasör açın."
                              : "Eşleşen dosya yok."}
                    </CommandEmpty>
                    {rankedFiles.length > 0 && (
                      <CommandGroup
                        heading={`Dosyalar · ${rankedFiles.length}${filesFor?.truncated ? " (liste kısıtlı)" : ""}`}
                      >
                        {rankedFiles.map(({ item, line }) => {
                          const name = baseName(item.rel);
                          const rel = item.rel.replace(/\\/g, "/");
                          const dir = rel.length > name.length ? rel.slice(0, rel.length - name.length).replace(/\/$/, "") : "";
                          const badges = [
                            item.open ? "açık" : null,
                            item.recent ? "son açılan" : null,
                            line ? `satır ${line}` : null,
                          ].filter(Boolean);
                          return (
                            <CommandItem
                              key={`file:${pathKey(item.path)}`}
                              value={`file:${pathKey(item.path)}`}
                              onSelect={run(() => openFileAt(item.path, line))}
                            >
                              <span style={{ display: "flex", alignItems: "baseline", gap: 6, minWidth: 0, overflow: "hidden" }}>
                                <span style={{ color: "var(--text-strong)", flexShrink: 0 }}>{name}</span>
                                {dir && (
                                  <span style={{ ...ellipsis, color: "var(--muted)", fontSize: "var(--fs-sm)" }}>{dir}</span>
                                )}
                              </span>
                              {badges.length > 0 && <span className="hint" style={{ flexShrink: 0 }}>{badges.join(" · ")}</span>}
                            </CommandItem>
                          );
                        })}
                      </CommandGroup>
                    )}
                  </CommandList>
                  <div style={footerStyle}>
                    <span style={{ ...ellipsis, flex: 1 }}>
                      {filesLoading
                        ? "Dosyalar yükleniyor…"
                        : filesFor
                          ? `${filesFor.entries.length} dosya taranıyor${filesFor.truncated ? " (liste kısıtlı)" : ""}`
                          : recentFiles.length > 0
                            ? `${recentFiles.length} son dosya`
                            : "Hızlı aç: dosya adı veya yolu yazın"}
                    </span>
                    <span style={{ flexShrink: 0 }}>› komutlar · # kayıtlar</span>
                  </div>
                </>
              )}
              {mode === "records" && (
                <>
                  <CommandList>
                    <CommandEmpty>
                      {recordsLoading
                        ? "Kayıtlar yükleniyor…"
                        : recordsError
                          ? `Kayıtlar okunamadı: ${recordsError}`
                          : !inTauri
                            ? "Kayıt araması masaüstü uygulamasında çalışır."
                            : !workspace
                              ? "Önce bir UW projesi klasörü açın."
                              : "Eşleşen kayıt yok."}
                    </CommandEmpty>
                    {rankedRecords.rows.length > 0 && (
                      <CommandGroup
                        heading={`Kayıtlar · ${rankedRecords.total}${rankedRecords.truncated ? " (liste kısıtlı)" : ""}`}
                      >
                        {rankedRecords.rows.map((row) => (
                          <CommandItem
                            key={`record:${row.table}:${row.rec.file}:${row.rec.line}:${row.rec.kind}:${row.rec.id}`}
                            value={`record:${row.table}:${row.rec.id}:${row.rec.file}:${row.rec.line}`}
                            onSelect={run(() => openRecord(row))}
                          >
                            <span style={{ ...ellipsis, color: "var(--text-strong)" }}>
                              {row.table} <span style={{ color: "var(--faint)" }}>·</span> {row.rec.id}
                            </span>
                            <span className="hint" style={{ ...ellipsis, flexShrink: 0, maxWidth: "55%" }}>
                              {row.rec.mode} · {baseName(row.rec.file)}:{row.rec.line}
                            </span>
                          </CommandItem>
                        ))}
                      </CommandGroup>
                    )}
                  </CommandList>
                  <div style={footerStyle}>
                    <span style={{ ...ellipsis, flex: 1 }}>
                      {recordsLoading
                        ? "Kayıtlar yükleniyor…"
                        : recordsFor
                          ? `${recordsFor.rows.length} kayıt${recordsFor.truncated ? " (liste kısıtlı)" : ""} · seçince kaynak satırı açılır`
                          : "Hızlı kayıt araması: tablo, kimlik, alan veya dosya"}
                    </span>
                    <span style={{ flexShrink: 0 }}>tüm tablolar</span>
                  </div>
                </>
              )}
            </Command>
          </>
      </div>
    </div>
  );
}

const footerStyle: CSSProperties = {
  display: "flex",
  alignItems: "center",
  justifyContent: "space-between",
  gap: 10,
  padding: "5px 12px",
  borderTop: "1px solid var(--border)",
  background: "var(--toolbar-bg)",
  fontSize: "var(--fs-xs)",
  color: "var(--muted)",
};

function ModeTabs({ mode, onModeChange }: { mode: PaletteMode; onModeChange: (mode: PaletteMode) => void }) {
  return (
    <div role="tablist" aria-label="Palet modu" style={{ display: "flex", alignItems: "center", gap: 2 }}>
      {MODE_TABS.map((tab) => {
        const active = tab.id === mode;
        return (
          <button
            key={tab.id}
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => {
              if (!active) onModeChange(tab.id);
            }}
            style={{
              border: "none",
              borderBottom: active ? "2px solid var(--accent)" : "2px solid transparent",
              background: active ? "var(--surface-hover)" : "transparent",
              color: active ? "var(--text-strong)" : "var(--muted)",
              fontSize: "var(--fs-sm)",
              fontWeight: active ? 600 : 400,
              padding: "3px 8px 2px",
              cursor: active ? "default" : "pointer",
              borderRadius: 0,
            }}
          >
            {tab.label}
          </button>
        );
      })}
    </div>
  );
}

function CommandRow({ command, onSelect }: { command: PaletteCommand; onSelect: () => void }) {
  const Icon = command.panelKind
    ? panelByKind(command.panelKind)?.icon ?? CATEGORY_ICONS[command.category]
    : CATEGORY_ICONS[command.category];
  const value = `${command.title} ${command.group} ${command.keywords.join(" ")} ${command.id}`;
  return (
    <CommandItem
      value={value}
      disabled={!command.enabled}
      onSelect={onSelect}
      style={{ opacity: command.enabled ? 1 : 0.55 }}
    >
      <span style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0, overflow: "hidden" }}>
        <Icon size={13} strokeWidth={1.7} style={iconStyle} />
        <span style={ellipsis}>{command.title}</span>
        {command.active && (
          <span aria-label="etkin" title="etkin" style={{ color: "var(--accent)", fontSize: "var(--fs-xs)", flexShrink: 0 }}>
            ●
          </span>
        )}
      </span>
      <span style={{ display: "flex", alignItems: "center", gap: 6, flexShrink: 0 }}>
        {command.hint && <span className="hint">{command.hint}</span>}
        {command.keys.map((chord) => (
          <kbd key={chord}>{chord}</kbd>
        ))}
      </span>
    </CommandItem>
  );
}
