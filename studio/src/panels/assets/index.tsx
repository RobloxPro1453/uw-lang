// Assets (Varlıklar): mod klasöründeki BRF/DDS/görsel/ses dosyalarını
// gruplar halinde listeler. Satır tıklaması (veya "Aç") uzantıya göre
// model3d paneline / fotoğraf tezgâhına / harici uygulamaya yönlendirir.

import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  Box,
  ChevronDown,
  ChevronRight,
  ExternalLink,
  FolderOpen,
  Image as ImageIcon,
  Music,
  RefreshCw,
  Search,
  Shapes,
  X,
} from "lucide-react";
import { api, inTauri, opener, type FileEntry } from "../../api";
import { useStudio } from "../../store";

type GroupKey = "model" | "image" | "audio" | "other";

const MODEL_EXTS = new Set(["brf", "obj", "gltf", "glb"]);
// gif: Photo paneli (WEB_EXTS) açabiliyor — burada yoksa harici editöre düşerdi.
const IMAGE_EXTS = new Set(["dds", "png", "jpg", "jpeg", "tga", "bmp", "webp", "gif"]);
const AUDIO_EXTS = new Set(["ogg", "wav", "mp3", "snd"]);

interface Section {
  key: GroupKey;
  title: string;
  icon: ReactNode;
}

const SECTIONS: Section[] = [
  {
    key: "model",
    title: "3B Modeller (.brf/.obj/.gltf/.glb)",
    icon: <Box size={15} strokeWidth={1.7} style={{ color: "var(--syn-type)", flexShrink: 0 }} />,
  },
  {
    key: "image",
    title: "Dokular & Görseller (.dds/.png/.jpg/.tga/.bmp/.webp/.gif)",
    icon: <ImageIcon size={15} strokeWidth={1.7} style={{ color: "var(--syn-string)", flexShrink: 0 }} />,
  },
  {
    key: "audio",
    title: "Ses & Müzik (.ogg/.wav/.mp3/.snd)",
    icon: <Music size={15} strokeWidth={1.7} style={{ color: "var(--syn-fn)", flexShrink: 0 }} />,
  },
  {
    key: "other",
    title: "Diğer varlıklar",
    icon: <Shapes size={15} strokeWidth={1.7} style={{ color: "var(--faint)", flexShrink: 0 }} />,
  },
];

function extOf(entry: FileEntry): string {
  const raw = entry.ext || entry.name.split(".").pop() || "";
  return raw.toLowerCase().replace(/^\./, "");
}

function cleanRel(rel: string): string {
  return rel.replace(/\\/g, "/").replace(/\/+$/, "");
}

function groupIcon(key: GroupKey): ReactNode {
  return SECTIONS.find((s) => s.key === key)?.icon ?? null;
}

function groupOf(entry: FileEntry): GroupKey | null {
  const ext = extOf(entry);
  if (MODEL_EXTS.has(ext)) return "model";
  if (IMAGE_EXTS.has(ext)) return "image";
  if (AUDIO_EXTS.has(ext)) return "audio";
  // Klasör adı eşleşmesi yalnız rel'den: mutlak yolda çalışma alanı adında
  // "textures" geçerse yanlış gruplama olurdu.
  const rel = cleanRel(entry.rel || "").toLowerCase();
  const parts = rel.split("/");
  if (parts.includes("textures") || parts.includes("resources")) return "other";
  return null;
}

function relDir(entry: FileEntry): string {
  const rel = cleanRel(entry.rel);
  const idx = rel.lastIndexOf("/");
  return idx >= 0 ? rel.slice(0, idx) : "";
}

const openBtnStyle: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  height: 22,
  padding: "0 9px",
  borderRadius: 2,
  border: "1px solid var(--widget-border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 11.5,
  fontWeight: 500,
  cursor: "pointer",
  whiteSpace: "nowrap",
  flexShrink: 0,
};

const iconBtnStyle: CSSProperties = {
  display: "grid",
  placeItems: "center",
  width: 24,
  height: 22,
  padding: 0,
  borderRadius: 2,
  border: "1px solid transparent",
  background: "transparent",
  color: "var(--muted)",
  cursor: "pointer",
  flexShrink: 0,
};

function AssetRow({
  entry,
  group,
  onOpen,
  onExternal,
}: {
  entry: FileEntry;
  group: GroupKey;
  onOpen: () => void;
  onExternal: () => void;
}) {
  const [hover, setHover] = useState(false);
  const dir = relDir(entry);
  return (
    <div
      role="button"
      tabIndex={0}
      title={entry.path}
      onClick={onOpen}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onOpen();
        }
      }}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        display: "flex",
        alignItems: "center",
        gap: 8,
        minHeight: 34,
        padding: "5px 12px 5px 8px",
        cursor: "pointer",
        background: hover ? "var(--surface-hover)" : "transparent",
      }}
    >
      <span aria-hidden style={{ display: "flex", flexShrink: 0 }}>
        {groupIcon(group)}
      </span>
      <span style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", gap: 1 }}>
        <span
          className="mono"
          style={{
            fontSize: 12,
            color: "var(--text)",
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
          }}
        >
          {entry.name}
        </span>
        {dir && (
          <span
            style={{
              fontSize: 11,
              color: "var(--muted)",
              whiteSpace: "nowrap",
              overflow: "hidden",
              textOverflow: "ellipsis",
            }}
          >
            {dir}
          </span>
        )}
      </span>
      <span style={{ display: "flex", alignItems: "center", gap: 4, flexShrink: 0 }}>
        <button
          type="button"
          title="Aç"
          style={openBtnStyle}
          onClick={(e) => {
            e.stopPropagation();
            onOpen();
          }}
          onMouseEnter={(e) => {
            e.currentTarget.style.background = "var(--btn-secondary-hover)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = "var(--btn-secondary)";
          }}
        >
          Aç
        </button>
        <button
          type="button"
          title="Harici uygulamada aç"
          aria-label={`Harici uygulamada aç: ${entry.name}`}
          style={iconBtnStyle}
          onClick={(e) => {
            e.stopPropagation();
            onExternal();
          }}
          onMouseEnter={(e) => {
            e.currentTarget.style.background = "var(--btn-secondary-hover)";
            e.currentTarget.style.color = "var(--text)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = "transparent";
            e.currentTarget.style.color = "var(--muted)";
          }}
        >
          <ExternalLink size={13} />
        </button>
      </span>
    </div>
  );
}

export default function AssetsPanel(_props: IDockviewPanelProps) {
  const { workspace, openFolderDialog, openPanel, openPhoto, pushConsole } = useStudio();
  const [entries, setEntries] = useState<FileEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [collapsed, setCollapsed] = useState<Set<GroupKey>>(new Set());
  const seqRef = useRef(0);
  const loadedForRef = useRef<string | null>(null);

  const load = useCallback(async () => {
    // Sıra numarası her koşuda artar: erken dönüşler de uçuşdaki eski cevabı geçersiz kılar.
    const seq = ++seqRef.current;
    if (!workspace) {
      loadedForRef.current = null;
      setEntries([]);
      setError(null);
      setLoading(false);
      return;
    }
    if (!inTauri) {
      loadedForRef.current = null;
      setEntries([]);
      setError("Tarayıcı önizlemesinde dosya listesi kullanılamıyor.");
      setLoading(false);
      return;
    }
    if (loadedForRef.current !== workspace) {
      // Önceki çalışma alanının listesi yeni klasörde flaş etmesin.
      loadedForRef.current = workspace;
      setEntries([]);
    }
    setLoading(true);
    setError(null);
    try {
      const list = await api.listFiles(workspace);
      if (seqRef.current === seq) setEntries(list);
    } catch (e) {
      if (seqRef.current === seq) setError(String(e));
    } finally {
      if (seqRef.current === seq) setLoading(false);
    }
  }, [workspace]);

  useEffect(() => {
    void load();
  }, [load]);

  // Unmount sonrası setState yok: uçuşdaki cevabı geçersiz kıl.
  useEffect(
    () => () => {
      seqRef.current += 1;
    },
    [],
  );

  useEffect(() => {
    setQuery("");
    setCollapsed(new Set());
  }, [workspace]);

  const searching = query.trim().length > 0;

  const grouped = useMemo(() => {
    const q = query.trim().toLowerCase();
    const map: Record<GroupKey, FileEntry[]> = { model: [], image: [], audio: [], other: [] };
    for (const entry of entries) {
      if (entry.kind !== "file") continue;
      const group = groupOf(entry);
      if (!group) continue;
      if (q && !`${entry.name} ${entry.rel}`.toLowerCase().includes(q)) continue;
      map[group].push(entry);
    }
    (Object.keys(map) as GroupKey[]).forEach((key) => {
      map[key].sort((a, b) => a.rel.toLowerCase().localeCompare(b.rel.toLowerCase()));
    });
    return map;
  }, [entries, query]);

  const totalAssets = useMemo(
    () => entries.filter((e) => e.kind === "file" && groupOf(e) !== null).length,
    [entries],
  );
  const visibleCount =
    grouped.model.length + grouped.image.length + grouped.audio.length + grouped.other.length;

  const toggleSection = (key: GroupKey) => {
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };

  const openExternal = useCallback(
    async (entry: FileEntry, prefix: string) => {
      if (!inTauri) {
        pushConsole("Tarayıcı modunda harici uygulama açılamaz — masaüstü uygulamasında açın.");
        return;
      }
      try {
        await opener.open(entry.path);
        pushConsole(`${prefix}: ${entry.name}`);
      } catch (e) {
        pushConsole(`Dosya açılamadı (${entry.name}): ${String(e)}`);
      }
    },
    [pushConsole],
  );

  const openEntry = useCallback(
    (entry: FileEntry, group: GroupKey) => {
      if (group === "model") {
        openPanel("model3d", { id: `model:${entry.path}`, title: entry.name, params: { path: entry.path } });
      } else if (group === "image") {
        openPhoto(entry.path); // fotoğraf tezgâhı (koda Esc ile dönülür)
      } else if (group === "audio") {
        void openExternal(entry, "Ses dosyası açılıyor");
      } else {
        void openExternal(entry, "Varlık açılıyor");
      }
    },
    [openPanel, openPhoto, openExternal],
  );

  if (!workspace) {
    return (
      <div
        style={{
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          justifyContent: "center",
          gap: 12,
          height: "100%",
          padding: 24,
          textAlign: "center",
          background: "var(--bg)",
        }}
      >
        <Shapes size={36} strokeWidth={1.4} style={{ color: "var(--faint)" }} />
        <p style={{ margin: 0, fontSize: 13, lineHeight: 1.5, color: "var(--muted)", maxWidth: 300 }}>
          Varlık gezgini için bir mod klasörü açın.
        </p>
        <button
          type="button"
          onClick={() => void openFolderDialog()}
          style={{
            display: "inline-flex",
            alignItems: "center",
            gap: 6,
            padding: "6px 12px",
            border: "none",
            borderRadius: 4,
            background: "var(--accent)",
            color: "#fff",
            fontSize: 12.5,
            fontWeight: 600,
            cursor: "pointer",
          }}
          onMouseEnter={(e) => {
            e.currentTarget.style.background = "var(--accent-hover)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = "var(--accent)";
          }}
        >
          <FolderOpen size={14} />
          Mod klasörü aç
        </button>
      </div>
    );
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, background: "var(--bg)" }}>
      {/* header */}
      <div
        style={{
          height: 32,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "0 8px 0 12px",
          background: "var(--chrome)",
          borderBottom: "1px solid var(--border)",
          fontSize: 12,
        }}
      >
        <Shapes size={14} style={{ color: "var(--syn-fn)", flexShrink: 0 }} />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Varlıklar</span>
        {totalAssets > 0 && <span style={{ color: "var(--muted)" }}>({totalAssets})</span>}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          title="Yenile"
          aria-label="Varlık listesini yenile"
          disabled={loading}
          onClick={() => void load()}
          style={{
            display: "grid",
            placeItems: "center",
            width: 24,
            height: 24,
            padding: 0,
            border: "none",
            borderRadius: 4,
            background: "transparent",
            color: "var(--muted)",
            cursor: loading ? "default" : "pointer",
            opacity: loading ? 0.5 : 1,
            flexShrink: 0,
          }}
          onMouseEnter={(e) => {
            if (!loading) e.currentTarget.style.background = "var(--surface-hover)";
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = "transparent";
          }}
        >
          <RefreshCw size={14} />
        </button>
      </div>

      {/* search */}
      <div style={{ padding: "8px 12px 4px", flexShrink: 0 }}>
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
            placeholder="Varlık ara…"
            aria-label="Varlık ara"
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
              aria-label="Aramayı temizle"
              title="Aramayı temizle"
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

      {/* body */}
      <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "2px 0 8px" }}>
        {loading && entries.length === 0 && (
          <div style={{ padding: "10px 12px", fontSize: 12.5, color: "var(--muted)" }}>Yükleniyor…</div>
        )}
        {error && (
          <div style={{ padding: "10px 12px", fontSize: 12, lineHeight: 1.5, color: "var(--error)", wordBreak: "break-word" }}>
            {error}
          </div>
        )}
        {!loading && !error && visibleCount === 0 && (
          <div style={{ padding: "10px 12px", fontSize: 12.5, color: "var(--muted)" }}>
            {searching ? "Eşleşen varlık yok" : "Bu klasörde varlık bulunamadı"}
          </div>
        )}
        {SECTIONS.map((section) => {
          const items = grouped[section.key];
          if (items.length === 0) return null;
          const isCollapsed = !searching && collapsed.has(section.key);
          return (
            <div key={section.key} style={{ marginTop: 4 }}>
              <button
                type="button"
                aria-expanded={!isCollapsed}
                title={section.title}
                onClick={() => toggleSection(section.key)}
                style={{
                  width: "100%",
                  display: "flex",
                  alignItems: "center",
                  gap: 6,
                  padding: "6px 12px",
                  border: "none",
                  background: "transparent",
                  color: "var(--text)",
                  fontSize: 12,
                  fontWeight: 500,
                  textAlign: "left",
                  cursor: "pointer",
                }}
                onMouseEnter={(e) => {
                  e.currentTarget.style.background = "var(--surface-hover)";
                }}
                onMouseLeave={(e) => {
                  e.currentTarget.style.background = "transparent";
                }}
              >
                {isCollapsed ? (
                  <ChevronRight size={14} style={{ color: "var(--faint)", flexShrink: 0 }} />
                ) : (
                  <ChevronDown size={14} style={{ color: "var(--faint)", flexShrink: 0 }} />
                )}
                {section.icon}
                <span
                  style={{
                    flex: 1,
                    minWidth: 0,
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                    color: "var(--text-strong)",
                  }}
                >
                  {section.title}
                </span>
                <span
                  style={{
                    fontSize: 11,
                    lineHeight: "16px",
                    color: "var(--muted)",
                    background: "var(--btn-secondary)",
                    border: "1px solid var(--widget-border)",
                    borderRadius: 8,
                    padding: "0 6px",
                    whiteSpace: "nowrap",
                    flexShrink: 0,
                  }}
                >
                  {items.length}
                </span>
              </button>
              {!isCollapsed &&
                items.map((entry) => (
                  <AssetRow
                    key={entry.path}
                    entry={entry}
                    group={section.key}
                    onOpen={() => openEntry(entry, section.key)}
                    onExternal={() => void openExternal(entry, "Harici uygulamada açılıyor")}
                  />
                ))}
            </div>
          );
        })}
      </div>

      {/* footer */}
      <div
        style={{
          padding: "6px 12px",
          borderTop: "1px solid var(--border)",
          fontSize: 11,
          lineHeight: 1.45,
          color: "var(--faint)",
          flexShrink: 0,
        }}
      >
        BRF/DDS ayrıntıları (mesh sayısı, doku bağı) yakında — Rust BRF ayrıştırıcısı yolda.
      </div>
    </div>
  );
}
