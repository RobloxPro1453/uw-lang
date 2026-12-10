// Explorer: flat file tree for the workspace folder. Directories collapse,
// files route to editor / photo / model3d panels by extension.

import { useCallback, useEffect, useMemo, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";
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
import { api, inTauri, type FileEntry } from "../../api";
import { useStudio } from "../../store";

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

/** Backend walk stops at 4000 entries (MAX_LIST_ENTRIES in the Tauri
 *  backend); reaching exactly that many means the list may be truncated. */
const BACKEND_ENTRY_CAP = 4000;
/** Render cap so a huge folder does not mount thousands of rows at once. */
const RENDER_CAP = 1200;

/** TitleBar's Dosya menu dispatches this after creating an entry; the
 *  tree reloads so menu-created folders/files appear without a restart. */
const EXPLORER_REFRESH_EVENT = "uw-explorer-refresh";

function cleanRel(rel: string): string {
  return rel.replace(/\\/g, "/").replace(/\/+$/, "");
}

/** Single-segment name only: creations land directly under the open
 *  folder root (mirrors the TitleBar create dialog's rule). */
function validateCreateName(raw: string): { ok: true; name: string } | { ok: false; error: string } {
  const name = raw.trim();
  if (name === "") return { ok: false, error: "Bir ad yazın." };
  if (name === "." || name === "..") return { ok: false, error: "“.” ve “..” ad olarak kullanılamaz." };
  if (/[/\\:*?"<>|]/.test(name)) {
    return { ok: false, error: "Ad; / \\ : * ? \" < > | karakterlerini içeremez." };
  }
  if (name.endsWith(".")) return { ok: false, error: "Ad nokta ile bitemez." };
  return { ok: true, name };
}

/** Backend create-dir command is wired by another lane (api.createDir);
 *  called defensively so this build stays green until that lands. */
async function createDirApi(path: string): Promise<void> {
  const fn = (api as unknown as { createDir?: (p: string) => Promise<void> }).createDir;
  if (typeof fn !== "function") {
    throw new Error("Klasör oluşturma bu sürümde henüz bağlı değil.");
  }
  await fn.call(api, path);
}

function normalizePath(p: string): string {
  return p.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
}

const RECENT_FOLDERS_KEY = "uw-explorer-recent-folders";
/** "Son açılanlar" üst sınırı: en yeni en üstte, tekilleştirilmiş yollar. */
const RECENT_FOLDERS_MAX = 5;

/** localStorage'daki son açılan klasörler (bozuk kayıt → boş liste). */
function loadRecentFolders(): string[] {
  try {
    const raw = localStorage.getItem(RECENT_FOLDERS_KEY);
    if (!raw) return [];
    const arr = JSON.parse(raw) as unknown;
    if (!Array.isArray(arr)) return [];
    const seen = new Set<string>();
    const out: string[] = [];
    for (const x of arr) {
      if (typeof x !== "string") continue;
      const p = x.trim();
      if (p === "") continue;
      const key = normalizePath(p);
      if (seen.has(key)) continue;
      seen.add(key);
      out.push(p);
      if (out.length >= RECENT_FOLDERS_MAX) break;
    }
    return out;
  } catch {
    return [];
  }
}

/** Yolu başa alır (aynı klasörün yazım biçimi farkları tekilleştirilir),
 *  kaydeder ve güncel listeyi döner. Yazma başarısızsa liste yine de
 *  bu oturum için geçerli döner. */
function rememberRecentFolder(path: string): string[] {
  const trimmed = path.trim();
  if (trimmed === "") return loadRecentFolders();
  const key = normalizePath(trimmed);
  const next = [trimmed, ...loadRecentFolders().filter((p) => normalizePath(p) !== key)].slice(
    0,
    RECENT_FOLDERS_MAX,
  );
  try {
    localStorage.setItem(RECENT_FOLDERS_KEY, JSON.stringify(next));
  } catch {
    /* kota/disk reddi: liste bu oturumda bellekten sürer */
  }
  return next;
}

function folderDisplayName(path: string): string {
  const clean = path.replace(/[\\/]+$/, "");
  return clean.split(/[\\/]/).pop() || path;
}

const headerBtnStyle: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 5,
  padding: "3px 8px",
  border: "1px solid var(--border)",
  borderRadius: 4,
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 11.5,
  cursor: "pointer",
  flexShrink: 0,
};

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
  children,
}: {
  depth: number;
  title?: string;
  onClick: () => void;
  /** Set for directories: enables aria-expanded. */
  expanded?: boolean;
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
        paddingLeft: 6 + depth * 14,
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
      {children}
    </div>
  );
}

/** "Son açılanlar" bölümü: en yeni en üstte; tıklayınca store'un
 *  mevcut openFolder eylemiyle yeniden açılır (state panel-yerel). */
function RecentFoldersSection({
  folders,
  onOpen,
}: {
  folders: string[];
  onOpen: (path: string) => void;
}) {
  if (folders.length === 0) return null;
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 1 }}>
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 5,
          padding: "0 6px 4px",
          fontSize: 11,
          fontWeight: 600,
          letterSpacing: "0.04em",
          color: "var(--muted)",
        }}
      >
        <History size={12} style={{ color: "var(--faint)", flexShrink: 0 }} />
        Son açılanlar
      </div>
      {folders.map((path) => (
        <Row key={normalizePath(path)} depth={0} title={path} onClick={() => onOpen(path)}>
          <Folder size={15} style={{ color: "var(--syn-fn)", flexShrink: 0 }} />
          <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{folderDisplayName(path)}</span>
        </Row>
      ))}
    </div>
  );
}

export default function Explorer() {
  const { workspace, openFolder, openFolderDialog, openPanel, openEditor, openPhoto, pushConsole } = useStudio();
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

  const load = useCallback(async () => {
    if (!workspace) {
      setEntries([]);
      setError(null);
      setLoading(false);
      return;
    }
    if (!inTauri) {
      setEntries([]);
      setError("Tarayıcı önizlemesinde dosya listesi kullanılamıyor.");
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const list = await api.listFiles(workspace);
      setEntries(list);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [workspace]);

  useEffect(() => {
    setQuery("");
    setCollapsedDirs(new Set());
    setShowAllRows(false);
    setCreateKind(null);
    setCreateName("");
    setCreateError(null);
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
    setCreating(true);
    setCreateError(null);
    try {
      if (kind === "dir") {
        await createDirApi(path);
        pushConsole(`✔ Klasör oluşturuldu: ${name}`);
      } else {
        await api.writeTextFile(path, "");
        pushConsole(`✔ Dosya oluşturuldu: ${name}`);
      }
      setCreateKind(null);
      setCreateName("");
      await load();
      if (kind === "file") openEditor(path);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setCreateError(msg);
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
  const backendMayTruncate = entries.length >= BACKEND_ENTRY_CAP;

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
      <RecentFoldersSection folders={visibleRecentFolders} onOpen={(p) => void openFolder(p)} />
    ) : null;

  if (!workspace) {
    return (
      <div style={{ padding: 16, display: "flex", flexDirection: "column", gap: 12 }}>
        <p style={{ margin: 0, fontSize: 13, lineHeight: 1.5, color: "var(--muted)" }}>
          Klasör açılmadı — üstteki düğmeden mod klasörünüzü seçin.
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
            fontWeight: 600,
            cursor: "pointer",
          }}
        >
          Mod klasörü aç
        </button>
        {recentSection}
      </div>
    );
  }

  return (
    <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
      {recentSection && <div style={{ padding: "8px 12px 2px", flexShrink: 0 }}>{recentSection}</div>}
      {/* create / refresh affordances */}
      <div
        style={{
          padding: "0 12px 8px",
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 6,
          flexWrap: "wrap",
        }}
      >
        <button
          type="button"
          title="Açık klasörün kökünde yeni klasör oluştur"
          aria-label="Yeni klasör oluştur"
          disabled={creating}
          onClick={() => startCreate("dir")}
          style={{ ...headerBtnStyle, opacity: creating ? 0.55 : 1, cursor: creating ? "wait" : "pointer" }}
        >
          <FolderPlus size={13} style={{ flexShrink: 0 }} />
          Yeni klasör
        </button>
        <button
          type="button"
          title="Açık klasörün kökünde boş yeni dosya oluştur (varsayılan: yeni.uw)"
          aria-label="Yeni dosya oluştur"
          disabled={creating}
          onClick={() => startCreate("file")}
          style={{ ...headerBtnStyle, opacity: creating ? 0.55 : 1, cursor: creating ? "wait" : "pointer" }}
        >
          <FilePlus2 size={13} style={{ flexShrink: 0 }} />
          Yeni dosya
        </button>
        <span style={{ flex: 1 }} />
        <button
          type="button"
          title="Dosya listesini yenile"
          aria-label="Dosya listesini yenile"
          disabled={loading}
          onClick={() => void load()}
          style={{ ...headerBtnStyle, opacity: loading ? 0.55 : 1, cursor: loading ? "wait" : "pointer" }}
        >
          <RefreshCw size={13} style={{ flexShrink: 0 }} />
          Yenile
        </button>
      </div>

      {/* inline create row: Enter creates, Esc cancels */}
      {createKind && (
        <div style={{ padding: "0 12px 8px", flexShrink: 0 }}>
          <div
            style={{
              display: "flex",
              alignItems: "center",
              gap: 6,
              height: 28,
              padding: "0 6px 0 8px",
              background: "var(--input-bg)",
              border: "1px solid var(--input-border)",
              borderRadius: 4,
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
            height: 26,
            padding: "0 8px",
            background: "var(--input-bg)",
            border: "1px solid var(--input-border)",
            borderRadius: 4,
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
            {backendMayTruncate
              ? ` • liste sınırına ulaşıldı (${BACKEND_ENTRY_CAP}); bazı dosyalar eksik olabilir`
              : ""}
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
