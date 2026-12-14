// Map Editor panel (Calradia): the project's parties (towns/castles/
// villages) plotted by `initial_coordinates` on a schematic top-down
// canvas — pan/zoom, drag a party to move it, save writes the coordinate
// back through `table_save_record_fields` (validated by the record layer).
// The atlas Native base parties draw underneath as a read-only layer
// (`native_parties`); defining/overriding one in the project turns it
// into a normal editable project party.
// Data comes from `table_project_records` (shape A and decompile output;
// decompile records are read-only here). Terrain art is out of scope for
// this version: an honest schematic grid with world-coordinate axes.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, MouseEvent, PointerEvent as ReactPointerEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { AlertTriangle, Info, Map as MapIcon, RefreshCw, Save, Search } from "lucide-react";
import {
  api,
  dialogs,
  inTauri,
  type NativeParty,
  type TableField,
  type TableProjectRecordsResult,
  type TableRecord,
} from "../../api";
import { useStudio } from "../../store";

const btnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  height: 27,
  padding: "0 10px",
  borderRadius: 4,
  border: "1px solid var(--border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12.5,
  fontWeight: 500,
  whiteSpace: "nowrap",
  flexShrink: 0,
};

function btnHover(e: MouseEvent<HTMLButtonElement>, disabled: boolean, on: boolean): void {
  if (disabled) return;
  e.currentTarget.style.background = on ? "var(--btn-secondary-hover)" : "var(--btn-secondary)";
}

function rowHover(e: MouseEvent<HTMLDivElement>, on: boolean): void {
  e.currentTarget.style.background = on ? "var(--surface-hover)" : "transparent";
}

function partyKey(r: TableRecord): string {
  return `${r.file}::${r.line}::${r.kind}::${r.id}::${r.mode}`;
}

function kindColor(kind: string): string {
  switch (kind) {
    case "town":
      return "var(--accent)";
    case "castle":
      return "var(--success)";
    case "village":
      return "var(--link)";
    default:
      return "var(--muted)";
  }
}

/** World coordinates of a party from its `initial_coordinates` field:
 *  decoded tuple `[x_milli, y_milli]` when present, else the kit text. */
function coordsOf(field: TableField | undefined): [number, number] | null {
  if (!field) return null;
  const v = field.value;
  const fromArray = (arr: unknown[]): [number, number] | null => {
    const nums = arr.filter((x): x is number => typeof x === "number");
    return nums.length >= 2 ? [nums[0] / 1000, nums[1] / 1000] : null;
  };
  if (Array.isArray(v)) {
    const got = fromArray(v);
    if (got) return got;
  }
  if (v !== null && typeof v === "object") {
    const list = (v as { list?: unknown }).list;
    if (Array.isArray(list)) {
      const got = fromArray(list);
      if (got) return got;
    }
  }
  const nums = field.text.match(/-?\d+(?:\.\d+)?/g);
  if (nums && nums.length >= 2) {
    const x = Number.parseFloat(nums[0] as string);
    const y = Number.parseFloat(nums[1] as string);
    if (Number.isFinite(x) && Number.isFinite(y)) return [x, y];
  }
  return null;
}

/** Integer thousandths -> display decimal ("-95000" -> "-95"). */
function fmtMilli(milli: number): string {
  const sign = milli < 0 ? "-" : "";
  const abs = Math.abs(Math.trunc(milli));
  const whole = Math.trunc(abs / 1000);
  const frac = String(abs % 1000).padStart(3, "0").replace(/0+$/, "");
  return frac ? `${sign}${whole}.${frac}` : `${sign}${whole}`;
}

function displayName(record: TableRecord): string {
  const name = record.fields.find((f) => f.name === "name");
  if (name && typeof name.value === "string" && name.value.trim()) return name.value;
  return record.id;
}

function CenterNote({ icon, title, body }: { icon: "info" | "error"; title: string; body?: string }) {
  const Icon = icon === "error" ? AlertTriangle : Info;
  return (
    <div
      style={{
        flex: 1,
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 8,
        padding: 16,
        textAlign: "center",
      }}
    >
      <Icon size={20} color={icon === "error" ? "var(--error)" : "var(--muted)"} />
      <span style={{ color: "var(--text)", fontSize: 12.5, fontWeight: 500, maxWidth: 440 }}>{title}</span>
      {body ? (
        <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 440, userSelect: "text", lineHeight: 1.5 }}>
          {body}
        </span>
      ) : null}
    </div>
  );
}

interface View {
  cx: number;
  cy: number;
  scale: number; // px per world unit
}

type Drafts = Record<string, [number, number]>;

export default function MapPanel(_props: IDockviewPanelProps) {
  const { workspace, pushConsole, registerGuard, setDirtyPaths } = useStudio();
  const [data, setData] = useState<TableProjectRecordsResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [drafts, setDrafts] = useState<Drafts>({});
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [view, setView] = useState<View>({ cx: 0, cy: 0, scale: 1.6 });
  // Native base layer (atlas parties, read-only): drawn under the project's
  // own parties; a base party the project also defines is drawn once, as
  // the project's (editable) party.
  const [baseParties, setBaseParties] = useState<NativeParty[]>([]);
  const [showBase, setShowBase] = useState(true);
  const [baseSelectedId, setBaseSelectedId] = useState<string | null>(null);
  const [size, setSize] = useState<{ w: number; h: number }>({ w: 0, h: 0 });
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const runRef = useRef(0);
  const workspaceRef = useRef(workspace);
  workspaceRef.current = workspace;
  const draftsRef = useRef(drafts);
  draftsRef.current = drafts;
  const dragRef = useRef<
    | { pointerId: number; kind: "pan"; startX: number; startY: number; baseCx: number; baseCy: number }
    | { pointerId: number; kind: "node"; key: string; offX: number; offY: number }
    | null
  >(null);

  // Resolves true when the project read succeeded (save flow keeps drafts
  // until then, so a failed reload never silently reverts saved positions).
  const load = useCallback(async (): Promise<boolean> => {
    if (!inTauri || !workspace) return false;
    const run = ++runRef.current;
    const stale = () => runRef.current !== run;
    setLoading(true);
    let ok = false;
    try {
      const result = await api.tableProjectRecords(workspace, "parties");
      if (stale()) return false;
      setData(result);
      setError(null);
      ok = true;
    } catch (e: unknown) {
      if (!stale()) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!stale()) setLoading(false);
    }
    // Base layer is best-effort: the panel works without an atlas.
    try {
      const base = await api.nativeParties(workspace);
      if (!stale()) setBaseParties(base.parties);
    } catch {
      if (!stale()) setBaseParties([]);
    }
    return ok;
  }, [workspace]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    setDrafts({});
    setSelectedKey(null);
    setBaseSelectedId(null);
    fittedRef.current = false;
  }, [workspace]);

  const parties = useMemo(() => data?.tables.parties ?? [], [data]);
  const placed = useMemo(
    () =>
      parties
        .map((p) => ({ party: p, coords: coordsOf(p.fields.find((f) => f.name === "initial_coordinates")) }))
        .filter((x): x is { party: TableRecord; coords: [number, number] } => x.coords !== null),
    [parties],
  );
  const unplaced = useMemo(
    () => parties.filter((p) => !placed.some((x) => x.party === p)),
    [parties, placed],
  );

  const effectiveCoords = useCallback(
    (party: TableRecord): [number, number] | null => {
      const key = partyKey(party);
      const draft = drafts[key];
      if (draft) return draft;
      return coordsOf(party.fields.find((f) => f.name === "initial_coordinates"));
    },
    [drafts],
  );

  const selected: TableRecord | null =
    parties.find((p) => partyKey(p) === selectedKey) ?? null;

  const dirtyParties = useMemo(
    () =>
      parties.filter((p) => {
        const draft = drafts[partyKey(p)];
        if (!draft) return false;
        const orig = coordsOf(p.fields.find((f) => f.name === "initial_coordinates"));
        return !orig || Math.abs(orig[0] - draft[0]) > 0.0005 || Math.abs(orig[1] - draft[1]) > 0.0005;
      }),
    [parties, drafts],
  );

  // Dirty reporting + exit guard (same contract as the Table Editor).
  useEffect(() => {
    const paths = dirtyParties.map((p) => {
      const norm = p.file.replace(/\\/g, "/");
      if (!workspace) return norm;
      const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
      return `${ws}/${norm}`;
    });
    setDirtyPaths("map", paths);
    return () => setDirtyPaths("map", []);
  }, [dirtyParties, setDirtyPaths, workspace]);

  // The exit guard uses the same saveable-change predicate as Save (a
  // draft moved back onto the original coordinates is not dirty).
  const dirtyRef = useRef(dirtyParties);
  dirtyRef.current = dirtyParties;
  useEffect(() => {
    const unregister = registerGuard(async () => {
      if (dirtyRef.current.length === 0) return true;
      return dialogs.confirm(
        "Haritada kaydedilmemiş konum değişiklikleri var.\nAtılırlarsa sürüklediğiniz partilerin konumları eski hâline döner. Yine de devam etmek istiyor musun?",
      );
    });
    return unregister;
  }, [registerGuard]);

  const fitAll = useCallback(() => {
    if (size.w === 0) return;
    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;
    const eat = (x: number, y: number) => {
      minX = Math.min(minX, x);
      maxX = Math.max(maxX, x);
      minY = Math.min(minY, y);
      maxY = Math.max(maxY, y);
    };
    for (const { party } of placed) {
      const c = effectiveCoords(party);
      if (c) eat(c[0], c[1]);
    }
    // No project party placed yet: frame the Native base instead.
    if (!Number.isFinite(minX) && showBase) {
      for (const b of baseParties) eat(b.x, b.y);
    }
    if (!Number.isFinite(minX)) return;
    const spanX = Math.max(10, maxX - minX);
    const spanY = Math.max(10, maxY - minY);
    const scale = Math.min(size.w / (spanX * 1.18), size.h / (spanY * 1.18));
    // Same zoom ceiling as the wheel (40) — otherwise the first wheel tick
    // after fitting a single point would jump the scale back down.
    setView({
      cx: (minX + maxX) / 2,
      cy: (minY + maxY) / 2,
      scale: Math.min(40, Math.max(0.05, scale)),
    });
  }, [placed, effectiveCoords, size, baseParties, showBase]);

  // Auto-fit policy (deliberate): once per workspace, when points first
  // appear. Refresh keeps the current viewport (use Sığdır to reframe) so
  // a reload after saving never yanks the user's pan/zoom away.
  const fittedRef = useRef(false);
  useEffect(() => {
    const hasPoints = placed.length > 0 || (showBase && baseParties.length > 0);
    if (!fittedRef.current && data && size.w > 0 && hasPoints) {
      fittedRef.current = true;
      fitAll();
    }
  }, [data, size.w, placed.length, baseParties.length, showBase, fitAll]);

  // Canvas sizing (ResizeObserver on the wrapper). The wrapper only mounts
  // in the loaded branch, so the effect keys on `data`: on first open the
  // wrapper is absent and a mount-only effect would never attach (size
  // stuck at 0, map never painted).
  useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const observer = new ResizeObserver(() => {
      const w = el.clientWidth;
      const h = el.clientHeight;
      setSize((prev) => (prev.w === w && prev.h === h ? prev : { w, h }));
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [data]);

  const toScreen = useCallback(
    (x: number, y: number): [number, number] => [
      (x - view.cx) * view.scale + size.w / 2,
      size.h / 2 - (y - view.cy) * view.scale,
    ],
    [view, size],
  );
  const toWorld = useCallback(
    (sx: number, sy: number): [number, number] => [
      (sx - size.w / 2) / view.scale + view.cx,
      view.cy - (sy - size.h / 2) / view.scale,
    ],
    [view, size],
  );

  // --- drawing --------------------------------------------------------------
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || size.w === 0) return;
    const dpr = window.devicePixelRatio || 1;
    if (canvas.width !== Math.round(size.w * dpr) || canvas.height !== Math.round(size.h * dpr)) {
      canvas.width = Math.round(size.w * dpr);
      canvas.height = Math.round(size.h * dpr);
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const cs = getComputedStyle(document.documentElement);
    const bg = cs.getPropertyValue("--bg").trim() || "#1e1e1e";
    const border = cs.getPropertyValue("--border").trim() || "#333";
    const muted = cs.getPropertyValue("--muted").trim() || "#888";
    const faint = cs.getPropertyValue("--faint").trim() || "#666";
    const textStrong = cs.getPropertyValue("--text-strong").trim() || "#eee";
    const accent = cs.getPropertyValue("--accent").trim() || "#4db3ff";

    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, size.w, size.h);

    const [wx0, wy1] = toWorld(0, 0);
    const [wx1, wy0] = toWorld(size.w, size.h);
    // "~100px per line" step (1/2/5×10^k): the old fixed 10/50/100 steps
    // vanished entirely at high zoom (single-point fit) or low zoom.
    const rawStep = 100 / Math.max(view.scale, 1e-6);
    const magnitude = 10 ** Math.floor(Math.log10(rawStep));
    const ratio = rawStep / magnitude;
    const step = magnitude * (ratio >= 5 ? 5 : ratio >= 2 ? 2 : 1);
    ctx.font = "10px Inter, system-ui, sans-serif";
    ctx.textAlign = "left";
    for (let gx = Math.ceil(wx0 / step) * step; gx <= wx1; gx += step) {
      const [sx] = toScreen(gx, 0);
      const major = Math.abs(gx % (step * 2)) < 0.001;
      ctx.strokeStyle = border;
      ctx.globalAlpha = major ? 0.9 : 0.45;
      ctx.beginPath();
      ctx.moveTo(sx, 0);
      ctx.lineTo(sx, size.h);
      ctx.stroke();
      ctx.globalAlpha = 1;
      if (major) {
        ctx.fillStyle = faint;
        ctx.fillText(String(gx), sx + 3, 13);
      }
    }
    for (let gy = Math.ceil(wy0 / step) * step; gy <= wy1; gy += step) {
      const [, sy] = toScreen(0, gy);
      const major = Math.abs(gy % (step * 2)) < 0.001;
      ctx.strokeStyle = border;
      ctx.globalAlpha = major ? 0.9 : 0.45;
      ctx.beginPath();
      ctx.moveTo(0, sy);
      ctx.lineTo(size.w, sy);
      ctx.stroke();
      ctx.globalAlpha = 1;
      if (major) {
        ctx.fillStyle = faint;
        ctx.fillText(String(gy), 4, sy - 3);
      }
    }

    const palette: Record<string, string> = {
      town: accent,
      castle: cs.getPropertyValue("--success").trim(),
      village: cs.getPropertyValue("--link").trim(),
    };
    const needle = filter.trim().toLowerCase();
    const dirtyKeySet = new Set(dirtyParties.map((p) => partyKey(p)));
    // Native base layer (under project parties): small muted dots; labels
    // only for search matches and the selected base party. A base party
    // the project itself defines is drawn once — as the project party.
    if (showBase) {
      const projectIds = new Set(parties.map((p) => p.id));
      for (const b of baseParties) {
        if (projectIds.has(b.id)) continue;
        const [sx, sy] = toScreen(b.x, b.y);
        if (sx < -40 || sx > size.w + 40 || sy < -40 || sy > size.h + 40) continue;
        const isBaseSelected = baseSelectedId === b.id;
        const matches =
          needle !== "" &&
          (b.id.toLowerCase().includes(needle) || b.name.toLowerCase().includes(needle));
        ctx.globalAlpha = needle !== "" && !matches && !isBaseSelected ? 0.18 : 0.55;
        ctx.beginPath();
        ctx.arc(sx, sy, isBaseSelected ? 5 : 3.5, 0, Math.PI * 2);
        ctx.fillStyle = muted;
        ctx.fill();
        ctx.globalAlpha = 1;
        if (isBaseSelected) {
          ctx.beginPath();
          ctx.arc(sx, sy, 9, 0, Math.PI * 2);
          ctx.strokeStyle = accent;
          ctx.lineWidth = 1.5;
          ctx.stroke();
        }
        if (matches || isBaseSelected) {
          ctx.fillStyle = muted;
          ctx.font = "11px Inter, system-ui, sans-serif";
          ctx.textAlign = "center";
          ctx.fillText(b.name, sx, sy + 18);
        }
      }
    }
    for (const { party } of placed) {
      const c = effectiveCoords(party);
      if (!c) continue;
      const [sx, sy] = toScreen(c[0], c[1]);
      if (sx < -40 || sx > size.w + 40 || sy < -40 || sy > size.h + 40) continue;
      const isSelected = selected !== null && partyKey(selected) === partyKey(party);
      const dimmed =
        needle !== "" &&
        !party.id.toLowerCase().includes(needle) &&
        !displayName(party).toLowerCase().includes(needle);
      const colorCss = palette[party.kind] ?? muted;
      ctx.globalAlpha = dimmed ? 0.25 : 1;
      ctx.beginPath();
      ctx.arc(sx, sy, isSelected ? 8 : 6, 0, Math.PI * 2);
      ctx.fillStyle = colorCss || muted;
      ctx.fill();
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = bg;
      ctx.stroke();
      if (isSelected) {
        ctx.beginPath();
        ctx.arc(sx, sy, 12, 0, Math.PI * 2);
        ctx.strokeStyle = accent;
        ctx.stroke();
      }
      if (dirtyKeySet.has(partyKey(party))) {
        ctx.beginPath();
        ctx.arc(sx + 8, sy - 8, 3, 0, Math.PI * 2);
        ctx.fillStyle = accent;
        ctx.fill();
      }
      ctx.fillStyle = textStrong;
      ctx.font = "11px Inter, system-ui, sans-serif";
      ctx.textAlign = "center";
      ctx.fillText(displayName(party), sx, sy + 20);
      ctx.globalAlpha = 1;
    }
  }, [size, view, placed, parties, dirtyParties, baseParties, showBase, baseSelectedId, effectiveCoords, selected, filter, toScreen, toWorld]);

  // --- pointer interaction ----------------------------------------------------
  const canvasPos = (e: ReactPointerEvent<HTMLCanvasElement>): [number, number] => {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return [0, 0];
    return [e.clientX - rect.left, e.clientY - rect.top];
  };

  const hitParty = (sx: number, sy: number): TableRecord | null => {
    let best: TableRecord | null = null;
    let bestDist = 14;
    for (const { party } of placed) {
      const c = effectiveCoords(party);
      if (!c) continue;
      const [px, py] = toScreen(c[0], c[1]);
      const d = Math.hypot(px - sx, py - sy);
      if (d < bestDist) {
        bestDist = d;
        best = party;
      }
    }
    return best;
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    // One active drag at a time, bound to the pointer that started it: a
    // second touch must not hijack or end the first touch's drag.
    if (dragRef.current) return;
    (e.target as HTMLCanvasElement).setPointerCapture(e.pointerId);
    const [sx, sy] = canvasPos(e);
    const hit = hitParty(sx, sy);
    if (hit) {
      setBaseSelectedId(null);
      setSelectedKey(partyKey(hit));
      if (hit.mode === "decompile") {
        // Read-only records select for inspection but never start a node
        // drag (the save would only reject the draft afterwards).
        dragRef.current = {
          pointerId: e.pointerId,
          kind: "pan",
          startX: sx,
          startY: sy,
          baseCx: view.cx,
          baseCy: view.cy,
        };
        return;
      }
      const c = effectiveCoords(hit);
      const [wx, wy] = toWorld(sx, sy);
      dragRef.current = {
        pointerId: e.pointerId,
        kind: "node",
        key: partyKey(hit),
        offX: c ? c[0] - wx : 0,
        offY: c ? c[1] - wy : 0,
      };
    } else {
      // Base-layer hit (read-only): select it; the drag still pans.
      if (showBase) {
        const projectIds = new Set(parties.map((p) => p.id));
        let best: NativeParty | null = null;
        let bestDist = 10;
        for (const b of baseParties) {
          if (projectIds.has(b.id)) continue;
          const [px, py] = toScreen(b.x, b.y);
          const d = Math.hypot(px - sx, py - sy);
          if (d < bestDist) {
            bestDist = d;
            best = b;
          }
        }
        if (best) {
          setBaseSelectedId(best.id);
          setSelectedKey(null);
        }
      }
      dragRef.current = {
        pointerId: e.pointerId,
        kind: "pan",
        startX: sx,
        startY: sy,
        baseCx: view.cx,
        baseCy: view.cy,
      };
    }
  };

  const onPointerMove = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const drag = dragRef.current;
    if (!drag || drag.pointerId !== e.pointerId) return;
    const [sx, sy] = canvasPos(e);
    if (drag.kind === "pan") {
      setView((v) => ({
        ...v,
        cx: drag.baseCx - (sx - drag.startX) / v.scale,
        cy: drag.baseCy + (sy - drag.startY) / v.scale,
      }));
    } else {
      const [wx, wy] = toWorld(sx, sy);
      const x = Math.round((wx + drag.offX) * 100) / 100;
      const y = Math.round((wy + drag.offY) * 100) / 100;
      setDrafts((prev) => ({ ...prev, [drag.key]: [x, y] }));
    }
  };

  const onPointerUp = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (dragRef.current?.pointerId === e.pointerId) dragRef.current = null;
  };

  const onWheel = (e: React.WheelEvent<HTMLCanvasElement>) => {
    const [sx, sy] = canvasPos(e as unknown as ReactPointerEvent<HTMLCanvasElement>);
    const [wxBefore, wyBefore] = toWorld(sx, sy);
    setView((v) => {
      const scale = Math.min(40, Math.max(0.05, v.scale * Math.exp(-e.deltaY * 0.0012)));
      const cx = wxBefore - (sx - size.w / 2) / scale;
      const cy = wyBefore + (sy - size.h / 2) / scale;
      return { cx, cy, scale };
    });
  };

  // --- save -------------------------------------------------------------------
  const saveAll = async () => {
    if (!workspace || saving || dirtyParties.length === 0) return;
    const wsAtStart = workspace;
    setSaving(true);
    setSaveError(null);
    const failures: string[] = [];
    // What was actually submitted, per party — only these drafts may be
    // dropped afterwards, and only if they were not edited again meanwhile.
    const submitted = new Map<string, [number, number]>();
    let saved = 0;
    for (const party of dirtyParties) {
      if (party.mode === "decompile") {
        failures.push(`${party.id}: decompile çıktısı düzenlenemez`);
        continue;
      }
      const draft = drafts[partyKey(party)];
      if (!draft) continue;
      try {
        await api.tableSaveRecordFields(workspace, party.file, party.mode, party.kind, party.id, [
          {
            name: "initial_coordinates",
            text: `(${fmtMilli(Math.round(draft[0] * 1000))}, ${fmtMilli(Math.round(draft[1] * 1000))})`,
          },
        ]);
        submitted.set(partyKey(party), draft);
        saved += 1;
      } catch (e: unknown) {
        failures.push(`${party.id}: ${e instanceof Error ? e.message : String(e)}`);
      }
    }
    setSaving(false);
    if (saved > 0) {
      pushConsole(`✔ Harita: ${saved} parti konumu kaydedildi`);
    }
    if (failures.length > 0) {
      setSaveError(failures.join("\n"));
    }
    if (saved > 0) {
      // Reload first; only then drop the submitted drafts (still matching
      // what was sent). A failed reload keeps the drafts — they show the
      // saved positions instead of silently reverting to the old ones —
      // and surfaces through the refresh-error band. If the workspace
      // switched mid-save, the writes already landed in the old workspace;
      // the new workspace's panel state must not be touched at all.
      if (workspaceRef.current !== wsAtStart) return;
      const ok = await load();
      if (ok) {
        setDrafts((prev) => {
          const next = { ...prev };
          for (const [key, sent] of submitted) {
            const cur = next[key];
            if (cur && Math.abs(cur[0] - sent[0]) < 0.0005 && Math.abs(cur[1] - sent[1]) < 0.0005) {
              delete next[key];
            }
          }
          return next;
        });
      }
    }
  };

  const selectedCoords = selected ? effectiveCoords(selected) : null;
  const baseSelectedParty: NativeParty | null =
    baseParties.find((b) => b.id === baseSelectedId) ?? null;
  const needle = filter.trim().toLowerCase();
  const listedParties = needle
    ? parties.filter(
        (p) =>
          p.id.toLowerCase().includes(needle) ||
          displayName(p).toLowerCase().includes(needle),
      )
    : parties;

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        background: "var(--bg)",
      }}
    >
      {/* Header */}
      <div
        style={{
          height: 28,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "0 8px",
          background: "var(--chrome)",
          borderBottom: "1px solid var(--border)",
          fontSize: 12,
        }}
      >
        <MapIcon size={13} color="var(--muted)" />
        <span style={{ color: "var(--text-strong)", fontWeight: 500 }}>Harita Editörü</span>
        {data ? (
          <span className="mono" style={{ color: "var(--muted)", fontSize: 11.5 }}>
            {parties.length} parti{showBase && baseParties.length > 0 ? ` · ${baseParties.length} taban` : ""}{dirtyParties.length > 0 ? ` · ${dirtyParties.length} taşınmış` : ""}
          </span>
        ) : null}
        <span style={{ flex: 1 }} />
        <button
          type="button"
          disabled={!inTauri || !workspace || loading}
          title={
            !inTauri
              ? "Tarayıcı modunda çalışmaz — masaüstü uygulamasında açın"
              : !workspace
                ? "Önce bir klasör açın"
                : "Parti konumlarını yeniden oku"
          }
          style={{
            ...btnBase,
            opacity: !inTauri || !workspace || loading ? 0.55 : 1,
            cursor: !inTauri || !workspace || loading ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || !workspace || loading, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || !workspace || loading, false)}
          onClick={() => void load()}
        >
          <RefreshCw size={13} />
          Yenile
        </button>
        <button
          type="button"
          disabled={!inTauri || !workspace || saving || dirtyParties.length === 0}
          title={
            dirtyParties.length === 0
              ? "Taşınmış parti yok"
              : "Konum değişikliklerini dosyaya yaz (doğrulamalı)"
          }
          style={{
            ...btnBase,
            opacity: !inTauri || !workspace || saving || dirtyParties.length === 0 ? 0.55 : 1,
            cursor: !inTauri || !workspace || saving || dirtyParties.length === 0 ? "default" : "pointer",
          }}
          onMouseEnter={(e) => btnHover(e, !inTauri || !workspace || saving || dirtyParties.length === 0, true)}
          onMouseLeave={(e) => btnHover(e, !inTauri || !workspace || saving || dirtyParties.length === 0, false)}
          onClick={() => void saveAll()}
        >
          <Save size={13} />
          Kaydet{dirtyParties.length > 0 ? ` (${dirtyParties.length})` : ""}
        </button>
      </div>

      {!inTauri ? (
        <CenterNote icon="info" title="Tarayıcı modunda harita editörü çalışmaz — masaüstü uygulamasında açın." />
      ) : !workspace ? (
        <CenterNote
          icon="info"
          title="Önce bir klasör açın."
          body="Parti konumları, açık UW projesinin parties kayıtlarından gelir."
        />
      ) : loading && !data ? (
        <CenterNote icon="info" title="Partiler okunuyor…" body="Proje .uw dosyaları ayrıştırılıyor." />
      ) : error && !data ? (
        <CenterNote icon="error" title="Partiler okunamadı." body={error} />
      ) : !data ? (
        <CenterNote icon="info" title="Henüz okunmadı." />
      ) : (
        <>
          {/* Toolbar */}
          <div
            style={{
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 8,
              padding: "8px 12px",
              borderBottom: "1px solid var(--border)",
            }}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: 6,
                background: "var(--input-bg)",
                border: "1px solid var(--input-border)",
                borderRadius: 4,
                padding: "0 8px",
                height: 27,
                width: 240,
              }}
            >
              <Search size={13} color="var(--muted)" />
              <input
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder="Parti ara (id ya da ad)"
                style={{
                  flex: 1,
                  minWidth: 0,
                  background: "transparent",
                  border: "none",
                  outline: "none",
                  color: "var(--text)",
                  fontSize: 12.5,
                  fontFamily: "inherit",
                }}
              />
            </div>
            <button
              type="button"
              title="Tüm partileri ekrana sığdır"
              style={{ ...btnBase, height: 24, fontSize: 11.5 }}
              onMouseEnter={(e) => btnHover(e, false, true)}
              onMouseLeave={(e) => btnHover(e, false, false)}
              onClick={fitAll}
            >
              Sığdır
            </button>
            <button
              type="button"
              aria-pressed={showBase}
              title="Native taban partilerini (atlas, salt görüntüleme) göster/gizle"
              style={{
                ...btnBase,
                height: 24,
                fontSize: 11.5,
                background: showBase ? "var(--btn-secondary-hover)" : "var(--btn-secondary)",
                opacity: baseParties.length === 0 ? 0.55 : 1,
              }}
              onMouseEnter={(e) => btnHover(e, baseParties.length === 0, true)}
              onMouseLeave={(e) => btnHover(e, baseParties.length === 0, showBase)}
              onClick={() => setShowBase((v) => !v)}
            >
              Native tabanı{baseParties.length > 0 ? ` (${baseParties.length})` : ""}
            </button>
            {baseSelectedParty ? (
              <span className="mono" style={{ color: "var(--muted)", fontSize: 12 }}>
                {baseSelectedParty.name} · ({baseSelectedParty.x.toFixed(1)}, {baseSelectedParty.y.toFixed(1)}) · Native taban
              </span>
            ) : null}
            {selected && selectedCoords ? (
              selected.mode === "decompile" ? (
                <span className="mono" style={{ color: "var(--muted)", fontSize: 12 }}>
                  {displayName(selected)} · ({selectedCoords[0].toFixed(1)}, {selectedCoords[1].toFixed(1)})
                </span>
              ) : (
                <span style={{ display: "inline-flex", alignItems: "center", gap: 6, color: "var(--muted)", fontSize: 12 }}>
                  <span>{displayName(selected)}</span>
                  <form
                    key={`${partyKey(selected)}:${Math.round(selectedCoords[0] * 100)},${Math.round(selectedCoords[1] * 100)}`}
                    style={{ display: "inline-flex", alignItems: "center", gap: 4 }}
                    onSubmit={(e) => {
                      e.preventDefault();
                      const fd = new FormData(e.currentTarget);
                      const x = Number.parseFloat(String(fd.get("x") ?? ""));
                      const y = Number.parseFloat(String(fd.get("y") ?? ""));
                      if (Number.isFinite(x) && Number.isFinite(y)) {
                        setDrafts((prev) => ({ ...prev, [partyKey(selected)]: [x, y] }));
                      }
                    }}
                  >
                    <input
                      name="x"
                      aria-label="Koordinat X"
                      defaultValue={selectedCoords[0].toFixed(2)}
                      className="mono"
                      style={{
                        width: 64,
                        height: 24,
                        background: "var(--input-bg)",
                        border: "1px solid var(--input-border)",
                        borderRadius: 4,
                        color: "var(--text)",
                        fontSize: 12,
                        padding: "0 6px",
                        fontFamily: "inherit",
                      }}
                    />
                    <span>,</span>
                    <input
                      name="y"
                      aria-label="Koordinat Y"
                      defaultValue={selectedCoords[1].toFixed(2)}
                      className="mono"
                      style={{
                        width: 64,
                        height: 24,
                        background: "var(--input-bg)",
                        border: "1px solid var(--input-border)",
                        borderRadius: 4,
                        color: "var(--text)",
                        fontSize: 12,
                        padding: "0 6px",
                        fontFamily: "inherit",
                      }}
                    />
                  </form>
                </span>
              )
            ) : null}
            <span style={{ flex: 1 }} />
            <span style={{ color: "var(--faint)", fontSize: 11.5 }}>
              Sürükle: taşı · Boş alan: kaydır · Tekerlek: yakınlaştır
            </span>
          </div>

          {error ? (
            <div
              style={{
                flexShrink: 0,
                margin: "8px 12px 0",
                padding: "6px 8px",
                border: "1px solid var(--border)",
                borderRadius: 4,
                background: "var(--chrome)",
                color: "var(--error)",
                fontSize: 12,
                userSelect: "text",
                whiteSpace: "pre-wrap",
              }}
            >
              Yenileme başarısız, önceki konumlar gösteriliyor: {error}
            </div>
          ) : null}
          {data.coreProject && parties.length > 0 ? (
            <div
              style={{
                flexShrink: 0,
                padding: "4px 12px",
                borderBottom: "1px solid var(--border)",
                color: "var(--faint)",
                fontSize: 11.5,
              }}
            >
              Gri noktalar Native tabanı (atlas; salt görüntüleme). Bir taban partisini
              taşımak için projede tanımlayın ya da ezın (new/override) — o zaman
              proje partisi olarak çizilir ve taşınabilir.
            </div>
          ) : null}
          {!data.coreProject && parties.length > 0 ? (
            <div
              style={{
                flexShrink: 0,
                padding: "6px 12px",
                borderBottom: "1px solid var(--border)",
                background: "var(--chrome)",
                color: "var(--muted)",
                fontSize: 12,
                lineHeight: 1.5,
              }}
            >
              Decompile çıktısı — konumlar <strong>salt görüntüleme</strong>; taşımak için UW
              projesini (main.uw + features/) açın.
            </div>
          ) : null}
          {saveError ? (
            <div
              style={{
                flexShrink: 0,
                margin: "8px 12px 0",
                padding: "6px 8px",
                border: "1px solid var(--border)",
                borderRadius: 4,
                background: "var(--chrome)",
                color: "var(--error)",
                fontSize: 12,
                userSelect: "text",
                whiteSpace: "pre-wrap",
              }}
            >
              {saveError}
            </div>
          ) : null}

          <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
            {/* Canvas */}
            <div ref={wrapRef} style={{ flex: 1, minWidth: 0, position: "relative" }}>
              <canvas
                ref={canvasRef}
                style={{
                  width: size.w || "100%",
                  height: size.h || "100%",
                  display: "block",
                  touchAction: "none",
                }}
                onPointerDown={onPointerDown}
                onPointerMove={onPointerMove}
                onPointerUp={onPointerUp}
                onPointerCancel={onPointerUp}
                onWheel={onWheel}
              />
              {parties.length === 0 ? (
                <div
                  style={{
                    position: "absolute",
                    inset: 0,
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    color: "var(--muted)",
                    fontSize: 12.5,
                    pointerEvents: "none",
                    textAlign: "center",
                    padding: 16,
                  }}
                >
                  Bu projede parti kaydı yok.
                </div>
              ) : null}
            </div>

            {/* Party list */}
            <div
              style={{
                width: 256,
                flexShrink: 0,
                borderLeft: "1px solid var(--border)",
                overflowY: "auto",
                padding: "4px 0",
              }}
            >
              {listedParties.map((p) => {
                const key = partyKey(p);
                const isSelected = selected !== null && partyKey(selected) === key;
                const c = effectiveCoords(p);
                const dirty = dirtyParties.some((d) => partyKey(d) === key);
                return (
                  <div
                    key={key}
                    role="button"
                    tabIndex={0}
                    title={`${p.file}:${p.line}`}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 6,
                      padding: "4px 10px",
                      cursor: "pointer",
                      background: isSelected ? "var(--list-selected)" : "transparent",
                      color: isSelected ? "var(--text-strong)" : "var(--text)",
                    }}
                    onMouseEnter={(e) => {
                      if (!isSelected) rowHover(e, true);
                    }}
                    onMouseLeave={(e) => rowHover(e, false)}
                    onClick={() => {
                      setBaseSelectedId(null);
                      setSelectedKey(key);
                    }}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        setBaseSelectedId(null);
                        setSelectedKey(key);
                      }
                    }}
                  >
                    <span
                      aria-hidden
                      style={{
                        width: 8,
                        height: 8,
                        borderRadius: "50%",
                        background: kindColor(p.kind),
                        flexShrink: 0,
                      }}
                    />
                    <span
                      style={{
                        fontSize: 12,
                        whiteSpace: "nowrap",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        flex: 1,
                        minWidth: 0,
                      }}
                    >
                      {displayName(p)}
                    </span>
                    {dirty ? (
                      <span title="Kaydedilmemiş taşıma var" style={{ color: "var(--accent)", fontSize: 10 }}>
                        ●
                      </span>
                    ) : null}
                    <span className="mono" style={{ color: "var(--faint)", fontSize: 10.5, flexShrink: 0 }}>
                      {c ? `(${c[0].toFixed(0)}, ${c[1].toFixed(0)})` : "konumsuz"}
                    </span>
                  </div>
                );
              })}
              {listedParties.length === 0 ? (
                <div style={{ color: "var(--muted)", fontSize: 12, padding: "10px 12px" }}>
                  Eşleşen parti yok.
                </div>
              ) : null}
              {unplaced.length > 0 && needle === "" ? (
                <div style={{ color: "var(--faint)", fontSize: 11, padding: "6px 12px", lineHeight: 1.5 }}>
                  {unplaced.length} partinin konumu okunamadı; haritada gösterilmiyor.
                </div>
              ) : null}
            </div>
          </div>
        </>
      )}
    </div>
  );
}
