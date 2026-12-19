// Screen preview and placement panel (U08).
//
// Draws every `screen` of the open project on the shared 1000×750 canvas with the calibration
// table (`uiCalibration.json`), marks offscreen / overlapping / black-on-dark parts, and lets
// the modder drag a part whose position statement is unambiguous in the project source. The
// drop is written through `screen_apply_position` (surgical source edit, atomic + backup +
// conflict check) as a step of the shared S28 history stack, so Ctrl+Z / Ctrl+Y work with the
// other workshops. The panel is not yet registered in `lib/panels.ts` (shared file, outside
// this task's write set); the required registry row is reported in `bitti/U08.md`.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import {
  AlertTriangle,
  ChevronLeft,
  ChevronRight,
  History,
  Lock,
  Move,
  RefreshCw,
  RotateCcw,
  Undo2,
  Redo2,
} from "lucide-react";
import { inTauri } from "../../api";
import { useStudio } from "../../store";
import { notifyExplorerRefresh } from "../../lib/workspaceEvents";
import { screenApi, screenMoveWriter, type ScreenInfo, type ScreenProject } from "./api.ts";
import { CALIBRATION, hexColour, honorsAlpha, honorsColor, honorsSize } from "./calibration.ts";
import {
  createScreenMoveCommand,
  formatCoord,
  type ScreenApplyResult,
  type ScreenBackupEntry,
} from "./edit.ts";
import {
  PAGE_SIZE,
  clampPage,
  kindLabel,
  layoutOverlays,
  pageCount,
  pageSlice,
  rectHeight,
  rectWidth,
  type EditablePosition,
  type OverlayInput,
  type ScreenLayout,
} from "./model.ts";
import ScreenCanvas from "./ScreenCanvas.tsx";
import "./screen.css";

type RightTab = "parts" | "warnings" | "backups";

interface FindingRow {
  key: string;
  text: string;
  overlayId?: number | null;
  tone: "error" | "warning";
}

function errText(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
}

function lowerTr(value: string): string {
  try {
    return value.toLocaleLowerCase("tr-TR");
  } catch {
    return value.toLowerCase();
  }
}

function includesTr(hay: string, needle: string): boolean {
  return lowerTr(hay).includes(lowerTr(needle.trim()));
}

function clip(text: string, max = 42): string {
  const t = text.replace(/\s+/g, " ").trim();
  if (t.length <= max) return t;
  return `${t.slice(0, Math.max(0, max - 1))}…`;
}

function sideLabel(side: string): string {
  switch (side) {
    case "left":
      return "sol";
    case "right":
      return "sağ";
    case "bottom":
      return "alt";
    case "top":
      return "üst";
    default:
      return side;
  }
}

function blockedReason(code: string | null | undefined): string {
  switch (code) {
    case "no-source":
      return "Proje dosyasında bu parçayı konumlandıran bir satır yok (std.ui yardımcısı ya da yardımcı işlev olabilir).";
    case "loop":
      return "Döngü içindeki bir konum satırı; taşıma birden fazla parçayı birlikte etkiler.";
    case "shared":
      return "Aynı konum satırı birden fazla parçayı konumlandırıyor; tek parça taşınamaz.";
    case "ambiguous":
      return "Aynı konumda birden fazla kaynak satır var; hangisinin bu parçaya ait olduğu belirlenemedi.";
    case "preview":
      return "Salt okunur önizleme.";
    default:
      return "Bu parçanın konum kaynağı düzenlenemiyor.";
  }
}

function Pager({
  page,
  total,
  onChange,
}: {
  page: number;
  total: number;
  onChange: (page: number) => void;
}) {
  if (total <= PAGE_SIZE) return null;
  const pages = pageCount(total);
  const safe = clampPage(page, total);
  return (
    <div className="scr-pager">
      <button
        type="button"
        className="uw-btn uw-btn-sm"
        disabled={safe <= 0}
        onClick={() => onChange(safe - 1)}
        title="Önceki sayfa"
      >
        <ChevronLeft size={12} /> Önceki
      </button>
      <span className="scr-pager-info">
        {safe + 1}/{pages} · {total} kayıt
      </span>
      <button
        type="button"
        className="uw-btn uw-btn-sm"
        disabled={safe >= pages - 1}
        onClick={() => onChange(safe + 1)}
        title="Sonraki sayfa"
      >
        DEVAMI <ChevronRight size={12} />
      </button>
    </div>
  );
}

export default function ScreenPanel(_props: IDockviewPanelProps) {
  const {
    workspace,
    pushConsole,
    history,
    historyExecute,
    historyUndo,
    historyRedo,
    historyState,
  } = useStudio();
  const [data, setData] = useState<ScreenProject | null>(null);
  const [backups, setBackups] = useState<ScreenBackupEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [screenKey, setScreenKey] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [screenQuery, setScreenQuery] = useState("");
  const [screenPage, setScreenPage] = useState(0);
  const [rightTab, setRightTab] = useState<RightTab>("parts");
  const [overlayPage, setOverlayPage] = useState(0);
  const [warningPage, setWarningPage] = useState(0);
  const [backupPage, setBackupPage] = useState(0);
  const [editX, setEditX] = useState("");
  const [editY, setEditY] = useState("");
  const [showGuides, setShowGuides] = useState(true);
  const [busyBackup, setBusyBackup] = useState<string | null>(null);
  const [moving, setMoving] = useState(false);
  const runRef = useRef(0);

  const loadAll = useCallback(
    async (silent = false) => {
      if (!workspace) {
        setData(null);
        setBackups([]);
        return;
      }
      const run = ++runRef.current;
      if (!silent) setLoading(true);
      try {
        const [project, backupList] = await Promise.all([
          screenApi.project(workspace),
          screenApi.backups(workspace),
        ]);
        if (run !== runRef.current) return;
        setData(project);
        setBackups(backupList);
        setError(null);
      } catch (e) {
        if (run !== runRef.current) return;
        setError(errText(e));
        if (!silent) {
          setData(null);
          setBackups([]);
        }
      } finally {
        if (run === runRef.current) setLoading(false);
      }
    },
    [workspace],
  );

  useEffect(() => {
    setScreenKey(null);
    setSelectedId(null);
    setActionError(null);
    setNotice(null);
    setScreenPage(0);
    setOverlayPage(0);
    setWarningPage(0);
    setBackupPage(0);
    if (workspace && inTauri) {
      void loadAll();
    } else {
      setData(null);
      setBackups([]);
    }
  }, [workspace, loadAll]);

  // Shared S28 history: refresh after our moves and after undo/redo from any panel.
  useEffect(() => {
    return history.subscribe((event) => {
      if (event.type !== "execute" && event.type !== "undo" && event.type !== "redo") return;
      if (event.workshop !== "screen" && event.command?.workshop !== "screen") return;
      void loadAll(true);
    });
  }, [history, loadAll]);

  const screens = useMemo(() => data?.screens ?? [], [data]);
  const filteredScreens = useMemo(
    () =>
      screens.filter(
        (s) =>
          includesTr(s.screenName, screenQuery) ||
          includesTr(s.presentation, screenQuery) ||
          (s.file ? includesTr(s.file, screenQuery) : false),
      ),
    [screens, screenQuery],
  );
  const safeScreenPage = clampPage(screenPage, filteredScreens.length);
  const pagedScreens = pageSlice(filteredScreens, safeScreenPage, PAGE_SIZE);
  const activeScreen: ScreenInfo | null =
    screens.find((s) => s.name === screenKey) ?? filteredScreens[0] ?? screens[0] ?? null;
  const activeKey = activeScreen?.name ?? null;

  useEffect(() => {
    if (screens.length === 0) {
      if (screenKey !== null) setScreenKey(null);
      return;
    }
    if (!screenKey || !screens.some((s) => s.name === screenKey)) {
      const preferred = screens.find((s) => s.file !== null) ?? (screens[0] as ScreenInfo);
      setScreenKey(preferred.name);
      setSelectedId(null);
    }
  }, [screens, screenKey]);

  useEffect(() => {
    setOverlayPage(0);
    setWarningPage(0);
    setRightTab("parts");
    setSelectedId(null);
  }, [activeKey]);

  const layout: ScreenLayout = useMemo(
    () => layoutOverlays(CALIBRATION, activeScreen?.overlays ?? []),
    [activeScreen],
  );

  const screenStats = useMemo(() => {
    const map = new Map<string, { offscreen: number; overlaps: number; dark: number; parts: number }>();
    for (const s of screens) {
      const l = layoutOverlays(CALIBRATION, s.overlays);
      map.set(s.name, {
        offscreen: l.offscreen.length,
        overlaps: l.overlaps.length,
        dark: l.blackOnDark.length,
        parts: s.overlays.length,
      });
    }
    return map;
  }, [screens]);

  const activeOverlays = activeScreen?.overlays ?? [];
  const selectedOverlay: OverlayInput | null =
    selectedId === null ? null : activeOverlays.find((o) => o.layer === selectedId) ?? null;
  const selectedLayout =
    selectedId === null ? undefined : layout.overlays.find((o) => o.id === selectedId);
  const selectedEdit = selectedOverlay?.edit ?? null;
  const selectedEditKey = selectedEdit
    ? `${selectedEdit.file}:${selectedEdit.line}:${selectedEdit.target}:${selectedEdit.oldX}:${selectedEdit.oldY}`
    : "";

  useEffect(() => {
    if (selectedEdit) {
      setEditX(formatCoord(selectedEdit.oldX));
      setEditY(formatCoord(selectedEdit.oldY));
    } else {
      setEditX("");
      setEditY("");
    }
    // Reset the numeric fields whenever the selected overlay/source changes.
  }, [selectedOverlay?.layer, selectedEditKey, selectedEdit]);

  const findings = useMemo<FindingRow[]>(() => {
    if (!activeScreen) return [];
    const rows: FindingRow[] = [];
    for (const warn of activeScreen.warnings) {
      rows.push({ key: `warn-${rows.length}`, text: `VM uyarısı: ${warn}`, tone: "warning" });
    }
    for (const o of layout.offscreen) {
      rows.push({
        key: `off-${o.id}`,
        text: `Ekran dışı: ${kindLabel(o.kind)} #${o.id}${o.text ? ` “${clip(o.text)}”` : ""} — ${o.sides
          .map(sideLabel)
          .join(", ")}`,
        overlayId: o.id,
        tone: "error",
      });
    }
    for (const o of layout.overlaps) {
      rows.push({
        key: `ov-${o.below}-${o.above}`,
        text: `Üst üste: ${kindLabel(o.belowKind)} #${o.below}${o.belowText ? ` “${clip(o.belowText, 20)}”` : ""} ↔ ${kindLabel(
          o.aboveKind,
        )} #${o.above}${o.aboveText ? ` “${clip(o.aboveText, 20)}”` : ""}`,
        overlayId: o.above,
        tone: "warning",
      });
    }
    for (const o of layout.blackOnDark) {
      rows.push({
        key: `bd-${o.id}`,
        text: `Koyu zemin üstünde siyah yazı: #${o.id} “${clip(o.text)}” (zemin ${hexColour(o.background)})`,
        overlayId: o.id,
        tone: "error",
      });
    }
    return rows;
  }, [activeScreen, layout]);

  const activeBackups = useMemo(() => {
    if (!activeScreen?.file) return backups;
    return backups.filter((b) => b.originalRel === activeScreen.file);
  }, [backups, activeScreen?.file]);

  const safeOverlayPage = clampPage(overlayPage, activeOverlays.length);
  const pagedParts = pageSlice(activeOverlays, safeOverlayPage, PAGE_SIZE);
  const safeWarningPage = clampPage(warningPage, findings.length);
  const pagedFindings = pageSlice(findings, safeWarningPage, PAGE_SIZE);
  const safeBackupPage = clampPage(backupPage, activeBackups.length);
  const pagedBackups = pageSlice(activeBackups, safeBackupPage, PAGE_SIZE);

  const handleMove = useCallback(
    async (overlay: OverlayInput, edit: EditablePosition, newX: number, newY: number) => {
      if (!workspace || !activeScreen?.file || !activeScreen.fileSha256) {
        setActionError("Taşıma için açık bir proje dosyası gerekli.");
        return;
      }
      if (moving) return;
      setMoving(true);
      setActionError(null);
      setNotice(null);
      try {
        const command = createScreenMoveCommand({
          writer: screenMoveWriter,
          root: workspace,
          file: activeScreen.file,
          screen: activeScreen.name,
          edit,
          shaBefore: activeScreen.fileSha256,
          newX,
          newY,
          onApplied: async (result: ScreenApplyResult) => {
            pushConsole(
              `Ekran: ${result.file}:${result.line} taşındı → (${formatCoord(result.newX)}, ${formatCoord(
                result.newY,
              )})`,
            );
            notifyExplorerRefresh();
          },
        });
        const result = await historyExecute(command);
        if (!result.ok) {
          setActionError(result.error?.message ?? "Taşıma uygulanamadı.");
          return;
        }
        setNotice(
          `Konum yazıldı: ${edit.file}:${edit.line} (${overlay.kind} #${overlay.layer}) → (${formatCoord(
            newX,
          )}, ${formatCoord(newY)})`,
        );
        void loadAll(true);
      } finally {
        setMoving(false);
      }
    },
    [workspace, activeScreen, moving, historyExecute, pushConsole, loadAll],
  );

  const applyNumeric = (): void => {
    if (!selectedOverlay?.edit) return;
    const x = Number(editX.replace(",", "."));
    const y = Number(editY.replace(",", "."));
    if (!Number.isFinite(x) || !Number.isFinite(y)) {
      setActionError("X ve Y sayı olmalı (ör. 0.25).");
      return;
    }
    if (x === selectedOverlay.edit.oldX && y === selectedOverlay.edit.oldY) {
      setNotice("Konum değişmedi.");
      return;
    }
    void handleMove(selectedOverlay, selectedOverlay.edit, x, y);
  };

  const onUndo = async (): Promise<void> => {
    setActionError(null);
    const result = await historyUndo();
    if (!result.ok) setActionError(result.error?.message ?? "Geri alınamadı.");
  };

  const onRedo = async (): Promise<void> => {
    setActionError(null);
    const result = await historyRedo();
    if (!result.ok) setActionError(result.error?.message ?? "Yinelenemedi.");
  };

  const restoreBackup = async (entry: ScreenBackupEntry): Promise<void> => {
    if (!workspace) return;
    const ok = window.confirm(
      `“${entry.originalRel}” dosyası ${entry.createdAt} tarihli yedeğe geri yüklenecek. Mevcut içerik önce yedeklenir. Devam edilsin mi?`,
    );
    if (!ok) return;
    setBusyBackup(entry.id);
    setActionError(null);
    setNotice(null);
    try {
      const res = await screenApi.restoreBackup(workspace, entry.id);
      pushConsole(`Ekran: ${res.file} yedekten geri yüklendi (${entry.createdAt})`);
      setNotice(`Geri yüklendi: ${res.file} (${entry.createdAt})`);
      notifyExplorerRefresh();
      await loadAll(true);
    } catch (e) {
      setActionError(errText(e));
    } finally {
      setBusyBackup(null);
    }
  };

  const refresh = (): void => {
    setActionError(null);
    void loadAll();
  };

  if (!workspace) {
    return (
      <div className="scr-root scr-empty">
        <p>Ekran önizlemesi için bir proje açın.</p>
      </div>
    );
  }
  if (!inTauri) {
    return (
      <div className="scr-root scr-empty">
        <p>Ekran önizleme ve yerleştirme, Studio masaüstü uygulamasında çalışır.</p>
      </div>
    );
  }

  const totalIssues = findings.length;

  return (
    <div className="scr-root">
      <div className="scr-toolbar">
        <div className="scr-title">
          <strong>{activeScreen ? activeScreen.screenName : "Ekranlar"}</strong>
          <span className="uw-pill uw-dev">1000×750</span>
          {activeScreen ? (
            <span className="scr-subtitle uw-dev">
              {activeScreen.file ? `${activeScreen.file}:${activeScreen.line}` : "kaynak dosya dışı (std/derleyici)"}
            </span>
          ) : null}
        </div>
        <div className="scr-toolbar-actions">
          <label className="scr-check">
            <input type="checkbox" checked={showGuides} onChange={(e) => setShowGuides(e.target.checked)} />
            Kılavuz
          </label>
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            onClick={() => void onUndo()}
            disabled={!historyState.canUndo || moving}
            title={historyState.undoLabel ? `Geri al: ${historyState.undoLabel}` : "Geri alınacak adım yok"}
          >
            <Undo2 size={13} /> Geri Al
          </button>
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            onClick={() => void onRedo()}
            disabled={!historyState.canRedo || moving}
            title={historyState.redoLabel ? `Yinele: ${historyState.redoLabel}` : "Yinelenecek adım yok"}
          >
            <Redo2 size={13} /> Yinele
          </button>
          <button
            type="button"
            className="uw-btn uw-btn-sm"
            onClick={refresh}
            disabled={loading}
            title="Projeyi diskten yeniden oku"
          >
            <RefreshCw size={13} className={loading ? "scr-spin" : undefined} /> Yenile
          </button>
        </div>
      </div>

      {error ? (
        <div className="scr-banner scr-banner-error" role="alert">
          <AlertTriangle size={14} />
          <span>{error}</span>
          <button type="button" className="uw-btn uw-btn-sm" onClick={refresh}>
            Yeniden dene
          </button>
        </div>
      ) : null}
      {actionError ? (
        <div className="scr-banner scr-banner-error" role="alert">
          <AlertTriangle size={14} />
          <span>{actionError}</span>
          <button type="button" className="uw-btn uw-btn-sm" onClick={() => setActionError(null)}>
            Kapat
          </button>
        </div>
      ) : null}
      {notice ? (
        <div className="scr-banner scr-banner-ok" role="status">
          <span>{notice}</span>
          <button type="button" className="uw-btn uw-btn-sm" onClick={() => setNotice(null)}>
            Kapat
          </button>
        </div>
      ) : null}

      {loading && !data ? (
        <div className="scr-empty">Proje ekranları çözümleniyor…</div>
      ) : data && screens.length === 0 ? (
        <div className="scr-empty">
          <p>Bu projede <code>screen</code> tanımı yok.</p>
          <p className="scr-muted">Bir ekran ekledikten sonra Yenile'ye basın.</p>
        </div>
      ) : data ? (
        <div className="scr-columns">
          {/* Left: screen list */}
          <aside className="scr-side scr-left" aria-label="Ekranlar">
            <div className="scr-side-head">
              <span>Ekranlar</span>
              <span className="scr-count">{screens.length}</span>
            </div>
            <input
              className="uw-input scr-search"
              placeholder="Ekran ara…"
              value={screenQuery}
              onChange={(e) => {
                setScreenQuery(e.target.value);
                setScreenPage(0);
              }}
              aria-label="Ekran ara"
            />
            <div className="scr-list">
              {pagedScreens.length === 0 ? (
                <div className="scr-muted scr-pad">Aramaya uyan ekran yok.</div>
              ) : null}
              {pagedScreens.map((s) => {
                const stats = screenStats.get(s.name);
                const active = activeScreen?.name === s.name;
                return (
                  <button
                    key={s.name}
                    type="button"
                    className={`scr-row ${active ? "scr-row-active" : ""}`}
                    onClick={() => {
                      setScreenKey(s.name);
                      setSelectedId(null);
                    }}
                    title={s.file ? `${s.file}:${s.line}` : s.presentation}
                  >
                    <span className="scr-row-main">
                      <span className="scr-row-title">{s.screenName}</span>
                      <span className="scr-row-sub uw-dev">{s.file ?? "kaynak dışı"}</span>
                    </span>
                    <span className="scr-row-badges">
                      {stats && stats.offscreen > 0 ? (
                        <span className="scr-badge scr-badge-error" title="Ekran dışı parça">{stats.offscreen}</span>
                      ) : null}
                      {stats && stats.overlaps > 0 ? (
                        <span className="scr-badge scr-badge-warn" title="Üst üste binen parça">{stats.overlaps}</span>
                      ) : null}
                      {stats && stats.dark > 0 ? (
                        <span className="scr-badge scr-badge-dark" title="Koyu üstü siyah yazı">{stats.dark}</span>
                      ) : null}
                    </span>
                  </button>
                );
              })}
            </div>
            <Pager page={safeScreenPage} total={filteredScreens.length} onChange={setScreenPage} />
          </aside>

          {/* Center: shared 1000×750 canvas */}
          <main className="scr-center">
            {activeScreen ? (
              <>
                <div className="scr-canvas-head">
                  <span className="scr-screen-name">{activeScreen.screenName}</span>
                  <code className="scr-presentation">{activeScreen.presentation}</code>
                  <span className="scr-muted">
                    {activeScreen.overlays.length} parça · {layout.offscreen.length} ekran dışı ·{" "}
                    {layout.overlaps.length} çakışma · {layout.blackOnDark.length} siyah yazı
                  </span>
                </div>
                <div className="scr-canvas-box">
                  <ScreenCanvas
                    overlays={activeOverlays}
                    calibration={CALIBRATION}
                    selectedId={selectedId}
                    onSelect={setSelectedId}
                    onMove={(overlay, edit, x, y) => void handleMove(overlay, edit, x, y)}
                    editable={!moving}
                    showGuides={showGuides}
                    ariaLabel={`${activeScreen.screenName} ekran önizlemesi (1000×750)`}
                  />
                </div>
                <div className="scr-legend">
                  <span><i className="scr-dot scr-dot-error" /> Ekran dışı</span>
                  <span><i className="scr-dot scr-dot-warn" /> Çakışma</span>
                  <span><i className="scr-dot scr-dot-dark" /> Koyu üstü siyah yazı</span>
                  <span><i className="scr-dot scr-dot-sel" /> Seçili</span>
                  <span className="scr-muted uw-dev">
                    Sürükle: taşı · Ok tuşları: 0.001 · Shift+Ok: 0.01 · Seçili parça sağda düzenlenir
                  </span>
                </div>
              </>
            ) : (
              <div className="scr-empty">Ekran seçin.</div>
            )}
          </main>

          {/* Right: selected overlay + tabs */}
          <aside className="scr-side scr-right" aria-label="Parça ve uyarılar">
            {selectedOverlay && selectedLayout ? (
              <div className="scr-detail">
                <div className="scr-detail-head">
                  <span className="scr-kind">{kindLabel(selectedOverlay.kind)}</span>
                  <span className="scr-muted">#{selectedOverlay.layer}</span>
                  {selectedOverlay.display ? null : <span className="scr-badge scr-badge-muted">gizli</span>}
                  {selectedOverlay.edit ? (
                    <span className="scr-badge scr-badge-ok" title="Konum satırı düzenlenebilir">
                      <Move size={10} /> taşınabilir
                    </span>
                  ) : (
                    <span className="scr-badge scr-badge-muted" title={blockedReason(selectedOverlay.editBlocked)}>
                      <Lock size={10} /> salt okunur
                    </span>
                  )}
                </div>
                {selectedOverlay.text ? <div className="scr-detail-text">“{clip(selectedOverlay.text, 120)}”</div> : null}
                <div className="scr-detail-grid">
                  <span>Görünen</span>
                  <span>
                    x {formatCoord(selectedLayout.rect.left)} · y {formatCoord(selectedLayout.rect.bottom)} · w{" "}
                    {formatCoord(rectWidth(selectedLayout.rect))} · h {formatCoord(rectHeight(selectedLayout.rect))}
                  </span>
                  <span>Yazılan</span>
                  <span>
                    ({formatCoord(selectedOverlay.position.x)}, {formatCoord(selectedOverlay.position.y)}) · dx{" "}
                    {formatCoord(selectedLayout.dx)} · boyut ({formatCoord(selectedOverlay.size.x)},{" "}
                    {formatCoord(selectedOverlay.size.y)})
                  </span>
                  <span>Renk</span>
                  <span>
                    {selectedLayout.textColor !== null
                      ? `yazı ${hexColour(selectedLayout.textColor)}`
                      : `${hexColour(selectedOverlay.colorSet || selectedOverlay.color !== 0 ? selectedOverlay.color : 0xffffff)}`}
                    {selectedOverlay.alphaSet || selectedOverlay.alpha !== 0
                      ? ` · alfa ${selectedOverlay.alpha}`
                      : " · alfa yazılmamış"}
                    {selectedLayout.background !== null ? ` · zemin ${hexColour(selectedLayout.background)}` : ""}
                  </span>
                </div>
                {!honorsSize(selectedOverlay.kind) ? (
                  <div className="scr-note">
                    {selectedOverlay.kind === "game_button" || selectedOverlay.kind === "in_game_button"
                      ? "game_button: yazılan boyut çizimi bozar (O3); doğal boyut kullanılır."
                      : "number_box/listbox: yazılan boyut etkisizdir (O10/O15)."}
                  </div>
                ) : null}
                {!honorsColor(selectedOverlay.kind) || !honorsAlpha(selectedOverlay.kind) ? (
                  <div className="scr-note">number_box/listbox: renk ve saydamlık etkisizdir (O10/O15).</div>
                ) : null}

                {selectedOverlay.edit ? (
                  <div className="scr-edit">
                    <div className="scr-edit-src">
                      <code>
                        {selectedOverlay.edit.file}:{selectedOverlay.edit.line}
                      </code>
                      <span className="scr-muted"> · {selectedOverlay.edit.target}</span>
                    </div>
                    <code className="scr-statement">{selectedOverlay.edit.statement}</code>
                    <div className="scr-edit-row">
                      <label>
                        X
                        <input
                          className="uw-input scr-num"
                          value={editX}
                          onChange={(e) => setEditX(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") applyNumeric();
                          }}
                          aria-label="Kaynak X"
                        />
                      </label>
                      <label>
                        Y
                        <input
                          className="uw-input scr-num"
                          value={editY}
                          onChange={(e) => setEditY(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") applyNumeric();
                          }}
                          aria-label="Kaynak Y"
                        />
                      </label>
                      <button
                        type="button"
                        className="uw-btn uw-btn-primary uw-btn-sm"
                        onClick={applyNumeric}
                        disabled={moving}
                        title="Kaynak koordinatları bu parçanın konum satırına yaz"
                      >
                        Uygula
                      </button>
                    </div>
                    <div className="scr-note">
                      {selectedOverlay.edit.sourceKind === "call"
                        ? "ui.*_at çağrısının son iki bağımsız değişkeni (görünen sol-alt köşe) yazılır."
                        : "Yalnız `.position = (x, y)` satırındaki iki sayı yazılır; dx telafisi korunur."}
                      {selectedOverlay.edit.function ? ` Yardımcı işlev: ${selectedOverlay.edit.function}.` : ""}
                    </div>
                  </div>
                ) : (
                  <div className="scr-note scr-locked">
                    <Lock size={11} /> {blockedReason(selectedOverlay.editBlocked)}
                  </div>
                )}

                {layout.offscreen.some((o) => o.id === selectedOverlay.layer) ? (
                  <div className="scr-warnline">
                    <AlertTriangle size={11} /> Ekran dışı:{" "}
                    {layout.offscreen
                      .find((o) => o.id === selectedOverlay.layer)
                      ?.sides.map(sideLabel)
                      .join(", ")}
                  </div>
                ) : null}
                {layout.blackOnDark.some((o) => o.id === selectedOverlay.layer) ? (
                  <div className="scr-warnline">
                    <AlertTriangle size={11} /> Koyu zemin üstünde siyah yazı; rengi açık bir değere çevirin.
                  </div>
                ) : null}
              </div>
            ) : (
              <div className="scr-detail scr-detail-empty">
                <span className="scr-muted">
                  Tuvalde bir parçaya tıklayın ya da listeden seçin. Sürüklenebilir parçalar kaynak satırındaki
                  konumu değiştirir.
                </span>
              </div>
            )}

            <div className="scr-tabs" role="tablist">
              <button
                type="button"
                role="tab"
                aria-selected={rightTab === "parts"}
                className={`scr-tab ${rightTab === "parts" ? "scr-tab-active" : ""}`}
                onClick={() => setRightTab("parts")}
              >
                Parçalar <span className="scr-count">{activeOverlays.length}</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={rightTab === "warnings"}
                className={`scr-tab ${rightTab === "warnings" ? "scr-tab-active" : ""}`}
                onClick={() => setRightTab("warnings")}
              >
                Uyarılar <span className="scr-count">{totalIssues}</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={rightTab === "backups"}
                className={`scr-tab ${rightTab === "backups" ? "scr-tab-active" : ""}`}
                onClick={() => setRightTab("backups")}
              >
                <History size={12} /> Yedekler <span className="scr-count">{activeBackups.length}</span>
              </button>
            </div>

            {rightTab === "parts" ? (
              <div className="scr-tab-body">
                <div className="scr-list">
                  {pagedParts.map((o) => {
                    const l = layout.overlays.find((x) => x.id === o.layer);
                    const selected = selectedId === o.layer;
                    return (
                      <button
                        key={o.layer}
                        type="button"
                        className={`scr-row ${selected ? "scr-row-active" : ""}`}
                        onClick={() => setSelectedId(o.layer)}
                        title={o.edit ? `${o.edit.file}:${o.edit.line}` : blockedReason(o.editBlocked)}
                      >
                        <span className="scr-row-main">
                          <span className="scr-row-title">
                            <span className="uw-dev">#{o.layer} </span>{kindLabel(o.kind)}
                            {o.text ? ` — ${clip(o.text, 26)}` : ""}
                          </span>
                          <span className="scr-row-sub uw-dev">
                            ({formatCoord(o.position.x)}, {formatCoord(o.position.y)})
                            {o.edit ? ` · ${o.edit.file}:${o.edit.line}` : " · konum satırı yok"}
                          </span>
                        </span>
                        <span className="scr-row-badges">
                          {o.display ? null : <span className="scr-badge scr-badge-muted">gizli</span>}
                          {l && !l.visible && o.display ? null : null}
                          {o.edit ? <Move size={11} /> : <Lock size={11} />}
                        </span>
                      </button>
                    );
                  })}
                </div>
                <Pager page={safeOverlayPage} total={activeOverlays.length} onChange={setOverlayPage} />
              </div>
            ) : null}

            {rightTab === "warnings" ? (
              <div className="scr-tab-body">
                {findings.length === 0 ? (
                  <div className="scr-muted scr-pad">Bu ekranda ekran dışı, çakışan ya da koyu üstü siyah parça yok.</div>
                ) : (
                  <div className="scr-findings">
                    {pagedFindings.map((f) => (
                      <button
                        key={f.key}
                        type="button"
                        className={`scr-finding scr-finding-${f.tone}`}
                        onClick={() => {
                          if (f.overlayId !== undefined && f.overlayId !== null) setSelectedId(f.overlayId);
                        }}
                        title={f.overlayId !== undefined ? "Parçayı seç" : undefined}
                      >
                        <AlertTriangle size={12} />
                        <span>{f.text}</span>
                      </button>
                    ))}
                  </div>
                )}
                <Pager page={safeWarningPage} total={findings.length} onChange={setWarningPage} />
              </div>
            ) : null}

            {rightTab === "backups" ? (
              <div className="scr-tab-body">
                {activeBackups.length === 0 ? (
                  <div className="scr-muted scr-pad">
                    {activeScreen?.file
                      ? "Bu dosya için henüz yedek yok. Taşımalar önceki hâli .uw-studio/backups/ekran/ klasörüne yedekler."
                      : "Kaynak dosyası olmayan ekranlar için yedek yok."}
                  </div>
                ) : (
                  <div className="scr-list">
                    {pagedBackups.map((b) => (
                      <div key={b.id} className="scr-backup-row">
                        <div className="scr-row-main">
                          <span className="scr-row-title">
                            {b.createdAt} · {b.reason}
                          </span>
                          <span className="scr-row-sub">
                            {b.originalRel} · {b.bytes} bayt · {b.id}
                          </span>
                        </div>
                        <button
                          type="button"
                          className="uw-btn uw-btn-sm"
                          disabled={busyBackup !== null}
                          onClick={() => void restoreBackup(b)}
                          title="Bu yedeği dosyaya geri yükle (mevcut içerik önce yedeklenir)"
                        >
                          <RotateCcw size={12} /> {busyBackup === b.id ? "Yükleniyor…" : "Geri yükle"}
                        </button>
                      </div>
                    ))}
                  </div>
                )}
                <Pager page={safeBackupPage} total={activeBackups.length} onChange={setBackupPage} />
              </div>
            ) : null}
          </aside>
        </div>
      ) : null}
    </div>
  );
}
