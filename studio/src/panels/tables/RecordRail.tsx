// S08 right rail for the remaining 25 record tables: reverse references
// (who uses this record), forward reference check, text-search code hits,
// table-specific cards (map link, mesh preview, faction relations/color,
// story/translation bridges) and the raw/unverified notes.

import { useEffect, useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { ExternalLink } from "lucide-react";
import BrfMeshScene from "../../components/BrfMeshScene";
import type { TableRecord } from "../../api";
import type { ItemBrfIndex } from "./itemBrfIndex";
import { getTableMeta, type TableBridge, type TableMeta as Meta } from "./tableForms";
import {
  parseTypedTupleList,
  type WorkshopSchema,
  type WorkshopSchemaField,
} from "./workshopModel";

const sectionTitle: CSSProperties = {
  fontSize: "var(--fs-sm)",
  fontWeight: 700,
  letterSpacing: "0.04em",
  textTransform: "uppercase",
  color: "var(--muted)",
  margin: "10px 0 5px",
};

const linkBtn: CSSProperties = {
  height: 22,
  fontSize: "var(--fs-sm)",
  padding: "0 6px",
  color: "var(--link)",
};

export interface ReverseUseGroup {
  sourceTable: string;
  entries: Array<{ id: string; detail: string }>;
}

export interface ForwardRefRow {
  field: string;
  label: string;
  targetTable: string;
  value: string;
  ok: boolean;
}

export interface RecordCodeHit {
  file: string;
  line: number;
  text: string;
}

export interface RecordRailProps {
  table: string;
  schema: WorkshopSchema;
  meta: Meta;
  record: TableRecord;
  display: (sf: WorkshopSchemaField, partName?: string) => string;
  reverseUses: ReverseUseGroup[];
  forwardRefs: ForwardRefRow[];
  codeHits: RecordCodeHit[];
  codeHitsLoading: boolean;
  codeHitsTruncated: boolean;
  brfIndex: ItemBrfIndex;
  onOpenRecord: (table: string, id: string) => void;
  onOpenCodeHit: (file: string, line: number) => void;
  onOpenAsset: (path: string, meshName: string) => void;
  onOpenBridge: (bridge: TableBridge) => void;
}

function parseColorNumber(raw: string): number | null {
  const t = raw.trim();
  if (/^0x[0-9a-fA-F]+$/.test(t)) {
    const v = Number.parseInt(t.slice(2), 16);
    return Number.isFinite(v) && v <= 0xffffff ? v : null;
  }
  if (/^\d+$/.test(t)) {
    const v = Number.parseInt(t, 10);
    return Number.isFinite(v) && v <= 0xffffff ? v : null;
  }
  return null;
}

function baseName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

export default function RecordRail(props: RecordRailProps) {
  const {
    table,
    schema,
    meta,
    display,
    reverseUses,
    forwardRefs,
    codeHits,
    codeHitsLoading,
    codeHitsTruncated,
    brfIndex,
    onOpenRecord,
    onOpenCodeHit,
    onOpenAsset,
    onOpenBridge,
  } = props;
  const [sceneError, setSceneError] = useState<string | null>(null);
  const sfOf = (name: string) => schema.fields.find((f) => f.name === name);
  const textOf = (name: string): string => {
    const sf = sfOf(name);
    return sf ? display(sf) : "";
  };

  const rawNotes = useMemo(
    () =>
      schema.fields
        .filter((f) => f.ty === "raw" && f.name !== "id")
        .map((f) => ({ name: f.name, note: meta.notes[f.name] ?? "Ham alan (raw); kayıt katmanı doğrular." })),
    [schema, meta],
  );

  const previewField = meta.previewMeshField;
  const meshName = previewField ? textOf(previewField).trim() : "";
  const brfPath = meshName ? brfIndex.meshToBrf.get(meshName) ?? null : null;
  useEffect(() => {
    setSceneError(null);
  }, [brfPath, meshName]);
  const sceneMeshes = useMemo(
    () => (brfPath && meshName ? [{ key: `${brfPath}::${meshName}`, path: brfPath, meshName }] : []),
    [brfPath, meshName],
  );

  const colorRaw = table === "factions" ? textOf("faction_color").trim() : "";
  const colorNum = colorRaw ? parseColorNumber(colorRaw) : null;
  const relationRows = table === "factions" ? parseTypedTupleList(textOf("relations")) : [];
  const coords = table === "parties" ? textOf("initial_coordinates") : "";
  const totalUses = reverseUses.reduce((n, group) => n + group.entries.length, 0);

  return (
    <div style={{ display: "flex", flexDirection: "column", minHeight: 0, overflow: "auto", padding: "0 12px 14px" }}>
      <div style={sectionTitle}>Bu kaydı kullananlar {totalUses > 0 ? `(${totalUses})` : ""}</div>
      {reverseUses.length === 0 ? (
        <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
          Proje kayıtlarında ve yüklenen atlas tablolarında bu kayda giden bağ bulunamadı.
        </div>
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          {reverseUses.map((group) => (
            <div key={group.sourceTable}>
              <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                {getTableMeta(group.sourceTable).listLabel} · {group.sourceTable} ({group.entries.length})
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 2, marginTop: 2 }}>
                {group.entries.slice(0, 12).map((entry, i) => {
                  const sourceMeta = group.sourceTable;
                  return (
                    <div key={`${entry.id}-${i}`} style={{ display: "flex", alignItems: "center", gap: 5, minWidth: 0 }}>
                      <button
                        type="button"
                        className="uw-btn uw-btn-sm"
                        style={{ ...linkBtn, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis" }}
                        title={`${entry.id}${entry.detail ? ` · ${entry.detail}` : ""}`}
                        onClick={() => onOpenRecord(sourceMeta, entry.id)}
                      >
                        <span className="mono">{entry.id}</span>
                      </button>
                      {entry.detail ? (
                        <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", whiteSpace: "nowrap" }}>{entry.detail}</span>
                      ) : null}
                    </div>
                  );
                })}
                {group.entries.length > 12 ? (
                  <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>+{group.entries.length - 12} kayıt daha</span>
                ) : null}
              </div>
            </div>
          ))}
        </div>
      )}

      <div style={sectionTitle}>Bu kaydın referansları</div>
      {forwardRefs.length === 0 ? (
        <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
          Şemada bu kayda giden tipli referans alanı yok{rawNotes.length > 0 ? "; ham alan notları aşağıda." : "."}
        </div>
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
          {forwardRefs.map((ref, i) => (
            <div key={`${ref.field}-${i}`} style={{ display: "flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)" }}>
              <span style={{ color: "var(--muted)" }}>{ref.label}:</span>
              <span className="mono" style={{ color: "var(--text-strong)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                {ref.value || "(boş)"}
              </span>
              <span style={{ color: ref.ok ? "var(--success)" : "var(--error)", fontSize: "var(--fs-xs)" }}>
                {ref.ok ? "[OK]" : "[!] bulunamadı"}
              </span>
            </div>
          ))}
        </div>
      )}

      {table === "factions" ? (
        <>
          <div style={sectionTitle}>İlişkiler (giden)</div>
          {relationRows.length === 0 ? (
            <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>İlişki satırı yok.</div>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
              {relationRows.slice(0, 14).map((row, i) => (
                <div key={i} style={{ display: "flex", gap: 6, fontSize: "var(--fs-sm)" }}>
                  <span className="mono" style={{ color: "var(--text-strong)" }}>{row[0]}</span>
                  <span className="mono" style={{ color: "var(--muted)" }}>{row[1]}</span>
                </div>
              ))}
              {relationRows.length > 14 ? <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>+{relationRows.length - 14} satır daha</span> : null}
            </div>
          )}
          <div style={sectionTitle}>Renk örneği</div>
          <div style={{ display: "flex", alignItems: "center", gap: 6, fontSize: "var(--fs-sm)" }}>
            {colorNum !== null ? (
              <span style={{ width: 18, height: 18, borderRadius: 3, border: "1px solid var(--border)", background: `#${colorNum.toString(16).padStart(6, "0")}` }} />
            ) : null}
            <span className="mono">{colorRaw || "(boş)"}</span>
          </div>
          <div style={{ fontSize: "var(--fs-xs)", color: "var(--warning)", marginTop: 2 }}>
            Renk kodlaması (0xRRGGBB) doğrulanmadı; örnek yalnız gösterim amaçlıdır.
          </div>
          <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 4 }}>
            Gelen ilişkiler tipli değil (relations ilk bileşeni metin); yalnız bu kaydın giden satırları gösterilir.
          </div>
        </>
      ) : null}

      {table === "parties" ? (
        <>
          <div style={sectionTitle}>Haritada göster</div>
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--text)", display: "flex", flexDirection: "column", gap: 4 }}>
            <span className="mono">X/Y: {coords || "(boş)"}</span>
            {meta.bridges?.map((bridge) => (
              <button
                key={bridge.label}
                type="button"
                className="uw-btn uw-btn-sm"
                style={{ justifyContent: "flex-start" }}
                onClick={() => onOpenBridge(bridge)}
              >
                <ExternalLink size={11} /> {bridge.label}
              </button>
            ))}
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
              Harita çizimi bu atölyede yok; konum Harita Atölyesi'nde düzenlenir.
            </span>
          </div>
        </>
      ) : null}

      {table === "skills" ? (
        <>
          <div style={sectionTitle}>Yuva eşlemesi</div>
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--warning)", lineHeight: 1.4 }}>
            Beceri yuvası eşlemesi (42 parça sırası) kit/atlas sırasına dayanır; bu eşleme doğrulanmadı.
          </div>
          <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 3 }}>
            Birlik dağılımı ve beceri etkileri oyun içi deneyle kanıtlanmalıdır.
          </div>
        </>
      ) : null}

      {table === "party_templates" ? (
        <>
          <div style={sectionTitle}>Üyeler (stacks)</div>
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--warning)", lineHeight: 1.4 }}>
            Şemada ham alan (raw); tipli düzenleyici sayısal birlik indeksli tuple yazar. Oyun içi sonuç doğrulanmadı.
          </div>
        </>
      ) : null}

      {table === "quests" ? (
        <>
          <div style={sectionTitle}>Görev akışı</div>
          {codeHits.length === 0 && !codeHitsLoading ? (
            <div style={{ fontSize: "var(--fs-sm)", color: "var(--warning)", lineHeight: 1.4 }}>
              Bu görevi başlatan kod yok — Hikâye Atölyesi'nden bağla (Morgh'ta ayrı Görev editörü doğrulanmadı).
            </div>
          ) : (
            <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              Morgh'ta ayrı Görev editörü doğrulanmadı; metin ve akış bağlantıları Hikâye Atölyesi'nin işidir.
            </div>
          )}
        </>
      ) : null}

      {table === "scene_props" ? (
        <>
          <div style={{ ...sectionTitle }}>Sahnelerde kullanım</div>
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.4 }}>
            Şemada tipli ters referans yok; <span className="mono">.sco</span> ikili yerleşimi bu atölye çözmez.
          </div>
        </>
      ) : null}

      {rawNotes.length > 0 && !["party_templates", "quests"].includes(table) ? (
        <>
          <div style={sectionTitle}>Ham alan notları</div>
          <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
            {rawNotes.map((note) => (
              <div key={note.name} style={{ fontSize: "var(--fs-sm)", color: "var(--warning)", lineHeight: 1.35 }}>
                <span className="mono">{note.name}</span>: {note.note}
              </div>
            ))}
          </div>
        </>
      ) : null}

      {previewField ? (
        <>
          <div style={sectionTitle}>Önizleme (3B)</div>
          <div
            style={{
              border: "1px dashed var(--border)",
              borderRadius: 4,
              padding: 8,
              fontSize: "var(--fs-sm)",
              color: "var(--muted)",
              background: "var(--surface-subtle)",
              display: "flex",
              flexDirection: "column",
              gap: 5,
            }}
          >
            {!meshName ? (
              <span>Mesh adı boş; önizlenecek mesh yok.</span>
            ) : brfIndex.loading ? (
              <span>BRF dosyaları taranıyor…</span>
            ) : brfPath ? (
              <>
                <BrfMeshScene meshes={sceneMeshes} height={190} onError={setSceneError} />
                {sceneError ? <span style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>{sceneError}</span> : null}
                <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                  {baseName(brfPath)} · {meshName}
                </span>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  style={{ justifyContent: "flex-start" }}
                  onClick={() => onOpenAsset(brfPath, meshName)}
                >
                  <ExternalLink size={11} /> Varlık Görüntüleyici'de Aç
                </button>
              </>
            ) : (
              <span>
                <span className="mono">{meshName}</span> taranan BRF dosyalarında bulunamadı
                {brfIndex.files.length === 0 ? " (çalışma alanında .brf yok)" : ""}.
              </span>
            )}
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
              Statik ilk kare mesh önizlemesi; iskelet/animasyon S26/S27 kapsamındadır.
            </span>
          </div>
        </>
      ) : null}

      {meta.bridges && table !== "parties" ? (
        <div style={{ display: "flex", flexDirection: "column", gap: 4, marginTop: 8 }}>
          {meta.bridges.map((bridge) => (
            <div key={bridge.label} style={{ display: "flex", flexDirection: "column", gap: 2 }}>
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={{ justifyContent: "flex-start" }}
                onClick={() => onOpenBridge(bridge)}
              >
                <ExternalLink size={11} /> {bridge.label}
              </button>
              {bridge.note ? <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>{bridge.note}</span> : null}
            </div>
          ))}
        </div>
      ) : null}

      <div className="mono" style={{ color: "var(--muted)", fontSize: "var(--fs-sm)", marginTop: 8 }}>
        Kodda geçen yerler ({codeHits.length}{codeHitsTruncated ? "+" : ""}) · metin araması, tipli değil
      </div>
      {codeHitsLoading ? (
        <div style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>Kaynaklarda aranıyor…</div>
      ) : codeHits.length === 0 ? (
        <div style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>Proje kaynaklarında geçmiyor.</div>
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: 2, marginTop: 3 }}>
          {codeHits.slice(0, 10).map((hit) => (
            <button
              key={`${hit.file}:${hit.line}`}
              type="button"
              className="uw-btn uw-btn-sm"
              style={{ ...linkBtn, justifyContent: "flex-start", height: "auto", padding: "2px 5px", textAlign: "left" }}
              title={hit.text}
              onClick={() => onOpenCodeHit(hit.file, hit.line)}
            >
              <span className="mono" style={{ fontSize: "var(--fs-xs)" }}>
                {hit.file}:{hit.line}
              </span>
            </button>
          ))}
          {codeHits.length > 10 ? (
            <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>+{codeHits.length - 10} eşleşme daha</span>
          ) : null}
        </div>
      )}
      <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 8, lineHeight: 1.35 }}>
        Kayıtlı kayıt burada silinmez; kimlik salt okurdur (yeni kimlik için Çoğalt). Toplu düzenleme ve karşılaştırma S09 kapsamındadır.
      </div>
    </div>
  );
}
