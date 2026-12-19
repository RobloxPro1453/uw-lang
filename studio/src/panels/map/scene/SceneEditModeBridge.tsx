// "Oyunda Dene (Edit Mode)" bridge dialog.
// Launches the game through the same exe path / `-mod` convention as the Play
// panel, guides the user through the in-game Edit Mode steps and probes the
// installed vs project `.sco` state. S19b adds "İçe Al (yedekli)": the
// installed SceneObj file is copied byte-identically over the project source
// through the backend adopt command (conflict check + backup + atomic write).
// It never edits launcher settings and never presses in-game keys.

import { useCallback, useEffect, useRef, useState } from "react";
import { AlertTriangle, ExternalLink, RefreshCw, Rocket, X } from "lucide-react";
import { api, inTauri, type SceneEditModeProbeResult } from "../../../api";
import { useStudio } from "../../../store";

const EXE_KEY = "uw-play-exe";
const MODULE_KEY = "uw-scene-module";

function baseName(path: string): string {
  const norm = path.replace(/\\/g, "/").replace(/\/+$/, "");
  return norm.split("/").pop() ?? "";
}

function readExe(): string {
  try {
    return window.localStorage?.getItem(EXE_KEY) ?? "";
  } catch {
    return "";
  }
}

function dirname(path: string): string {
  const idx = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return idx > 0 ? path.slice(0, idx) : "";
}

function shortSha(sha: string | null | undefined): string {
  if (!sha) return "—";
  return `${sha.slice(0, 12)}…`;
}

interface Props {
  sceneId: string;
  sourceRel?: string | null;
  workspace: string | null;
  detect?: string | null;
  version?: number | null;
  demo?: boolean;
  onClose: () => void;
  /** Called after a successful adopt (reload the open document / refresh lists). */
  onAdopted?: (message: string) => void | Promise<void>;
}

export default function SceneEditModeBridge({
  sceneId,
  sourceRel,
  workspace,
  detect,
  version,
  demo,
  onClose,
  onAdopted,
}: Props) {
  const { openPanel, pushConsole } = useStudio();
  const exePath = readExe();
  const [moduleName, setModuleName] = useState<string>(() => {
    try {
      return window.localStorage?.getItem(MODULE_KEY) || baseName(workspace ?? "");
    } catch {
      return baseName(workspace ?? "");
    }
  });
  const [probe, setProbe] = useState<SceneEditModeProbeResult | null>(null);
  const [probing, setProbing] = useState(false);
  const [probeError, setProbeError] = useState<string | null>(null);
  const [launching, setLaunching] = useState(false);
  const [launched, setLaunched] = useState(false);
  const [launchMessage, setLaunchMessage] = useState<string | null>(null);
  const [launchError, setLaunchError] = useState<string | null>(null);
  const [adopting, setAdopting] = useState(false);
  const [adoptMessage, setAdoptMessage] = useState<string | null>(null);
  const [adoptError, setAdoptError] = useState<string | null>(null);
  const runRef = useRef(0);
  const initialInstalledShaRef = useRef<string | null>(null);

  const runProbe = useCallback(async () => {
    if (!inTauri || !workspace || demo) return;
    const run = ++runRef.current;
    setProbing(true);
    setProbeError(null);
    try {
      const res = await api.sceneEditModeProbe(
        workspace,
        sceneId,
        exePath || null,
        moduleName.trim() || null,
      );
      if (runRef.current !== run) return;
      setProbe(res);
      if (initialInstalledShaRef.current === null && res.installedExists) {
        initialInstalledShaRef.current = res.installedSha256 ?? "";
      }
    } catch (e: unknown) {
      if (runRef.current === run) {
        setProbeError(e instanceof Error ? e.message : String(e));
      }
    } finally {
      if (runRef.current === run) setProbing(false);
    }
  }, [workspace, demo, sceneId, exePath, moduleName]);

  const adoptInstalled = useCallback(async () => {
    if (!probe || !probe.installedExists || !inTauri || !workspace || demo || adopting) return;
    const ok = window.confirm(
      `Kurulu SceneObj/scn_${sceneId}.sco dosyası (${probe.installedSha256 ? probe.installedSha256.slice(0, 12) : "?"}…) proje kaynağına (${sourceRel || `assets/scenes/${sceneId}.sco`}) içe alınacak.\n\nMevcut proje dosyası önce yedeklenecek; içerik değiştirilmeden bayt-aynı kopyalanacaktır. Devam edilsin mi?`,
    );
    if (!ok) return;
    setAdopting(true);
    setAdoptError(null);
    setAdoptMessage(null);
    try {
      const res = await api.sceneEditModeAdopt(workspace, sceneId, {
        exePath: exePath || null,
        moduleName: moduleName.trim() || null,
        baselineSha: probe.sourceSha256 ?? null,
        source: "installed",
      });
      const msg = `İçe alındı: v${res.diff.versionFrom ?? "?"} → v${res.diff.versionTo ?? "?"} · ${res.diff.objectsFrom} → ${res.diff.objectsTo} nesne · ${res.bytesWritten} bayt${res.backupId ? ` · önceki kaynak yedeklendi` : " · önceki kaynak yoktu"}.`;
      setAdoptMessage(msg);
      await onAdopted?.(msg);
      await runProbe();
    } catch (e: unknown) {
      setAdoptError(e instanceof Error ? e.message : String(e));
    } finally {
      setAdopting(false);
    }
  }, [probe, inTauri, workspace, demo, adopting, sceneId, sourceRel, exePath, moduleName, onAdopted, runProbe]);

  useEffect(() => {
    void runProbe();
    return () => {
      runRef.current += 1;
    };
  }, [runProbe]);

  // Poll while the bridge dialog is open after a launch (2 s, same probe).
  useEffect(() => {
    if (!launched || !inTauri || demo) return;
    const id = window.setInterval(() => {
      void runProbe();
    }, 2000);
    return () => window.clearInterval(id);
  }, [launched, demo, runProbe]);

  useEffect(() => {
    try {
      if (moduleName.trim()) window.localStorage?.setItem(MODULE_KEY, moduleName.trim());
    } catch {
      /* localStorage optional */
    }
  }, [moduleName]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const launch = async () => {
    if (!probe?.exeFound || demo) return;
    setLaunching(true);
    setLaunchError(null);
    setLaunchMessage(null);
    try {
      const mod = moduleName.trim() || probe.moduleName;
      await api.launchExe(exePath, ["-mod", mod], dirname(exePath) || undefined);
      setLaunched(true);
      setLaunchMessage("Oyun başlatıldı. Günlüğü Oyna panelinden izleyebilirsiniz.");
      pushConsole(`Oyunda Dene (Edit Mode): başlatıldı — ${exePath} -mod ${mod}`);
      window.setTimeout(() => void runProbe(), 1500);
    } catch (e: unknown) {
      setLaunchError(e instanceof Error ? e.message : String(e));
    } finally {
      setLaunching(false);
    }
  };

  const oldVersion = version !== null && version !== undefined && version < 4;
  const sourceLabel = sourceRel || `assets/scenes/${sceneId}.sco`;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Oyunda Dene (Edit Mode)"
      style={{
        position: "fixed",
        inset: 0,
        zIndex: 1200,
        background: "rgba(8,10,14,0.62)",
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
          width: "min(780px, 96vw)",
          maxHeight: "88vh",
          overflow: "auto",
          background: "var(--surface, #232730)",
          border: "1px solid var(--border, #3a404b)",
          borderRadius: 8,
          boxShadow: "0 18px 50px rgba(0,0,0,0.5)",
          padding: 16,
          display: "flex",
          flexDirection: "column",
          gap: 12,
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <Rocket size={16} />
          <span className="uw-heading" style={{ fontSize: "var(--fs-lg)", flex: 1 }}>
            Oyunda Dene (Edit Mode) — <span className="mono">{sceneId}</span>
          </span>
          <button type="button" className="uw-btn uw-btn-sm" onClick={onClose} title="Kapat (Esc)">
            <X size={13} /> Kapat
          </button>
        </div>

        {demo && (
          <div className="uw-banner" style={{ fontSize: "var(--fs-md)" }}>
            Salt okur demo — masaüstü uygulamasında oyun başlatma ve dosya denetimi etkindir.
          </div>
        )}

        {oldVersion && (
          <div
            className="uw-banner"
            style={{
              fontSize: "var(--fs-md)",
              borderColor: "var(--warning, #d9a441)",
              display: "flex",
              gap: 8,
              alignItems: "flex-start",
            }}
          >
            <AlertTriangle size={14} style={{ flexShrink: 0, marginTop: 1 }} />
            <div>
              Bu dosya eski biçimde (<span className="mono">v{version}</span>
              {detect === "v0" ? ", sihirsiz" : ""}). Studio bu sürümü kendisi yükseltmez. Doğru
              biçime geçmek için: aşağıdaki adımlarla oyunda Edit Mode'da açıp değiştirin ve
              çıkarken kaydedin; oyunun yazdığı yeni dosyayı sonraki dilimde (İçe Al, yedekli) proje
              kaynağına alın. O zamana kadar eski dosyayı elle yedekleyin.
            </div>
          </div>
        )}

        <div style={{ fontSize: "var(--fs-md)", lineHeight: 1.55 }}>
          <div style={{ fontWeight: 600, marginBottom: 4 }}>Kaynak ve kurulu dosya</div>
          <div style={{ display: "grid", gridTemplateColumns: "120px 1fr", gap: "3px 10px" }}>
            <span style={{ color: "var(--muted)" }}>Proje kaynağı</span>
            <span className="mono" style={{ wordBreak: "break-all" }}>
              {sourceLabel}
            </span>
            <span style={{ color: "var(--muted)" }}>Oyun exe</span>
            <span className="mono" style={{ wordBreak: "break-all" }}>
              {exePath || "(seçilmedi — Oyna panelinden oyun exe'sini seçin)"}
            </span>
            <span style={{ color: "var(--muted)" }}>Modül adı</span>
            <span style={{ display: "flex", gap: 6, alignItems: "center" }}>
              <input
                value={moduleName}
                onChange={(e) => setModuleName(e.target.value)}
                className="mono"
                style={{
                  width: 200,
                  height: 24,
                  background: "var(--bg, #1b1e24)",
                  color: "var(--text)",
                  border: "1px solid var(--border, #3a404b)",
                  borderRadius: 4,
                  padding: "0 6px",
                  fontSize: "var(--fs-md)",
                }}
                placeholder="Modül klasör adı"
              />
              <span style={{ color: "var(--faint)", fontSize: "var(--fs-sm)" }}>
                (Oyna paneliyle ortak ayar sonraki dilimde)
              </span>
            </span>
          </div>
          <div style={{ display: "flex", gap: 6, marginTop: 8, flexWrap: "wrap" }}>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              onClick={() => openPanel("play", { title: "Oyna" })}
            >
              <ExternalLink size={12} /> Oyna panelini aç (exe seç / günlük)
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              disabled={!inTauri || demo || probing}
              onClick={() => void runProbe()}
            >
              <RefreshCw size={12} /> Durumu Denetle
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-primary uw-btn-sm"
              disabled={!inTauri || demo || !probe?.exeFound || launching}
              onClick={() => void launch()}
              title={
                !probe?.exeFound
                  ? "Önce Oyna panelinden oyun exe'sini seçin"
                  : "Oyunu -mod <modül> ile başlatır"
              }
            >
              <Rocket size={12} /> {launching ? "Başlatılıyor…" : "Oyunu Başlat (-mod)"}
            </button>
          </div>
          {probeError && (
            <div className="uw-banner uw-banner-error" style={{ marginTop: 8, fontSize: "var(--fs-md)" }}>
              {probeError}
            </div>
          )}
          {launchError && (
            <div className="uw-banner uw-banner-error" style={{ marginTop: 8, fontSize: "var(--fs-md)" }}>
              Oyun başlatılamadı: {launchError}
            </div>
          )}
          {launchMessage && (
            <div className="uw-banner" style={{ marginTop: 8, fontSize: "var(--fs-md)" }}>
              {launchMessage}
            </div>
          )}
        </div>

        {probe && !demo && (
          <div
            style={{
              fontSize: "var(--fs-md)",
              border: "1px solid var(--border, #3a404b)",
              borderRadius: 6,
              padding: 10,
              display: "grid",
              gridTemplateColumns: "160px 1fr",
              gap: "4px 10px",
            }}
          >
            <span style={{ color: "var(--muted)" }}>Oyun exe bulundu</span>
            <span>{probe.exeFound ? "evet" : "hayır — Oyna panelinden exe seçin"}</span>
            <span style={{ color: "var(--muted)" }}>Modül klasörü / module.ini</span>
            <span>
              {probe.moduleDirFound ? "var" : "yok"} / {probe.moduleIniFound ? "var" : "yok"}{" "}
              <span className="mono" style={{ color: "var(--faint)" }}>
                {probe.moduleDir || "—"}
              </span>
            </span>
            <span style={{ color: "var(--muted)" }}>Kaynak dosya</span>
            <span className="mono">
              {probe.sourceExists
                ? `var · ${probe.sourceSize ?? "?"} B · v${
                    probe.sourceVersion === 0 ? "0" : probe.sourceVersion ?? "?"
                  } · ${shortSha(probe.sourceSha256)}`
                : "yok"}
            </span>
            <span style={{ color: "var(--muted)" }}>Kurulu SceneObj dosyası</span>
            <span className="mono" style={{ wordBreak: "break-all" }}>
              {probe.installedExists
                ? `var · ${probe.installedSize ?? "?"} B · v${
                    probe.installedVersion === 0 ? "0" : probe.installedVersion ?? "?"
                  } · ${shortSha(probe.installedSha256)}`
                : `yok — ${probe.installedPath || "kurulu modül yolu çözülemedi"}`}
            </span>
            {probe.changed && (
              <>
                <span style={{ color: "var(--warning, #d9a441)" }}>Fark</span>
                <span style={{ color: "var(--warning, #d9a441)" }}>
                  Kurulu dosya proje kaynağından farklı. Edit Mode değişikliği olabilir.
                  <div style={{ marginTop: 4, display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
                    <button
                      type="button"
                      className="uw-btn uw-btn-primary uw-btn-sm"
                      disabled={adopting || probing}
                      onClick={() => void adoptInstalled()}
                      title="Kurulu dosyayı proje kaynağına içe al: çakışma denetimi + yedek + atomik bayt-aynı yazım"
                    >
                      {adopting ? "İçe alınıyor…" : "İçe Al (yedekli)"}
                    </button>
                    <span style={{ color: "var(--muted)", fontSize: "var(--fs-sm)" }}>
                      Yalnız <span className="mono">assets/scenes/{sceneId}.sco</span> hedefine yazılır; mevcut dosya
                      önce <span className="mono">.uw-studio/backups/scenes/</span> içine yedeklenir.
                    </span>
                  </div>
                  {adoptError && (
                    <div style={{ color: "var(--error, #e06c75)", marginTop: 4, whiteSpace: "pre-wrap" }}>
                      {adoptError} — kaynak dosya dışarıdan değiştiyse "Durumu Denetle" ile temel özeti
                      yenileyip tekrar deneyin.
                    </div>
                  )}
                </span>
              </>
            )}
            {adoptMessage && (
              <>
                <span style={{ color: "var(--ok, #7ec699)" }}>İçe alma</span>
                <span style={{ color: "var(--ok, #7ec699)" }}>{adoptMessage}</span>
              </>
            )}
            {!probe.changed && adoptMessage && (
              <>
                <span style={{ color: "var(--muted)" }}>İçe alma</span>
                <span>{adoptMessage}</span>
              </>
            )}
            {!probe.installedExists && probe.moduleDirFound && (
              <>
                <span style={{ color: "var(--muted)" }}>Kurulu dosya yok</span>
                <span>
                  Önce <strong>Derle</strong> (kurulum) yapın ya da Oyna panelindeki modül adını
                  kontrol edin. Edit Mode'un başka bir yola yazdığını düşünüyorsanız o dosyayı elle
                  kontrol edin.
                </span>
              </>
            )}
          </div>
        )}

        <div style={{ fontSize: "var(--fs-md)", lineHeight: 1.6 }}>
          <div style={{ fontWeight: 600, marginBottom: 4 }}>Adım adım (oyunda Edit Mode)</div>
          <ol style={{ margin: 0, paddingLeft: 20 }}>
            <li>
              Projeyi derleyip kurun (değişiklik varsa önce kaydedin, sonra <strong>Derle</strong>{" "}
              / <span className="mono">Ctrl+Shift+B</span>). Derleme kurulu modüle yazar.
            </li>
            <li>
              Warband launcher'da <strong>"Allow Edit mode" / "Enable Edit Mode"</strong>{" "}
              işaretli olsun (Studio launcher ayarını değiştirmez; pencere modu önerilir).
            </li>
            <li>
              Oyunu başlatın: <span className="mono">-mod {moduleName.trim() || "(modül)"}</span>{" "}
              ile açılır. Günlük için Oyna panelini kullanabilirsiniz.
            </li>
            <li>
              Oyun içinde ilgili sahneye girin (hangi menüyle girileceği modunuza/mission
              template'e bağlıdır; Studio belirli sahneye doğrudan atlamaz).
            </li>
            <li>
              <span className="mono">Ctrl+E</span> ile Edit Mode'a girin; sağ üstte Edit Mode
              göstergesi görünür.
            </li>
            <li>
              Değişiklikleri yapın ve <strong>çıkarken kaydedin</strong>. Değişiklikler yalnız
              Edit Mode'dan çıkarken kaydedilir; çökme/çıkmadan kapatma tüm değişiklikleri
              kaybettirir.
            </li>
            <li>
              Studio'ya dönün; buradaki <strong>Durumu Denetle</strong> kurulu dosyanın
              değişip değişmediğini gösterir (pencere açıkken 2 saniyede bir yoklanır).
            </li>
          </ol>
          <div style={{ marginTop: 6, color: "var(--muted)", fontSize: "var(--fs-sm)" }}>
            Köprü oyunu değiştirmez, launcher ayarı yazmaz, oyun içinde tuşa basmaz veya ekranı
            okumaz; yalnız başlatır, yönlendirir ve dosya durumunu denetler. Görsel doğruluk ve AI
            yürüyüşü için nihai kanıt oyundaki Edit Mode'dur.
          </div>
        </div>
      </div>
    </div>
  );
}
