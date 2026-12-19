// "Ekle" inspector tab (S19b): add-object library for the five SCO object
// types. Props/items come from project records + Atlas table entries; numeric
// table ids are prefilled from Atlas numeric detail where available and are
// always editable because the combined project+Native order is only an
// estimate until a build (SAHNE_ATOLYESI §4.5). Plants fall back to a manual
// numeric id when `flora_kinds` is unavailable. New objects take the file's
// own `unk`; for a 0-object file the backend asks for explicit confirmation
// before writing 0 (never a fabricated constant).

import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, Plus, RefreshCw } from "lucide-react";
import {
  api,
  inTauri,
  type AtlasTableEntry,
  type SceneAddItemPayload,
  type SceneObjectDto,
  type SceneOpPayload,
  type TableRecord,
} from "../../../api";
import VirtualList from "./VirtualList";
import { parseNumber } from "./transform";

type Cat = "prop" | "entry" | "item" | "plant" | "passage";

const CATS: Array<{ id: Cat; typeRaw: number; label: string; table: string | null }> = [
  { id: "prop", typeRaw: 0, label: "Scene Props", table: "scene_props" },
  { id: "entry", typeRaw: 1, label: "Entry Point", table: null },
  { id: "item", typeRaw: 2, label: "Item Kinds", table: "items" },
  { id: "plant", typeRaw: 4, label: "Plants", table: "flora_kinds" },
  { id: "passage", typeRaw: 5, label: "Passage", table: null },
];

interface CatalogItem {
  key: string;
  name: string;
  label: string;
  source: string;
  detail?: string;
  numericId: number | null;
}

function normalizeTr(s: string): string {
  return s.toLocaleLowerCase("tr");
}

function meshesOfRecord(record: TableRecord): string | null {
  const f = record.fields.find((x) => x.name === "mesh_name") ?? record.fields.find((x) => x.name === "mesh");
  if (!f) return null;
  if (typeof f.value === "string" && f.value.trim()) return f.value.trim();
  const t = f.text.trim().replace(/^["']|["']$/g, "");
  return t || null;
}

interface Props {
  workspace: string | null;
  writable: boolean;
  version: number | null;
  demo?: boolean;
  objects: SceneObjectDto[];
  propRecords?: TableRecord[];
  placement: [number, number, number];
  apply: (op: SceneOpPayload) => Promise<void>;
}

const smallInput: React.CSSProperties = {
  width: 72,
  height: 22,
  padding: "0 4px",
  fontSize: "var(--fs-sm)",
  background: "var(--bg)",
  color: "var(--text)",
  border: "1px solid var(--border)",
  borderRadius: 4,
  fontFamily: "var(--mono, monospace)",
};

export default function AddLibrary({
  workspace,
  writable,
  version,
  demo,
  objects,
  propRecords,
  placement,
  apply,
}: Props) {
  const [cat, setCat] = useState<Cat>("prop");
  const [filter, setFilter] = useState("");
  const [catalog, setCatalog] = useState<CatalogItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [loadNote, setLoadNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [manualId, setManualId] = useState("0");
  const [manualTag, setManualTag] = useState("");
  const [variation1, setVariation1] = useState("0");
  const [variation2, setVariation2] = useState("0");
  const [busy, setBusy] = useState(false);
  const editable = writable && !demo;

  const catDef = CATS.find((c) => c.id === cat)!;

  useEffect(() => {
    setSelectedKey(null);
    setError(null);
    setLoadNote(null);
    if (!catDef.table) {
      setCatalog([]);
      if (cat === "entry") {
        // Suggest the next entry number: max entry variation_1 + 1.
        const maxEntry = objects
          .filter((o) => o.typeRaw === 1)
          .reduce((m, o) => Math.max(m, o.variation1), 0);
        setVariation1(String(maxEntry + 1));
        setVariation2("0");
        setManualId("0");
        setManualTag("");
      } else {
        setVariation1("0");
        setVariation2("0");
        setManualId("0");
        setManualTag("");
      }
      return;
    }
    if (!inTauri || !workspace) {
      // HTTP demo: only project records if any (none in demo) + manual id.
      setCatalog([]);
      setLoadNote("Salt okur demo: katalog boş; masaüstünde proje + Atlas kayıtları yüklenir.");
      return;
    }
    let cancelled = false;
    setLoading(true);
    void api
      .atlasTableEntries(catDef.table, workspace)
      .then((entries: AtlasTableEntry[]) => {
        if (cancelled) return;
        const items: CatalogItem[] = entries.map((e, i) => {
          const numeric = e.source === "native" && e.detail && /^\d+$/.test(e.detail) ? Number(e.detail) : null;
          return {
            key: `${e.source}:${e.id}:${i}`,
            name: e.id,
            label: e.label || e.id,
            source: e.source,
            detail: e.detail,
            numericId: numeric,
          };
        });
        if (items.length === 0 && cat === "prop" && propRecords && propRecords.length > 0) {
          for (const r of propRecords) {
            const mesh = meshesOfRecord(r);
            items.push({
              key: `project:${r.id}:${r.file}:${r.line}`,
              name: r.id,
              label: mesh ? `${r.id} · ${mesh}` : r.id,
              source: "project",
              detail: `${r.file}:${r.line}`,
              numericId: null,
            });
          }
        }
        setCatalog(items);
        if (items.length === 0) {
          setLoadNote(
            cat === "plant"
              ? "Bitki kütüphanesi (flora_kinds) atlas'ta bulunamadı; bitki kimliğini elle girin."
              : "Bu tablo için kayıt bulunamadı; id ve etiketi elle girin.",
          );
        }
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setCatalog([]);
        setLoadNote(`Katalog yüklenemedi: ${e instanceof Error ? e.message : String(e)}`);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cat, workspace, propRecords]);

  const filtered = useMemo(() => {
    const needle = normalizeTr(filter.trim());
    if (!needle) return catalog;
    return catalog.filter((c) =>
      normalizeTr(`${c.name} ${c.label} ${c.source} ${c.detail ?? ""}`).includes(needle),
    );
  }, [catalog, filter]);

  const selected = selectedKey ? catalog.find((c) => c.key === selectedKey) ?? null : null;

  const pick = (item: CatalogItem) => {
    setSelectedKey(item.key);
    setManualId(item.numericId !== null ? String(item.numericId) : "");
    setManualTag(item.name);
  };

  const add = async () => {
    setError(null);
    if (!editable) {
      setError("Salt okur: ekleme kapalıdır.");
      return;
    }
    const idNum = parseNumber(manualId);
    if (idNum === null || !Number.isInteger(idNum) || idNum < 0) {
      setError("Tablo ID negatif olmayan bir tam sayı olmalı.");
      return;
    }
    const v1 = parseNumber(variation1);
    const v2 = parseNumber(variation2);
    if (v1 === null || v2 === null || !Number.isInteger(v1) || !Number.isInteger(v2) || v1 < 0 || v2 < 0) {
      setError("Varyasyon değerleri negatif olmayan tam sayı olmalı.");
      return;
    }
    if ((cat === "prop" || cat === "item" || cat === "plant") && !selected && !manualTag.trim()) {
      setError("Önce listeden bir kayıt seçin ya da etiketi elle girin.");
      return;
    }
    const typeRaw = catDef.typeRaw;
    const base: SceneAddItemPayload = {
      typeRaw,
      id: typeRaw === 1 || typeRaw === 5 ? 0 : Math.round(idNum),
      pos: placement,
      tag: typeRaw === 1 || typeRaw === 5 ? "" : manualTag.trim(),
      variation1: Math.round(v1),
      variation2: Math.round(v2),
      scale: version === 2 ? null : [1, 1, 1],
    };
    setBusy(true);
    try {
      try {
        await apply({ kind: "addObjects", items: [base] });
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : String(e);
        if (msg.startsWith("SCO-E-UNK-NO-SAMPLE")) {
          const ok = window.confirm(
            "Bu dosyada hiç nesne yok; dosyanın kendi 'unk' değeri örnek alınamıyor. İlk nesne için geçici 0 yazılacak (oyun deneyiyle doğrulanmalı). Devam edilsin mi?",
          );
          if (!ok) return;
          await apply({ kind: "addObjects", items: [{ ...base, allowUnkZero: true }] });
        } else {
          throw e;
        }
      }
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
      <div style={{ display: "flex", gap: 3, padding: "6px 8px 4px", flexWrap: "wrap" }}>
        {CATS.map((c) => (
          <button
            key={c.id}
            type="button"
            className={`uw-pill ${cat === c.id ? "active" : ""}`}
            style={{ fontSize: "var(--fs-xs)", padding: "2px 6px" }}
            onClick={() => setCat(c.id)}
          >
            {c.label}
          </button>
        ))}
      </div>
      {!editable && (
        <div className="uw-banner" style={{ margin: "0 8px 4px", fontSize: "var(--fs-sm)" }}>
          {demo ? "Salt okur demo: ekleme kapalıdır." : "Bu belge salt okurdur; ekleme kapalıdır."}
        </div>
      )}
      {error && (
        <div className="uw-banner uw-banner-error" style={{ margin: "0 8px 4px", fontSize: "var(--fs-sm)", whiteSpace: "pre-wrap" }}>
          {error}
        </div>
      )}
      {catDef.table && (
        <>
          <div style={{ display: "flex", gap: 4, padding: "0 8px 4px" }}>
            <div className="uw-search" style={{ flex: 1, height: 24 }}>
              <input
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                onKeyDown={(e) => e.stopPropagation()}
                placeholder="Ad, etiket, kaynak ara…"
              />
            </div>
            {loading && <RefreshCw size={12} style={{ alignSelf: "center" }} />}
          </div>
          {loadNote && (
            <div style={{ margin: "0 8px 4px", fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
              <AlertTriangle size={10} /> {loadNote}
            </div>
          )}
          <div style={{ height: 190, borderTop: "1px solid var(--border)", borderBottom: "1px solid var(--border)", marginBottom: 6 }}>
            <VirtualList
              items={filtered}
              rowHeight={40}
              keyOf={(c) => c.key}
              empty={
                <div style={{ padding: 10, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  {loading ? "Katalog yükleniyor…" : catalog.length === 0 ? "Kayıt yok — aşağıdan elle girin." : "Eşleşen kayıt yok."}
                </div>
              }
              renderRow={(c) => {
                const sel = c.key === selectedKey;
                return (
                  <div
                    role="button"
                    tabIndex={0}
                    className={`uw-list-row ${sel ? "selected" : ""}`}
                    style={{
                      height: 40,
                      padding: "3px 8px",
                      cursor: "pointer",
                      display: "flex",
                      alignItems: "center",
                      gap: 6,
                      background: sel ? "rgba(79,195,247,0.14)" : "transparent",
                    }}
                    onClick={() => pick(c)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.preventDefault();
                        pick(c);
                      }
                    }}
                  >
                    <div style={{ flex: 1, minWidth: 0 }}>
                      <div className="mono" style={{ fontSize: "var(--fs-sm)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                        {c.label}
                      </div>
                      <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                        {c.name}
                        {c.numericId !== null ? ` · id ${c.numericId}` : ""}
                        {c.detail ? ` · ${c.detail}` : ""}
                      </div>
                    </div>
                    <span className="uw-badge" style={{ fontSize: "var(--fs-xs)", padding: "1px 4px" }}>
                      {c.source}
                    </span>
                  </div>
                );
              }}
            />
          </div>
        </>
      )}

      <div className="uw-scroll" style={{ flex: 1, minHeight: 0, padding: "0 10px 10px", fontSize: "var(--fs-sm)", display: "flex", flexDirection: "column", gap: 5 }}>
        {cat === "entry" && (
          <div style={{ color: "var(--muted)" }}>
            Entry Point: numara (varyasyon 1) = giriş no; id 0, etiket boş. Yeni öneri = mevcut en büyük + 1.
          </div>
        )}
        {cat === "passage" && (
          <div style={{ color: "var(--muted)" }}>
            Passage: id 0, etiket boş; varyasyon 1/2 anlamı tip başına oyun deneyiyle doğrulanır. Sahne
            kaydındaki passages/chest_troops listelerini hatırlatıcı olarak kontrol edin.
          </div>
        )}
        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <span style={{ width: 78, color: "var(--muted)" }}>Etiket (tag)</span>
          <input
            value={manualTag}
            disabled={cat === "entry" || cat === "passage"}
            onChange={(e) => setManualTag(e.target.value)}
            onKeyDown={(e) => e.stopPropagation()}
            style={{ ...smallInput, width: 170, fontFamily: "inherit" }}
          />
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <span style={{ width: 78, color: "var(--muted)" }}>Tablo ID</span>
          <input
            value={manualId}
            disabled={cat === "entry" || cat === "passage"}
            onChange={(e) => setManualId(e.target.value)}
            onKeyDown={(e) => e.stopPropagation()}
            style={smallInput}
          />
          <span style={{ color: "var(--faint)", fontSize: "var(--fs-xs)" }}>
            {selected?.numericId !== null && selected?.numericId !== undefined
              ? "Atlas sırasından önerildi; derleme sonrası düzeltilebilir"
              : cat === "prop" || cat === "item" || cat === "plant"
                ? "Tahmini dizin — derleme sonrası tablo sırasıyla doğrulayın"
                : ""}
          </span>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <span style={{ width: 78, color: "var(--muted)" }}>Varyasyon 1/2</span>
          <input
            value={variation1}
            onChange={(e) => setVariation1(e.target.value)}
            onKeyDown={(e) => e.stopPropagation()}
            style={{ ...smallInput, width: 54 }}
          />
          <input
            value={variation2}
            disabled={cat === "entry"}
            onChange={(e) => setVariation2(e.target.value)}
            onKeyDown={(e) => e.stopPropagation()}
            style={{ ...smallInput, width: 54 }}
          />
        </div>
        <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
          Yerleştirme noktası: ({placement.map((v) => v.toFixed(2)).join(", ")}) — seçili nesne yoksa sahne
          merkezi. Eklendikten sonra konumu Özellikler'den veya G/T araçlarıyla değiştirin.
          {version === 2 ? " v2'de ölçek alanı yok." : ""}
        </div>
        <button
          type="button"
          className="uw-btn uw-btn-primary uw-btn-sm"
          disabled={!editable || busy}
          onClick={() => void add()}
          style={{ alignSelf: "flex-start" }}
        >
          <Plus size={12} /> {busy ? "Ekleniyor…" : "Nesneyi Ekle"}
        </button>
      </div>
    </div>
  );
}
