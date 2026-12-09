// Explorer: flat file tree for the workspace folder. Directories collapse,
// files route to editor / photo / model3d panels by extension.

import { useEffect, useMemo, useState, type CSSProperties, type ReactNode } from "react";
import {
  Box,
  ChevronDown,
  ChevronRight,
  File,
  FileCode2,
  FileJson2,
  Folder,
  FolderOpen,
  Image as ImageIcon,
  Search,
  X,
} from "lucide-react";
import { api, inTauri, type FileEntry } from "../api";
import { useStudio } from "../store";

const MODEL_EXTS = new Set(["brf", "obj", "gltf", "glb"]);
const IMAGE_EXTS = new Set(["dds", "png", "jpg", "jpeg", "tga", "bmp", "webp"]);
const CODE_EXTS = new Set(["uw", "txt", "md"]);
const DATA_EXTS = new Set(["json", "toml"]);

function cleanRel(rel: string): string {
  return rel.replace(/\\/g, "/").replace(/\/+$/, "");
}

function extOf(entry: FileEntry): string {
  const raw = entry.ext || entry.name.split(".").pop() || "";
  return raw.toLowerCase().replace(/^\./, "");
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
  children,
}: {
  depth: number;
  title?: string;
  onClick: () => void;
  children: ReactNode;
}) {
  const [hover, setHover] = useState(false);
  return (
    <div
      title={title}
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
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
        background: hover ? "var(--surface-hover)" : "transparent",
      }}
    >
      {children}
    </div>
  );
}

export default function Explorer() {
  const { workspace, openFolderDialog, openPanel, openEditor } = useStudio();
  const [entries, setEntries] = useState<FileEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [collapsedDirs, setCollapsedDirs] = useState<Set<string>>(new Set());

  useEffect(() => {
    setQuery("");
    setCollapsedDirs(new Set());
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
    let cancelled = false;
    setLoading(true);
    setError(null);
    api
      .listFiles(workspace)
      .then((list) => {
        if (!cancelled) setEntries(list);
      })
      .catch((e) => {
        if (!cancelled) setError(String(e));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [workspace]);

  const searching = query.trim().length > 0;

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase();
    const filtered = entries.filter(
      (e) => !q || `${e.rel} ${e.name}`.toLowerCase().includes(q),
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
      openPanel("photo", { id: `photo:${entry.path}`, title: entry.name, params: { path: entry.path } });
    } else {
      openEditor(entry.path);
    }
  };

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
      </div>
    );
  }

  return (
    <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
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
            onChange={(e) => setQuery(e.target.value)}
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
        {visible.map((entry) => {
          const relClean = cleanRel(entry.rel);
          const depth = relClean ? relClean.split("/").length - 1 : 0;
          if (entry.kind === "dir") {
            const collapsed = collapsedDirs.has(relClean);
            return (
              <Row key={entry.path} depth={depth} title={entry.path} onClick={() => toggleDir(relClean)}>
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

      {entries.length > 0 && (
        <div
          style={{
            padding: "5px 12px",
            borderTop: "1px solid var(--border)",
            fontSize: 11,
            color: "var(--faint)",
            flexShrink: 0,
          }}
        >
          {entries.length} öğe
        </div>
      )}
    </div>
  );
}
