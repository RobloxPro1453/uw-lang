// Dynamic, adaptive context menu system for UW Studio.
// Replaces WebView2's native browser menu ("Farklı Kaydet uw-studio.html", etc.)
// globally while respecting Monaco Editor's own code menu and letting any panel
// register rich target-specific actions (Explorer files/folders, Dockview tabs,
// Atlas rows, inputs, selected text, and studio workspace chrome).

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { Clipboard, Copy, Command, Home, PanelLeft, Scissors, TextSelect } from "lucide-react";

export type ContextMenuEntry =
  | { separator: true }
  | {
      label: string;
      shortcut?: string;
      icon?: ReactNode;
      danger?: boolean;
      disabled?: boolean;
      onSelect: () => void | Promise<void>;
    };

interface OpenState {
  x: number;
  y: number;
  items: ContextMenuEntry[];
}

interface ContextMenuApi {
  openContextMenu: (
    e: ReactMouseEvent | MouseEvent,
    items: ContextMenuEntry[],
  ) => void;
  closeContextMenu: () => void;
}

const ContextMenuCtx = createContext<ContextMenuApi>({
  openContextMenu: () => {},
  closeContextMenu: () => {},
});

export function useContextMenu(): ContextMenuApi {
  return useContext(ContextMenuCtx);
}

export async function copyToClipboard(text: string): Promise<boolean> {
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      /* fallback below */
    }
  }
  const ta = document.createElement("textarea");
  ta.value = text;
  ta.setAttribute("readonly", "");
  ta.style.position = "fixed";
  ta.style.opacity = "0";
  document.body.appendChild(ta);
  const prev = document.activeElement as HTMLElement | null;
  let ok = false;
  try {
    ta.select();
    ok = document.execCommand("copy");
  } catch {
    ok = false;
  } finally {
    ta.remove();
    prev?.focus?.();
  }
  return ok;
}

function isEditableInput(el: Element | null): el is HTMLInputElement | HTMLTextAreaElement {
  if (!el) return false;
  if (el instanceof HTMLTextAreaElement) return true;
  if (el instanceof HTMLInputElement) {
    const t = (el.type || "text").toLowerCase();
    return ["text", "search", "url", "email", "password", "tel", "number"].includes(t);
  }
  return false;
}

function setNativeInputValue(el: HTMLInputElement | HTMLTextAreaElement, nextValue: string) {
  const proto =
    el instanceof HTMLTextAreaElement
      ? HTMLTextAreaElement.prototype
      : HTMLInputElement.prototype;
  const descriptor = Object.getOwnPropertyDescriptor(proto, "value");
  descriptor?.set?.call(el, nextValue);
  el.dispatchEvent(new Event("input", { bubbles: true }));
}

function normalizeEntries(raw: ContextMenuEntry[]): ContextMenuEntry[] {
  const out: ContextMenuEntry[] = [];
  for (const item of raw) {
    if ("separator" in item) {
      if (out.length === 0 || "separator" in out[out.length - 1]) continue;
      out.push(item);
    } else {
      out.push(item);
    }
  }
  while (out.length > 0 && "separator" in out[out.length - 1]) {
    out.pop();
  }
  return out;
}

export interface ContextMenuProviderProps {
  children: ReactNode;
  onOpenPalette?: () => void;
  onToggleSidebar?: () => void;
  onOpenWelcome?: () => void;
}

export function ContextMenuProvider({
  children,
  onOpenPalette,
  onToggleSidebar,
  onOpenWelcome,
}: ContextMenuProviderProps) {
  const [menu, setMenu] = useState<OpenState | null>(null);
  const [pos, setPos] = useState<{ left: number; top: number }>({ left: 0, top: 0 });
  const [focusIdx, setFocusIdx] = useState<number>(-1);
  const menuRef = useRef<HTMLDivElement | null>(null);

  const closeContextMenu = useCallback(() => {
    setMenu(null);
    setFocusIdx(-1);
  }, []);

  const openContextMenu = useCallback(
    (e: ReactMouseEvent | MouseEvent, items: ContextMenuEntry[]) => {
      e.preventDefault();
      e.stopPropagation();
      const cleaned = normalizeEntries(items);
      if (cleaned.length === 0) {
        setMenu(null);
        return;
      }
      setPos({ left: e.clientX, top: e.clientY });
      setFocusIdx(-1);
      setMenu({ x: e.clientX, y: e.clientY, items: cleaned });
    },
    [],
  );

  // Global adaptive fallback: suppress WebView2's native browser context menu everywhere
  // except Monaco's own code menu, and provide genuine context-aware actions.
  useEffect(() => {
    const onGlobalContextMenu = (e: MouseEvent) => {
      if (e.defaultPrevented) return;
      const target = e.target instanceof Element ? e.target : null;
      if (target?.closest(".monaco-editor")) return;

      e.preventDefault();

      // 1) Editable text input / textarea
      const editable = target?.closest("input, textarea") ?? null;
      if (isEditableInput(editable)) {
        const readOnly = editable.readOnly || editable.disabled;
        const start = editable.selectionStart ?? 0;
        const end = editable.selectionEnd ?? 0;
        const selected = editable.value.slice(start, end);
        const hasSel = selected.length > 0;
        const items: ContextMenuEntry[] = [
          {
            label: "Kes",
            shortcut: "Ctrl+X",
            icon: <Scissors size={13} />,
            disabled: !hasSel || readOnly,
            onSelect: async () => {
              if (!hasSel || readOnly) return;
              await copyToClipboard(selected);
              const next = editable.value.slice(0, start) + editable.value.slice(end);
              setNativeInputValue(editable, next);
              editable.focus();
              editable.setSelectionRange(start, start);
            },
          },
          {
            label: "Kopyala",
            shortcut: "Ctrl+C",
            icon: <Copy size={13} />,
            disabled: !hasSel,
            onSelect: async () => {
              if (hasSel) await copyToClipboard(selected);
            },
          },
          {
            label: "Yapıştır",
            shortcut: "Ctrl+V",
            icon: <Clipboard size={13} />,
            disabled: readOnly,
            onSelect: async () => {
              if (readOnly) return;
              try {
                const clip = await navigator.clipboard.readText();
                const next =
                  editable.value.slice(0, start) + clip + editable.value.slice(end);
                setNativeInputValue(editable, next);
                editable.focus();
                const caret = start + clip.length;
                editable.setSelectionRange(caret, caret);
              } catch {
                editable.focus();
                document.execCommand("paste");
              }
            },
          },
          { separator: true },
          {
            label: "Tümünü Seç",
            shortcut: "Ctrl+A",
            icon: <TextSelect size={13} />,
            disabled: editable.value.length === 0,
            onSelect: () => {
              editable.focus();
              editable.select();
            },
          },
        ];
        setPos({ left: e.clientX, top: e.clientY });
        setFocusIdx(-1);
        setMenu({ x: e.clientX, y: e.clientY, items });
        return;
      }

      // 2) Selected text anywhere in a panel
      const selectionText = window.getSelection()?.toString() ?? "";
      if (selectionText.trim().length > 0) {
        const items: ContextMenuEntry[] = [
          {
            label: "Seçili Metni Kopyala",
            shortcut: "Ctrl+C",
            icon: <Copy size={13} />,
            onSelect: async () => {
              await copyToClipboard(selectionText);
            },
          },
          {
            label: "Seçimi Temizle",
            onSelect: () => {
              window.getSelection()?.removeAllRanges();
            },
          },
        ];
        setPos({ left: e.clientX, top: e.clientY });
        setFocusIdx(-1);
        setMenu({ x: e.clientX, y: e.clientY, items });
        return;
      }

      // 3) Clean studio workspace menu (never WebView2's "Save As uw-studio.html")
      const fallback: ContextMenuEntry[] = [];
      if (onOpenPalette) {
        fallback.push({
          label: "Komut Paleti…",
          shortcut: "Ctrl+K",
          icon: <Command size={13} />,
          onSelect: onOpenPalette,
        });
      }
      if (onToggleSidebar) {
        fallback.push({
          label: "Kenar Çubuğunu Gizle / Göster",
          shortcut: "Ctrl+B",
          icon: <PanelLeft size={13} />,
          onSelect: onToggleSidebar,
        });
      }
      if (onOpenWelcome) {
        fallback.push({ separator: true });
        fallback.push({
          label: "Başlangıç Ekranı",
          icon: <Home size={13} />,
          onSelect: onOpenWelcome,
        });
      }
      if (fallback.length > 0) {
        setPos({ left: e.clientX, top: e.clientY });
        setFocusIdx(-1);
        setMenu({ x: e.clientX, y: e.clientY, items: normalizeEntries(fallback) });
      }
    };

    window.addEventListener("contextmenu", onGlobalContextMenu);
    return () => window.removeEventListener("contextmenu", onGlobalContextMenu);
  }, [onOpenPalette, onToggleSidebar, onOpenWelcome]);

  // Viewport clamping so the menu never clips off-screen
  useLayoutEffect(() => {
    if (!menu || !menuRef.current) return;
    const rect = menuRef.current.getBoundingClientRect();
    const pad = 8;
    let left = menu.x;
    let top = menu.y;
    if (left + rect.width > window.innerWidth - pad) {
      left = Math.max(pad, window.innerWidth - rect.width - pad);
    }
    if (top + rect.height > window.innerHeight - pad) {
      top = Math.max(pad, window.innerHeight - rect.height - pad);
    }
    setPos({ left, top });
  }, [menu]);

  // Close on outside click, Escape, blur, resize, or wheel; arrow-key navigation
  useEffect(() => {
    if (!menu) return;
    const onPointerDown = (e: MouseEvent) => {
      if (e.button === 2) return;
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        closeContextMenu();
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        closeContextMenu();
        return;
      }
      const actionable: number[] = [];
      menu.items.forEach((it, idx) => {
        if (!("separator" in it) && !it.disabled) actionable.push(idx);
      });
      if (actionable.length === 0) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        const curPos = actionable.indexOf(focusIdx);
        setFocusIdx(actionable[(curPos + 1) % actionable.length]);
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        const curPos = actionable.indexOf(focusIdx);
        setFocusIdx(actionable[(curPos - 1 + actionable.length) % actionable.length]);
      } else if (e.key === "Enter" && focusIdx >= 0) {
        const chosen = menu.items[focusIdx];
        if (chosen && !("separator" in chosen) && !chosen.disabled) {
          e.preventDefault();
          closeContextMenu();
          void chosen.onSelect();
        }
      }
    };
    window.addEventListener("mousedown", onPointerDown, true);
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("blur", closeContextMenu);
    window.addEventListener("resize", closeContextMenu);
    return () => {
      window.removeEventListener("mousedown", onPointerDown, true);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("blur", closeContextMenu);
      window.removeEventListener("resize", closeContextMenu);
    };
  }, [menu, focusIdx, closeContextMenu]);

  return (
    <ContextMenuCtx.Provider value={{ openContextMenu, closeContextMenu }}>
      {children}
      {menu &&
        createPortal(
          <div
            ref={menuRef}
            role="menu"
            className="uw-context-menu"
            style={{ left: pos.left, top: pos.top }}
            onContextMenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
            }}
          >
            {menu.items.map((entry, idx) =>
              "separator" in entry ? (
                <div key={`sep-${idx}`} role="separator" className="uw-context-sep" />
              ) : (
                <button
                  key={`item-${idx}-${entry.label}`}
                  type="button"
                  role="menuitem"
                  disabled={entry.disabled}
                  className={`uw-context-item${entry.danger ? " danger" : ""}${focusIdx === idx ? " focused" : ""}`}
                  onMouseEnter={() => setFocusIdx(idx)}
                  onClick={() => {
                    if (entry.disabled) return;
                    closeContextMenu();
                    void entry.onSelect();
                  }}
                >
                  <span className="uw-context-icon">{entry.icon ?? null}</span>
                  <span className="uw-context-label">{entry.label}</span>
                  {entry.shortcut && (
                    <span className="uw-context-shortcut">{entry.shortcut}</span>
                  )}
                </button>
              ),
            )}
          </div>,
          document.body,
        )}
    </ContextMenuCtx.Provider>
  );
}
