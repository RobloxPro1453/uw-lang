// Right rail of the Record Workshop item form (S07): who uses this item
// (troop inventories with slot numbers, mission template spawn records, text
// references), bulk-action entry points (S09), and a static BRF mesh preview
// with a link to the full 3D viewer.

import { useEffect, useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { ExternalLink, Eye, X } from "lucide-react";
import BrfMeshScene from "../../components/BrfMeshScene";
import type { ItemBrfIndex } from "./itemBrfIndex";
import { itemTypeLabel, type TupleRow } from "./workshopModel";

const sectionTitle: CSSProperties = {
  fontSize: "var(--fs-sm)",
  fontWeight: 700,
  letterSpacing: "0.04em",
  textTransform: "uppercase",
  color: "var(--muted)",
  margin: "10px 0 6px",
};

const linkBtn: CSSProperties = {
  height: 22,
  fontSize: "var(--fs-sm)",
  padding: "0 6px",
  color: "var(--link)",
};

export interface ItemTroopUse {
  troopId: string;
  troopName: string;
  slots: number[];
}

export interface ItemCodeHit {
  file: string;
  line: number;
  text: string;
}

export interface ItemRailProps {
  itemName: string;
  typeName: string;
  meshes: TupleRow[];
  previewMeshIndex: number | null;
  onPreviewMeshIndex: (index: number | null) => void;
  brfIndex: ItemBrfIndex;
  troopUsage: ItemTroopUse[];
  templateUsers: string[];
  codeHits: ItemCodeHit[];
  codeHitsLoading: boolean;
  codeHitsTruncated: boolean;
  onOpenTroop: (id: string) => void;
  onOpenCodeHit: (file: string, line: number) => void;
  onOpenAsset: (path: string, meshName: string) => void;
  /** S09: open bulk edit (replace reference / remove from all inventories). */
  onReplaceEverywhere?: () => void;
  onRemoveEverywhere?: () => void;
}

function baseName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

export default function ItemRail(props: ItemRailProps) {
  const {
    itemName,
    typeName,
    meshes,
    previewMeshIndex,
    onPreviewMeshIndex,
    brfIndex,
    troopUsage,
    templateUsers,
    codeHits,
    codeHitsLoading,
    codeHitsTruncated,
    onOpenTroop,
    onOpenCodeHit,
    onOpenAsset,
    onReplaceEverywhere,
    onRemoveEverywhere,
  } = props;
  const [sceneError, setSceneError] = useState<string | null>(null);

  const activeMeshIndex = useMemo(() => {
    if (meshes.length === 0) return null;
    if (previewMeshIndex !== null && previewMeshIndex >= 0 && previewMeshIndex < meshes.length) {
      return previewMeshIndex;
    }
    return 0;
  }, [meshes, previewMeshIndex]);
  const activeMesh = activeMeshIndex !== null ? meshes[activeMeshIndex] : undefined;
  const meshName = activeMesh?.name.trim() ?? "";
  const brfPath = meshName ? brfIndex.meshToBrf.get(meshName) ?? null : null;
  const totalSlots = troopUsage.reduce((sum, use) => sum + use.slots.length, 0);

  useEffect(() => {
    setSceneError(null);
  }, [brfPath, meshName]);

  const sceneMeshes = useMemo(
    () =>
      brfPath && meshName
        ? [{ key: `${brfPath}::${meshName}`, path: brfPath, meshName }]
        : [],
    [brfPath, meshName],
  );

  const previewBody = (() => {
    if (meshes.length === 0) {
      return (
        <span>
          Mesh listesi boş. Orta formdaki <strong>Mesh Seç (BRF)</strong> ile bir mesh ekleyin.
        </span>
      );
    }
    if (!meshName) {
      return <span>Seçili mesh satırında ad yok; önizlemek için bir mesh adı yazın.</span>;
    }
    if (brfIndex.loading) {
      return <span>BRF dosyaları taranıyor…</span>;
    }
    if (brfPath) {
      return (
        <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <BrfMeshScene meshes={sceneMeshes} height={196} onError={setSceneError} />
          {sceneError ? (
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>{sceneError}</span>
          ) : null}
          <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
            {baseName(brfPath)} · {meshName}
          </span>
        </div>
      );
    }
    if (brfIndex.files.length === 0) {
      return (
        <span>
          Çalışma alanında <span className="mono">.brf</span> dosyası bulunamadı; 3B önizleme için
          mod klasörünüzdeki <span className="mono">Resource/*.brf</span> dosyalarını içeren projeyi
          açın.
        </span>
      );
    }
    return (
      <span>
        <span className="mono">{meshName}</span> taranan {brfIndex.files.length} BRF dosyasında
        bulunamadı. Mesh adını veya BRF dosyasını kontrol edin.
      </span>
    );
  })();

  return (
    <div style={{ display: "flex", flexDirection: "column", minHeight: 0, overflow: "auto", padding: "0 12px 14px" }}>
      <div style={sectionTitle}>Bu eşyayı kim kullanıyor</div>
      <div style={{ fontSize: "var(--fs-md)", color: "var(--text)" }}>
        <div className="mono" style={{ color: "var(--muted)", fontSize: "var(--fs-sm)" }}>
          Birlikler ({troopUsage.length} birlik · {totalSlots} yuva)
        </div>
        {troopUsage.length === 0 ? (
          <div style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>Hiçbir birliğin envanterinde yok.</div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 3, marginTop: 3 }}>
            {troopUsage.slice(0, 12).map((use) => (
              <div key={use.troopId} style={{ display: "flex", alignItems: "center", gap: 5, minWidth: 0 }}>
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  style={{ ...linkBtn, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis" }}
                  title={`${use.troopId}${use.troopName ? ` — ${use.troopName}` : ""} · yuva: ${use.slots.join(", ")}`}
                  onClick={() => onOpenTroop(use.troopId)}
                >
                  <span className="mono">{use.troopId}</span>
                </button>
                <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", whiteSpace: "nowrap" }}>
                  yuva {use.slots.join(", ")}
                </span>
              </div>
            ))}
            {troopUsage.length > 12 ? (
              <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
                +{troopUsage.length - 12} birlik daha
              </span>
            ) : null}
          </div>
        )}

        <div className="mono" style={{ color: "var(--muted)", fontSize: "var(--fs-sm)", marginTop: 8 }}>
          Şablonlar ({templateUsers.length})
        </div>
        {templateUsers.length === 0 ? (
          <div style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>
            <span className="mono">mission_templates.spawn_records</span> içinde yok.
          </div>
        ) : (
          <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 3 }}>
            {templateUsers.map((id) => (
              <span key={id} className="uw-badge mono" style={{ fontSize: "var(--fs-xs)" }} title="mission_templates.spawn_records">
                {id}
              </span>
            ))}
          </div>
        )}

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
      </div>

      <div style={sectionTitle}>Toplu işlemler</div>
      <div style={{ display: "flex", flexDirection: "column", gap: 5 }}>
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          style={{ justifyContent: "flex-start" }}
          disabled={!onReplaceEverywhere}
          title="Bu eşyayı kullanan proje birliklerini toplu düzenlemede ön-seçili açar (referans değiştir: bu eşya → başka eşya; yedek + Ctrl+Z)"
          onClick={onReplaceEverywhere}
        >
          Tüm birliklerde değiştir{troopUsage.length > 0 ? ` (${troopUsage.length})` : ""}
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          style={{ justifyContent: "flex-start" }}
          disabled={!onRemoveEverywhere}
          title="Bu eşyayı kullanan proje birliklerini toplu düzenlemede ön-seçili açar (bu eşyayı tüm envanterlerden çıkar)"
          onClick={onRemoveEverywhere}
        >
          Tüm envanterlerden çıkar{totalSlots > 0 ? ` (${totalSlots})` : ""}
        </button>
        <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.35 }}>
          Toplu düzenleme, kullanan proje birliklerini (taslaklar dahil) ön-seçili açar; Native
          birlikler salt okunurdur. Kayıtlı kayıt burada silinmez; işlem tek geri al adımıdır.
        </span>
      </div>

      <div style={{ ...sectionTitle, display: "flex", alignItems: "center", gap: 6 }}>
        <span>Önizleme (3B)</span>
        <span style={{ flex: 1 }} />
        {meshes.length > 1 ? (
          <select
            aria-label="Önizlenecek mesh"
            value={activeMeshIndex ?? 0}
            onChange={(e) => onPreviewMeshIndex(Number.parseInt(e.target.value, 10))}
            style={{
              height: 22,
              fontSize: "var(--fs-xs)",
              maxWidth: 150,
              background: "var(--input-bg)",
              color: "var(--text)",
              border: "1px solid var(--input-border)",
              borderRadius: 2,
            }}
          >
            {meshes.map((row, i) => (
              <option key={`${row.name}:${i}`} value={i}>
                {i + 1}. {row.name || "(adsız)"}
              </option>
            ))}
          </select>
        ) : null}
      </div>
      <div
        style={{
          border: "1px dashed var(--border)",
          borderRadius: 4,
          padding: 10,
          fontSize: "var(--fs-sm)",
          color: "var(--muted)",
          background: "var(--surface-subtle)",
          display: "flex",
          flexDirection: "column",
          gap: 6,
        }}
      >
        <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
          <span className="mono" style={{ color: "var(--text-strong)", fontSize: "var(--fs-sm)", overflowWrap: "anywhere" }}>
            {itemName || "(adsız eşya)"}
          </span>
          <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
            {itemTypeLabel(typeName)} · {meshes.length} mesh
          </span>
        </div>
        {previewBody}
        {activeMeshIndex !== null ? (
          <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
            {meshes.map((row, i) => (
              <button
                key={`pick-${row.name}:${i}`}
                type="button"
                className={`uw-pill ${i === activeMeshIndex ? "active" : ""}`}
                style={{ height: 21, fontSize: "var(--fs-xs)", maxWidth: 140, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}
                title={`${row.name || "(adsız)"} · değer ${row.value}`}
                onClick={() => onPreviewMeshIndex(i)}
              >
                <Eye size={10} style={{ marginRight: 3, verticalAlign: "middle" }} />
                {row.name || "(adsız)"}
              </button>
            ))}
          </div>
        ) : null}
        <div style={{ display: "flex", gap: 5, flexWrap: "wrap" }}>
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            disabled={!brfPath || !meshName}
            title={
              brfPath
                ? "Seçili BRF dosyasını 3B Model panelinde aç"
                : "Önce mesh'i çalışma alanı BRF'lerinde bulun"
            }
            onClick={() => {
              if (brfPath && meshName) onOpenAsset(brfPath, meshName);
            }}
          >
            <ExternalLink size={11} /> Varlık Görüntüleyici'de Aç
          </button>
          {previewMeshIndex !== null && meshes.length > 0 ? (
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              title="Mesh seçimini temizle (ilk mesh gösterilir)"
              onClick={() => onPreviewMeshIndex(null)}
            >
              <X size={11} /> Seçimi Kapat
            </button>
          ) : null}
        </div>
        {brfIndex.warnings.length > 0 ? (
          <div style={{ fontSize: "var(--fs-xs)", color: "var(--warning)", lineHeight: 1.35 }}>
            {brfIndex.warnings.slice(0, 3).map((w, i) => (
              <div key={i}>⚠ {w}</div>
            ))}
            {brfIndex.warnings.length > 3 ? <div>+{brfIndex.warnings.length - 3} tarama notu daha</div> : null}
          </div>
        ) : null}
        <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.35 }}>
          Statik ilk kare mesh önizlemesi; iskelet/poz/yüz morfu ve tam giydirme S27 kapsamındadır.
        </span>
      </div>
    </div>
  );
}
