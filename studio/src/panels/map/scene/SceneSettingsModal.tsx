// S19c scene settings modal: terrain_code hex key decoder/encoder (P1-C1) and
// read-only view of the rest of the scene record. Writes ONLY `terrain_code`
// to the `.uw` record through the canonical Table Editor field path
// (`tableSaveRecordFields`, span splice + reparse + record validation); the
// `.sco` file is never touched here. The bit table is verified in
// `crates/uw_sco/src/terrain_code.rs` against SceneObj.html (Public Domain)
// and mab-tools terrain.html (Unlicense); no source code was copied.

import { useEffect, useMemo, useRef, useState } from "react";
import { Settings } from "lucide-react";
import {
  api,
  inTauri,
  type TableRecord,
  type TerrainCodeError,
  type TerrainCodeFields,
} from "../../../api";
import { quoteKitText, unquoteKitText } from "../../../lib/kitText";

interface FieldMeta {
  key: keyof TerrainCodeFields;
  label: string;
  hint: string;
  max: number;
}

const FIELDS: FieldMeta[] = [
  { key: "seed1", label: "seed_1", hint: "Arazi tohumu 1 (31 bit)", max: 2147483647 },
  { key: "seed2", label: "seed_2", hint: "Nehir/yükseklik tohumu 2 (31 bit)", max: 2147483647 },
  { key: "deepWater", label: "deep_water", hint: "Derin su (0/1)", max: 1 },
  { key: "seed3", label: "seed_3", hint: "Bitki örtüsü tohumu 3 (31 bit)", max: 2147483647 },
  { key: "sizeX", label: "size_x", hint: "Arazi boyutu X (0–1023 birim)", max: 1023 },
  { key: "sizeY", label: "size_y", hint: "Arazi boyutu Y (0–1023 birim)", max: 1023 },
  { key: "shadeOccluded", label: "shade_occluded", hint: "Gölge kapanması (0/1)", max: 1 },
  { key: "placeRiver", label: "place_river", hint: "Nehir yerleştir (0/1)", max: 1 },
  { key: "valley", label: "valley", hint: "Vadi (0–127)", max: 127 },
  { key: "hillHeight", label: "hill_height", hint: "Tepe yüksekliği (0–127)", max: 127 },
  { key: "ruggedness", label: "ruggedness", hint: "Pürüzlülük (0–127)", max: 127 },
  { key: "vegetation", label: "vegetation", hint: "Bitki yoğunluğu (0–127)", max: 127 },
  {
    key: "regionType",
    label: "region_type",
    hint: "Arazi türü (0–15; gözlenen: 2 kır, 3 ova, 4 kar, 5 çöl, 10–13 orman/palmiye)",
    max: 15,
  },
  {
    key: "regionDetail",
    label: "region_detail",
    hint: "Çokgen boyu indeksi (0–3; oyunda +2 m)",
    max: 3,
  },
  { key: "disableGrass", label: "disable_grass", hint: "Ot kapatma (0/1; 2 bit)", max: 3 },
];

function terrainCodeRaw(record: TableRecord | null): string {
  const f = record?.fields.find((x) => x.name === "terrain_code");
  if (!f) return "";
  if (typeof f.value === "string") return f.value;
  if (typeof f.value === "number") return String(f.value);
  return unquoteKitText(f.text);
}

export default function SceneSettingsModal({
  workspace,
  sceneId,
  record,
  demo,
  onClose,
  onRecordUpdated,
  onOpenTables,
  onOpenEditor,
}: {
  workspace: string | null;
  sceneId: string;
  record: TableRecord | null;
  demo?: boolean;
  onClose: () => void;
  onRecordUpdated: (record: TableRecord) => void;
  onOpenTables: (record: TableRecord) => void;
  onOpenEditor: (record: TableRecord) => void;
}) {
  const initialRaw = useMemo(() => terrainCodeRaw(record), [record]);
  const [draftHex, setDraftHex] = useState(initialRaw);
  const [fields, setFields] = useState<TerrainCodeFields | null>(null);
  const [errors, setErrors] = useState<TerrainCodeError[]>([]);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [valid, setValid] = useState(false);
  const [canonicalHex, setCanonicalHex] = useState("");
  const [savedHex, setSavedHex] = useState(initialRaw);
  const [decoding, setDecoding] = useState(false);
  const [saving, setSaving] = useState(false);
  const [saveMsg, setSaveMsg] = useState<string | null>(null);
  const [saveErr, setSaveErr] = useState<string | null>(null);
  const reqRef = useRef(0);

  const writableRecord =
    !demo &&
    inTauri &&
    !!workspace &&
    !!record &&
    record.mode !== "decompile" &&
    record.error === null;

  // Debounced decode: runs on mount for the record's current terrain_code and
  // whenever the hex text field is edited.
  useEffect(() => {
    if (!inTauri) return;
    if (!draftHex.trim()) {
      setFields(null);
      setErrors([]);
      setWarnings([]);
      setValid(false);
      setCanonicalHex("");
      return;
    }
    const handle = window.setTimeout(() => {
      const id = ++reqRef.current;
      setDecoding(true);
      setSaveMsg(null);
      setSaveErr(null);
      void api
        .terrainCodeDecode(draftHex)
        .then((res) => {
          if (id !== reqRef.current) return;
          if (res.fields) setFields(res.fields);
          setErrors(res.errors);
          setWarnings(res.warnings);
          setValid(res.valid);
          setCanonicalHex(res.valid ? res.hex : "");
        })
        .catch((e: unknown) => {
          if (id !== reqRef.current) return;
          setErrors([{ code: "SCO-E-TC-DECODE", message: e instanceof Error ? e.message : String(e) }]);
          setValid(false);
          setCanonicalHex("");
        })
        .finally(() => {
          if (id === reqRef.current) setDecoding(false);
        });
    }, 260);
    return () => window.clearTimeout(handle);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [draftHex]);

  const changeField = (key: keyof TerrainCodeFields, rawValue: string) => {
    if (!fields) return;
    const trimmed = rawValue.trim();
    const n = trimmed === "" ? 0 : Number(trimmed);
    if (!Number.isFinite(n) || !Number.isInteger(n) || n < 0) return;
    const next: TerrainCodeFields = { ...fields, [key]: Math.trunc(n) };
    setFields(next);
    setSaveMsg(null);
    setSaveErr(null);
    if (!inTauri) return;
    const id = ++reqRef.current;
    setDecoding(true);
    void api
      .terrainCodeEncode(next)
      .then((res) => {
        if (id !== reqRef.current) return;
        setErrors(res.errors);
        setWarnings(res.warnings);
        setValid(res.valid);
        if (res.valid) {
          setCanonicalHex(res.hex);
          setDraftHex(res.hex);
        } else {
          setCanonicalHex("");
        }
      })
      .catch((e: unknown) => {
        if (id !== reqRef.current) return;
        setErrors([{ code: "SCO-E-TC-ENCODE", message: e instanceof Error ? e.message : String(e) }]);
        setValid(false);
        setCanonicalHex("");
      })
      .finally(() => {
        if (id === reqRef.current) setDecoding(false);
      });
  };

  const candidate = (valid ? canonicalHex : "").trim();
  const changed = candidate !== "" && candidate.toLowerCase() !== savedHex.trim().toLowerCase();
  const fieldError = (key: string): TerrainCodeError | undefined =>
    errors.find((e) => e.field === key);
  const generalErrors = errors.filter((e) => !e.field);
  const terrainField = record?.fields.find((f) => f.name === "terrain_code");
  const rawUnreadable = !fields && !valid && initialRaw.trim() !== "";

  const saveTerrainCode = async () => {
    if (!record || !workspace || !writableRecord || !valid || !changed || saving) return;
    setSaving(true);
    setSaveErr(null);
    setSaveMsg(null);
    try {
      await api.tableSaveRecordFields(
        workspace,
        record.file,
        record.mode === "override" ? "override" : "new",
        record.kind,
        record.id,
        [{ name: "terrain_code", text: quoteKitText(candidate) }],
      );
      setSavedHex(candidate);
      setDraftHex(candidate);
      const updatedField = {
        name: "terrain_code",
        ty: terrainField?.ty ?? "text",
        written: true,
        value: candidate,
        text: quoteKitText(candidate),
      };
      const updated: TableRecord = {
        ...record,
        fields: terrainField
          ? record.fields.map((f) => (f.name === "terrain_code" ? { ...f, ...updatedField } : f))
          : [...record.fields, updatedField],
      };
      onRecordUpdated(updated);
      setSaveMsg(`terrain_code kaydedildi: ${record.file} (${candidate})`);
    } catch (e: unknown) {
      setSaveErr(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Sahne Ayarları"
      style={{
        position: "fixed",
        inset: 0,
        zIndex: 1100,
        background: "rgba(8,10,14,0.55)",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 20,
      }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="uw-panel"
        style={{
          width: "min(760px, 95vw)",
          maxHeight: "88vh",
          overflow: "auto",
          background: "var(--surface, #232730)",
          border: "1px solid var(--border, #3a404b)",
          borderRadius: 8,
          padding: 14,
          fontSize: "var(--fs-md)",
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 8 }}>
          <Settings size={14} />
          <span className="uw-heading" style={{ fontSize: "var(--fs-md)", flex: 1 }}>
            Sahne Ayarları — <span className="mono">{sceneId}</span>
          </span>
          <button type="button" className="uw-btn uw-btn-sm" onClick={onClose}>
            Kapat
          </button>
        </div>
        <p style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", marginTop: 0 }}>
          Bu alanlar <span className="mono">new/override scene</span> kaydına (`.uw`) aittir,
          `.sco` dosyasına değil. <span className="mono">terrain_code</span> düzenlemesi Kayıt
          Atölyesi'nin kanonik alan yazımıyla kaydedilir; diğer alanlar salt okur gösterilir.
        </p>
        {record ? (
          <>
            <div className="uw-heading" style={{ fontSize: "var(--fs-md)", margin: "8px 0 4px" }}>
              terrain_code (15 alan · 6 × 32 bit LE · 48 hex)
            </div>
            <div style={{ display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
              <input
                className="mono"
                aria-label="terrain_code hex"
                value={draftHex}
                onChange={(e) => setDraftHex(e.target.value)}
                placeholder="0x… (en fazla 48 hex karakter)"
                spellCheck={false}
                style={{
                  flex: 1,
                  minWidth: 280,
                  height: 26,
                  fontSize: "var(--fs-md)",
                  background: "var(--bg, #1b1e24)",
                  color: "var(--text, #d7dce3)",
                  border: `1px solid ${valid ? "var(--border, #3a404b)" : "var(--warning, #d9a441)"}`,
                  borderRadius: 4,
                  padding: "0 6px",
                }}
              />
              <span
                className="uw-badge"
                title={valid ? "Kod çözüldü" : "Kod çözülemedi; ham metin korunur"}
                style={{ color: valid ? "var(--ok, #7ec699)" : "var(--warning, #d9a441)" }}
              >
                {decoding ? "çözülüyor…" : valid ? "geçerli" : "çözülemedi / geçersiz"}
              </span>
            </div>
            {rawUnreadable && (
              <div style={{ color: "var(--warning, #d9a441)", fontSize: "var(--fs-sm)", marginTop: 4 }}>
                Kayıttaki ham değer çözülemedi; ham metin korunuyor:{" "}
                <span className="mono">{initialRaw}</span>
              </div>
            )}
            {generalErrors.length > 0 && (
              <div style={{ color: "var(--error, #e06c75)", fontSize: "var(--fs-sm)", marginTop: 4 }}>
                {generalErrors.map((e, i) => (
                  <div key={i}>
                    • <span className="mono">{e.code}</span> {e.message}
                  </div>
                ))}
              </div>
            )}
            {warnings.length > 0 && (
              <div style={{ color: "var(--warning, #d9a441)", fontSize: "var(--fs-sm)", marginTop: 4 }}>
                {warnings.map((w, i) => (
                  <div key={i}>• {w}</div>
                ))}
              </div>
            )}
            {fields ? (
              <div
                style={{
                  display: "grid",
                  gridTemplateColumns: "repeat(auto-fill, minmax(218px, 1fr))",
                  gap: 6,
                  marginTop: 8,
                }}
              >
                {FIELDS.map((fm) => {
                  const err = fieldError(fm.label);
                  return (
                    <label
                      key={fm.key}
                      title={`${fm.hint} · 0..=${fm.max}`}
                      style={{ display: "flex", flexDirection: "column", gap: 2 }}
                    >
                      <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                        {fm.label}
                      </span>
                      <input
                        className="mono"
                        type="number"
                        min={0}
                        max={fm.max}
                        step={1}
                        value={fields[fm.key]}
                        onChange={(e) => changeField(fm.key, e.target.value)}
                        style={{
                          height: 24,
                          fontSize: "var(--fs-sm)",
                          background: "var(--bg, #1b1e24)",
                          color: "var(--text, #d7dce3)",
                          border: `1px solid ${err ? "var(--error, #e06c75)" : "var(--border, #3a404b)"}`,
                          borderRadius: 4,
                          padding: "0 5px",
                        }}
                      />
                      <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
                        {fm.hint} · 0–{fm.max}
                      </span>
                      {err && (
                        <span style={{ fontSize: "var(--fs-xs)", color: "var(--error, #e06c75)" }}>
                          {err.message}
                        </span>
                      )}
                    </label>
                  );
                })}
              </div>
            ) : (
              <div style={{ color: "var(--muted)", fontSize: "var(--fs-sm)", marginTop: 6 }}>
                {initialRaw.trim() === ""
                  ? "Kayıtta terrain_code alanı yok. Hex alanına geçerli bir kod yazıp kaydedebilirsiniz."
                  : "15 alan gösterilemiyor; ham metin korunuyor."}
              </div>
            )}
            <div
              style={{
                display: "flex",
                gap: 8,
                alignItems: "center",
                flexWrap: "wrap",
                marginTop: 10,
                paddingTop: 8,
                borderTop: "1px solid var(--border)",
              }}
            >
              <button
                type="button"
                className="uw-btn uw-btn-primary uw-btn-sm"
                disabled={!writableRecord || !valid || !changed || saving || decoding}
                onClick={() => void saveTerrainCode()}
                title={
                  !record
                    ? "Kayıt yok"
                    : record.mode === "decompile"
                      ? "Salt görüntüleme modunda yazılamaz"
                      : demo
                        ? "Demo modunda yazma kapalı"
                        : !valid
                          ? "Geçerli bir terrain_code gerekli"
                          : !changed
                            ? "Değişiklik yok"
                            : "Kayıt dosyasına kanonik alan yazımıyla kaydet"
                }
              >
                {saving ? "Kaydediliyor…" : "terrain_code Kaydet"}
              </button>
              {changed && (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--warning, #d9a441)" }}>
                  Kaydedilmemiş terrain_code değişikliği var.
                </span>
              )}
              {saveMsg && (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--ok, #7ec699)", wordBreak: "break-all" }}>
                  {saveMsg}
                </span>
              )}
              {saveErr && (
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--error, #e06c75)", wordBreak: "break-all" }}>
                  {saveErr}
                </span>
              )}
            </div>
            <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", margin: "10px 0 6px" }}>
              {record.mode} · {record.file}:{record.line}
              {record.like ? ` · like ${record.like}` : ""}
            </div>
            <div className="uw-heading" style={{ fontSize: "var(--fs-md)", margin: "8px 0 4px" }}>
              Kayıt alanları (salt okur — kaydetmek için Kayıt Atölyesi)
            </div>
            <table className="uw-table" style={{ fontSize: "var(--fs-sm)" }}>
              <thead>
                <tr>
                  <th style={{ width: 170 }}>Alan</th>
                  <th style={{ width: 120 }}>Tip</th>
                  <th>Değer</th>
                </tr>
              </thead>
              <tbody>
                {record.fields.map((f) => (
                  <tr key={f.name}>
                    <td className="mono">{f.name}</td>
                    <td className="mono" style={{ color: "var(--faint)", fontSize: "var(--fs-xs)" }}>
                      {f.ty}
                      {f.written ? "" : " (varsayılan)"}
                    </td>
                    <td
                      className="mono"
                      style={{ wordBreak: "break-word", userSelect: "text", fontSize: "var(--fs-sm)" }}
                    >
                      {f.text || (typeof f.value === "string" ? f.value : JSON.stringify(f.value))}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            <div style={{ marginTop: 10, display: "flex", gap: 6, flexWrap: "wrap" }}>
              <button type="button" className="uw-btn uw-btn-sm" onClick={() => onOpenTables(record)}>
                Kayıt Atölyesinde Aç
              </button>
              <button type="button" className="uw-btn uw-btn-sm" onClick={() => onOpenEditor(record)}>
                Kodu Aç
              </button>
            </div>
          </>
        ) : (
          <div className="uw-banner" style={{ fontSize: "var(--fs-md)" }}>
            Bu `.sco` için eşleşen proje sahne kaydı yok (sahipsiz dosya ya da demo). Derleyici
            yalnız <span className="mono">new scene</span> kaydının adlandırdığı dosyayı kopyalar;
            sahipsiz dosyalar <span className="mono">unused</span> uyarısı alır.
          </div>
        )}
      </div>
    </div>
  );
}
