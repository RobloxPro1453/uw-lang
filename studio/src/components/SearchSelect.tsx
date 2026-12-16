// Enterprise theme-aware SearchSelect (Combobox) for UW Studio.
// Replaces harsh native OS `<select>` popups with a crisp, portal-mounted,
// searchable, keyboard-navigable dropdown that matches Dark, Light, and UWLang themes.

import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown, Plus, Search, X } from "lucide-react";

export interface SearchSelectOption {
  value: string;
  label: string;
  sublabel?: string;
  group?: string;
  swatch?: string;
}

export interface SearchSelectProps {
  value: string;
  options: SearchSelectOption[];
  onChange: (value: string) => void;
  placeholder?: string;
  searchPlaceholder?: string;
  disabled?: boolean;
  searchable?: boolean;
  /** Optional pinned footer action (e.g. "+ Yeni Harita İkonu Oluştur"). */
  footerAction?: {
    label: string;
    onClick: () => void;
  };
  /** Allow typing an arbitrary custom value not yet in `options`. */
  allowCustom?: boolean;
  emptyText?: string;
  className?: string;
  height?: number;
  icon?: ReactNode;
}

export default function SearchSelect({
  value,
  options,
  onChange,
  placeholder = "Seçin…",
  searchPlaceholder = "Filtrele…",
  disabled = false,
  searchable,
  footerAction,
  allowCustom = false,
  emptyText = "Eşleşen kayıt yok",
  className = "",
  height = 27,
  icon,
}: SearchSelectProps) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [focusIdx, setFocusIdx] = useState(0);
  const [rect, setRect] = useState<{ left: number; top: number; width: number; openUp: boolean }>({
    left: 0,
    top: 0,
    width: 240,
    openUp: false,
  });

  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const showSearch = searchable ?? (options.length > 7 || allowCustom);

  const selectedOption = useMemo(
    () => options.find((o) => o.value === value) ?? null,
    [options, value],
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return options.slice(0, 160);
    const out: SearchSelectOption[] = [];
    for (const o of options) {
      if (
        o.label.toLowerCase().includes(q) ||
        o.value.toLowerCase().includes(q) ||
        (o.sublabel && o.sublabel.toLowerCase().includes(q)) ||
        (o.group && o.group.toLowerCase().includes(q))
      ) {
        out.push(o);
        if (out.length >= 160) break;
      }
    }
    return out;
  }, [options, query]);

  // Group filtered options while preserving declaration order of groups.
  const grouped = useMemo(() => {
    const groups: Array<{ name: string | null; items: Array<{ opt: SearchSelectOption; flatIdx: number }> }> = [];
    const map = new Map<string, number>();
    filtered.forEach((opt, flatIdx) => {
      const key = opt.group ?? "";
      let gi = map.get(key);
      if (gi === undefined) {
        gi = groups.length;
        map.set(key, gi);
        groups.push({ name: opt.group ?? null, items: [] });
      }
      groups[gi]!.items.push({ opt, flatIdx });
    });
    return groups;
  }, [filtered]);

  const reposition = () => {
    const el = triggerRef.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    const spaceBelow = window.innerHeight - r.bottom;
    const openUp = spaceBelow < 230 && r.top > 240;
    const width = Math.max(r.width, 228);
    const left = Math.min(Math.max(8, r.left), Math.max(8, window.innerWidth - width - 8));
    setRect({
      left,
      top: openUp ? r.top - 4 : r.bottom + 3,
      width,
      openUp,
    });
  };

  useEffect(() => {
    if (!open) return;
    reposition();
    setQuery("");
    const activeIndex = Math.max(0, options.findIndex((o) => o.value === value));
    setFocusIdx(activeIndex < 160 ? activeIndex : 0);
    const timer = window.setTimeout(() => {
      inputRef.current?.focus();
    }, 10);

    const onDown = (e: MouseEvent) => {
      const target = e.target as Node | null;
      if (
        target &&
        !triggerRef.current?.contains(target) &&
        !menuRef.current?.contains(target)
      ) {
        setOpen(false);
      }
    };
    const onResize = () => reposition();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        setOpen(false);
        triggerRef.current?.focus();
      }
    };
    window.addEventListener("mousedown", onDown, true);
    window.addEventListener("resize", onResize);
    window.addEventListener("scroll", onResize, true);
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("mousedown", onDown, true);
      window.removeEventListener("resize", onResize);
      window.removeEventListener("scroll", onResize, true);
      window.removeEventListener("keydown", onKey, true);
    };
  }, [open]);

  const pick = (val: string) => {
    onChange(val);
    setOpen(false);
    triggerRef.current?.focus();
  };

  const handleListKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setFocusIdx((i) => Math.min(filtered.length - 1, i + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setFocusIdx((i) => Math.max(0, i - 1));
    } else if (e.key === "Enter") {
      e.preventDefault();
      const target = filtered[focusIdx];
      if (target) {
        pick(target.value);
      } else if (allowCustom && query.trim()) {
        pick(query.trim());
      }
    }
  };

  const displayLabel = selectedOption ? selectedOption.label : value || placeholder;
  const isPlaceholder = !selectedOption && !value;

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => !disabled && setOpen((v) => !v)}
        className={`uw-select-trigger ${open ? "open" : ""} ${className}`}
        style={{ height }}
      >
        {icon && <span className="uw-select-icon">{icon}</span>}
        {selectedOption?.swatch && (
          <span
            aria-hidden
            style={{
              width: 8,
              height: 8,
              borderRadius: 2,
              background: selectedOption.swatch,
              flexShrink: 0,
            }}
          />
        )}
        <span
          className="uw-select-value"
          style={{ color: isPlaceholder ? "var(--faint)" : "var(--text-strong)" }}
          title={displayLabel}
        >
          {displayLabel}
        </span>
        <ChevronDown size={13} className="uw-select-caret" />
      </button>

      {open &&
        createPortal(
          <div
            ref={menuRef}
            className="uw-select-popover"
            role="listbox"
            onKeyDown={handleListKeyDown}
            style={{
              left: rect.left,
              width: rect.width,
              ...(rect.openUp
                ? { bottom: window.innerHeight - rect.top }
                : { top: rect.top }),
            }}
          >
            {showSearch && (
              <div className="uw-select-search">
                <Search size={12} color="var(--muted)" style={{ flexShrink: 0 }} />
                <input
                  ref={inputRef}
                  value={query}
                  onChange={(e) => {
                    setQuery(e.target.value);
                    setFocusIdx(0);
                  }}
                  placeholder={searchPlaceholder}
                />
                {query && (
                  <button
                    type="button"
                    aria-label="Temizle"
                    onClick={() => setQuery("")}
                    style={{
                      border: "none",
                      background: "transparent",
                      color: "var(--muted)",
                      padding: 2,
                      display: "inline-flex",
                    }}
                  >
                    <X size={11} />
                  </button>
                )}
              </div>
            )}

            <div className="uw-select-list">
              {grouped.map((g, gi) => (
                <div key={g.name ?? `_g_${gi}`}>
                  {g.name && <div className="uw-select-group">{g.name}</div>}
                  {g.items.map(({ opt, flatIdx }) => {
                    const isSelected = opt.value === value;
                    const isFocused = flatIdx === focusIdx;
                    return (
                      <button
                        key={`${opt.value}::${flatIdx}`}
                        type="button"
                        role="option"
                        aria-selected={isSelected}
                        className={`uw-select-option ${isSelected ? "selected" : ""} ${isFocused ? "focused" : ""}`}
                        onMouseEnter={() => setFocusIdx(flatIdx)}
                        onClick={() => pick(opt.value)}
                      >
                        {opt.swatch && (
                          <span
                            aria-hidden
                            style={{
                              width: 8,
                              height: 8,
                              borderRadius: 2,
                              background: opt.swatch,
                              flexShrink: 0,
                            }}
                          />
                        )}
                        <span className="uw-select-opt-label" title={opt.label}>
                          {opt.label}
                        </span>
                        {opt.sublabel && (
                          <span className="uw-select-opt-sub mono">{opt.sublabel}</span>
                        )}
                        {isSelected && (
                          <Check size={12} style={{ color: "var(--accent)", flexShrink: 0 }} />
                        )}
                      </button>
                    );
                  })}
                </div>
              ))}

              {filtered.length === 0 && (
                <div className="uw-select-empty">
                  {allowCustom && query.trim() ? (
                    <button
                      type="button"
                      className="uw-btn uw-btn-sm uw-btn-primary"
                      style={{ width: "100%", justifyContent: "center" }}
                      onClick={() => pick(query.trim())}
                    >
                      Özel değer kullan: “{query.trim()}”
                    </button>
                  ) : (
                    emptyText
                  )}
                </div>
              )}
            </div>

            {footerAction && (
              <div className="uw-select-footer">
                <button
                  type="button"
                  className="uw-select-footer-btn"
                  onClick={() => {
                    setOpen(false);
                    footerAction.onClick();
                  }}
                >
                  <Plus size={12} />
                  <span>{footerAction.label}</span>
                </button>
              </div>
            )}
          </div>,
          document.body,
        )}
    </>
  );
}
