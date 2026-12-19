// Small controlled inputs for the editable Scene inspector (S19b).
// Numeric/text values apply on Enter or blur only; invalid input keeps the
// model unchanged and shows a red border (SAHNE_ATOLYESI §4.1 rule 3).

import { useEffect, useRef, useState } from "react";
import { parseNumber } from "./transform";

const INPUT_STYLE: React.CSSProperties = {
  width: 64,
  height: 22,
  padding: "0 4px",
  fontSize: "var(--fs-sm)",
  background: "var(--bg)",
  color: "var(--text)",
  border: "1px solid var(--border)",
  borderRadius: 4,
  fontFamily: "var(--mono, monospace)",
};

export function NumField({
  value,
  onCommit,
  disabled,
  width,
  title,
  digits = 3,
  integer = false,
}: {
  value: number;
  onCommit: (next: number) => Promise<void> | void;
  disabled?: boolean;
  width?: number;
  title?: string;
  digits?: number;
  integer?: boolean;
}) {
  const [draft, setDraft] = useState<string>(() =>
    integer ? String(Math.round(value)) : Number(value.toFixed(digits)).toString(),
  );
  const [focused, setFocused] = useState(false);
  const [invalid, setInvalid] = useState(false);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const format = (v: number) =>
    integer ? String(Math.round(v)) : Number.isFinite(v) ? Number(v.toFixed(digits)).toString() : "NaN";
  useEffect(() => {
    if (!focused) {
      setDraft(format(value));
      setInvalid(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value, focused]);

  const commit = async () => {
    const parsed = parseNumber(draft);
    if (parsed === null || (integer && !Number.isInteger(parsed))) {
      setInvalid(true);
      inputRef.current?.focus();
      return;
    }
    if (parsed === value) {
      setInvalid(false);
      setDraft(format(value));
      return;
    }
    try {
      await onCommit(parsed);
      setInvalid(false);
    } catch {
      setInvalid(true);
      setDraft(format(value));
    }
  };

  return (
    <input
      ref={inputRef}
      type="text"
      inputMode="decimal"
      value={draft}
      disabled={disabled}
      title={title}
      onChange={(e) => {
        setDraft(e.target.value);
        setInvalid(false);
      }}
      onFocus={() => setFocused(true)}
      onBlur={() => {
        setFocused(false);
        void commit();
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          void commit();
          (e.target as HTMLInputElement).blur();
        } else if (e.key === "Escape") {
          e.preventDefault();
          setDraft(format(value));
          setInvalid(false);
          (e.target as HTMLInputElement).blur();
        }
        e.stopPropagation();
      }}
      style={{
        ...INPUT_STYLE,
        width: width ?? INPUT_STYLE.width,
        borderColor: invalid ? "var(--error, #e06c75)" : "var(--border)",
        opacity: disabled ? 0.55 : 1,
      }}
    />
  );
}

export function TextField({
  value,
  onCommit,
  disabled,
  width,
  placeholder,
  title,
}: {
  value: string;
  onCommit: (next: string) => Promise<void> | void;
  disabled?: boolean;
  width?: number;
  placeholder?: string;
  title?: string;
}) {
  const [draft, setDraft] = useState(value);
  const [focused, setFocused] = useState(false);
  useEffect(() => {
    if (!focused) setDraft(value);
  }, [value, focused]);
  const commit = async () => {
    if (draft === value) return;
    try {
      await onCommit(draft);
    } catch {
      setDraft(value);
    }
  };
  return (
    <input
      type="text"
      value={draft}
      disabled={disabled}
      placeholder={placeholder}
      title={title}
      onChange={(e) => setDraft(e.target.value)}
      onFocus={() => setFocused(true)}
      onBlur={() => {
        setFocused(false);
        void commit();
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          void commit();
          (e.target as HTMLInputElement).blur();
        } else if (e.key === "Escape") {
          e.preventDefault();
          setDraft(value);
          (e.target as HTMLInputElement).blur();
        }
        e.stopPropagation();
      }}
      style={{
        ...INPUT_STYLE,
        width: width ?? 160,
        fontFamily: "inherit",
        opacity: disabled ? 0.55 : 1,
      }}
    />
  );
}

export function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div style={{ display: "flex", alignItems: "center", gap: 6, minHeight: 24 }}>
      <span style={{ width: 86, flexShrink: 0, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>{label}</span>
      <div style={{ display: "flex", alignItems: "center", gap: 4, flexWrap: "wrap", flex: 1 }}>
        {children}
      </div>
    </div>
  );
}
