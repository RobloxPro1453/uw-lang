// "+ Yeni" / "Çoğalt" dialog (S06): creates an in-memory draft only — the
// first disk write happens on Kaydet. Supports new (like base), new like none
// and override of a Native record; shows live id conflict feedback.

import { useEffect, useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { X } from "lucide-react";
import type { TableRecord } from "../../api";
import SearchSelect from "../../components/SearchSelect";
import { tableBaseRecord } from "./workshopApi";
import { initialDisplay, type WorkshopSchema } from "./workshopModel";

const inputStyle: CSSProperties = {
  width: "100%",
  height: 28,
  background: "var(--input-bg)",
  border: "1px solid var(--input-border)",
  borderRadius: 2,
  padding: "0 8px",
  color: "var(--text-strong)",
  fontSize: "var(--fs-md)",
  outline: "none",
};

export interface DraftCreation {
  id: string;
  mode: "new" | "override";
  like: string | null;
  file: string;
  baseRecord: TableRecord | null;
  seed: Record<string, true>;
  values: Record<string, string>;
}

export function seedValuesFromRecord(
  source: TableRecord,
  schema: WorkshopSchema,
  seedNames: string[],
): Record<string, string> {
  const values: Record<string, string> = {};
  for (const sf of schema.fields) {
    if (!seedNames.includes(sf.name)) continue;
    const field = source.fields.find((f) => f.name === sf.name);
    if (sf.ty === "bits") {
      for (const part of sf.parts) {
        values[`${sf.name}.${part.name}`] = initialDisplay(field, sf, part.name);
      }
    } else {
      values[sf.name] = initialDisplay(field, sf);
    }
  }
  return values;
}

export interface NewRecordDialogProps {
  root: string;
  schema: WorkshopSchema;
  atlasTroops: TableRecord[];
  projectTroops: TableRecord[];
  projectFiles: string[];
  defaultFile: string;
  duplicateSource: TableRecord | null;
  /** Turkish singular record word for labels ("Birlik", "Eşya"). */
  recordLabel?: string;
  onCancel: () => void;
  onCreate: (creation: DraftCreation) => void;
}

export default function NewRecordDialog(props: NewRecordDialogProps) {
  const {
    root,
    schema,
    atlasTroops,
    projectTroops,
    projectFiles,
    defaultFile,
    duplicateSource,
    recordLabel = "Kayıt",
    onCancel,
    onCreate,
  } = props;
  const recordWord = recordLabel.toLocaleLowerCase("tr");
  const isDuplicate = duplicateSource !== null;
  // Positional tables (dialogs, triggers, simple_triggers, strings, skins)
  // have no kit name/id field; Native bases cannot be addressed by id from
  // the record engine, so only a from-scratch draft is offered honestly.
  const positional = !schema.fields.some((f) => f.name === "id");
  const [mode, setMode] = useState<"like" | "none" | "override">(positional ? "none" : "like");
  const [baseId, setBaseId] = useState("");
  const [id, setId] = useState(isDuplicate ? `${duplicateSource!.id}_copy` : schema.idPrefix);
  const [file, setFile] = useState(defaultFile);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (isDuplicate) return;
    if (mode === "override" && baseId) setId(baseId);
  }, [mode, baseId, isDuplicate]);

  const atlasOptions = useMemo(
    () =>
      atlasTroops.map((t) => {
        const labelFields = ["name", "quest_name", "field_1", "description", "resource_name", "mesh_name", "skeleton_name", "dialog_text", "text"];
        const nameField = labelFields
          .map((name) => t.fields.find((f) => f.name === name))
          .find((f) => f && (typeof f.value === "string" || f.text.trim() !== ""));
        const plural = t.fields.find((f) => f.name === "plural_name");
        const label = typeof nameField?.value === "string" ? nameField.value : nameField?.text ?? t.id;
        const pluralText = typeof plural?.value === "string" ? plural.value : "";
        return {
          value: t.id,
          label: `${t.id} — ${label}`,
          sublabel: pluralText ? `${pluralText}` : "Native",
        };
      }),
    [atlasTroops],
  );

  const existingProjectKeys = useMemo(() => {
    const map = new Map<string, string>();
    for (const r of projectTroops) {
      if ((r.mode as string) === "native") continue;
      map.set(`${r.kind}.${r.id}`, `${r.mode} · ${r.file}:${r.line}`);
    }
    return map;
  }, [projectTroops]);

  const atlasIdIndex = useMemo(() => {
    const map = new Map<string, string>();
    for (const t of atlasTroops) {
      map.set(t.id, t.id);
      const idField = t.fields.find((f) => f.name === "id");
      const rawId = typeof idField?.value === "string" ? idField.value : idField?.text ?? "";
      if (rawId) map.set(rawId, t.id);
    }
    return map;
  }, [atlasTroops]);

  const trimmedId = id.trim();
  const idFormatOk = /^[A-Za-z0-9_]+$/.test(trimmedId);
  const effectiveMode: "new" | "override" = mode === "override" ? "override" : "new";
  const targetId = effectiveMode === "override" ? baseId : trimmedId;
  const projectConflict = existingProjectKeys.get(`${schema.kind}.${targetId}`);
  const atlasConflict =
    effectiveMode === "new" ? atlasIdIndex.has(targetId) : atlasIdIndex.has(targetId);
  const fileOk = /\.uw$/i.test(file.trim()) && !file.trim().startsWith("/") && !file.trim().includes("..");

  const duplicateSeed = useMemo(() => {
    if (!duplicateSource) return { seed: {} as Record<string, true>, values: {} as Record<string, string> };
    const writtenNames = duplicateSource.fields.filter((f) => f.written).map((f) => f.name);
    const seed: Record<string, true> = {};
    for (const name of writtenNames) seed[name] = true;
    return { seed, values: seedValuesFromRecord(duplicateSource, schema, writtenNames) };
  }, [duplicateSource, schema]);

  const submit = async () => {
    setError(null);
    if (!idFormatOk) {
      setError("Kimlik yalnız harf, rakam ve alt çizgi içerebilir (boşluk yok).");
      return;
    }
    if (!fileOk) {
      setError("Hedef dosya proje içinde göreli bir .uw yolu olmalı (ör. main.uw, features/world.uw).");
      return;
    }
    if (isDuplicate && duplicateSource) {
      if (projectConflict) {
        setError(`Bu kimlik projede zaten tanımlı (${projectConflict}). Çoğalt için başka bir kimlik yazın.`);
        return;
      }
      if (atlasIdIndex.has(trimmedId)) {
        setError("Bu kimlik atlas'ta (Native) var; çoğaltma için yeni bir kimlik yazın (ör. _copy).");
        return;
      }
      const duplicateLike =
        duplicateSource.mode === "override"
          ? duplicateSource.id
          : duplicateSource.like ?? null;
      onCreate({
        id: trimmedId,
        mode: "new",
        like: duplicateLike,
        file: file.trim(),
        baseRecord: duplicateSource,
        seed: duplicateSeed.seed,
        values: duplicateSeed.values,
      });
      return;
    }
    if (projectConflict) {
      setError(`Bu kimlik projede zaten tanımlı (${projectConflict}). Çift tanım yazılmaz.`);
      return;
    }
    if (mode === "like" || mode === "override") {
      if (!baseId) {
        setError(mode === "override" ? "Ezlenecek Native kaydını seçin." : "like için Native taban kaydını seçin.");
        return;
      }
      setBusy(true);
      try {
        const base = await tableBaseRecord(root, schema.table, baseId);
        if (mode === "override" && projectConflict) {
          setError(`Bu Native kaydın projede zaten override'ı var (${projectConflict}). Var olan kaydı düzenleyin.`);
          return;
        }
        onCreate({
          id: mode === "override" ? base.id || baseId : trimmedId,
          mode: mode === "override" ? "override" : "new",
          like: mode === "like" ? baseId : null,
          file: file.trim(),
          baseRecord: base,
          seed: {},
          values: {},
        });
      } catch (e: unknown) {
        setError(e instanceof Error ? e.message : String(e));
      } finally {
        setBusy(false);
      }
      return;
    }
    // like none: start from schema with no base record.
    onCreate({
      id: trimmedId,
      mode: "new",
      like: null,
      file: file.trim(),
      baseRecord: null,
      seed: {},
      values: {},
    });
  };

  const fileOptions = useMemo(() => {
    const set = new Set<string>([...projectFiles, "main.uw"]);
    if (file && !set.has(file)) set.add(file);
    return Array.from(set).map((f) => ({ value: f, label: f }));
  }, [projectFiles, file]);

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={isDuplicate ? "Kaydı Çoğalt" : "Yeni Kayıt"}
      style={{
        position: "absolute",
        inset: 0,
        background: "rgba(0,0,0,0.45)",
        zIndex: 50,
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 20,
      }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onCancel();
      }}
    >
      <div
        style={{
          width: 520,
          maxWidth: "92%",
          maxHeight: "88%",
          overflow: "auto",
          background: "var(--surface)",
          border: "1px solid var(--border)",
          borderRadius: 6,
          boxShadow: "0 12px 40px rgba(0,0,0,0.45)",
          padding: 14,
          display: "flex",
          flexDirection: "column",
          gap: 10,
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            onCancel();
          }
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <strong style={{ fontSize: "var(--fs-lg)" }}>
            {isDuplicate ? `Kaydı Çoğalt — ${duplicateSource?.id}` : `Yeni Kayıt — ${recordLabel}`}
          </strong>
          <span style={{ flex: 1 }} />
          <button type="button" className="uw-btn uw-btn-sm" aria-label="Kapat" onClick={onCancel}>
            <X size={12} />
          </button>
        </div>
        <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          Taslak bellekte oluşturulur; dosyaya ilk yazım <strong>Kaydet</strong> ile olur.
        </div>

        {!isDuplicate ? (
          <>
            <div style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-md)" }}>
              <label style={{ display: "inline-flex", alignItems: "center", gap: 6, opacity: positional ? 0.55 : 1 }}>
                <input type="radio" name="new-mode" disabled={positional} checked={mode === "like"} onChange={() => setMode("like")} />
                Native'den kopyala (<span className="mono">like</span>)
              </label>
              <label style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                <input type="radio" name="new-mode" checked={mode === "none"} onChange={() => setMode("none")} />
                Şemadan boş başlat (<span className="mono">like none</span>)
              </label>
              <label style={{ display: "inline-flex", alignItems: "center", gap: 6, opacity: positional ? 0.55 : 1 }}>
                <input type="radio" name="new-mode" disabled={positional} checked={mode === "override"} onChange={() => setMode("override")} />
                Native kaydını ez (<span className="mono">override</span>) — <span className="mono">native.lock</span>
              </label>
              {positional ? (
                <div style={{ fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
                  Bu tabloda Native kayıtların kit adı/ID'si yok (konum tablosu); şablon seçilemez, yalnız
                  şemadan boş taslak (<span className="mono">like none</span>) açılır.
                </div>
              ) : null}
            </div>

            {mode === "like" || mode === "override" ? (
              <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  Taban kayıt (atlas; {atlasTroops.length} Native {recordWord})
                </span>
                <SearchSelect
                  value={baseId}
                  options={atlasOptions}
                  onChange={setBaseId}
                  height={28}
                  searchPlaceholder={`${recordLabel} ara: ad / id...`}
                  placeholder="Native taban seçin..."
                />
                {mode === "override" ? (
                  <span style={{ fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
                    Native kaydı ezeceksin; <span className="mono">native.lock</span> parmak izi izler. Kit güncellenirse
                    derleme <span className="mono">--relock</span> ister.
                  </span>
                ) : (
                  <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
                    like tabanı yalnız kit atlasından çözülür; yazılmayan alanlar tabandan kalıtılır.
                  </span>
                )}
              </div>
            ) : (
              <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                <span className="mono">like none</span>: şemada varsayılanı olmayan zorunlu alanlar yazılmadan kayıt
                katmanı reddeder; form eksikleri kırmızı listeler.
              </div>
            )}

            <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-md)" }}>
              <span>Kimlik {mode === "override" ? "(Native kaydın id'si korunur)" : `(önek önerisi ${schema.idPrefix || "yok"})`}</span>
              <input
                value={mode === "override" ? baseId : id}
                disabled={mode === "override"}
                onChange={(e) => setId(e.target.value)}
                className="mono"
                style={{ ...inputStyle, color: mode === "override" ? "var(--muted)" : undefined }}
                spellCheck={false}
                autoFocus={isDuplicate}
              />
              {!isDuplicate && mode !== "override" && trimmedId !== "" ? (
                <span
                  style={{
                    fontSize: "var(--fs-sm)",
                    color: !idFormatOk || projectConflict || atlasConflict ? "var(--error)" : "var(--success)",
                  }}
                >
                  {!idFormatOk
                    ? "Geçersiz kimlik: yalnız harf, rakam, alt çizgi."
                    : projectConflict
                      ? `Bu kimlik projede var: ${projectConflict}`
                      : atlasConflict
                        ? `Bu kimlik atlas'ta (Native) var: ${atlasIdIndex.get(targetId)} — override kullanın ya da başka id seçin.`
                        : "Bu kimlik projede ve atlasta yok: EVET (kullanılabilir)"}
                </span>
              ) : null}
              {mode === "override" && baseId && projectConflict ? (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--error)" }}>
                  Bu Native kaydın projede zaten override'ı var: {projectConflict}. Var olan kaydı düzenleyin.
                </span>
              ) : null}
            </label>
          </>
        ) : (
          <div style={{ fontSize: "var(--fs-md)", color: "var(--muted)" }}>
            <div>
              Kaynak: <span className="mono">{duplicateSource?.id}</span> ({duplicateSource?.mode}
              {duplicateSource?.like ? ` · like ${duplicateSource.like}` : ""})
            </div>
            <div style={{ marginTop: 4 }}>
              Yeni taslak <span className="mono">new {schema.kind} &lt;yeni id&gt; like {duplicateSource?.mode === "override" ? duplicateSource?.id : duplicateSource?.like ?? "none"}</span>{" "}
              olarak açılır; kaynağın yazdığı alanlar kopyalanır, orijinal kayıt değişmez.
            </div>
          </div>
        )}

        <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-md)" }}>
          <span>Hedef dosya (proje köküne göreli)</span>
          <SearchSelect
            value={file}
            options={fileOptions}
            onChange={setFile}
            height={28}
            allowCustom
            searchPlaceholder="Dosya ara ya da yeni yol yaz..."
          />
          {!fileOk ? <span style={{ fontSize: "var(--fs-sm)", color: "var(--error)" }}>Geçerli bir .uw yolu girin (proje içinde, .. yok).</span> : null}
        </label>

        {error ? <div className="uw-banner uw-banner-error" style={{ whiteSpace: "pre-wrap", userSelect: "text" }}>{error}</div> : null}
        <div style={{ display: "flex", justifyContent: "flex-end", gap: 6 }}>
          <button type="button" className="uw-btn uw-btn-sm" onClick={onCancel}>
            İptal
          </button>
          <button
            type="button"
            className="uw-btn uw-btn-primary uw-btn-sm"
            disabled={
              busy ||
              !idFormatOk ||
              !fileOk ||
              Boolean(projectConflict) ||
              (isDuplicate ? atlasIdIndex.has(trimmedId) : mode !== "override" && atlasConflict)
            }
            onClick={() => void submit()}
          >
            {busy ? "Hazırlanıyor..." : "Taslak Oluştur"}
          </button>
        </div>
      </div>
    </div>
  );
}
