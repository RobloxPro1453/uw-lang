// Editable "Özellikler" inspector for the Scene Atelier (S19b).
// Single selection edits type/id/tag/variations, position, Euler rotation and
// scale (v3+; v2 has no scale field). Multi selection applies shared deltas /
// absolute values as single undo steps. Negative scale and mirroring stay
// disabled until game proof (CHECKUP #4); existing negative scales are kept.

import { useMemo, useState } from "react";
import { Copy, Crosshair, RotateCcw, Trash2 } from "lucide-react";
import type { SceneObjectDto, SceneOpPayload, TableRecord } from "../../../api";
import { NumField, Row, TextField } from "./SceneFields";
import { matrixOrthogonality, matrixToEuler, parseNumber } from "./transform";

const TYPE_LABEL: Record<number, string> = {
  0: "Prop (0)",
  1: "Entry (1)",
  2: "Item (2)",
  3: "Unused (3)",
  4: "Bitki (4)",
  5: "Passage (5)",
};

interface Props {
  objects: SceneObjectDto[];
  selectedIds: number[];
  writable: boolean;
  version: number | null;
  demo?: boolean;
  propRecords?: TableRecord[];
  apply: (op: SceneOpPayload) => Promise<void>;
  onFocus: (uid: number) => void;
  onOpenRecord: (record: TableRecord) => void;
  onDelete: () => void;
  onDuplicate: () => void;
  onCopyText: (label: string, text: string) => void;
}

const BTN = "uw-btn uw-btn-sm";
const BTN_TINY: React.CSSProperties = { padding: "1px 6px", fontSize: "var(--fs-xs)" };

function SmallInput({
  value,
  onChange,
  placeholder,
  width = 54,
  title,
}: {
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  width?: number;
  title?: string;
}) {
  return (
    <input
      type="text"
      inputMode="decimal"
      value={value}
      placeholder={placeholder}
      title={title}
      onChange={(e) => onChange(e.target.value)}
      onKeyDown={(e) => e.stopPropagation()}
      style={{
        width,
        height: 22,
        padding: "0 4px",
        fontSize: "var(--fs-sm)",
        background: "var(--bg)",
        color: "var(--text)",
        border: "1px solid var(--border)",
        borderRadius: 4,
        fontFamily: "var(--mono, monospace)",
      }}
    />
  );
}

export default function ObjectInspector({
  objects,
  selectedIds,
  writable,
  version,
  demo,
  propRecords,
  apply,
  onFocus,
  onOpenRecord,
  onDelete,
  onDuplicate,
  onCopyText,
}: Props) {
  const selected = useMemo(
    () => selectedIds.map((id) => objects.find((o) => o.index === id)).filter(Boolean) as SceneObjectDto[],
    [objects, selectedIds],
  );
  const primary = selected[0] ?? null;
  const multi = selected.length > 1;
  const editable = writable && !demo;
  const v2 = version === 2;
  const canScale = !v2 && !demo;

  // Multi-selection shared drafts.
  const [delta, setDelta] = useState({ x: "0", y: "0", z: "0" });
  const [absPos, setAbsPos] = useState({ x: "", y: "", z: "" });
  const [rotAxis, setRotAxis] = useState<"x" | "y" | "z">("z");
  const [rotDeg, setRotDeg] = useState("15");
  const [scaleBy, setScaleBy] = useState("1.1");
  const [scaleAbs, setScaleAbs] = useState("1");
  // Seeded randomize controls.
  const [randOpen, setRandOpen] = useState(false);
  const [randRot, setRandRot] = useState(true);
  const [randRotMin, setRandRotMin] = useState("0");
  const [randRotMax, setRandRotMax] = useState("360");
  const [randScale, setRandScale] = useState(false);
  const [randScaleMin, setRandScaleMin] = useState("0.8");
  const [randScaleMax, setRandScaleMax] = useState("1.2");
  const [randSeed, setRandSeed] = useState("1");

  if (!primary) {
    return (
      <div style={{ padding: "8px 10px", fontSize: "var(--fs-md)", color: "var(--muted)" }}>
        Nesne seçilmedi. Tuvalde bir işaretçiye tıklayın ya da soldaki
        <strong> Nesneler</strong> sekmesinden seçin. Sağ tık seçer, Ctrl+sağ tık çoklu seçime
        ekler.
      </div>
    );
  }

  const ids = selected.map((o) => o.index);
  const derived = matrixToEuler(primary.matrix);
  const ortho = matrixOrthogonality(primary.matrix);
  const propRecord =
    primary.typeRaw === 0 && propRecords
      ? propRecords.find((r) => r.id === primary.tag || r.id.toLowerCase() === primary.tag.toLowerCase()) ?? null
      : null;

  const commitPos = async (axis: 0 | 1 | 2, n: number) => {
    const next: [number, number, number] = [primary.pos[0], primary.pos[1], primary.pos[2]];
    next[axis] = n;
    await apply({ kind: "setPosition", ids, pos: next });
  };
  const commitEuler = async (axis: 0 | 1 | 2, n: number) => {
    const next: [number, number, number] = [derived.euler[0], derived.euler[1], derived.euler[2]];
    next[axis] = n;
    await apply({ kind: "setRotationEuler", ids, euler: next });
  };
  const commitScale = async (axis: 0 | 1 | 2, n: number) => {
    const cur = primary.scale ?? [1, 1, 1];
    const next: [number, number, number] = [cur[0], cur[1], cur[2]];
    next[axis] = n;
    await apply({ kind: "scale", ids, scale: next });
  };

  const applyDelta = async () => {
    const x = parseNumber(delta.x) ?? 0;
    const y = parseNumber(delta.y) ?? 0;
    const z = parseNumber(delta.z) ?? 0;
    await apply({ kind: "setPosition", ids, delta: [x, y, z] });
  };
  const applyAbs = async () => {
    const x = parseNumber(absPos.x);
    const y = parseNumber(absPos.y);
    const z = parseNumber(absPos.z);
    if (x === null || y === null || z === null) throw new Error("Konum alanlarını sayı olarak girin.");
    await apply({ kind: "setPosition", ids, pos: [x, y, z] });
  };
  const applyMultiRotate = async () => {
    const d = parseNumber(rotDeg);
    if (d === null) throw new Error("Dönüş açısı sayı olmalı.");
    await apply({ kind: "rotate", ids, axis: rotAxis, degrees: d });
  };
  const applyMultiScaleBy = async () => {
    const f = parseNumber(scaleBy);
    if (f === null) throw new Error("Ölçek çarpanı sayı olmalı.");
    await apply({ kind: "scaleBy", ids, factor: [f, f, f] });
  };
  const applyMultiScaleAbs = async () => {
    const f = parseNumber(scaleAbs);
    if (f === null) throw new Error("Ölçek değeri sayı olmalı.");
    await apply({ kind: "scale", ids, scale: [f, f, f] });
  };
  const applyRandomize = async () => {
    const rMin = parseNumber(randRotMin);
    const rMax = parseNumber(randRotMax);
    const sMin = parseNumber(randScaleMin);
    const sMax = parseNumber(randScaleMax);
    const seed = parseNumber(randSeed);
    if (seed === null || !Number.isInteger(seed) || seed < 0) {
      throw new Error("Tohum negatif olmayan bir tam sayı olmalı.");
    }
    if (randRot && (rMin === null || rMax === null)) throw new Error("Dönüş aralığı geçersiz.");
    if (randScale && (sMin === null || sMax === null || sMin <= 0)) {
      throw new Error("Ölçek aralığı geçersiz (0'dan büyük olmalı).");
    }
    await apply({
      kind: "randomize",
      ids,
      rotationDeg: randRot ? [rMin!, rMax!] : null,
      scaleRange: randScale && !v2 ? [sMin!, sMax!] : null,
      seed,
    });
  };

  return (
    <div className="uw-scroll" style={{ flex: 1, minHeight: 0, padding: "8px 10px", fontSize: "var(--fs-md)" }}>
      <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <span style={{ fontWeight: 600 }}>
            {multi ? `${selected.length} nesne seçili` : `Nesne #${primary.order + 1}`}{" "}
            <span style={{ color: "var(--muted)", fontWeight: 400 }}>
              {multi ? "" : `(dosya sırası ${primary.order})`}
            </span>
          </span>
          <span style={{ flex: 1 }} />
          {!multi && (
            <button type="button" className={BTN} onClick={() => onFocus(primary.index)} title="Kamerayı bu nesneye odakla (F)">
              <Crosshair size={11} /> Odakla
            </button>
          )}
        </div>

        {!editable && (
          <div className="uw-banner" style={{ fontSize: "var(--fs-sm)" }}>
            {demo
              ? "Salt okur demo: değişiklikler kaydedilmez."
              : version === 0
                ? "v0 (eski biçim) salt okurdur; düzenleme kapalıdır."
                : "Bu belge salt okurdur; düzenleme kapalıdır."}
          </div>
        )}

        {!multi && (
          <>
            <table className="uw-table" style={{ fontSize: "var(--fs-sm)" }}>
              <tbody>
                <tr>
                  <td style={{ color: "var(--muted)", width: 112 }}>Tür</td>
                  <td>
                    <select
                      value={primary.typeRaw}
                      disabled={!editable}
                      title="Tür değiştirmek Varyasyon 1/2'nin anlamını değiştirebilir; değerler korunur."
                      onChange={(e) => {
                        const t = Number(e.target.value);
                        void apply({ kind: "setFields", ids, fields: { typeRaw: t } }).catch(() => undefined);
                      }}
                      style={{
                        height: 22,
                        fontSize: "var(--fs-sm)",
                        background: "var(--bg)",
                        color: "var(--text)",
                        border: "1px solid var(--border)",
                        borderRadius: 4,
                      }}
                    >
                      {[0, 1, 2, 3, 4, 5].map((t) => (
                        <option key={t} value={t}>
                          {TYPE_LABEL[t]}
                        </option>
                      ))}
                      {primary.typeRaw > 5 && (
                        <option value={primary.typeRaw}>Bilinmeyen ({primary.typeRaw})</option>
                      )}
                    </select>
                  </td>
                </tr>
                <tr>
                  <td style={{ color: "var(--muted)" }}>Tablo ID</td>
                  <td>
                    <NumField
                      value={primary.id}
                      integer
                      disabled={!editable}
                      onCommit={(n) => apply({ kind: "setFields", ids, fields: { id: Math.max(0, Math.round(n)) } })}
                    />
                    {propRecord && (
                      <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginLeft: 6 }}>
                        {propRecord.id}
                      </span>
                    )}
                  </td>
                </tr>
                <tr>
                  <td style={{ color: "var(--muted)" }}>Etiket (tag)</td>
                  <td>
                    <TextField
                      value={primary.tag}
                      width={170}
                      disabled={!editable}
                      onCommit={(s) => apply({ kind: "setFields", ids, fields: { tag: s } })}
                    />
                  </td>
                </tr>
                <tr>
                  <td style={{ color: "var(--muted)" }}>Opak alan (unk)</td>
                  <td className="mono" title="Anlam yüklenmez; dosyanın kendi ham değeri korunur">
                    {primary.unkHex} <span style={{ color: "var(--faint)" }}>salt okur</span>
                  </td>
                </tr>
                <tr>
                  <td style={{ color: "var(--muted)" }}>Varyasyon 1 / 2</td>
                  <td style={{ display: "flex", gap: 6, alignItems: "center" }}>
                    <NumField
                      value={primary.variation1}
                      integer
                      disabled={!editable}
                      onCommit={(n) => apply({ kind: "setFields", ids, fields: { variation1: Math.max(0, Math.round(n)) } })}
                    />
                    <span style={{ color: "var(--faint)" }}>/</span>
                    <NumField
                      value={primary.variation2 ?? 0}
                      integer
                      disabled={!editable}
                      onCommit={(n) => apply({ kind: "setFields", ids, fields: { variation2: Math.max(0, Math.round(n)) } })}
                    />
                  </td>
                </tr>
              </tbody>
            </table>

            <div style={{ borderTop: "1px solid var(--border)", paddingTop: 6 }}>
              <Row label="Konum X / Y / Z">
                <NumField value={primary.pos[0]} disabled={!editable} onCommit={(n) => commitPos(0, n)} />
                <NumField value={primary.pos[1]} disabled={!editable} onCommit={(n) => commitPos(1, n)} />
                <NumField value={primary.pos[2]} disabled={!editable} onCommit={(n) => commitPos(2, n)} />
              </Row>
              <Row label="Dönüş X/Y/Z °">
                <NumField
                  value={derived.euler[0]}
                  disabled={!editable}
                  digits={2}
                  title="Euler X (derece) — gelenek CHECKUP #7 bekliyor"
                  onCommit={(n) => commitEuler(0, n)}
                />
                <NumField
                  value={derived.euler[1]}
                  disabled={!editable}
                  digits={2}
                  onCommit={(n) => commitEuler(1, n)}
                />
                <NumField
                  value={derived.euler[2]}
                  disabled={!editable}
                  digits={2}
                  onCommit={(n) => commitEuler(2, n)}
                />
                <button
                  type="button"
                  className={BTN}
                  style={BTN_TINY}
                  disabled={!editable}
                  title="Dönüşü sıfırla (R)"
                  onClick={() => void apply({ kind: "resetRotation", ids }).catch(() => undefined)}
                >
                  <RotateCcw size={10} /> R
                </button>
              </Row>
              {derived.gimbal && (
                <div style={{ fontSize: "var(--fs-xs)", color: "var(--warning, #d9a441)", marginLeft: 92 }}>
                  Gimbal tekil: Euler görüntüsü belirsiz; matrise dokunulmaz.
                </div>
              )}
              <div style={{ display: "flex", gap: 3, marginLeft: 92, marginTop: 3, flexWrap: "wrap" }}>
                {(["x", "y", "z"] as const).map((axis) => (
                  <button
                    key={axis}
                    type="button"
                    className={BTN}
                    style={BTN_TINY}
                    disabled={!editable}
                    title={`${axis.toUpperCase()} ekseninde 90° döndür`}
                    onClick={() =>
                      void apply({ kind: "rotate", ids, axis, degrees: 90 }).catch(() => undefined)
                    }
                  >
                    +90° {axis.toUpperCase()}
                  </button>
                ))}
                <button
                  type="button"
                  className={BTN}
                  style={BTN_TINY}
                  disabled={!editable}
                  title="Dünya yukarı ekseni (Z) etrafında 90°"
                  onClick={() =>
                    void apply({ kind: "rotate", ids, axis: "u", degrees: 90 }).catch(() => undefined)
                  }
                >
                  +90° U
                </button>
              </div>
              {ortho > 0.01 && (
                <div style={{ color: "var(--warning, #d9a441)", fontSize: "var(--fs-xs)", marginLeft: 92 }}>
                  Matris satır normu 1'den sapıyor (mevcut veri korunur; bilgi).
                </div>
              )}
            </div>

            <div style={{ borderTop: "1px solid var(--border)", paddingTop: 6 }}>
              <Row label="Ölçek X / Y / Z">
                {v2 ? (
                  <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                    v2'de ölçek alanı yok — etkin (1.000, 1.000, 1.000) salt okur
                  </span>
                ) : (
                  <>
                    <NumField
                      value={(primary.scale ?? [1, 1, 1])[0]}
                      disabled={!editable}
                      onCommit={(n) => commitScale(0, n)}
                    />
                    <NumField
                      value={(primary.scale ?? [1, 1, 1])[1]}
                      disabled={!editable}
                      onCommit={(n) => commitScale(1, n)}
                    />
                    <NumField
                      value={(primary.scale ?? [1, 1, 1])[2]}
                      disabled={!editable}
                      onCommit={(n) => commitScale(2, n)}
                    />
                    <button
                      type="button"
                      className={BTN}
                      style={BTN_TINY}
                      disabled={!editable}
                      title="Ölçeği sıfırla (Alt+B)"
                      onClick={() => void apply({ kind: "resetScale", ids }).catch(() => undefined)}
                    >
                      Sıfırla
                    </button>
                  </>
                )}
              </Row>
              {!v2 && (
                <div style={{ display: "flex", gap: 3, marginLeft: 92, marginTop: 3 }}>
                  {(["X", "Y", "Z"] as const).map((a) => (
                    <button
                      key={a}
                      type="button"
                      className={BTN}
                      style={BTN_TINY}
                      disabled
                      title="Negatif ölçek/aynalama oyun kanıtı bekliyor (CHECKUP #4); mevcut negatif ölçekler korunur"
                    >
                      Aynala {a}
                    </button>
                  ))}
                </div>
              )}
              {primary.negativeScale && (
                <div style={{ color: "var(--warning, #d9a441)", fontSize: "var(--fs-sm)", marginLeft: 92 }}>
                  Mevcut negatif ölçek korunur; yeni negatif değer yazılamaz.
                </div>
              )}
              {primary.scaleZero && (
                <div style={{ color: "var(--error, #e06c75)", fontSize: "var(--fs-sm)", marginLeft: 92 }}>
                  Ölçek bileşeni sıfır/çok küçük — düzeltilmeden kaydedilemez.
                </div>
              )}
            </div>

            <div>
              <div style={{ color: "var(--muted)", fontSize: "var(--fs-sm)", marginBottom: 3 }}>
                Dönüş matrisi (3×3 satır-öncelikli, salt okur)
              </div>
              <table className="uw-table mono" style={{ fontSize: "var(--fs-sm)" }}>
                <tbody>
                  {[0, 1, 2].map((r) => (
                    <tr key={r}>
                      {[0, 1, 2].map((c) => (
                        <td key={c}>{(primary.matrix[r * 3 + c] ?? NaN).toFixed(5)}</td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}

        {multi && (
          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              Ortak işlemler seçili {selected.length} nesneye tek adım olarak uygulanır.
            </div>
            <Row label="Taşı (delta)">
              <SmallInput value={delta.x} onChange={(v) => setDelta((d) => ({ ...d, x: v }))} title="ΔX" />
              <SmallInput value={delta.y} onChange={(v) => setDelta((d) => ({ ...d, y: v }))} title="ΔY" />
              <SmallInput value={delta.z} onChange={(v) => setDelta((d) => ({ ...d, z: v }))} title="ΔZ" />
              <button type="button" className={BTN} style={BTN_TINY} disabled={!editable} onClick={() => void applyDelta().catch(() => undefined)}>
                Taşı
              </button>
            </Row>
            <Row label="Konum ata">
              <SmallInput value={absPos.x} onChange={(v) => setAbsPos((p) => ({ ...p, x: v }))} placeholder="X" />
              <SmallInput value={absPos.y} onChange={(v) => setAbsPos((p) => ({ ...p, y: v }))} placeholder="Y" />
              <SmallInput value={absPos.z} onChange={(v) => setAbsPos((p) => ({ ...p, z: v }))} placeholder="Z" />
              <button
                type="button"
                className={BTN}
                style={BTN_TINY}
                disabled={!editable}
                title="Tüm seçiliyi aynı noktaya yığar"
                onClick={() => {
                  if (window.confirm(`${selected.length} nesne aynı konuma yığılacak. Devam edilsin mi?`)) {
                    void applyAbs().catch(() => undefined);
                  }
                }}
              >
                Uygula
              </button>
            </Row>
            <Row label="Döndür">
              <select
                value={rotAxis}
                onChange={(e) => setRotAxis(e.target.value as "x" | "y" | "z")}
                style={{ height: 22, fontSize: "var(--fs-sm)", background: "var(--bg)", color: "var(--text)", border: "1px solid var(--border)", borderRadius: 4 }}
              >
                <option value="x">X</option>
                <option value="y">Y</option>
                <option value="z">Z</option>
              </select>
              <SmallInput value={rotDeg} onChange={setRotDeg} width={46} title="Derece" />
              <button type="button" className={BTN} style={BTN_TINY} disabled={!editable} onClick={() => void applyMultiRotate().catch(() => undefined)}>
                Döndür
              </button>
              <button
                type="button"
                className={BTN}
                style={BTN_TINY}
                disabled={!editable}
                onClick={() => void apply({ kind: "resetRotation", ids }).catch(() => undefined)}
              >
                R sıfırla
              </button>
            </Row>
            <Row label="Ölçek (v2 kapalı)">
              <SmallInput value={scaleBy} onChange={setScaleBy} width={46} title="Çarpan (pozitif)" />
              <button type="button" className={BTN} style={BTN_TINY} disabled={!editable || !canScale} onClick={() => void applyMultiScaleBy().catch(() => undefined)}>
                Çarp
              </button>
              <SmallInput value={scaleAbs} onChange={setScaleAbs} width={46} title="Mutlak ölçek" />
              <button type="button" className={BTN} style={BTN_TINY} disabled={!editable || !canScale} onClick={() => void applyMultiScaleAbs().catch(() => undefined)}>
                Ata
              </button>
              <button
                type="button"
                className={BTN}
                style={BTN_TINY}
                disabled={!editable || !canScale}
                onClick={() => void apply({ kind: "resetScale", ids }).catch(() => undefined)}
              >
                Sıfırla
              </button>
            </Row>
          </div>
        )}

        <div style={{ display: "flex", gap: 5, flexWrap: "wrap", borderTop: "1px solid var(--border)", paddingTop: 6 }}>
          {!multi && (
            <>
              <button
                type="button"
                className={BTN}
                onClick={() => onCopyText("Konum", primary.pos.join(" "))}
              >
                <Copy size={11} /> Konumu Kopyala
              </button>
              <button
                type="button"
                className={BTN}
                onClick={() =>
                  onCopyText(
                    "Dönüşüm",
                    `pos=${primary.pos.join(",")} mtx=${primary.matrix.join(",")} scale=${
                      primary.scale?.join(",") ?? "1,1,1"
                    }`,
                  )
                }
              >
                <Copy size={11} /> Dönüşümü Kopyala
              </button>
              {propRecord && (
                <button type="button" className={BTN} onClick={() => onOpenRecord(propRecord)}>
                  Kaynağa Git
                </button>
              )}
            </>
          )}
          <button type="button" className={BTN} disabled={!editable} onClick={onDuplicate} title="Seçiliyi klonla (Ctrl+D)">
            <Copy size={11} /> Kopyala
          </button>
          <button
            type="button"
            className={BTN}
            disabled={!editable}
            title="Zemin yükseklik katmanına oturt (pos.z güncellenir)"
            onClick={() => void apply({ kind: "snapToGround", ids, zOffset: 0 }).catch(() => undefined)}
          >
            Yüzeye Oturt
          </button>
          <button type="button" className={BTN} disabled={!editable} onClick={onDelete} title="Seçiliyi sil (Delete)">
            <Trash2 size={11} /> Sil
          </button>
        </div>

        <div style={{ borderTop: "1px solid var(--border)", paddingTop: 6 }}>
          <button
            type="button"
            className={BTN}
            onClick={() => setRandOpen((v) => !v)}
            disabled={!editable}
            title="Tohumlu rastgele dönüş/ölçek (aynı tohum + seçim + aralık = aynı sonuç)"
          >
            {randOpen ? "Rastgele ▾" : "Rastgele ▸"}
          </button>
          {randOpen && (
            <div style={{ marginTop: 6, display: "flex", flexDirection: "column", gap: 4 }}>
              <label style={{ display: "flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)" }}>
                <input type="checkbox" checked={randRot} onChange={(e) => setRandRot(e.target.checked)} />
                Dönüş (Z, °)
                <SmallInput value={randRotMin} onChange={setRandRotMin} width={44} title="min°" />
                <span>–</span>
                <SmallInput value={randRotMax} onChange={setRandRotMax} width={44} title="max°" />
              </label>
              <label style={{ display: "flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)", opacity: v2 ? 0.5 : 1 }}>
                <input
                  type="checkbox"
                  checked={randScale && !v2}
                  disabled={v2}
                  onChange={(e) => setRandScale(e.target.checked)}
                />
                Ölçek {v2 ? "(v2'de yok)" : "(çarpan)"}
                <SmallInput value={randScaleMin} onChange={setRandScaleMin} width={44} title="min" />
                <span>–</span>
                <SmallInput value={randScaleMax} onChange={setRandScaleMax} width={44} title="max" />
              </label>
              <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Tohum</span>
                <SmallInput value={randSeed} onChange={setRandSeed} width={70} title="Tam sayı tohum" />
                <button
                  type="button"
                  className={BTN}
                  style={BTN_TINY}
                  onClick={() => setRandSeed(String(Math.floor(Math.random() * 1_000_000)))}
                  title="Rastgele tohum üret"
                >
                  Yeni tohum
                </button>
                <button
                  type="button"
                  className={BTN}
                  style={BTN_TINY}
                  onClick={() => void applyRandomize().catch(() => undefined)}
                >
                  Uygula
                </button>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
