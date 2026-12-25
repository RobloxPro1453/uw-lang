// Home dashboard — original grounded VS Code / PageHeader + TaskCard layout,
// backed by real Pascal v4 (`uw new`) mod creation and live UW / external tool workflows.

import { useEffect, useState } from "react";
import { X } from "lucide-react";
import { api, dialogs, inTauri, type ProjectMeta } from "../../api";
import { baseName } from "../../lib/paths";
import { forgetRecentFolder, loadRecentFolders, useStudio, type PanelKind } from "../../store";
import { AREA_ART, PageHeader, TaskCard } from "../../components/kit";

type ModPreset = "native" | "empty" | "classic";

function projectNameError(name: string): string | undefined {
  const trimmed = name.trim();
  if (!trimmed) return "Proje adı boş bırakılamaz.";
  if (trimmed === "." || trimmed === "..") return "“.” ve “..” ad olarak kullanılamaz.";
  if (/[/\\:*?"<>|]/.test(trimmed)) return "Ad geçersiz karakter içeriyor.";
  if (trimmed.endsWith(".")) return "Ad nokta ile bitemez.";
  return undefined;
}

export default function WelcomePanel() {
  const {
    workspace,
    workspaceMode,
    mod,
    jobLabel,
    openFolderDialog,
    openFolder,
    runDecompile,
    runCheck,
    runBuild,
    openPanel,
    openEditor,
    pushConsole,
  } = useStudio();

  const [recentFolders, setRecentFolders] = useState<string[]>(() => loadRecentFolders());
  const [meta, setMeta] = useState<ProjectMeta | null>(null);
  useEffect(() => {
    setRecentFolders(loadRecentFolders());
  }, [workspace]);

  useEffect(() => {
    if (!inTauri || !workspace) {
      setMeta(null);
      return;
    }
    let live = true;
    void api
      .detectProjectMeta(workspace)
      .then((m) => {
        if (live) setMeta(m);
      })
      .catch(() => {
        if (live) setMeta(null);
      });
    return () => {
      live = false;
    };
  }, [workspace]);

  const [showNewForm, setShowNewForm] = useState(false);
  const [projectName, setProjectName] = useState("yeni-mod");
  const [preset, setPreset] = useState<ModPreset>("native");
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | undefined>(undefined);
  const [createdPath, setCreatedPath] = useState<string | undefined>(undefined);

  const busy = jobLabel !== null;

  const createProject = async () => {
    setCreateError(undefined);
    setCreatedPath(undefined);
    const nameError = projectNameError(projectName);
    if (nameError) {
      setCreateError(nameError);
      return;
    }
    const parent = await dialogs.pickFolder("Projenin oluşturulacağı üst klasörü seçin");
    if (!parent) return;
    setCreating(true);
    try {
      const dir = await api.createPascalMod(parent, projectName.trim(), preset);
      setCreatedPath(dir);
      setShowNewForm(false);
      pushConsole(`✓ Yeni mod oluşturuldu (${preset}): ${dir}`);
      await openFolder(dir);
    } catch (e) {
      setCreateError(`Proje oluşturulamadı: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setCreating(false);
    }
  };

  const openEntryFile = () => {
    if (!workspace) return;
    const entry = meta?.entryFile || "main.uw";
    const sep = workspace.includes("\\") ? "\\" : "/";
    openEditor(`${workspace.replace(/[\\/]+$/, "")}${sep}${entry}`);
  };

  const recentVisible = recentFolders.filter((p) => p !== workspace).slice(0, 6);

  const modeLabel = meta?.isPascalV4
    ? "Pascal Projesi"
    : workspaceMode === "uw"
      ? "UW Projesi"
      : workspaceMode === "decompile"
        ? "Decompile"
        : workspaceMode === "compiled"
          ? "Derlenmiş Mod"
          : "Klasör";

  const go = (kind: PanelKind, title: string, params?: Record<string, unknown>) =>
    openPanel(kind, { title, params });

  return (
    <div className="uw-home">
      <PageHeader
        title={workspace ? baseName(workspace) : "UW Studio"}
        lead={workspace ? "Bugün ne yapmak istiyorsun?" : "Bir mod klasörü aç ya da yeni bir mod başlat."}
        art={AREA_ART.home}
      >
        {workspace ? (
          <>
            <button
              type="button"
              className="uw-btn uw-btn-primary uw-btn-lg"
              disabled={!inTauri || busy}
              onClick={() => go("play", "Test & Oyna")}
            >
              Oyunda dene
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-lg"
              disabled={!inTauri}
              onClick={() => {
                setShowNewForm((v) => !v);
                setCreateError(undefined);
              }}
            >
              Yeni mod
            </button>
          </>
        ) : (
          <>
            <button
              type="button"
              className="uw-btn uw-btn-primary uw-btn-lg"
              disabled={!inTauri}
              title={!inTauri ? "Masaüstü uygulamasında çalışır" : undefined}
              onClick={() => void openFolderDialog()}
            >
              Mod klasörü aç
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-lg"
              disabled={!inTauri}
              onClick={() => {
                setShowNewForm((v) => !v);
                setCreateError(undefined);
              }}
            >
              Yeni mod
            </button>
          </>
        )}
      </PageHeader>

      <div className="uw-home-body">
        {showNewForm ? (
          <div className="uw-home-new">
            <input
              className="uw-input"
              aria-label="Modun adı"
              value={projectName}
              onChange={(e) => setProjectName(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && inTauri && !creating) void createProject();
                if (e.key === "Escape") setShowNewForm(false);
              }}
              disabled={!inTauri || creating}
              placeholder="yeni-mod"
              autoFocus
            />
            <select
              className="uw-input"
              aria-label="Mod şablonu"
              value={preset}
              onChange={(e) => setPreset(e.target.value as ModPreset)}
              disabled={!inTauri || creating}
              style={{ width: 220, height: 32 }}
            >
              <option value="native">Tam oyun — Pascal (uw new)</option>
              <option value="empty">Boş dünya (uw new --empty)</option>
              <option value="classic">Klasik yama (uw create)</option>
            </select>
            <button
              type="button"
              className="uw-btn uw-btn-primary"
              disabled={!inTauri || creating}
              onClick={() => void createProject()}
            >
              {creating ? "Oluşturuluyor…" : "Yer seç ve oluştur"}
            </button>
            <button
              type="button"
              className="uw-btn uw-btn-ghost"
              disabled={creating}
              onClick={() => setShowNewForm(false)}
            >
              Vazgeç
            </button>
            {createError ? (
              <div role="alert" className="uw-home-error">
                {createError}
              </div>
            ) : null}
          </div>
        ) : null}
        {createdPath && !createError ? <p className="uw-home-note">Mod oluşturuldu: {createdPath}</p> : null}

        {workspace ? (
          <>
            <h2 className="uw-home-h">Ne yapmak istiyorsun?</h2>
            <div className="uw-task-grid">
              <TaskCard
                title="Kodu düzenle"
                text={`${meta?.entryFile || "main.uw"} ve .uw dosyaları`}
                art={AREA_ART.story}
                onClick={openEntryFile}
              />
              <TaskCard
                title="Ekranları önizle"
                text="1000×750 düzen ve çakışma denetimi (uw preview)"
                art={AREA_ART.rules}
                onClick={() => go("preview", "Ekran Önizleme")}
              />
              <TaskCard
                title="Hazır parça ekle"
                text={`uw add kataloğu (${meta?.pieceCount ?? 0} kurulu)`}
                art={AREA_ART.armies}
                onClick={() => go("pieces", "Parçalar")}
              />
              <TaskCard
                title="Test et ve oyna"
                text="Warband (--windowed), robot ve simülasyon"
                art={AREA_ART.play}
                onClick={() => go("play", "Test & Oyna")}
              />
              <TaskCard
                title="Fark ve denge"
                text="Native karşılaştırma ve ekonomi raporu"
                art={AREA_ART.world}
                onClick={() => go("inspect", "Fark & Denge")}
              />
              <TaskCard
                title="Harici araçlar"
                text="OpenBRF, Morgh's, Thorgrim, Cartographer, WSE2"
                art={AREA_ART.items}
                onClick={() => go("tools", "Topluluk Araçları")}
              />
            </div>

            <div className="uw-dev uw-home-dev">
              {workspaceMode === "uw" ? (
                <>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    disabled={!inTauri || busy}
                    onClick={() => void runCheck()}
                  >
                    Hataları denetle
                  </button>
                  <button
                    type="button"
                    className="uw-btn uw-btn-sm"
                    disabled={!inTauri || busy}
                    onClick={() => void runBuild()}
                  >
                    Derle
                  </button>
                </>
              ) : null}
              {workspaceMode === "compiled" ? (
                <button
                  type="button"
                  className="uw-btn uw-btn-sm"
                  disabled={!inTauri || busy}
                  onClick={() => void runDecompile()}
                >
                  Decompile Et
                </button>
              ) : null}
              <span className="mono">{workspace}</span>
              <span>
                {modeLabel}
                {mod ? ` · ${mod.recordCount.toLocaleString("tr-TR")} kayıt` : ""}
              </span>
            </div>
          </>
        ) : null}

        {recentVisible.length > 0 && inTauri ? (
          <>
            <h2 className="uw-home-h">Son modların</h2>
            <div className="uw-home-recent">
              {recentVisible.map((p) => (
                <div key={p} className="uw-home-recent-row">
                  <button type="button" className="uw-home-recent-open" title={p} onClick={() => void openFolder(p)}>
                    {baseName(p)}
                  </button>
                  <button
                    type="button"
                    aria-label="Listeden kaldır"
                    title="Listeden kaldır"
                    className="uw-btn uw-btn-ghost uw-btn-sm uw-home-recent-x"
                    onClick={() => setRecentFolders(forgetRecentFolder(p))}
                  >
                    <X size={12} />
                  </button>
                </div>
              ))}
            </div>
          </>
        ) : null}
      </div>
    </div>
  );
}
