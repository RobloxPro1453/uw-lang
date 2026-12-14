// Explorer: flat file tree for the workspace folder. Directories collapse,
// files route to editor / photo / model3d panels by extension.

import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import {
  Box,
  Check,
  ChevronDown,
  ChevronRight,
  File,
  FileCode2,
  FileJson2,
  FilePlus2,
  Folder,
  FolderOpen,
  FolderPlus,
  History,
  Image as ImageIcon,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { api, inTauri, validateCreateName, type FileEntry } from "../../api";
import { forgetRecentFolder, loadRecentFolders, normalizePath, rememberRecentFolder, useStudio } from "../../store";

const MODEL_EXTS = new Set(["brf", "obj", "gltf", "glb"]);
const IMAGE_EXTS = new Set(["dds", "png", "jpg", "jpeg", "tga", "bmp", "webp", "gif"]);
const CODE_EXTS = new Set([
  "uw", "txt", "md", "rs", "py", "js", "ts", "tsx", "jsx", "css", "html", "xml",
  "csv", "c", "h", "cpp", "hpp", "java", "sh", "yml", "yaml", "ini", "cfg", "log",
]);
const DATA_EXTS = new Set(["json", "toml"]);

/** Backend already skips these (case-sensitively); mirror the list
 *  case-insensitively here so e.g. a `.GIT` folder on a case-insensitive
 *  filesystem cannot flood the tree either. */
const SKIP_DIR_NAMES = new Set([".git", ".svn", ".hg", "node_modules", "target", ".evrim", "__pycache__"]);

/** Render cap so a huge folder does not mount thousands of rows at once. */
const RENDER_CAP = 1200;

/** TitleBar's Dosya menu dispatches this after creating an entry; the
 *  tree reloads so menu-created folders/files appear without a restart. */
const EXPLORER_REFRESH_EVENT = "uw-explorer-refresh";

function cleanRel(rel: string): string {
  return rel.replace(/\\/g, "/").replace(/\/+$/, "");
}

/* Ad doğrulaması ve klasör oluşturma tek kaynaktan gelir (`api.ts`:
   `validateCreateName` + `api.createDir`); TitleBar menüsü de aynısını
   kullanır. */

function folderDisplayName(path: string): string {
  const clean = path.replace(/[\\/]+$/, "");
  return clean.split(/[\\/]/).pop() || path;
}

const headerBtnStyle: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  justifyContent: "center",
  width: 24,
  height: 24,
  padding: 0,
  border: "none",
  borderRadius: 4,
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
  // Prefer the name's own last extension (handles ".BRF", ".Tar.GZ") and
  // only fall back to the backend `ext` field for dotfiles like ".uwrc"
  // or extensionless names. Always lower-cased: routing must not depend
  // on the case the file happens to use.
  const name = entry.name || "";
  const dot = name.lastIndexOf(".");
  if (dot > 0) {
    const fromName = name.slice(dot + 1).toLowerCase();
    if (fromName !== "") return fromName;
  }
  return (entry.ext || "").toLowerCase().replace(/^\./, "").trim();
}

function isInSkippedDir(entry: FileEntry): boolean {
  const parts = cleanRel(entry.rel).split("/").filter((p) => p !== "");
  const dirParts = entry.kind === "dir" ? parts : parts.slice(0, -1);
  return dirParts.some((p) => SKIP_DIR_NAMES.has(p.toLowerCase()));
}

/** Case-fold variants: plain Unicode lower plus Turkish lower, so both
 *  "I"->"i" (ASCII names) and "İ"->"i" (Turkish queries) match. */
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
  const style: CSSProperties = { flexShrink: 0 };
  if (CODE_EXTS.has(ext)) return <FileCode2 size={15} strokeWidth={1.7} style={{ ...style, color: "var(--syn-keyword)" }} />;
  if (MODEL_EXTS.has(ext)) return <Box size={15} strokeWidth={1.7} style={{ ...style, color: "var(--syn-type)" }} />;
  if (IMAGE_EXTS.has(ext)) return <ImageIcon size={15} strokeWidth={1.7} style={{ ...style, color: "var(--syn-string)" }} />;
  if (DATA_EXTS.has(ext)) return <FileJson2 size={15} strokeWidth={1.7} style={{ ...style, color: "var(--syn-fn)" }} />;
  return <File size={15} strokeWidth={1.7} style={{ ...style, color: "var(--faint)" }} />;
}

function Row({
  depth,
  title,
  onClick,
  expanded,
  trailing,
  children,
}: {
  depth: number;
  title?: string;
  onClick: () => void;
  /** Set for directories: enables aria-expanded. */
  expanded?: boolean;
  trailing?: ReactNode;
  children: ReactNode;
}) {
  const [hover, setHover] = useState(false);
  const [focus, setFocus] = useState(false);
  return (
    <div
      title={title}
      role="button"
      tabIndex={0}
      aria-expanded={expanded}
      onClick={onClick}
      onKeyDown={(e: KeyboardEvent<HTMLDivElement>) => {
        // Satır içi kontrollerde (kaldır × düğmesi) Enter/Space düğmeye aittir.
        if (e.target !== e.currentTarget) return;
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onClick();
        }
      }}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      onFocus={() => setFocus(true)}
      onBlur={() => setFocus(false)}
      style={{
        height: 24,
        display: "flex",
        alignItems: "center",
        gap: 6,
        paddingLeft: 6,
        paddingRight: 8,
        fontSize: 13,
        color: "var(--text)",
        whiteSpace: "nowrap",
        overflow: "hidden",
        cursor: "pointer",
        background: hover || focus ? "var(--surface-hover)" : "transparent",
        outline: focus ? "1px solid var(--accent)" : "none",
        outlineOffset: -1,
      }}
    >
      {/* Indent guides (VS Code style hairlines, one per depth level). */}
      {Array.from({ length: depth }, (_, i) => (
        <span
          key={i}
          aria-hidden
          style={{
            width: 14,
            height: "100%",
            flexShrink: 0,
            borderLeft: "1px solid var(--border)",
            opacity: 0.55,
          }}
        />
      ))}
      {children}
      {trailing ? <span style={{ marginLeft: "auto", display: "inline-flex" }}>{trailing}</span> : null}
    </div>
  );
}

/** "Son açılanlar" bölümü: en yeni en üstte; tıklayınca store'un
 *  mevcut openFolder eylemiyle yeniden açılır (state panel-yerel).
 *  Katlanabilir başlık (çalışma alanı açıkken varsayılan kapalı) ve satır
 *  başına kaldır (×) düğmesi. */
function RecentFoldersSection({
  folders,
  defaultOpen,
  onOpen,
  onRemove,
}: {
  folders: string[];
  defaultOpen: boolean;
  onOpen: (path: string) => void;
  onRemove: (path: string) => void;
}) {
  const [open, setOpen] = useState(defaultOpen);
  useEffect(() => {
    setOpen(defaultOpen);
  }, [defaultOpen]);
  if (folders.length === 0) return null;
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 1 }}>
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        style={{
          display: "flex",
          alignItems: "center",
          gap: 5,
          padding: "0 6px 4px",
          fontSize: 11,
          fontWeight: 600,
          letterSpacing: "0.04em",
          color: "var(--muted)",
          background: "transparent",
          border: "none",
          cursor: "pointer",
          fontFamily: "inherit",
          textAlign: "left",
        }}
      >
        {open ? (
          <ChevronDown size={13} style={{ color: "var(--faint)", flexShrink: 0 }} />
        ) : (
          <ChevronRight size={13} style={{ color: "var(--faint)", flexShrink: 0 }} />
        )}
        <History size={12} style={{ color: "var(--faint)", flexShrink: 0 }} />
        Son açılanlar ({folders.length})
      </button>
      {open
        ? folders.map((path) => (
            <Row
              key={normalizePath(path)}
              depth={0}
              title={path}
              onClick={() => onOpen(path)}
              trailing={
                <button
                  type="button"
                  aria-label="Son açılanlardan kaldır"
                  title="Listeden kaldır"
                  onClick={(e) => {
                    e.stopPropagation();
                    onRemove(path);
                  }}
                  style={{
                    display: "inline-flex",
                    alignItems: "center",
                    justifyContent: "center",
                    width: 20,
                    height: 20,
                    borderRadius: 3,
                    border: "none",
                    background: "transparent",
                    color: "var(--muted)",
                    cursor: "pointer",
                    padding: 0,
                  }}
                >
                  <X size={12} />
                </button>
              }
            >
              <Folder size={15} style={{ color: "var(--syn-fn)", flexShrink: 0 }} />
              <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{folderDisplayName(path)}</span>
            </Row>
          ))
        : null}
    </div>
  );
}

export default function Explorer() {
  const { workspace, mod, jobLabel, openFolder, openFolderDialog, openPanel, openEditor, openPhoto, runDecompile, pushConsole } = useStudio();
  const [recentFolders, setRecentFolders] = useState<string[]>(() => loadRecentFolders());
  const [entries, setEntries] = useState<FileEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [collapsedDirs, setCollapsedDirs] = useState<Set<string>>(new Set());
  const [showAllRows, setShowAllRows] = useState(false);
  const [createKind, setCreateKind] = useState<"dir" | "file" | null>(null);
  const [createName, setCreateName] = useState("");
  const [createError, setCreateError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);

  // Sıra koruması: yalnız en son yükleme isteği yazabilir. Yavaş diskte A
  // klasörünün geç gelen listesi, B'ye geçilmiş ağacın üzerine yazamaz
  // (store.folderSeqRef / Play deseni).
  const loadSeqRef = useRef(0);
  const workspaceRef = useRef(workspace);
  workspaceRef.current = workspace;
  const [listTruncated, setListTruncated] = useState(false);

  const load = useCallback(async () => {
    const seq = ++loadSeqRef.current;
    if (!workspace) {
      setEntries([]);
      setListTruncated(false);
      setError(null);
      setLoading(false);
      return;
    }
    if (!inTauri) {
      setEntries([]);
      setListTruncated(false);
      setError("Tarayıcı önizlemesinde dosya listesi kullanılamıyor.");
      setLoading(false);
      return;
    }
    const target = workspace;
    setLoading(true);
    setError(null);
    try {
      const list = await api.listFiles(target);
      if (loadSeqRef.current !== seq) return; // newer load (or folder) won
      setEntries(list.entries);
      setListTruncated(list.truncated);
    } catch (e) {
      if (loadSeqRef.current !== seq) return;
      setError(String(e));
    } finally {
      if (loadSeqRef.current === seq) setLoading(false);
    }
  }, [workspace]);

  useEffect(() => {
    setQuery("");
    setCollapsedDirs(new Set());
    setShowAllRows(false);
    setCreateKind(null);
    setCreateName("");
    setCreateError(null);
    // Önceki klasörün girdileri yeni yükleme bitene dek tıklanabilir kalmasın.
    setEntries([]);
    setListTruncated(false);
    void load();
  }, [workspace, load]);

  // Hangi yoldan açılmış olursa olsun (bu paneldeki düğme, Dosya menüsü,
  // karşılama ekranı) güncel workspace "son açılanlar"ın başına yazılır.
  useEffect(() => {
    if (!workspace) return;
    setRecentFolders(rememberRecentFolder(workspace));
  }, [workspace]);

  // TitleBar Dosya menüsünden oluşturulan öğeler de ağaçta görünsün.
  useEffect(() => {
    const onRefresh = () => void load();
    window.addEventListener(EXPLORER_REFRESH_EVENT, onRefresh);
    return () => window.removeEventListener(EXPLORER_REFRESH_EVENT, onRefresh);
  }, [load]);

  const startCreate = (kind: "dir" | "file") => {
    setCreateKind(kind);
    setCreateName(kind === "file" ? "yeni.uw" : "");
    setCreateError(null);
  };

  const cancelCreate = () => {
    setCreateKind(null);
    setCreateName("");
    setCreateError(null);
  };

  const submitCreate = async () => {
    if (creating || !createKind) return;
    if (!workspace) {
      setCreateError("Önce bir klasör açın.");
      return;
    }
    if (!inTauri) {
      setCreateError("Oluşturma masaüstü uygulamasında çalışır; tarayıcı önizlemesinde kullanılamaz.");
      pushConsole("✖ Oluşturulamadı: tarayıcı önizlemesinde dosya oluşturulamaz.");
      return;
    }
    const check = validateCreateName(createName);
    if (!check.ok) {
      setCreateError(check.error);
      return;
    }
    const name = check.name;
    const path = `${workspace.replace(/[\\/]+$/, "")}/${name}`;
    // Never clobber: refuse when the already-listed tree has this path.
    if (entries.some((e) => normalizePath(e.path) === normalizePath(path))) {
      const msg = `“${name}” zaten var — başka bir ad deneyin.`;
      setCreateError(msg);
      pushConsole(`✖ Oluşturulamadı: ${msg}`);
      return;
    }
    const kind = createKind;
    const wsAtStart = workspace;
    setCreating(true);
    setCreateError(null);
    try {
      if (kind === "dir") {
        await api.createDir(path);
        pushConsole(`✔ Klasör oluşturuldu: ${name}`);
      } else {
        await api.writeTextFile(path, "");
        pushConsole(`✔ Dosya oluşturuldu: ${name}`);
      }
      // Kullanıcı bu arada başka klasöre geçtiyse: bu panel B'nin listesini
      // A'nın yüklemesiyle ezmemeli, B'de editör de açmamalı.
      if (workspaceRef.current !== wsAtStart) return;
      setCreateKind(null);
      setCreateName("");
      await load();
      if (kind === "file") openEditor(path);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      if (workspaceRef.current === wsAtStart) setCreateError(msg);
      pushConsole(`✖ Oluşturulamadı: ${msg}`);
    } finally {
      setCreating(false);
    }
  };

  const searching = query.trim().length > 0;

  const skippedCount = useMemo(
    () => entries.filter((e) => isInSkippedDir(e)).length,
    [entries],
  );

  const visible = useMemo(() => {
    const qVars = foldVariants(query.trim());
    const hasQuery = query.trim() !== "";
    const filtered = entries.filter(
      (e) =>
        !isInSkippedDir(e) &&
        (!hasQuery || matchesQuery(`${e.rel} ${e.name}`, qVars)),
    );
    if (searching || collapsedDirs.size === 0) return filtered;
    const isHidden = (relClean: string) => {
      const parts = relClean.split("/");
      for (let i = 1; i < parts.length; i++) {
        if (collapsedDirs.has(parts.slice(0, i).join("/"))) return true;
      }
      return false;
    };
    return filtered.filter((e) => !isHidden(cleanRel(e.rel)));
  }, [entries, query, searching, collapsedDirs]);

  const rendered = showAllRows ? visible : visible.slice(0, RENDER_CAP);
  const rowsTruncated = rendered.length < visible.length;
  // Backend zarfındaki truncated bayrağı (4000 girdi / 6 derinlik sınırları).
  const backendMayTruncate = listTruncated;

  const toggleDir = (relClean: string) => {
    setCollapsedDirs((prev) => {
      const next = new Set(prev);
      if (next.has(relClean)) next.delete(relClean);
      else next.add(relClean);
      return next;
    });
  };

  const openFile = (entry: FileEntry) => {
    const ext = extOf(entry);
    if (MODEL_EXTS.has(ext)) {
      openPanel("model3d", { id: `model:${entry.path}`, title: entry.name, params: { path: entry.path } });
    } else if (IMAGE_EXTS.has(ext)) {
      openPhoto(entry.path); // tam ekran tezgâh modu (koda Esc ile dönülür)
    } else {
      openEditor(entry.path);
    }
  };

  // Açık klasör listenin kendisidir; bölümde yalnızca diğer son klasörler
  // görünür (boşken en fazla RECENT_FOLDERS_MAX öğe).
  const visibleRecentFolders = recentFolders.filter(
    (p) => !workspace || normalizePath(p) !== normalizePath(workspace),
  );
  const recentSection =
    visibleRecentFolders.length > 0 ? (
      <RecentFoldersSection
        folders={visibleRecentFolders}
        defaultOpen={!workspace}
        onOpen={(p) => void openFolder(p)}
        onRemove={(p) => setRecentFolders(forgetRecentFolder(p))}
      />
    ) : null;

  if (!workspace) {
    return (
      <div style={{ padding: 16, display: "flex", flexDirection: "column", gap: 12 }}>
        <p style={{ margin: 0, fontSize: 12.5, lineHeight: 1.5, color: "var(--muted)" }}>
          Henüz bir klasör açılmadı.
        </p>
        <button
          type="button"
          onClick={() => void openFolderDialog()}
          style={{
            alignSelf: "flex-start",
            padding: "6px 12px",
            border: "none",
            borderRadius: 4,
            background: "var(--accent)",
            color: "#fff",
            fontSize: 12.5,
            fontWeight: 500,
            cursor: "pointer",
          }}
        >
          Mod klasörü aç
        </button>
        {recentSection}
      </div>
    );
  }

  const rootNames = new Set(
    entries
      .filter((e) => !e.rel.includes("/") && !e.rel.includes("\\"))
      .map((e) => e.name.toLowerCase()),
  );
  const workspaceMode:
    | { tag: string; detail: string; kind: "uw" | "decompile" | "compiled" | "plain" } =
    rootNames.has("uw.toml") || (rootNames.has("main.uw") && rootNames.has("features"))
      ? {
          tag: "UW Projesi",
          detail: "Düzenlenebilir UW mod projesi — Kontrol, Derle, Tablo, Harita ve Diyalog düzenleme açık.",
          kind: "uw",
        }
      : mod !== null || rootNames.has("rawops.json") || rootNames.has(".decompile")
        ? {
            tag: "Decompile · Salt-okur",
            detail:
              "Geri derlenmiş mod inceleme klasörü — Flow, Decompile, Forge, Çeviri ve salt-okur Tablo/Harita görünümü açık.",
            kind: "decompile",
          }
        : rootNames.has("module.ini") && (rootNames.has("scripts.txt") || rootNames.has("troops.txt"))
          ? {
              tag: "Warband Modu (.txt)",
              detail: "Derlenmiş Warband modu — incelemek için önce Decompile etmeniz gerekir.",
              kind: "compiled",
            }
          : {
              tag: "Klasör",
              detail: "Genel klasör görünümü.",
              kind: "plain",
            };

  return (
    <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
      {recentSection && <div style={{ padding: "6px 12px 2px", flexShrink: 0 }}>{recentSection}</div>}
      {/* workspace mode indicator + create / refresh affordances */}
      <div
        style={{
          padding: "4px 12px 6px",
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 4,
        }}
      >
        <span
          title={workspaceMode.detail}
          style={{
            fontSize: 10.5,
            fontWeight: 600,
            padding: "2px 6px",
            borderRadius: 3,
            background: "var(--surface)",
            border: "1px solid var(--border)",
            color:
              workspaceMode.kind === "uw"
                ? "var(--success)"
                : workspaceMode.kind === "decompile"
                  ? "var(--link)"
                  : workspaceMode.kind === "compiled"
                    ? "var(--warning)"
                    : "var(--muted)",
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
          }}
        >
          {workspaceMode.tag}
        </span>
        <span style={{ flex: 1 }} />
        <button
          type="button"
          title="Açık klasörün kökünde boş yeni dosya oluştur (varsayılan: yeni.uw)"
          aria-label="Yeni dosya oluştur"
          disabled={creating}
          onClick={() => startCreate("file")}
          onMouseEnter={(e) => headerBtnHover(e, true)}
          onMouseLeave={(e) => headerBtnHover(e, false)}
          style={{ ...headerBtnStyle, opacity: creating ? 0.55 : 1, cursor: creating ? "wait" : "pointer" }}
        >
          <FilePlus2 size={15} style={{ flexShrink: 0 }} />
        </button>
        <button
          type="button"
          title="Açık klasörün kökünde yeni klasör oluştur"
          aria-label="Yeni klasör oluştur"
          disabled={creating}
          onClick={() => startCreate("dir")}
          onMouseEnter={(e) => headerBtnHover(e, true)}
          onMouseLeave={(e) => headerBtnHover(e, false)}
          style={{ ...headerBtnStyle, opacity: creating ? 0.55 : 1, cursor: creating ? "wait" : "pointer" }}
        >
          <FolderPlus size={15} style={{ flexShrink: 0 }} />
        </button>
        <button
          type="button"
          title="Dosya listesini yenile"
          aria-label="Dosya listesini yenile"
          disabled={loading}
          onClick={() => void load()}
          onMouseEnter={(e) => headerBtnHover(e, true)}
          onMouseLeave={(e) => headerBtnHover(e, false)}
          style={{ ...headerBtnStyle, opacity: loading ? 0.55 : 1, cursor: loading ? "wait" : "pointer" }}
        >
          <RefreshCw size={15} style={{ flexShrink: 0 }} />
        </button>
      </div>

      {workspaceMode.kind === "compiled" && (
        <div
          style={{
            margin: "0 12px 8px",
            padding: "8px 10px",
            borderRadius: 4,
            background: "var(--surface)",
            border: "1px solid var(--border)",
            display: "flex",
            flexDirection: "column",
            gap: 6,
            flexShrink: 0,
          }}
        >
          <span style={{ fontSize: 11.5, color: "var(--muted)", lineHeight: 1.4 }}>
            Derlenmiş Warband modu açıldı. Kod ve tabloları incelemek için decompile edin.
          </span>
          <button
            type="button"
            disabled={jobLabel !== null}
            onClick={() => void runDecompile()}
            style={{
              alignSelf: "flex-start",
              padding: "4px 10px",
              borderRadius: 4,
              border: "none",
              background: "var(--accent)",
              color: "#fff",
              fontSize: 11.5,
              fontWeight: 500,
              opacity: jobLabel !== null ? 0.55 : 1,
              cursor: jobLabel !== null ? "wait" : "pointer",
            }}
          >
            {jobLabel ? "Çalışıyor…" : "Decompile et"}
          </button>
        </div>
      )}

      {/* inline create row: Enter creates, Esc cancels */}
      {createKind && (
        <div style={{ padding: "0 12px 8px", flexShrink: 0 }}>
          <div
            style={{
              display: "flex",
              alignItems: "center",
              gap: 6,
              height: 30,
              padding: "0 6px 0 8px",
              background: "var(--input-bg)",
              border: "1px solid var(--input-border)",
              borderRadius: 8,
            }}
          >
            {createKind === "dir" ? (
              <FolderPlus size={14} style={{ color: "var(--syn-fn)", flexShrink: 0 }} />
            ) : (
              <FilePlus2 size={14} style={{ color: "var(--syn-fn)", flexShrink: 0 }} />
            )}
            <input
              autoFocus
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
                  cancelCreate();
                }
              }}
              style={{
                flex: 1,
                minWidth: 0,
                background: "transparent",
                border: "none",
                outline: "none",
                color: "var(--text)",
                fontSize: 12.5,
                userSelect: "text",
              }}
            />
            <button
              type="button"
              aria-label="Oluştur"
              title="Oluştur (Enter)"
              disabled={creating || createName.trim() === ""}
              onClick={() => void submitCreate()}
              style={{
                display: "grid",
                placeItems: "center",
                width: 22,
                height: 22,
                padding: 0,
                border: "none",
                borderRadius: 3,
                background: "transparent",
                color: "var(--accent)",
                cursor: creating || createName.trim() === "" ? "not-allowed" : "pointer",
                opacity: creating || createName.trim() === "" ? 0.45 : 1,
                flexShrink: 0,
              }}
            >
              <Check size={14} />
            </button>
            <button
              type="button"
              aria-label="Vazgeç"
              title="Vazgeç (Esc)"
              disabled={creating}
              onClick={cancelCreate}
              style={{
                display: "grid",
                placeItems: "center",
                width: 22,
                height: 22,
                padding: 0,
                border: "none",
                borderRadius: 3,
                background: "transparent",
                color: "var(--muted)",
                cursor: creating ? "wait" : "pointer",
                flexShrink: 0,
              }}
            >
              <X size={14} />
            </button>
          </div>
          {createError && (
            <div
              role="alert"
              style={{ marginTop: 5, fontSize: 11.5, lineHeight: 1.5, color: "var(--error)", wordBreak: "break-word" }}
            >
              {createError}
            </div>
          )}
        </div>
      )}

      {/* filter */}
      <div style={{ padding: "0 12px 8px", flexShrink: 0 }}>
        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 6,
            height: 29,
            padding: "0 8px",
            background: "var(--input-bg)",
            border: "1px solid var(--input-border)",
            borderRadius: 8,
          }}
        >
          <Search size={13} style={{ color: "var(--faint)", flexShrink: 0 }} />
          <input
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setShowAllRows(false);
            }}
            placeholder="Filtrele…"
            aria-label="Dosya filtrele"
            style={{
              flex: 1,
              minWidth: 0,
              background: "transparent",
              border: "none",
              outline: "none",
              color: "var(--text)",
              fontSize: 12,
              userSelect: "text",
            }}
          />
          {query && (
            <button
              type="button"
              aria-label="Filtreyi temizle"
              title="Filtreyi temizle"
              onClick={() => {
                setQuery("");
                setShowAllRows(false);
              }}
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
              <X size={13} />
            </button>
          )}
        </div>
      </div>

      {/* rows */}
      <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "2px 0 8px" }}>
        {loading && <div style={{ padding: "10px 12px", fontSize: 12.5, color: "var(--muted)" }}>Yükleniyor…</div>}
        {error && (
          <div style={{ padding: "10px 12px", fontSize: 12, lineHeight: 1.5, color: "var(--error)", wordBreak: "break-word" }}>
            {error}
          </div>
        )}
        {!loading && !error && visible.length === 0 && (
          <div style={{ padding: "10px 12px", fontSize: 12.5, color: "var(--muted)" }}>
            {searching ? "Eşleşen dosya yok" : "Bu klasör boş görünüyor"}
          </div>
        )}
        {rendered.map((entry) => {
          const relClean = cleanRel(entry.rel);
          const depth = relClean ? relClean.split("/").length - 1 : 0;
          if (entry.kind === "dir") {
            const collapsed = collapsedDirs.has(relClean);
            return (
              <Row key={entry.path} depth={depth} title={entry.path} expanded={!collapsed} onClick={() => toggleDir(relClean)}>
                {collapsed ? (
                  <ChevronRight size={14} style={{ color: "var(--faint)", flexShrink: 0 }} />
                ) : (
                  <ChevronDown size={14} style={{ color: "var(--faint)", flexShrink: 0 }} />
                )}
                {collapsed ? (
                  <Folder size={15} style={{ color: "var(--syn-fn)", flexShrink: 0 }} />
                ) : (
                  <FolderOpen size={15} style={{ color: "var(--syn-fn)", flexShrink: 0 }} />
                )}
                <span style={{ overflow: "hidden", textOverflow: "ellipsis", color: "var(--text)" }}>{entry.name}</span>
              </Row>
            );
          }
          return (
            <Row key={entry.path} depth={depth} title={entry.path} onClick={() => openFile(entry)}>
              <span aria-hidden style={{ width: 14, flexShrink: 0 }} />
              {fileIcon(entry)}
              <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{entry.name}</span>
            </Row>
          );
        })}
      </div>

      {(entries.length > 0 || backendMayTruncate) && (
        <div
          style={{
            padding: "5px 12px",
            borderTop: "1px solid var(--border)",
            fontSize: 11,
            color: "var(--faint)",
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 8,
          }}
        >
          <span style={{ flex: 1, minWidth: 0 }}>
            {searching
              ? `${visible.length} eşleşme / ${entries.length} öğe`
              : `${entries.length} öğe`}
            {skippedCount > 0 ? ` • ${skippedCount} gizli klasör öğesi gizleniyor` : ""}
            {rowsTruncated
              ? ` • ilk ${rendered.length} satır gösteriliyor (${visible.length} satırdan)`
              : ""}
            {backendMayTruncate ? ` • liste kısaltıldı` : ""}
          </span>
          {rowsTruncated && !showAllRows ? (
            <button
              type="button"
              title="Tüm satırları göster (yavaş olabilir)"
              onClick={() => setShowAllRows(true)}
              style={{
                padding: "1px 8px",
                border: "1px solid var(--border)",
                borderRadius: 3,
                background: "var(--btn-secondary)",
                color: "var(--text)",
                fontSize: 11,
                cursor: "pointer",
                flexShrink: 0,
              }}
            >
              Tümünü göster
            </button>
          ) : null}
        </div>
      )}
    </div>
  );
}
