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
/** Tür filtresi: bir grup ya da hepsi. */
type TypeFilter = GroupKey | "all";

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

/** Kısa tür etiketi (proje varlıkları satırlarında ve alt grup başlıklarında). */
const KIND_LABELS: Record<GroupKey, string> = {
  model: "Model",
  image: "Doku & Görsel",
  audio: "Ses",
  other: "Diğer",
};

function extOf(entry: FileEntry): string {
  const raw = entry.ext || entry.name.split(".").pop() || "";
  return raw.toLowerCase().replace(/^\./, "");
}

function cleanRel(rel: string): string {
  return rel.replace(/\\/g, "/").replace(/\/+$/, "");
}

/** Türkçe küçük harf: "I"→"ı", "İ"→"i" eşlemesi için arama iki tarafta da bunu kullanır. */
function trLower(s: string): string {
  return s.toLocaleLowerCase("tr-TR");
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

/** Proje varlığı mı: çalışma alanına göreli yol `assets/` ile başlar (büyük/küçük harf duyarsız). */
function isProjectAsset(entry: FileEntry): boolean {
  return cleanRel(entry.rel || "").toLowerCase().startsWith("assets/");
}

function relDir(entry: FileEntry): string {
  const rel = cleanRel(entry.rel);
  const idx = rel.lastIndexOf("/");
  return idx >= 0 ? rel.slice(0, idx) : "";
}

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
  kindLabel,
  fullRel,
}: {
  entry: FileEntry;
  group: GroupKey;
  onOpen: () => void;
  onExternal: () => void;
  /** Verilirse satırda tür etiketi rozeti gösterilir (proje varlıkları bölümü). */
  kindLabel?: string;
  /** true ise ana satır dosya adı yerine tam rel yolu gösterir. */
  fullRel?: boolean;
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
          {fullRel ? cleanRel(entry.rel) : entry.name}
        </span>
        {!fullRel && dir && (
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
        {kindLabel && (
          <span
            style={{
              fontSize: 10.5,
              lineHeight: "16px",
              color: "var(--muted)",
              whiteSpace: "nowrap",
              flexShrink: 0,
            }}
          >
            {kindLabel}
          </span>
        )}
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
  const [typeFilter, setTypeFilter] = useState<TypeFilter>("all");
  const [collapsed, setCollapsed] = useState<Set<GroupKey>>(new Set());
  // Proje varlıkları bölümünün elle aç/kapa seçimi; null = otomatik (20'den çok kayıtta kapalı).
  const [projectOverride, setProjectOverride] = useState<boolean | null>(null);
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
      if (seqRef.current === seq) setEntries(list.entries);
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
    setTypeFilter("all");
    setCollapsed(new Set());
    setProjectOverride(null);
  }, [workspace]);

  const searching = query.trim().length > 0;
  const filtering = searching || typeFilter !== "all";

  const grouped = useMemo(() => {
    const q = trLower(query.trim());
    const map: Record<GroupKey, FileEntry[]> = { model: [], image: [], audio: [], other: [] };
    for (const entry of entries) {
      if (entry.kind !== "file") continue;
      const group = groupOf(entry);
      if (!group) continue;
      if (typeFilter !== "all" && group !== typeFilter) continue;
      if (q && !trLower(`${entry.name} ${entry.rel}`).includes(q)) continue;
      map[group].push(entry);
    }
    (Object.keys(map) as GroupKey[]).forEach((key) => {
      map[key].sort((a, b) => a.rel.toLowerCase().localeCompare(b.rel.toLowerCase()));
    });
    return map;
  }, [entries, query, typeFilter]);

  // Proje varlıkları (assets/): aynı liste, aynı arama + tür filtresi; tür groupOf'tan,
  // sınıflandırılamayanlar "other"a düşer (assets/ altındaki her dosya listelenir).
  const projectGrouped = useMemo(() => {
    const q = trLower(query.trim());
    const map: Record<GroupKey, FileEntry[]> = { model: [], image: [], audio: [], other: [] };
    for (const entry of entries) {
      if (entry.kind !== "file") continue;
      if (!isProjectAsset(entry)) continue;
      const group = groupOf(entry) ?? "other";
      if (typeFilter !== "all" && group !== typeFilter) continue;
      if (q && !trLower(`${entry.name} ${entry.rel}`).includes(q)) continue;
      map[group].push(entry);
    }
    (Object.keys(map) as GroupKey[]).forEach((key) => {
      map[key].sort((a, b) => a.rel.toLowerCase().localeCompare(b.rel.toLowerCase()));
    });
    return map;
  }, [entries, query, typeFilter]);
  const projectVisibleCount =
    projectGrouped.model.length +
    projectGrouped.image.length +
    projectGrouped.audio.length +
    projectGrouped.other.length;
  // Mevcut bölümler varsayılan açık başlar; bu bölüm 20'den çok kayıtla kapalı gelir
  // (elle açılırsa seçim kalır, filtre/arama varken zorla açık — diğer bölümlerle aynı).
  const projectAutoCollapsed = projectVisibleCount > 20;
  const projectIsCollapsed = !filtering && (projectOverride ?? projectAutoCollapsed);

  /** Filtresiz grup sayıları: çipler ve başlık toplamı bunlardan gelir. */
  const groupCounts = useMemo(() => {
    const counts: Record<GroupKey, number> = { model: 0, image: 0, audio: 0, other: 0 };
    for (const entry of entries) {
      if (entry.kind !== "file") continue;
      const group = groupOf(entry);
      if (group) counts[group] += 1;
    }
    return counts;
  }, [entries]);
  const totalAssets = groupCounts.model + groupCounts.image + groupCounts.audio + groupCounts.other;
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

  const toggleProjectSection = () => {
    setProjectOverride(!(projectOverride ?? projectAutoCollapsed));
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

      {/* type filter */}
      {totalAssets > 0 && (
        <div
          role="group"
          aria-label="Varlık türü filtresi"
          style={{
            flexShrink: 0,
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            gap: 6,
            padding: "4px 12px 2px",
          }}
        >
          {(
            [
              { key: "all" as TypeFilter, label: "Tümü", title: "Tüm varlık türleri", count: totalAssets },
              { key: "model" as TypeFilter, label: "Modeller", title: SECTIONS[0].title, count: groupCounts.model },
              { key: "image" as TypeFilter, label: "Doku & Görsel", title: SECTIONS[1].title, count: groupCounts.image },
              { key: "audio" as TypeFilter, label: "Ses", title: SECTIONS[2].title, count: groupCounts.audio },
              { key: "other" as TypeFilter, label: "Diğer", title: SECTIONS[3].title, count: groupCounts.other },
            ]
          ).map((chip) => {
            const active = typeFilter === chip.key;
            return (
              <button
                key={chip.key}
                type="button"
                className={`uw-pill ${active ? "active" : ""}`}
                aria-pressed={active}
                title={`${chip.title}: ${chip.count}`}
                onClick={() => setTypeFilter(chip.key)}
              >
                {chip.label}
                <span className="mono" style={{ fontSize: 11, opacity: 0.8 }}>
                  {chip.count}
                </span>
              </button>
            );
          })}
        </div>
      )}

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
        {!loading && !error && visibleCount === 0 && projectVisibleCount === 0 && (
          <div style={{ padding: "10px 12px", fontSize: 12.5, color: "var(--muted)" }}>
            {filtering ? "Eşleşen varlık yok" : "Bu klasörde varlık bulunamadı"}
          </div>
        )}
        {SECTIONS.map((section) => {
          const items = grouped[section.key];
          if (items.length === 0) return null;
          const isCollapsed = !filtering && collapsed.has(section.key);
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
              {!isCollapsed && (
                <div
                  style={{
                    display: "grid",
                    gridTemplateColumns: "repeat(auto-fill, minmax(220px, 1fr))",
                    gap: 8,
                    padding: "6px 14px 12px",
                  }}
                >
                  {items.map((entry) => (
                    <div
                      key={entry.path}
                      role="button"
                      tabIndex={0}
                      className="uw-card"
                      title={entry.rel}
                      onClick={() => openEntry(entry, section.key)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          openEntry(entry, section.key);
                        }
                      }}
                      style={{
                        padding: "10px 12px",
                        display: "flex",
                        flexDirection: "column",
                        gap: 6,
                        cursor: "pointer",
                        minWidth: 0,
                      }}
                    >
                      <div style={{ display: "flex", alignItems: "center", gap: 7, minWidth: 0 }}>
                        {section.icon}
                        <span
                          style={{
                            flex: 1,
                            minWidth: 0,
                            fontSize: 12.5,
                            fontWeight: 600,
                            color: "var(--text-strong)",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                          }}
                        >
                          {entry.name}
                        </span>
                        <span className="uw-badge" style={{ fontSize: 10, height: 18 }}>
                          {(entry.ext || "dosya").toUpperCase()}
                        </span>
                      </div>
                      <div style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0 }}>
                        <span
                          className="mono"
                          style={{
                            flex: 1,
                            minWidth: 0,
                            fontSize: 11,
                            color: "var(--faint)",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                          }}
                        >
                          {entry.rel}
                        </span>
                        <button
                          type="button"
                          className="uw-btn uw-btn-ghost uw-btn-sm"
                          style={{ height: 20, padding: "0 5px", fontSize: 10.5 }}
                          onClick={(e) => {
                            e.stopPropagation();
                            void openExternal(entry, "Harici uygulamada açılıyor");
                          }}
                        >
                          Dışarıda
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          );
        })}
        {projectVisibleCount > 0 && (
          <div style={{ marginTop: 8 }}>
            <button
              type="button"
              aria-expanded={!projectIsCollapsed}
              title="Proje varlıkları (assets/)"
              onClick={toggleProjectSection}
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
              {projectIsCollapsed ? (
                <ChevronRight size={14} style={{ color: "var(--faint)", flexShrink: 0 }} />
              ) : (
                <ChevronDown size={14} style={{ color: "var(--faint)", flexShrink: 0 }} />
              )}
              <FolderOpen size={15} strokeWidth={1.7} style={{ color: "var(--syn-fn)", flexShrink: 0 }} />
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
                Proje varlıkları (assets/)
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
                {projectVisibleCount}
              </span>
            </button>
            {!projectIsCollapsed &&
              SECTIONS.map((sub) => {
                const items = projectGrouped[sub.key];
                if (items.length === 0) return null;
                return (
                  <div key={sub.key}>
                    <div style={{ padding: "6px 12px 2px", fontSize: 11.5, fontWeight: 500, color: "var(--muted)" }}>
                      {KIND_LABELS[sub.key]} ({items.length})
                    </div>
                    {items.map((entry) => (
                      <AssetRow
                        key={entry.path}
                        entry={entry}
                        group={sub.key}
                        fullRel
                        kindLabel={KIND_LABELS[sub.key]}
                        onOpen={() => openEntry(entry, sub.key)}
                        onExternal={() => void openExternal(entry, "Harici uygulamada açılıyor")}
                      />
                    ))}
                  </div>
                );
              })}
          </div>
        )}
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
        BRF dosyalarına tıklayarak 3B Model panelinde mesh ve malzeme önizlemesi açabilirsiniz.
      </div>
    </div>
  );
}
