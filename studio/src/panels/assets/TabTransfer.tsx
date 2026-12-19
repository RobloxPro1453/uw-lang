// "Aktar" tab of the S25a Asset Atelier (read-only): import/export and LOD
// matrix from VARLIK_ATOLYESI.md §6, with explicit disabled reasons. No
// transfer runs in S25a; every action button is disabled with its stage.

import { useMemo, useState } from "react";
import { ArrowLeftRight, Search } from "lucide-react";
import { Btn, ReadOnlyNote, inputStyle } from "./uiBits";

interface TransferRow {
  id: string;
  category: "model" | "texture" | "audio" | "scene" | "lod" | "tool";
  operation: string;
  formats: string;
  stage: string;
  state: "next" | "p1" | "p2" | "license" | "read-only" | "ready";
  reason: string;
}

const ROWS: readonly TransferRow[] = [
  {
    id: "static-mesh",
    category: "model",
    operation: "Statik mesh dışa / içe",
    formats: "OBJ, PLY, DXF, DAE, OFF",
    stage: "P1 — OBJ önce; DXF/OFF P2",
    state: "p1",
    reason: "OBJ kendi yazıcı/okuyucumuzla P1'de (temiz oda); bu görev salt okur.",
  },
  {
    id: "skinned-mesh",
    category: "model",
    operation: "Derili mesh + iskelet + animasyon",
    formats: "SMD, MA/MB (eski)",
    stage: "P1 — SMD dışa; içe P1–P2; MA/MB P2",
    state: "p2",
    reason: "S22 veri modeli hazır; dışa aktarma P1–P2. SMD ölçek/eksen davranışı sentetik fixture ile doğrulanmalı.",
  },
  {
    id: "vertex-anim",
    category: "model",
    operation: "Vertex animasyon",
    formats: "MD3, MD3 paketleri",
    stage: "P2 — S22 ek kareleri",
    state: "p2",
    reason: "Ek kare dışa/içe aktarma P2; bu görevde yalnız okuma S26'da mevcut.",
  },
  {
    id: "collision-obj",
    category: "scene",
    operation: "Çarpışma gövdesi dışa / içe",
    formats: "OBJ (collision), body ağacı",
    stage: "P1",
    state: "p1",
    reason: "Body ağacı S26'da salt okunur görüntülenir; düzenleme ve OBJ aktarımı P1.",
  },
  {
    id: "brf-import-export",
    category: "model",
    operation: "BRF içe / dışa aktar",
    formats: "Seçili / yeni .brf",
    stage: "P1 - Dalga 3 (ayrı iş)",
    state: "next",
    reason: "BRF içe/dışa aktarma (nesne alıp başka BRF'ye kopyalama) 3B/Materyal sekmelerindeki Override ve + Yeni ile yapılır; OBJ/SMD vb. içe-dışa P1 (Dalga 3) tasarımda kapalıdır.",
  },
  {
    id: "blender",
    category: "model",
    operation: "Blender köprüsü (dış süreç)",
    formats: "GLB / GLTF",
    stage: "P1",
    state: "p1",
    reason: "Kullanıcının kurulu Blender'ı dış süreçle çağrılır; GPL kodu paketlenmez. Dalga 3.",
  },
  {
    id: "texture-export",
    category: "texture",
    operation: "Doku dışa aktarma",
    formats: "DDS → PNG (S24 hazır), PNG/JPEG/WebP/TGA",
    stage: "P0 - Doku sekmesinde çalışıyor (DDS→PNG)",
    state: "ready",
    reason: "Seçili DDS mip seviyesi Doku sekmesindeki 'DDS → PNG' düğmesiyle PNG olarak dışa aktarılır; diğer biçimler (JPEG/WebP/TGA) P1'dir.",
  },
  {
    id: "texture-write",
    category: "texture",
    operation: "Doku yazma / Görsel → DDS",
    formats: "DXT1, DXT3, DXT5, BC5, RGBA8; mip veya :nomip",
    stage: "P0 - Doku sekmesinde çalışıyor (Görsel→DDS, Doku > Düzenle)",
    state: "ready",
    reason: "Görsel→DDS dönüştürme ve bağlamlı Doku > Düzenle kaydı Doku sekmesinde canlıdır (DXT1/3/5, BC5, RGBA8 + mip; yedekli atomik kayıt).",
  },
  {
    id: "audio-export",
    category: "audio",
    operation: "Ses dışa aktar / dosya değiştir",
    formats: "WAV dışa aktarma; dosya değiştirme",
    stage: "P1 — rodio + izinli decoder seti",
    state: "license",
    reason: "Yalnız MIT/Apache çözücüler; Symphonia MPL-2.0 alınmaz. Lisans kararı ve bağımlılık Dalga 3'te.",
  },
  {
    id: "drag-drop",
    category: "tool",
    operation: "Sürükle-bırak",
    formats: "Dosya → BRF/OBJ vb. → Aktar veya 3B",
    stage: "P1",
    state: "p1",
    reason: "Hedef üzerine yazma onayı ve yedek zorunlu; Dalga 3.",
  },
  {
    id: "lod-generate",
    category: "lod",
    operation: "Otomatik LOD üretimi",
    formats: "Yeni mesh ad.lodN (kaynak değişmez, geri alınabilir)",
    stage: "P1 — kalite ölçütü + oyun CHECKUP",
    state: "p1",
    reason: "GPL OpenBRF LOD algoritması kullanılmaz; kendi algoritmamız ve kalite ölçümü sonraki iş. LOD listeleme S26'da hazır.",
  },
  {
    id: "mesh-tools",
    category: "tool",
    operation: "Mesh araçları",
    formats: "Normaller/teğetler, birleştir, backface, köşe rengi/HSB, AO, aynala/ölçekle/döndür, UV dönüşümü, adapt-to-res",
    stage: "P1/P2 — S25 sonrası ayrı iş",
    state: "p2",
    reason: "Formüller kendi kodumuzla; GPL kod kopyalanmaz. Bu görev salt okur.",
  },
  {
    id: "lod-view",
    category: "lod",
    operation: "LOD görüntüleme / seçici",
    formats: "ad.lodN gruplama, LOD gizle",
    stage: "S26 (3B sekmesinde hazır)",
    state: "read-only",
    reason: "3B sekmesindeki 'LOD gizle' ve mesh listesi S26 görüntüleyicisinden gelir; salt okunur.",
  },
];

const CATEGORY_LABELS: Record<TransferRow["category"], string> = {
  model: "Model / BRF",
  texture: "Doku",
  audio: "Ses",
  scene: "Sahne / Çarpışma",
  lod: "LOD",
  tool: "Araç",
};

const STATE_LABELS: Record<TransferRow["state"], string> = {
  next: "P1 (Dalga 3)",
  p1: "P1",
  p2: "P2",
  license: "Lisans kararı bekliyor",
  "read-only": "Salt okur hazır",
  ready: "Hazır (Doku sekmesi)",
};

export default function TabTransfer() {
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState<"all" | TransferRow["category"]>("all");
  const filtered = useMemo(() => {
    const q = search.trim().toLocaleLowerCase("tr");
    return ROWS.filter((r) => {
      if (category !== "all" && r.category !== category) return false;
      if (!q) return true;
      return `${r.operation} ${r.formats} ${r.stage} ${r.reason}`.toLocaleLowerCase("tr").includes(q);
    });
  }, [search, category]);

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, minWidth: 0 }}>
      <div style={{ flexShrink: 0, display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", padding: "5px 10px", borderBottom: "1px solid var(--border)", background: "var(--surface-subtle)" }}>
        <ArrowLeftRight size={14} style={{ color: "var(--muted)" }} />
        <span style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>Aktar — içe / dışa aktarma ve LOD matrisi</span>
        <div className="uw-search" style={{ width: 190, height: 24 }}>
          <Search size={12} color="var(--muted)" style={{ flexShrink: 0 }} />
          <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder="İşlem / biçim ara…" />
        </div>
        <select aria-label="Kategori filtresi" value={category} onChange={(e) => setCategory(e.target.value as "all" | TransferRow["category"])} style={{ ...inputStyle, width: "auto" }} title="Kategori">
          <option value="all">Tüm kategoriler</option>
          {(Object.keys(CATEGORY_LABELS) as TransferRow["category"][]).map((c) => (
            <option key={c} value={c}>{CATEGORY_LABELS[c]}</option>
          ))}
        </select>
        <span style={{ flex: 1 }} />
        <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>{filtered.length}/{ROWS.length} işlem · Doku sekmeleri açık, model aktarımı Dalga 3</span>
      </div>

      <div style={{ flex: 1, minHeight: 32, overflow: "auto", padding: "8px 12px 16px" }}>
        <div style={{ border: "1px solid var(--border)", borderRadius: 2, overflow: "hidden", background: "var(--surface)" }}>
          <table className="uw-table" style={{ fontSize: "var(--fs-sm)" }}>
            <thead>
              <tr>
                <th style={{ width: 110 }}>Kategori</th>
                <th style={{ width: 190 }}>İşlem</th>
                <th>Biçimler / kapsam</th>
                <th style={{ width: 190 }}>Aşama</th>
                <th style={{ width: 132 }}>Durum</th>
                <th style={{ width: 96 }}>Eylem</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((r) => (
                <tr key={r.id}>
                  <td style={{ color: "var(--muted)" }}>{CATEGORY_LABELS[r.category]}</td>
                  <td style={{ color: "var(--text-strong)", fontWeight: 500 }}>{r.operation}</td>
                  <td>
                    <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text)" }}>{r.formats}</div>
                    <div style={{ marginTop: 2, fontSize: "var(--fs-xs)", color: "var(--muted)", lineHeight: 1.5 }}>{r.reason}</div>
                  </td>
                  <td style={{ color: "var(--muted)", fontSize: "var(--fs-sm)" }}>{r.stage}</td>
                  <td>
                    <span
                      className={`uw-badge ${
                        r.state === "next"
                          ? "uw-badge-warning"
                          : r.state === "p1"
                            ? "uw-badge-accent"
                            : r.state === "license"
                              ? "uw-badge-error"
                              : r.state === "ready"
                                ? "uw-badge-success"
                                : "uw-badge"
                      }`}
                    >
                      {STATE_LABELS[r.state]}
                    </span>
                  </td>
                  <td>
                    <Btn disabled title={r.reason} style={{ height: 22 }}>
                      {r.state === "ready" ? "Doku sekmesinde" : r.state === "read-only" ? "Salt okur" : "Kapalı (Dalga 3)"}
                    </Btn>
                  </td>
                </tr>
              ))}
              {filtered.length === 0 && (
                <tr>
                  <td colSpan={6} style={{ color: "var(--muted)", padding: "16px 10px", textAlign: "center" }}>
                    Aramaya uyan aktarım işlemi yok.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>

        <ReadOnlyNote>
          Doku içe/dışa aktarma (DDS→PNG, Görsel→DDS, Doku &gt; Düzenle) Doku sekmesinde çalışır; model/mesh aktarımı, sürükle-bırak ve LOD üretimi Dalga 3 (P1-P2) tasarımda kapalıdır. Her hedef üzerine yazmada onay + yedek zorunludur. LOD üretimi GPL algoritma kopyalamaz; kendi kalite ölçümü ve oyun CHECKUP'ı ile gelir.
        </ReadOnlyNote>
      </div>
    </div>
  );
}
