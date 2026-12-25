// Virtualized VS Code-style File Explorer:
// - Header toolbar (New File, New Folder, Refresh, Collapse All, Hide Sidebar) never clips at any width.
// - Folder-aware file/folder creation: creates inside the selected folder (or parent folder of a selected file).
// - Full keyboard support: Delete (safe confirm + delete), F2 (inline rename), ArrowUp/Down, Enter.
// - Rich adaptive right-click context menu for files, folders, and empty workspace space.
// - 60fps virtual scrolling showing ALL files with zero truncation cap.

import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type DragEvent,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { ask } from "@tauri-apps/plugin-dialog";
import {
  Box,
  Check,
  ChevronDown,
  ChevronRight,
  ChevronsDownUp,
  Copy,
  File,
  FileCode2,
  FileJson2,
  FilePlus2,
  Folder,
  FolderOpen,
  FolderPlus,
  Image as ImageIcon,
  PanelLeftClose,
  Pencil,
  RefreshCw,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { api, inTauri, opener, severityOf, validateCreateName, type FileEntry, type ProjectSearchResult } from "../../api";
import { filterExplorerMine } from "../../lib/pascalDetect";
import { baseName } from "../../lib/paths";
import { EXPLORER_REFRESH_EVENT, type ExplorerRefreshDetail } from "../../lib/workspaceEvents";
import { invalidateUwSymbols } from "../../monacoSetup";
import { normalizePath, useStudio } from "../../store";
import { copyToClipboard, useContextMenu, type ContextMenuEntry } from "../../components/ContextMenu";
import {
  SEPARATE_PROJECT_BADGE,
  folderContainsMainUw,
  isMainUwEntry,
  mainUwAt,
  mainUwDeleteWarning,
  mainUwProtectedMoveWarning,
  moveBoundaryError,
  projectRootOfEntry,
} from "./projectRelations";

const MODEL_EXTS = new Set(["brf", "obj", "gltf", "glb"]);
const IMAGE_EXTS = new Set(["dds", "png", "jpg", "jpeg", "tga", "bmp", "webp", "gif"]);
const CODE_EXTS = new Set([
  "uw", "txt", "md", "rs", "py", "js", "ts", "tsx", "jsx", "css", "html", "xml",
  "csv", "c", "h", "cpp", "hpp", "java", "sh", "yml", "yaml", "ini", "cfg", "log",
]);
const DATA_EXTS = new Set(["json", "toml"]);

const SKIP_DIR_NAMES = new Set([".git", ".svn", ".hg", "node_modules", "target", ".evrim", "__pycache__"]);
// Crash-leftover atomic `slots.lock` temp files (`slots.lock.<pid>.<counter>.new`).
const LOCK_TEMP_FILE = /^slots\.lock\..*\.new$/i;

const ROW_HEIGHT = 24;
const OVERSCAN = 18;

function cleanRel(rel: string): string {
  return rel.replace(/\\/g, "/").replace(/^\/+|\/+$/g, "");
}

function parentRelOf(relClean: string): string {
  const idx = relClean.lastIndexOf("/");
  return idx > 0 ? relClean.slice(0, idx) : "";
}

function joinWorkspacePath(root: string, relClean: string): string {
  const sep = root.includes("\\") ? "\\" : "/";
  const trimmedRoot = root.replace(/[\\/]+$/, "");
  if (!relClean) return trimmedRoot;
  return `${trimmedRoot}${sep}${relClean.replace(/\//g, sep)}`;
}

// `features/a/x.uw` -> `a.x`, `lib/sight.uw` -> `lib.sight` (same form as `import …` in main.uw).
function relToImportPath(rel: string): string {
  const noExt = cleanRel(rel).replace(/\.uw$/i, "");
  const stripped = noExt.startsWith("features/") ? noExt.slice("features/".length) : noExt;
  return stripped.split("/").filter(Boolean).join(".");
}

const headerBtnStyle: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  justifyContent: "center",
  width: 22,
  height: 22,
  padding: 0,
  border: "1px solid transparent",
  borderRadius: 3,
  background: "transparent",
  color: "var(--muted)",
  cursor: "pointer",
  flexShrink: 0,
};

function headerBtnHover(e: MouseEvent<HTMLButtonElement>, on: boolean): void {
  e.currentTarget.style.background = on ? "var(--surface-hover)" : "transparent";
  e.currentTarget.style.color = on ? "var(--text-strong)" : "var(--muted)";
}

function extOf(entry: FileEntry): string {
  const name = entry.name || "";
  const dot = name.lastIndexOf(".");
  if (dot > 0) {
    const fromName = name.slice(dot + 1).toLowerCase();
    if (fromName !== "") return fromName;
  }
  return (entry.ext || "").toLowerCase().replace(/^\./, "").trim();
}

function isHiddenInExplorer(entry: FileEntry): boolean {
  const parts = cleanRel(entry.rel).split("/").filter((p) => p !== "");
  const dirParts = entry.kind === "dir" ? parts : parts.slice(0, -1);
  if (dirParts.some((p) => SKIP_DIR_NAMES.has(p.toLowerCase()))) return true;
  return entry.kind === "file" && LOCK_TEMP_FILE.test(entry.name || "");
}

function foldVariants(s: string): string[] {
  const plain = s.toLowerCase();
  const tr = s.toLocaleLowerCase("tr-TR");
  return plain === tr ? [plain] : [plain, tr];
}

function matchesQuery(haystack: string, queryVariants: string[]): boolean {
  return foldVariants(haystack).some((h) => queryVariants.some((q) => h.includes(q)));
}

function fileIcon(entry: FileEntry): ReactNode {
  const ext = extOf(entry);
  const style: CSSProperties = { flexShrink: 0, color: "var(--muted)" };
  if (CODE_EXTS.has(ext)) return <FileCode2 size={14} strokeWidth={1.6} style={style} />;
  if (MODEL_EXTS.has(ext)) return <Box size={14} strokeWidth={1.6} style={style} />;
  if (IMAGE_EXTS.has(ext)) return <ImageIcon size={14} strokeWidth={1.6} style={style} />;
  if (DATA_EXTS.has(ext)) return <FileJson2 size={14} strokeWidth={1.6} style={style} />;
  return <File size={14} strokeWidth={1.6} style={{ flexShrink: 0, color: "var(--faint)" }} />;
}

async function confirmDialog(message: string): Promise<boolean> {
  if (inTauri) {
    return ask(message, { title: "UW Studio", kind: "warning" });
  }
  return window.confirm(message);
}

function TreeRow({
  depth,
  icon,
  chevron,
  label,
  title,
  badge,
  dirty,
  selected,
  faded,
  top,
  isRenaming,
  renameValue,
  onRenameChange,
  onRenameCommit,
  onRenameCancel,
  onClick,
  onDoubleClick,
  onContextMenu,
  dragEnabled,
  dropTarget,
  onDragStart,
  onDragEnd,
  onDragOver,
  onDragLeave,
  onDrop,
}: {
  depth: number;
  icon: ReactNode;
  chevron?: ReactNode;
  label: string;
  title?: string;
  badge?: string;
  dirty?: boolean;
  selected?: boolean;
  faded?: boolean;
  top: number;
  isRenaming?: boolean;
  renameValue?: string;
  onRenameChange?: (val: string) => void;
  onRenameCommit?: () => void;
  onRenameCancel?: () => void;
  onClick: () => void;
  onDoubleClick?: () => void;
  onContextMenu: (e: MouseEvent<HTMLDivElement>) => void;
  dragEnabled?: boolean;
  dropTarget?: boolean;
  onDragStart?: (e: DragEvent<HTMLDivElement>) => void;
  onDragEnd?: () => void;
  onDragOver?: (e: DragEvent<HTMLDivElement>) => void;
  onDragLeave?: (e: DragEvent<HTMLDivElement>) => void;
  onDrop?: (e: DragEvent<HTMLDivElement>) => void;
}) {
  const [hover, setHover] = useState(false);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!isRenaming) return;
    const el = inputRef.current;
    if (!el) return;
    el.focus();
    const dot = el.value.lastIndexOf(".");
    if (dot > 0) el.setSelectionRange(0, dot);
    else el.select();
  }, [isRenaming]);

  return (
    <div
      role="treeitem"
      aria-selected={selected}
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      onDoubleClick={(e) => {
        e.stopPropagation();
        onDoubleClick?.();
      }}
      onContextMenu={onContextMenu}
      draggable={dragEnabled === true}
      onDragStart={onDragStart}
      onDragEnd={onDragEnd}
      onDragOver={onDragOver}
      onDragLeave={onDragLeave}
      onDrop={onDrop}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      title={title ?? label}
      data-faded={faded ? "true" : undefined}
      style={{
        position: "absolute",
        top,
        left: 0,
        right: 0,
        height: ROW_HEIGHT,
        display: "flex",
        alignItems: "center",
        gap: 5,
        paddingLeft: 8 + depth * 14,
        paddingRight: 8,
        cursor: "pointer",
        background: dropTarget
          ? "var(--list-selected)"
          : selected
            ? "var(--list-selected)"
            : hover
              ? "var(--surface-hover)"
              : "transparent",
        boxShadow: dropTarget ? "inset 0 0 0 1px var(--accent)" : undefined,
        color: selected ? "var(--text-strong)" : "var(--text)",
        opacity: faded ? 0.55 : 1,
        fontSize: "var(--fs-md)",
        userSelect: "none",
        boxSizing: "border-box",
      }}
    >
      {depth > 0 &&
        Array.from({ length: depth }, (_, i) => (
          <span
            key={i}
            aria-hidden
            style={{
              position: "absolute",
              left: 14 + i * 14,
              top: 0,
              bottom: 0,
              width: 1,
              background: "var(--border)",
              opacity: 0.45,
              pointerEvents: "none",
            }}
          />
        ))}
      <span
        style={{
          width: 12,
          height: 12,
          display: "inline-flex",
          alignItems: "center",
          justifyContent: "center",
          color: "var(--faint)",
          flexShrink: 0,
        }}
      >
        {chevron ?? null}
      </span>
      {icon}
      {isRenaming ? (
        <input
          ref={inputRef}
          value={renameValue ?? ""}
          onChange={(e) => onRenameChange?.(e.target.value)}
          onClick={(e) => e.stopPropagation()}
          onDoubleClick={(e) => e.stopPropagation()}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === "Enter") {
              e.preventDefault();
              onRenameCommit?.();
            } else if (e.key === "Escape") {
              e.preventDefault();
              onRenameCancel?.();
            }
          }}
          onBlur={() => onRenameCommit?.()}
          style={{
            flex: 1,
            minWidth: 0,
            height: 20,
            padding: "0 5px",
            fontSize: "var(--fs-md)",
            borderRadius: 2,
            border: "1px solid var(--accent)",
            background: "var(--input-bg)",
            color: "var(--text-strong)",
            outline: "none",
            userSelect: "text",
          }}
        />
      ) : (
        <span
          style={{
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
            flex: 1,
            minWidth: 0,
          }}
        >
          {label}
        </span>
      )}
      {badge && !isRenaming && (
        <span
          title="Kendi main.uw dosyası var; ayrı bir UW projesi"
          style={{
            flexShrink: 0,
            fontSize: "var(--fs-xs)",
            lineHeight: "14px",
            padding: "0 4px",
            borderRadius: 3,
            border: "1px solid var(--border)",
            background: "var(--surface-subtle)",
            color: "var(--muted)",
            whiteSpace: "nowrap",
          }}
        >
          {badge}
        </span>
      )}
      {dirty && !isRenaming && (
        <span
          title="Kaydedilmemiş değişiklikler"
          style={{
            width: 6,
            height: 6,
            borderRadius: "50%",
            background: "var(--warning)",
            flexShrink: 0,
          }}
        />
      )}
    </div>
  );
}

export default function Explorer({
  onCollapseSidebar,
}: {
  onCollapseSidebar?: () => void;
} = {}) {
  const {
    workspace,
    dock,
    openFolderDialog,
    openEditor,
    pushConsole,
    dirtyPaths,
  } = useStudio();
  const { openContextMenu } = useContextMenu();

  const dirtySet = useMemo(() => new Set(dirtyPaths.map(normalizePath)), [dirtyPaths]);
  const [entries, setEntries] = useState<FileEntry[]>([]);
  const [sidebarTab, setSidebarTab] = useState<"files" | "search">("files");
  const [projSearchQuery, setProjSearchQuery] = useState("");
  const [projSearchPart, setProjSearchPart] = useState(true);
  const [projSearchRes, setProjSearchRes] = useState<ProjectSearchResult | null>(null);
  const [projSearchBusy, setProjSearchBusy] = useState(false);
  const [projSearchErr, setProjSearchErr] = useState<string | null>(null);
  const projSearchInputRef = useRef<HTMLInputElement | null>(null);
  const [changedFiles, setChangedFiles] = useState<string[] | null>(null);
  const [scope, setScope] = useState<"mine" | "all">("all");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [collapsedDirs, setCollapsedDirs] = useState<Set<string>>(() => new Set());
  const [selectedRel, setSelectedRel] = useState<string | null>(null);

  const [creating, setCreating] = useState<{ kind: "file" | "dir"; parentRel: string } | null>(null);
  const [createName, setCreateName] = useState("");
  const [createError, setCreateError] = useState<string | null>(null);
  const [createBusy, setCreateBusy] = useState(false);
  const createInputRef = useRef<HTMLInputElement | null>(null);

  const [renamingRel, setRenamingRel] = useState<string | null>(null);
  const [renameValue, setRenameValue] = useState("");
  const renameBusyRef = useRef(false);

  const [refreshTick, setRefreshTick] = useState(0);
  // Separate tick for the compiler check behind the "unimported .uw" hint, so a
  // plain window-focus refresh does not spawn `uw check` every few seconds.
  const [checkTick, setCheckTick] = useState(0);
  const refresh = useCallback(() => {
    setRefreshTick((t) => t + 1);
    setCheckTick((t) => t + 1);
  }, []);
  const [unimportedPaths, setUnimportedPaths] = useState<Set<string>>(() => new Set());

  const dragRelRef = useRef<string | null>(null);
  const [draggingRel, setDraggingRel] = useState<string | null>(null);
  const [dropTargetRel, setDropTargetRel] = useState<string | null>(null);

  useEffect(() => {
    const onKeyDown = (e: globalThis.KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        setSidebarTab("search");
        requestAnimationFrame(() => projSearchInputRef.current?.focus());
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const runProjectSearch = useCallback(
    async (q: string, part: boolean) => {
      if (!workspace || !inTauri) return;
      const trimmed = q.trim();
      if (!trimmed) {
        setProjSearchRes(null);
        setProjSearchErr(null);
        return;
      }
      setProjSearchBusy(true);
      setProjSearchErr(null);
      try {
        const res = await api.findInProject(workspace, trimmed, part);
        setProjSearchRes(res);
      } catch (e) {
        setProjSearchErr(e instanceof Error ? e.message : String(e));
      } finally {
        setProjSearchBusy(false);
      }
    },
    [workspace],
  );

  // Virtual scroll state
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(600);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const update = () => setViewportHeight(el.clientHeight || 600);
    update();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, [workspace]);

  useEffect(() => {
    const onRefresh = (ev: Event) => {
      const detail = (ev as CustomEvent<ExplorerRefreshDetail>).detail;
      if (detail?.expandDir) {
        const clean = cleanRel(detail.expandDir);
        if (clean) {
          const parts = clean.split("/").filter(Boolean);
          setCollapsedDirs((prev) => {
            const next = new Set(prev);
            for (let i = 1; i <= parts.length; i++) {
              next.delete(parts.slice(0, i).join("/"));
            }
            return next;
          });
        }
      }
      if (detail?.refreshSymbols !== false) {
        invalidateUwSymbols();
      }
      setRefreshTick((t) => t + 1);
      setCheckTick((t) => t + 1);
    };
    window.addEventListener(EXPLORER_REFRESH_EVENT, onRefresh);

    // Lightly sync Explorer when returning focus to UW Studio (e.g. files created via CLI/external tools).
    let lastFocusRefresh = 0;
    const onFocus = () => {
      const now = Date.now();
      if (now - lastFocusRefresh < 2500) return;
      lastFocusRefresh = now;
      setRefreshTick((t) => t + 1);
    };
    window.addEventListener("focus", onFocus);

    return () => {
      window.removeEventListener(EXPLORER_REFRESH_EVENT, onRefresh);
      window.removeEventListener("focus", onFocus);
    };
  }, []);

  useEffect(() => {
    if (!creating) return;
    const t = window.setTimeout(() => createInputRef.current?.focus(), 0);
    return () => window.clearTimeout(t);
  }, [creating]);

  useEffect(() => {
    setCollapsedDirs(new Set());
    setSelectedRel(null);
    setCreating(null);
    setCreateName("");
    setCreateError(null);
    setRenamingRel(null);
    setQuery("");
    setScrollTop(0);
    dragRelRef.current = null;
    setDraggingRel(null);
    setDropTargetRel(null);
  }, [workspace]);

  useEffect(() => {
    if (!workspace || !inTauri) {
      setEntries([]);
      setError(null);
      setLoading(false);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);
    api
      .listFiles(workspace)
      .then((res) => {
        if (cancelled) return;
        const clean = res.entries.filter((e) => !isHiddenInExplorer(e));
        setEntries(clean);
        setLoading(false);
        if (clean.length > 120) {
          void api
            .listChangedFiles(workspace)
            .then((mine) => {
              if (cancelled) return;
              setChangedFiles(mine);
              if (mine.length > 0) setScope("mine");
            })
            .catch(() => {
              if (!cancelled) setChangedFiles(null);
            });
        } else {
          setChangedFiles(null);
          setScope("all");
        }
      })
      .catch((e) => {
        if (cancelled) return;
        setError(String(e));
        setLoading(false);
        pushConsole(`✖ Dosya listesi alınamadı: ${String(e)}`);
      });
    return () => {
      cancelled = true;
    };
  }, [workspace, refreshTick, pushConsole]);

  // Compiler truth for "this .uw file is not built": `uw check --json` warns
  // `not built: main.uw does not import it ...` for every file outside main.uw's
  // import chain. No guessing from source here.
  useEffect(() => {
    if (!workspace || !inTauri) {
      setUnimportedPaths(new Set());
      return;
    }
    let cancelled = false;
    setUnimportedPaths(new Set());
    const root = workspace;
    api
      .runCheck(root)
      .then((diags) => {
        if (cancelled) return;
        const normRoot = normalizePath(root);
        const next = new Set<string>();
        for (const d of diags) {
          if (severityOf(d) !== "warning") continue;
          if (!d.message.trimStart().toLowerCase().startsWith("not built:")) continue;
          const normFile = normalizePath(d.file);
          if (!normFile) continue;
          let rel = normFile;
          if (normFile === normRoot) rel = "";
          else if (normFile.startsWith(`${normRoot}/`)) rel = normFile.slice(normRoot.length + 1);
          rel = rel.replace(/^\.?\//, "");
          if (rel) next.add(rel);
        }
        setUnimportedPaths(next);
      })
      .catch(() => {
        if (!cancelled) setUnimportedPaths(new Set());
      });
    return () => {
      cancelled = true;
    };
  }, [workspace, checkTick]);

  const entryByRel = useMemo(() => {
    const map = new Map<string, FileEntry>();
    for (const e of entries) map.set(cleanRel(e.rel), e);
    return map;
  }, [entries]);

  const isInCoreProject = useCallback(
    (rel: string): boolean => {
      let dir = parentRelOf(cleanRel(rel));
      for (;;) {
        const mainEntry = entryByRel.get(dir ? `${dir}/main.uw` : "main.uw");
        if (mainEntry && mainEntry.kind === "file") return true;
        if (!dir) return false;
        dir = parentRelOf(dir);
      }
    },
    [entryByRel],
  );

  const resolveTargetDirRel = useCallback(
    (explicitRel?: string | null): string => {
      const key = explicitRel !== undefined ? explicitRel : selectedRel;
      if (!key) return "";
      const found = entryByRel.get(key);
      if (!found) return "";
      return found.kind === "dir" ? key : parentRelOf(key);
    },
    [entryByRel, selectedRel],
  );

  const expandAncestors = useCallback((dirRel: string) => {
    if (!dirRel) return;
    const parts = dirRel.split("/").filter(Boolean);
    setCollapsedDirs((prev) => {
      const next = new Set(prev);
      for (let i = 1; i <= parts.length; i++) {
        next.delete(parts.slice(0, i).join("/"));
      }
      return next;
    });
  }, []);

  const startCreate = useCallback(
    (kind: "file" | "dir", explicitDirRel?: string | null) => {
      if (!workspace || !inTauri) return;
      const parentRel =
        explicitDirRel !== undefined ? (explicitDirRel ?? "") : resolveTargetDirRel();
      expandAncestors(parentRel);
      setRenamingRel(null);
      setCreating({ kind, parentRel });
      setCreateName("");
      setCreateError(null);
    },
    [workspace, resolveTargetDirRel, expandAncestors],
  );

  const cancelCreate = useCallback(() => {
    setCreating(null);
    setCreateName("");
    setCreateError(null);
  }, []);

  const submitCreate = useCallback(async () => {
    if (!workspace || !creating || createBusy) return;
    const check = validateCreateName(createName);
    if (!check.ok) {
      setCreateError(check.error);
      return;
    }
    const targetRel = creating.parentRel ? `${creating.parentRel}/${check.name}` : check.name;
    const full = joinWorkspacePath(workspace, targetRel);
    setCreateBusy(true);
    setCreateError(null);
    try {
      if (creating.kind === "dir") {
        await api.createDir(full);
        pushConsole(`✓ Klasör oluşturuldu: ${targetRel}`);
      } else {
        await api.writeTextFile(full, "");
        pushConsole(`✓ Dosya oluşturuldu: ${targetRel}`);
      }
      expandAncestors(creating.parentRel);
      setSelectedRel(targetRel);
      setCreating(null);
      setCreateName("");
      refresh();
      if (creating.kind === "file") {
        openEditor(full);
        const isUw = check.name.toLowerCase().endsWith(".uw");
        const isMain = check.name.toLowerCase() === "main.uw";
        if (isUw && !isMain && isInCoreProject(targetRel)) {
          try {
            const addImport = await ask(
              `“${check.name}” oluşturuldu.\n\nmain.uw'ye import eklensin mi?`,
              {
                title: "UW Studio",
                kind: "info",
                okLabel: "Evet",
                cancelLabel: "Hayır",
              },
            );
            if (addImport) {
              const added = await invoke<boolean>("ensure_file_import", {
                root: workspace,
                path: full,
              });
              if (added) {
                pushConsole(`✓ main.uw'ye import eklendi: ${targetRel}`);
              } else {
                pushConsole(`• main.uw'de import zaten var ya da gerek yok: ${targetRel}`);
              }
            }
          } catch (e) {
            pushConsole(`✖ main.uw'ye import eklenemedi: ${String(e)}`);
          }
        }
      }
    } catch (e) {
      setCreateError(String(e));
      pushConsole(`✖ Oluşturulamadı (${targetRel}): ${String(e)}`);
    } finally {
      setCreateBusy(false);
    }
  }, [workspace, creating, createBusy, createName, expandAncestors, openEditor, isInCoreProject, pushConsole, refresh]);

  const onCreateKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      void submitCreate();
    } else if (e.key === "Escape") {
      e.preventDefault();
      cancelCreate();
    }
  };

  const closeTabsForPath = useCallback(
    (targetPath: string, isDir: boolean) => {
      if (!dock) return;
      const normTarget = normalizePath(targetPath);
      const dirPrefix = `${normTarget}/`;
      for (const panel of [...dock.panels]) {
        const paramsPath = (panel.params as { path?: unknown } | undefined)?.path;
        const p =
          typeof paramsPath === "string"
            ? paramsPath
            : panel.id.startsWith("editor:")
              ? panel.id.slice("editor:".length)
              : panel.id.startsWith("model:")
                ? panel.id.slice("model:".length)
                : undefined;
        if (!p) continue;
        const normP = normalizePath(p);
        if (normP === normTarget || (isDir && normP.startsWith(dirPrefix))) {
          try {
            panel.api.close();
          } catch {
            /* best-effort */
          }
        }
      }
    },
    [dock],
  );

  const deleteItem = useCallback(
    async (entry: FileEntry) => {
      if (!workspace || !inTauri) return;
      const isDir = entry.kind === "dir";
      const relClean = cleanRel(entry.rel);
      const containsMainUw = isDir
        ? folderContainsMainUw(entryByRel, relClean)
        : isMainUwEntry(entry);
      const msg = containsMainUw
        ? mainUwDeleteWarning(entry.name, isDir, relClean)
        : isDir
          ? `“${entry.name}” klasörü ve içindeki tüm dosyalar Geri Dönüşüm Kutusu'na taşınsın mı?\n\n(${relClean})`
          : `“${entry.name}” dosyası Geri Dönüşüm Kutusu'na taşınsın mı?\n\n(${relClean})`;
      const ok = await confirmDialog(msg);
      if (!ok) return;
      try {
        await api.deleteEntry(entry.path, workspace);
        closeTabsForPath(entry.path, isDir);
        if (selectedRel === relClean || (isDir && selectedRel?.startsWith(`${relClean}/`))) {
          setSelectedRel(null);
        }
        pushConsole(`✓ Silindi: ${relClean}`);
        refresh();
      } catch (e) {
        pushConsole(`✖ Silinemedi (${relClean}): ${String(e)}`);
      }
    },
    [workspace, entryByRel, closeTabsForPath, selectedRel, pushConsole, refresh],
  );

  // Shared by inline/context-menu rename AND drag-drop move: both go through
  // `api.renameEntry` -> backend `rename_entry` -> `rename_entry_inner`, which
  // rewrites project import lines and prepares the `slots.lock` update before
  // touching disk and rolls the move back on failure.
  const performMove = useCallback(
    async (
      entry: FileEntry,
      nextRel: string,
      renaming: boolean,
      doneLabel: string,
      failLabel: string,
    ): Promise<boolean> => {
      if (!workspace || !inTauri) return false;
      const oldRel = cleanRel(entry.rel);
      const nextPath = joinWorkspacePath(workspace, nextRel);
      const isDir = entry.kind === "dir";
      const boundaryError = moveBoundaryError(entryByRel, entry, nextRel);
      if (boundaryError) {
        pushConsole(`✖ ${boundaryError}`);
        return false;
      }
      const touchesMainUw = isDir
        ? folderContainsMainUw(entryByRel, oldRel)
        : isMainUwEntry(entry);
      if (touchesMainUw) {
        const ok = await confirmDialog(
          mainUwProtectedMoveWarning(entry.name, isDir, oldRel, nextRel, renaming),
        );
        if (!ok) {
          pushConsole(`• main.uw korundu; ${isDir ? "klasör" : "dosya"} taşınmadı: ${oldRel}`);
          return false;
        }
      }
      try {
        await api.renameEntry(entry.path, nextPath, workspace);
        closeTabsForPath(entry.path, isDir);
        setSelectedRel(nextRel);
        pushConsole(`✓ ${doneLabel}: ${oldRel} → ${nextRel}`);
        if (
          isInCoreProject(oldRel) &&
          !projectRootOfEntry(entryByRel, entry).isProjectRoot
        ) {
          const movedUw = isDir
            ? entries
                .filter(
                  (e) =>
                    e.kind === "file" &&
                    extOf(e) === "uw" &&
                    cleanRel(e.rel).startsWith(`${oldRel}/`),
                )
                .map((e) => cleanRel(e.rel))
                .sort()
            : extOf(entry) === "uw"
              ? [oldRel]
              : [];
          if (movedUw.length > 0) {
            const mappings = movedUw.map((oldFile) => {
              const suffix = isDir ? oldFile.slice(oldRel.length) : "";
              const newFile = isDir ? `${nextRel}${suffix}` : nextRel;
              return `import ${relToImportPath(oldFile)} → import ${relToImportPath(newFile)}`;
            });
            const shown = mappings.slice(0, 3);
            const more = mappings.length > 3 ? ` (+${mappings.length - 3} dosya daha)` : "";
            pushConsole(`✓ Import satırları güncellendi: ${shown.join(", ")}${more}`);
          }
        }
        refresh();
        return true;
      } catch (e) {
        pushConsole(`✖ ${failLabel}: ${String(e)}`);
        return false;
      }
    },
    [
      workspace,
      entries,
      entryByRel,
      isInCoreProject,
      closeTabsForPath,
      pushConsole,
      refresh,
    ],
  );

  const beginRename = useCallback((entry: FileEntry) => {
    if (!inTauri) return;
    setCreating(null);
    const relClean = cleanRel(entry.rel);
    setSelectedRel(relClean);
    setRenamingRel(relClean);
    setRenameValue(entry.name);
  }, []);

  const commitRename = useCallback(async () => {
    if (!workspace || !renamingRel || renameBusyRef.current) return;
    const entry = entryByRel.get(renamingRel);
    const trimmed = renameValue.trim();
    if (!entry || !trimmed || trimmed === entry.name) {
      setRenamingRel(null);
      return;
    }
    if (trimmed.includes("/") || trimmed.includes("\\")) {
      pushConsole("✖ Yeniden adlandırmada klasör ayırıcı (/ veya \\) kullanılamaz.");
      setRenamingRel(null);
      return;
    }
    const check = validateCreateName(trimmed);
    if (!check.ok) {
      pushConsole(`✖ Geçersiz ad: ${check.error}`);
      setRenamingRel(null);
      return;
    }
    const parent = parentRelOf(renamingRel);
    const nextRel = parent ? `${parent}/${check.name}` : check.name;
    renameBusyRef.current = true;
    try {
      await performMove(entry, nextRel, true, "Yeniden adlandırıldı", "Yeniden adlandırılamadı");
    } finally {
      renameBusyRef.current = false;
      setRenamingRel(null);
    }
  }, [workspace, renamingRel, renameValue, entryByRel, performMove, pushConsole]);

  const canDropIntoDir = useCallback(
    (sourceRel: string, targetDirRel: string): boolean => {
      const source = entryByRel.get(sourceRel);
      if (!source) return false;
      const srcRel = cleanRel(source.rel);
      if (parentRelOf(srcRel) === targetDirRel) return false;
      if (
        source.kind === "dir" &&
        (targetDirRel === srcRel || targetDirRel.startsWith(`${srcRel}/`))
      ) {
        return false;
      }
      return true;
    },
    [entryByRel],
  );

  const dropEntryIntoDir = useCallback(
    async (sourceRel: string, targetDirRel: string) => {
      if (!workspace || !inTauri || renameBusyRef.current) return;
      const source = entryByRel.get(sourceRel);
      if (!source) return;
      const srcRel = cleanRel(source.rel);
      const targetDir = cleanRel(targetDirRel);
      if (source.kind === "dir" && (targetDir === srcRel || targetDir.startsWith(`${srcRel}/`))) {
        pushConsole("✖ Bir klasör kendi içine taşınamaz.");
        return;
      }
      if (parentRelOf(srcRel) === targetDir) return;
      const nextRel = targetDir ? `${targetDir}/${source.name}` : source.name;
      if (nextRel === srcRel) return;
      renameBusyRef.current = true;
      try {
        await performMove(source, nextRel, false, "Taşındı", "Taşınamadı");
      } finally {
        renameBusyRef.current = false;
      }
    },
    [workspace, entryByRel, performMove, pushConsole],
  );

  const beginEntryDrag = useCallback((e: DragEvent<HTMLDivElement>, entry: FileEntry) => {
    if (!inTauri) {
      e.preventDefault();
      return;
    }
    e.stopPropagation();
    const relClean = cleanRel(entry.rel);
    dragRelRef.current = relClean;
    setDraggingRel(relClean);
    e.dataTransfer.effectAllowed = "move";
    e.dataTransfer.setData("text/plain", relClean);
  }, []);

  const endEntryDrag = useCallback(() => {
    dragRelRef.current = null;
    setDraggingRel(null);
    setDropTargetRel(null);
  }, []);

  const dragOverFolder = useCallback(
    (e: DragEvent<HTMLDivElement>, targetDirRel: string) => {
      const sourceRel = dragRelRef.current;
      if (!sourceRel || !canDropIntoDir(sourceRel, targetDirRel)) return;
      e.preventDefault();
      e.stopPropagation();
      e.dataTransfer.dropEffect = "move";
      setDropTargetRel((prev) => (prev === targetDirRel ? prev : targetDirRel));
    },
    [canDropIntoDir],
  );

  const dragLeaveFolder = useCallback((e: DragEvent<HTMLDivElement>, targetDirRel: string) => {
    if (e.currentTarget.contains(e.relatedTarget as Node | null)) return;
    setDropTargetRel((prev) => (prev === targetDirRel ? null : prev));
  }, []);

  const dropOnFolder = useCallback(
    (e: DragEvent<HTMLDivElement>, targetDirRel: string) => {
      e.preventDefault();
      e.stopPropagation();
      const sourceRel = dragRelRef.current;
      dragRelRef.current = null;
      setDraggingRel(null);
      setDropTargetRel(null);
      if (sourceRel) void dropEntryIntoDir(sourceRel, targetDirRel);
    },
    [dropEntryIntoDir],
  );

  const searching = query.trim().length > 0;

  const visible = useMemo(() => {
    const baseEntries =
      scope === "mine" && changedFiles && changedFiles.length > 0
        ? filterExplorerMine(entries, changedFiles)
        : entries;
    const q = query.trim();
    const qVariants = q ? foldVariants(q) : [];
    const filtered = baseEntries.filter((e) => {
      if (!searching) return true;
      return matchesQuery(e.name, qVariants) || matchesQuery(e.rel, qVariants);
    });
    if (searching) return filtered;
    const isHidden = (relClean: string): boolean => {
      const parts = relClean.split("/");
      for (let i = 1; i < parts.length; i++) {
        if (collapsedDirs.has(parts.slice(0, i).join("/"))) return true;
      }
      return false;
    };
    return filtered.filter((e) => !isHidden(cleanRel(e.rel)));
  }, [entries, scope, changedFiles, query, searching, collapsedDirs]);

  const toggleDir = useCallback((relClean: string) => {
    setCollapsedDirs((prev) => {
      const next = new Set(prev);
      if (next.has(relClean)) next.delete(relClean);
      else next.add(relClean);
      return next;
    });
  }, []);

  const collapseAllDirs = useCallback(() => {
    const allDirs = new Set<string>();
    for (const e of entries) {
      if (e.kind === "dir") allDirs.add(cleanRel(e.rel));
    }
    setCollapsedDirs(allDirs);
  }, [entries]);

  const openFile = useCallback(
    (entry: FileEntry) => {
      const ext = extOf(entry);
      if (MODEL_EXTS.has(ext) || IMAGE_EXTS.has(ext)) {
        void opener.open(entry.path).catch((e: unknown) => console.warn("open failed", e));
      } else {
        openEditor(entry.path);
      }
    },
    [openEditor],
  );

  const onTreeKeyDown = useCallback(
    (e: KeyboardEvent<HTMLDivElement>) => {
      if (renamingRel || creating) return;
      if (visible.length === 0) return;
      const curIdx = selectedRel ? visible.findIndex((x) => cleanRel(x.rel) === selectedRel) : -1;
      const selectedEntry = curIdx >= 0 ? visible[curIdx] : null;

      if (e.key === "ArrowDown") {
        e.preventDefault();
        const nextIdx = Math.min(visible.length - 1, curIdx + 1);
        setSelectedRel(cleanRel(visible[nextIdx].rel));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        const prevIdx = curIdx <= 0 ? 0 : curIdx - 1;
        setSelectedRel(cleanRel(visible[prevIdx].rel));
      } else if (e.key === "Enter" && selectedEntry) {
        e.preventDefault();
        if (selectedEntry.kind === "dir") toggleDir(cleanRel(selectedEntry.rel));
        else openFile(selectedEntry);
      } else if (e.key === "Delete" && selectedEntry) {
        e.preventDefault();
        void deleteItem(selectedEntry);
      } else if (e.key === "F2" && selectedEntry) {
        e.preventDefault();
        beginRename(selectedEntry);
      }
    },
    [renamingRel, creating, visible, selectedRel, toggleDir, openFile, deleteItem, beginRename],
  );

  const openEntryContextMenu = useCallback(
    (e: MouseEvent<HTMLDivElement>, entry: FileEntry) => {
      const relClean = cleanRel(entry.rel);
      const isDir = entry.kind === "dir";
      setSelectedRel(relClean);
      const targetDir = isDir ? relClean : parentRelOf(relClean);
      const showImportActions =
        !isDir && extOf(entry) === "uw" && entry.name.toLowerCase() !== "main.uw";
      const canEditMainImport = showImportActions && isInCoreProject(relClean);

      const items: ContextMenuEntry[] = isDir
        ? [
            {
              label: "Yeni Dosya…",
              icon: <FilePlus2 size={13} />,
              disabled: !inTauri,
              onSelect: () => startCreate("file", relClean),
            },
            {
              label: "Yeni Klasör…",
              icon: <FolderPlus size={13} />,
              disabled: !inTauri,
              onSelect: () => startCreate("dir", relClean),
            },
            { separator: true },
            {
              label: collapsedDirs.has(relClean) ? "Klasörü Genişlet" : "Klasörü Daralt",
              icon: collapsedDirs.has(relClean) ? <FolderOpen size={13} /> : <Folder size={13} />,
              onSelect: () => toggleDir(relClean),
            },
            {
              label: "Yeniden Adlandır",
              shortcut: "F2",
              icon: <Pencil size={13} />,
              disabled: !inTauri,
              onSelect: () => beginRename(entry),
            },
            {
              label: "Sil",
              shortcut: "Del",
              icon: <Trash2 size={13} />,
              danger: true,
              disabled: !inTauri,
              onSelect: () => deleteItem(entry),
            },
            { separator: true },
            {
              label: "Yolu Kopyala",
              icon: <Copy size={13} />,
              onSelect: async () => {
                await copyToClipboard(entry.path);
              },
            },
            {
              label: "Göreli Yolu Kopyala",
              onSelect: async () => {
                await copyToClipboard(relClean);
              },
            },
            ...(inTauri
              ? [
                  {
                    label: "Gezgin'de Göster",
                    icon: <FolderOpen size={13} />,
                    onSelect: async () => {
                      try {
                        await api.revealInExplorer(entry.path);
                      } catch (err) {
                        pushConsole(`✖ Gezgin açılamadı: ${String(err)}`);
                      }
                    },
                  } satisfies ContextMenuEntry,
                ]
              : []),
          ]
        : [
            {
              label: "Aç",
              shortcut: "Enter",
              icon: <FileCode2 size={13} />,
              onSelect: () => openFile(entry),
            },
            ...(showImportActions
              ? [
                  {
                    label: "Tüm eksik importları düzelt (uw fix)",
                    icon: <Check size={13} />,
                    disabled: !inTauri || !workspace,
                    onSelect: async () => {
                      if (!workspace) return;
                      try {
                        const out = await api.fixProjectImports(workspace, true);
                        const summary = (out.stdout || out.stderr || "Tamamlandı").trim().split("\n")[0];
                        pushConsole(`✓ uw fix imports: ${summary}`);
                        refresh();
                      } catch (err) {
                        pushConsole(`✖ uw fix imports başarısız: ${String(err)}`);
                      }
                    },
                  } satisfies ContextMenuEntry,
                  { separator: true } satisfies ContextMenuEntry,
                  {
                    label: "main.uw'ye import ekle",
                    icon: <FileCode2 size={13} />,
                    disabled: !inTauri || !canEditMainImport,
                    onSelect: async () => {
                      if (!workspace) return;
                      try {
                        const added = await invoke<boolean>("ensure_file_import", {
                          root: workspace,
                          path: entry.path,
                        });
                        if (added) {
                          pushConsole(`✓ main.uw'ye import eklendi: ${relClean}`);
                        } else {
                          pushConsole(`• main.uw'de import zaten var ya da gerek yok: ${relClean}`);
                        }
                        refresh();
                      } catch (err) {
                        pushConsole(`✖ main.uw'ye import eklenemedi: ${String(err)}`);
                      }
                    },
                  } satisfies ContextMenuEntry,
                  {
                    label: "main.uw'deki importu kaldır",
                    icon: <X size={13} />,
                    disabled: !inTauri || !canEditMainImport,
                    onSelect: async () => {
                      if (!workspace) return;
                      try {
                        const removed = await invoke<boolean>("remove_file_import", {
                          root: workspace,
                          path: entry.path,
                        });
                        if (removed) {
                          pushConsole(`✓ main.uw'deki import kaldırıldı: ${relClean}`);
                        } else {
                          pushConsole(`• main.uw'de bu dosyanın importu yok: ${relClean}`);
                        }
                        refresh();
                      } catch (err) {
                        pushConsole(`✖ main.uw'deki import kaldırılamadı: ${String(err)}`);
                      }
                    },
                  } satisfies ContextMenuEntry,
                  {
                    label: "Tüm eksik importları düzelt (uw fix)",
                    icon: <Check size={13} />,
                    disabled: !inTauri || !workspace,
                    onSelect: async () => {
                      if (!workspace) return;
                      try {
                        const out = await api.fixProjectImports(workspace, true);
                        const summary = (out.stdout || out.stderr || "Tamamlandı").trim().split("\n")[0];
                        pushConsole(`✓ uw fix imports: ${summary}`);
                        refresh();
                      } catch (err) {
                        pushConsole(`✖ uw fix imports başarısız: ${String(err)}`);
                      }
                    },
                  } satisfies ContextMenuEntry,
                  { separator: true } satisfies ContextMenuEntry,
                ]
              : []),
            {
              label: "Bu Klasörde Yeni Dosya…",
              icon: <FilePlus2 size={13} />,
              disabled: !inTauri,
              onSelect: () => startCreate("file", targetDir),
            },
            {
              label: "Bu Klasörde Yeni Klasör…",
              icon: <FolderPlus size={13} />,
              disabled: !inTauri,
              onSelect: () => startCreate("dir", targetDir),
            },
            { separator: true },
            {
              label: "Yeniden Adlandır",
              shortcut: "F2",
              icon: <Pencil size={13} />,
              disabled: !inTauri,
              onSelect: () => beginRename(entry),
            },
            {
              label: "Sil",
              shortcut: "Del",
              icon: <Trash2 size={13} />,
              danger: true,
              disabled: !inTauri,
              onSelect: () => deleteItem(entry),
            },
            { separator: true },
            {
              label: "Yolu Kopyala",
              icon: <Copy size={13} />,
              onSelect: async () => {
                await copyToClipboard(entry.path);
              },
            },
            {
              label: "Göreli Yolu Kopyala",
              onSelect: async () => {
                await copyToClipboard(relClean);
              },
            },
            ...(inTauri
              ? [
                  {
                    label: "Gezgin'de Göster",
                    icon: <FolderOpen size={13} />,
                    onSelect: async () => {
                      try {
                        await api.revealInExplorer(entry.path);
                      } catch (err) {
                        pushConsole(`✖ Gezgin açılamadı: ${String(err)}`);
                      }
                    },
                  } satisfies ContextMenuEntry,
                ]
              : []),
          ];

      openContextMenu(e, items);
    },
    [
      collapsedDirs,
      startCreate,
      toggleDir,
      beginRename,
      deleteItem,
      openFile,
      workspace,
      isInCoreProject,
      refresh,
      pushConsole,
      openContextMenu,
    ],
  );

  const openEmptyAreaContextMenu = useCallback(
    (e: MouseEvent<HTMLDivElement>) => {
      if (!workspace) return;
      setSelectedRel(null);
      const items: ContextMenuEntry[] = [
        {
          label: "Yeni Dosya (Kök)…",
          icon: <FilePlus2 size={13} />,
          disabled: !inTauri,
          onSelect: () => startCreate("file", ""),
        },
        {
          label: "Yeni Klasör (Kök)…",
          icon: <FolderPlus size={13} />,
          disabled: !inTauri,
          onSelect: () => startCreate("dir", ""),
        },
        { separator: true },
        {
          label: "Yenile",
          icon: <RefreshCw size={13} />,
          onSelect: () => refresh(),
        },
        {
          label: "Tüm Klasörleri Daralt",
          icon: <ChevronsDownUp size={13} />,
          onSelect: () => collapseAllDirs(),
        },
        ...(inTauri
          ? [
              { separator: true } satisfies ContextMenuEntry,
              {
                label: "Klasörü Gezgin'de Aç",
                icon: <FolderOpen size={13} />,
                onSelect: async () => {
                  try {
                    await api.revealInExplorer(workspace);
                  } catch (err) {
                    pushConsole(`✖ Gezgin açılamadı: ${String(err)}`);
                  }
                },
              } satisfies ContextMenuEntry,
            ]
          : []),
      ];
      openContextMenu(e, items);
    },
    [workspace, startCreate, refresh, collapseAllDirs, pushConsole, openContextMenu],
  );

  const totalHeight = visible.length * ROW_HEIGHT;
  const startIdx = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
  const endIdx = Math.min(visible.length, Math.ceil((scrollTop + viewportHeight) / ROW_HEIGHT) + OVERSCAN);
  const slice = visible.slice(startIdx, endIdx);

  return (
    <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column", overflow: "hidden" }}>
      {/* Clean VS Code-style Explorer header: Workspace title + non-clipping right-aligned action icons */}
      <div
        style={{
          height: 30,
          padding: "0 6px 0 10px",
          display: "flex",
          alignItems: "center",
          gap: 4,
          background: "var(--surface-subtle)",
          borderBottom: "1px solid var(--border)",
          flexShrink: 0,
          minWidth: 0,
        }}
      >
        <span
          title={workspace ?? "Dosyalar"}
          style={{
            flex: 1,
            minWidth: 0,
            fontSize: "var(--fs-sm)",
            fontWeight: 600,
            letterSpacing: "0.05em",
            color: "var(--muted)",
            textTransform: "uppercase",
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
          }}
        >
          {workspace ? baseName(workspace) : "Dosyalar"}
        </span>
        {workspace && (
          <div style={{ display: "flex", alignItems: "center", gap: 1, flexShrink: 0 }}>
            <button
              type="button"
              title={
                resolveTargetDirRel()
                  ? `Yeni dosya (${resolveTargetDirRel()}/)`
                  : "Yeni dosya oluştur"
              }
              aria-label="Yeni dosya oluştur"
              disabled={!inTauri}
              onClick={() => startCreate("file")}
              onMouseEnter={(e) => headerBtnHover(e, true)}
              onMouseLeave={(e) => headerBtnHover(e, false)}
              style={{ ...headerBtnStyle, opacity: inTauri ? 1 : 0.4 }}
            >
              <FilePlus2 size={13} strokeWidth={1.7} />
            </button>
            <button
              type="button"
              title={
                resolveTargetDirRel()
                  ? `Yeni klasör (${resolveTargetDirRel()}/)`
                  : "Yeni klasör oluştur"
              }
              aria-label="Yeni klasör oluştur"
              disabled={!inTauri}
              onClick={() => startCreate("dir")}
              onMouseEnter={(e) => headerBtnHover(e, true)}
              onMouseLeave={(e) => headerBtnHover(e, false)}
              style={{ ...headerBtnStyle, opacity: inTauri ? 1 : 0.4 }}
            >
              <FolderPlus size={13} strokeWidth={1.7} />
            </button>
            <button
              type="button"
              title="Dosya listesini yenile"
              aria-label="Yenile"
              onClick={refresh}
              onMouseEnter={(e) => headerBtnHover(e, true)}
              onMouseLeave={(e) => headerBtnHover(e, false)}
              style={headerBtnStyle}
            >
              <RefreshCw size={12.5} strokeWidth={1.7} />
            </button>
            <button
              type="button"
              title="Tüm klasörleri daralt"
              aria-label="Tüm klasörleri daralt"
              onClick={collapseAllDirs}
              onMouseEnter={(e) => headerBtnHover(e, true)}
              onMouseLeave={(e) => headerBtnHover(e, false)}
              style={headerBtnStyle}
            >
              <ChevronsDownUp size={13} strokeWidth={1.7} />
            </button>
          </div>
        )}
        {onCollapseSidebar && (
          <button
            type="button"
            title="Kenar çubuğunu daralt (Ctrl+B)"
            aria-label="Kenar çubuğunu daralt"
            onClick={onCollapseSidebar}
            onMouseEnter={(e) => headerBtnHover(e, true)}
            onMouseLeave={(e) => headerBtnHover(e, false)}
            style={headerBtnStyle}
          >
            <PanelLeftClose size={13} strokeWidth={1.7} />
          </button>
        )}
      </div>

      {!workspace ? (
        <div style={{ padding: 14, display: "flex", flexDirection: "column", gap: 10 }}>
          <p style={{ margin: 0, fontSize: "var(--fs-md)", lineHeight: 1.5, color: "var(--muted)" }}>
            Klasör açık değil.
          </p>
          <button
            type="button"
            className="uw-btn"
            disabled={!inTauri}
            title={!inTauri ? "Masaüstü uygulamasında çalışır" : undefined}
            onClick={() => void openFolderDialog()}
            style={{ alignSelf: "flex-start" }}
          >
            Klasör Aç…
          </button>
        </div>
      ) : (
        <>
          <div className="uw-explorer-filter-bar" role="tablist" aria-label="Kenar çubuğu görünümü">
            <button
              type="button"
              role="tab"
              aria-selected={sidebarTab === "files"}
              className={`uw-explorer-filter-btn${sidebarTab === "files" ? " active" : ""}`}
              onClick={() => setSidebarTab("files")}
            >
              Dosyalar
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={sidebarTab === "search"}
              className={`uw-explorer-filter-btn${sidebarTab === "search" ? " active" : ""}`}
              onClick={() => {
                setSidebarTab("search");
                requestAnimationFrame(() => projSearchInputRef.current?.focus());
              }}
            >
              Ara
            </button>
          </div>

          {sidebarTab === "search" ? (
            <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void runProjectSearch(projSearchQuery, projSearchPart);
                }}
                style={{
                  padding: "6px 8px",
                  borderBottom: "1px solid var(--border)",
                  display: "flex",
                  flexDirection: "column",
                  gap: 6,
                }}
              >
                <div className="uw-search" style={{ width: "100%", minWidth: 0, height: 26, padding: "0 6px" }}>
                  <Search size={12} style={{ color: "var(--faint)", flexShrink: 0 }} />
                  <input
                    ref={projSearchInputRef}
                    value={projSearchQuery}
                    onChange={(e) => setProjSearchQuery(e.target.value)}
                    placeholder="Projede ara (.uw ve .csv)…"
                    aria-label="Projede ara"
                    style={{ fontSize: "var(--fs-sm)", minWidth: 0, width: "100%", userSelect: "text" }}
                  />
                  {projSearchQuery ? (
                    <button
                      type="button"
                      aria-label="Temizle"
                      onClick={() => {
                        setProjSearchQuery("");
                        setProjSearchRes(null);
                      }}
                      style={{
                        display: "grid",
                        placeItems: "center",
                        padding: 0,
                        border: "none",
                        background: "transparent",
                        color: "var(--muted)",
                        cursor: "pointer",
                      }}
                    >
                      <X size={12} />
                    </button>
                  ) : null}
                </div>
                <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
                  <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: "var(--fs-xs)", color: "var(--muted)", cursor: "pointer" }}>
                    <input
                      type="checkbox"
                      checked={!projSearchPart}
                      onChange={(e) => {
                        const nextPart = !e.target.checked;
                        setProjSearchPart(nextPart);
                        if (projSearchQuery.trim()) void runProjectSearch(projSearchQuery, nextPart);
                      }}
                    />
                    Tam sözcük
                  </label>
                  <button type="submit" className="uw-btn uw-btn-sm" disabled={projSearchBusy}>
                    {projSearchBusy ? "Aranıyor…" : "Ara"}
                  </button>
                </div>
              </form>

              <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "6px 0" }}>
                {projSearchErr ? (
                  <div style={{ padding: "6px 10px", fontSize: "var(--fs-xs)", color: "var(--error)" }}>
                    {projSearchErr}
                  </div>
                ) : null}
                {projSearchRes ? (
                  <>
                    <div style={{ padding: "2px 10px 6px", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                      {projSearchRes.hits.length} sonuç ({projSearchRes.searchedFiles} dosya)
                      {projSearchRes.truncated ? " · kısaltıldı" : ""}
                    </div>
                    {projSearchRes.hits.length === 0 ? (
                      <div style={{ padding: "8px 10px", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                        Eşleşme bulunamadı.
                      </div>
                    ) : (
                      projSearchRes.hits.map((h, i) => (
                        <button
                          key={`${h.relPath}:${h.line}:${i}`}
                          type="button"
                          onClick={() => openEditor(h.file, h.line)}
                          title={`${h.relPath}:${h.line}`}
                          style={{
                            width: "100%",
                            textAlign: "left",
                            padding: "4px 10px",
                            border: "none",
                            background: "transparent",
                            color: "var(--text)",
                            cursor: "pointer",
                            display: "flex",
                            flexDirection: "column",
                            gap: 1,
                          }}
                        >
                          <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                            {h.relPath}:{h.line}
                          </span>
                          <span
                            className="mono"
                            style={{
                              fontSize: "var(--fs-xs)",
                              whiteSpace: "nowrap",
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                            }}
                          >
                            {h.text}
                          </span>
                        </button>
                      ))
                    )}
                  </>
                ) : (
                  <div style={{ padding: "10px", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                    Kısayol: Ctrl+Shift+F. Tüm .uw ve languages/*.csv dosyalarında arar.
                  </div>
                )}
              </div>
            </div>
          ) : (
            <>
          {changedFiles && changedFiles.length > 0 ? (
            <div className="uw-explorer-filter-bar" role="tablist" aria-label="Dosya kapsamı">
              <button
                type="button"
                role="tab"
                aria-selected={scope === "mine"}
                className={`uw-explorer-filter-btn${scope === "mine" ? " active" : ""}`}
                onClick={() => setScope("mine")}
              >
                Benim Dosyalarım ({changedFiles.length})
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={scope === "all"}
                className={`uw-explorer-filter-btn${scope === "all" ? " active" : ""}`}
                onClick={() => setScope("all")}
              >
                Tüm Oyun ({entries.length})
              </button>
            </div>
          ) : null}

          {/* Full-width filter row (minWidth: 0 guarantees zero clipping at any sidebar width) */}
          <div
            style={{
              padding: "6px 8px",
              flexShrink: 0,
              borderBottom: "1px solid var(--border)",
            }}
          >
            <div className="uw-search" style={{ width: "100%", minWidth: 0, height: 24, padding: "0 6px" }}>
              <Search size={12} style={{ color: "var(--faint)", flexShrink: 0 }} />
              <input
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  if (scrollRef.current) scrollRef.current.scrollTop = 0;
                  setScrollTop(0);
                }}
                placeholder="Filtrele…"
                aria-label="Dosya filtrele"
                style={{ fontSize: "var(--fs-sm)", minWidth: 0, width: "100%", userSelect: "text" }}
              />
              {query && (
                <button
                  type="button"
                  aria-label="Filtreyi temizle"
                  title="Filtreyi temizle"
                  onClick={() => setQuery("")}
                  style={{
                    display: "grid",
                    placeItems: "center",
                    padding: 0,
                    border: "none",
                    background: "transparent",
                    color: "var(--muted)",
                    cursor: "pointer",
                    flexShrink: 0,
                  }}
                >
                  <X size={12} />
                </button>
              )}
            </div>
          </div>

          {/* Inline create form — clearly shows exact target folder */}
          {creating && (
            <div
              style={{
                padding: "7px 8px",
                borderBottom: "1px solid var(--border)",
                background: "var(--surface)",
                flexShrink: 0,
                display: "flex",
                flexDirection: "column",
                gap: 5,
              }}
            >
              <div
                style={{
                  fontSize: "var(--fs-xs)",
                  color: "var(--muted)",
                  display: "flex",
                  alignItems: "center",
                  gap: 4,
                  overflow: "hidden",
                }}
              >
                <span style={{ flexShrink: 0 }}>
                  {creating.kind === "dir" ? "Yeni klasör:" : "Yeni dosya:"}
                </span>
                <span
                  className="mono"
                  title={creating.parentRel || "(kök klasör)"}
                  style={{
                    color: "var(--text-strong)",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                >
                  {creating.parentRel ? `${creating.parentRel}/` : "(kök)/"}
                </span>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                <input
                  ref={createInputRef}
                  type="text"
                  value={createName}
                  disabled={createBusy}
                  onChange={(e) => {
                    setCreateName(e.target.value);
                    if (createError) setCreateError(null);
                  }}
                  onKeyDown={onCreateKeyDown}
                  placeholder={creating.kind === "dir" ? "klasor_adi" : "dosya.uw"}
                  aria-label={creating.kind === "dir" ? "Yeni klasör adı" : "Yeni dosya adı"}
                  className="uw-input"
                  style={{ flex: 1, minWidth: 0, height: 24, fontSize: "var(--fs-md)", padding: "0 6px" }}
                />
                <button
                  type="button"
                  title="Oluştur (Enter)"
                  aria-label="Oluştur"
                  disabled={createBusy}
                  onClick={() => void submitCreate()}
                  style={{ ...headerBtnStyle, color: "var(--success)" }}
                >
                  <Check size={14} strokeWidth={2} />
                </button>
                <button
                  type="button"
                  title="İptal (Esc)"
                  aria-label="İptal"
                  disabled={createBusy}
                  onClick={cancelCreate}
                  style={headerBtnStyle}
                >
                  <X size={14} strokeWidth={1.8} />
                </button>
              </div>
              {createError && (
                <div style={{ fontSize: "var(--fs-sm)", color: "var(--error)", lineHeight: 1.35 }}>
                  {createError}
                </div>
              )}
            </div>
          )}

          {/* Virtualized file tree — ALL entries, zero limit */}
          <div
            ref={scrollRef}
            role="tree"
            tabIndex={0}
            aria-label="Proje dosyaları"
            onKeyDown={onTreeKeyDown}
            onClick={() => setSelectedRel(null)}
            onContextMenu={openEmptyAreaContextMenu}
            onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
            style={{
              flex: 1,
              minHeight: 0,
              overflowY: "auto",
              overflowX: "hidden",
              position: "relative",
              outline: "none",
            }}
          >
            {loading && entries.length === 0 && (
              <div style={{ padding: 12, fontSize: "var(--fs-md)", color: "var(--faint)" }}>Yükleniyor…</div>
            )}
            {error && (
              <div style={{ padding: 12, fontSize: "var(--fs-md)", color: "var(--error)" }}>{error}</div>
            )}
            {!loading && !error && visible.length === 0 && (
              <div style={{ padding: 12, fontSize: "var(--fs-md)", color: "var(--faint)" }}>
                {searching ? "Eşleşen dosya yok." : "Klasörde dosya yok."}
              </div>
            )}
            {visible.length > 0 && (
              <div style={{ position: "relative", height: totalHeight + 28, width: "100%" }}>
                {slice.map((entry, idx) => {
                  const absoluteIdx = startIdx + idx;
                  const relClean = cleanRel(entry.rel);
                  const depth = searching ? 0 : Math.max(0, relClean.split("/").length - 1);
                  const isDir = entry.kind === "dir";
                  const collapsed = collapsedDirs.has(relClean);
                  const dirty = !isDir && dirtySet.has(normalizePath(entry.path));
                  const isSelected = selectedRel === relClean;
                  const isRenaming = renamingRel === relClean;
                  const unimported =
                    !isDir && extOf(entry) === "uw" && unimportedPaths.has(relClean.toLowerCase());
                  const isDropTarget = isDir && dropTargetRel === relClean && draggingRel !== null;
                  return (
                    <TreeRow
                      key={entry.path}
                      depth={depth}
                      top={absoluteIdx * ROW_HEIGHT + 4}
                      chevron={
                        isDir && !searching ? (
                          collapsed ? (
                            <ChevronRight size={12} strokeWidth={1.8} />
                          ) : (
                            <ChevronDown size={12} strokeWidth={1.8} />
                          )
                        ) : undefined
                      }
                      icon={
                        isDir ? (
                          collapsed ? (
                            <Folder size={14} strokeWidth={1.6} style={{ flexShrink: 0, color: "var(--muted)" }} />
                          ) : (
                            <FolderOpen size={14} strokeWidth={1.6} style={{ flexShrink: 0, color: "var(--muted)" }} />
                          )
                        ) : (
                          fileIcon(entry)
                        )
                      }
                      label={searching ? entry.rel : entry.name}
                      title={
                        unimported
                          ? `${entry.rel} — main.uw import etmiyor, derlenmez`
                          : entry.rel
                      }
                      badge={
                        isDir && relClean !== "" && mainUwAt(entryByRel, relClean)
                          ? SEPARATE_PROJECT_BADGE
                          : undefined
                      }
                      dirty={dirty}
                      selected={isSelected}
                      faded={unimported}
                      dragEnabled={inTauri && !isRenaming}
                      dropTarget={isDropTarget}
                      onDragStart={(e) => beginEntryDrag(e, entry)}
                      onDragEnd={endEntryDrag}
                      onDragOver={isDir ? (e) => dragOverFolder(e, relClean) : undefined}
                      onDragLeave={isDir ? (e) => dragLeaveFolder(e, relClean) : undefined}
                      onDrop={isDir ? (e) => dropOnFolder(e, relClean) : undefined}
                      isRenaming={isRenaming}
                      renameValue={renameValue}
                      onRenameChange={setRenameValue}
                      onRenameCommit={() => void commitRename()}
                      onRenameCancel={() => setRenamingRel(null)}
                      onClick={() => {
                        setSelectedRel(relClean);
                        if (isDir) toggleDir(relClean);
                        else openFile(entry);
                      }}
                      onContextMenu={(e) => openEntryContextMenu(e, entry)}
                    />
                  );
                })}
              </div>
            )}
          </div>
            </>
          )}
        </>
      )}
    </div>
  );
}
