import { useEffect, useState } from "react";
import {
  highlightSegments,
  isEditable,
  isFlagSetting,
  isSettingChanged,
  parseInput,
  unitSuffix,
  type GridValues,
  type Setting,
} from "./model";

export function SafetyBadge({ safety }: { safety: string }) {
  const title =
    safety === "G"
      ? "G — güvenle değişir (kitte doğrulandı)"
      : safety === "R"
        ? "R — riskli / doğrulanmamış; salt okunur"
        : "D — değiştirilemez / kitte karşılığı yok";
  return (
    <span className={`tweak-badge safety-${safety} uw-dev`} title={title} aria-label={title}>
      {safety}
    </span>
  );
}

export interface InvalidInput {
  text: string;
  error: string;
}

export interface TweakRowProps {
  setting: Setting;
  selected: boolean;
  values: GridValues;
  invalid?: InvalidInput;
  query: string;
  top: number;
  height: number;
  onSelect(id: string): void;
  onCommit(id: string, value: number): void;
  onInvalid(id: string, invalid: InvalidInput | null): void;
}

export default function TweakRow({
  setting,
  selected,
  values,
  invalid,
  query,
  top,
  height,
  onSelect,
  onCommit,
  onInvalid,
}: TweakRowProps) {
  const editable = isEditable(setting);
  const fallback = setting.default ?? 0;
  const value = editable ? (values[setting.id] ?? fallback) : fallback;
  const changed = isSettingChanged(setting, values);
  const flag = isFlagSetting(setting);
  const invalidError = invalid?.error;
  const [text, setText] = useState<string>(invalid ? invalid.text : String(value));

  useEffect(() => {
    setText(invalid ? invalid.text : String(value));
    // invalid is a fresh object per edit; text/error are the meaningful parts.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [invalid?.text, invalid?.error, value]);

  const displayTitle =
    setting.title_tr.trim() !== "" ? setting.title_tr : setting.id;

  const handleText = (raw: string) => {
    setText(raw);
    const parsed = parseInput(setting, raw);
    if (parsed.ok) {
      onInvalid(setting.id, null);
      if (parsed.value !== value) onCommit(setting.id, parsed.value);
    } else {
      onInvalid(setting.id, { text: raw, error: parsed.error });
    }
  };

  return (
    <div
      role="option"
      id={`tweak-opt-${setting.id}`}
      aria-selected={selected}
      data-tweak-row={setting.id}
      className={`tweak-row${selected ? " selected" : ""}${changed ? " changed" : ""}`}
      style={{ top, height }}
      onClick={(e) => {
        onSelect(setting.id);
        const list = e.currentTarget.closest<HTMLElement>(".tweak-list");
        list?.focus({ preventScroll: true });
      }}
      title={`${displayTitle} — ${setting.id}`}
    >
      <span
        className={`tweak-dot${changed ? " on" : ""}`}
        aria-hidden="true"
        title={changed ? "Taslakta değiştirildi" : undefined}
      />
      <SafetyBadge safety={setting.safety} />
      <div className="tweak-row-main">
        <span className="tweak-row-title">
          {highlightSegments(displayTitle, query).map((seg, i) =>
            seg.match ? <mark key={i}>{seg.text}</mark> : <span key={i}>{seg.text}</span>,
          )}
        </span>
        <span className="tweak-row-id uw-dev">{setting.id}</span>
      </div>
      {setting.verified === "catalog_mismatch" && (
        <span className="tweak-flag warn uw-dev" title="Katalog farkı — kit 1.171 değeri esas alındı">
          !
        </span>
      )}
      {setting.verified === "unverified" && (
        <span className="tweak-flag unverified uw-dev" title="Doğrulanmamış kayıt — salt okunur">
          ?
        </span>
      )}
      {editable && changed && (
        <span
          className="tweak-row-arrow"
          title={`Varsayılan ${fallback} → taslak ${value}`}
        >
          {fallback} →
        </span>
      )}
      <div className="tweak-row-control" onClick={(e) => e.stopPropagation()}>
        {editable ? (
          flag ? (
            <label className="tweak-flag-control" title={`${setting.title_tr} (0/1)`}>
              <input
                type="checkbox"
                checked={value === 1}
                aria-label={`${displayTitle} (aç/kapa)`}
                onFocus={() => onSelect(setting.id)}
                onChange={(e) => {
                  onInvalid(setting.id, null);
                  onCommit(setting.id, e.target.checked ? 1 : 0);
                }}
              />
              <span>{value === 1 ? "açık" : "kapalı"}</span>
            </label>
          ) : (
            <div className="tweak-input-wrap">
              <input
                className={`tweak-input${invalidError ? " invalid" : ""}`}
                value={text}
                aria-label={displayTitle}
                aria-invalid={invalidError ? true : undefined}
                aria-describedby={invalidError ? `tweak-err-${setting.id}` : undefined}
                spellCheck={false}
                inputMode="numeric"
                title={
                  invalidError ??
                  `Aralık ${setting.range?.min ?? "?"}…${setting.range?.max ?? "?"}, adım ${setting.range?.step ?? 1}`
                }
                onChange={(e) => handleText(e.target.value)}
                onFocus={(e) => {
                  onSelect(setting.id);
                  e.currentTarget.select();
                }}
                onBlur={() => {
                  if (!invalidError) setText(String(value));
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    e.currentTarget.blur();
                  } else if (e.key === "Escape") {
                    e.stopPropagation();
                    setText(String(value));
                    onInvalid(setting.id, null);
                    e.currentTarget.blur();
                  }
                }}
              />
              <span className="tweak-unit" aria-hidden="true">
                {unitSuffix(setting.kind)}
              </span>
              {invalidError && (
                <span
                  id={`tweak-err-${setting.id}`}
                  className="tweak-inline-error"
                  role="alert"
                  title={invalidError}
                >
                  {invalidError}
                </span>
              )}
            </div>
          )
        ) : (
          <span
            className="tweak-readonly"
            title={`Salt okunur (${setting.safety}) — bu ayar değiştirilemez`}
          >
            {setting.default !== null ? `${setting.default}${unitSuffix(setting.kind)}` : "—"}
          </span>
        )}
      </div>
    </div>
  );
}
