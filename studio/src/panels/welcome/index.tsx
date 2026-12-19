// Home (UX_PLANI §4 Ş4, dashboard): one big action on top, then the modder's
// six jobs as picture cards. Pictures are the game's own art (kit.tsx).

import { useEffect, useState } from "react";
import { X } from "lucide-react";
import { api, dialogs, inTauri } from "../../api";
import { baseName } from "../../lib/paths";
import { forgetRecentFolder, loadRecentFolders, useStudio, type PanelKind } from "../../store";
import { AREA_ART, PageHeader, TaskCard } from "../../components/kit";

const EMPTY_UW_TOML =
  "# Core project on the empty base (no Native tables; `sal_d01`/asset and seed\n" +
  "# handling lives in the build; see docs/meclis/DEVIR.md known gaps).\n" +
  'base = "empty"\n';
const EMPTY_MAIN_UW =
  "// main.uw — entry of an empty-base project (`uw new --empty`).\n" +
  '// base = "empty" means there are no Native records to patch: the world starts\n' +
  "// from the empty seeds. Put mod code in .uw files and import it here.\n\n" +
  'on game.start {\n    display.message("empty-base mod loaded")\n}\n';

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
  } = useStudio();

  const [recentFolders, setRecentFolders] = useState<string[]>(() => loadRecentFolders());
  useEffect(() => {
    setRecentFolders(loadRecentFolders());
  }, [workspace]);

  const [showNewForm, setShowNewForm] = useState(false);
  const [projectName, setProjectName] = useState("yeni-mod");
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | undefined>(undefined);
  const [createdPath, setCreatedPath] = useState<string | undefined>(undefined);

  const busy = jobLabel !== null;

  const createEmptyProject = async () => {
    setCreateError(undefined);
    setCreatedPath(undefined);
    const nameError = projectNameError(projectName);
    if (nameError) {
      setCreateError(nameError);
      return;
    }
    const parent = await dialogs.pickFolder("Projenin oluşturulacağı üst klasörü seçin");
    if (!parent) return;
    const dir = `${parent.replace(/[\\/]+$/, "")}/${projectName.trim()}`;
    setCreating(true);
    try {
      let occupied = false;
      try {
        await api.readTextFile(`${dir}/uw.toml`);
        occupied = true;
      } catch (e) {
        const msg = String(e);
        if (!/(?:os error 2\b|no such file|cannot find|does not exist)/i.test(msg)) {
          setCreateError(`Klasör okunamadı: ${msg}`);
          return;
        }
      }
      if (occupied) {
        setCreateError(`Bu klasörde zaten uw.toml var: ${dir}`);
        return;
      }
      await api.createDir(`${dir}/features`);
      await api.writeTextFile(`${dir}/main.uw`, EMPTY_MAIN_UW);
      await api.writeTextFile(`${dir}/uw.toml`, EMPTY_UW_TOML);
      setCreatedPath(dir);
      setShowNewForm(false);
      await openFolder(dir);
    } catch (e) {
      setCreateError(`Proje oluşturulamadı: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setCreating(false);
    }
  };

  const recentVisible = recentFolders.filter((p) => p !== workspace).slice(0, 6);

  const modeLabel =
    workspaceMode === "uw"
      ? "UW Projesi"
      : workspaceMode === "decompile"
        ? "Decompile"
        : workspaceMode === "compiled"
          ? "Derlenmiş Mod"
          : "Klasör";

  const go = (kind: PanelKind, title: string, params?: Record<string, unknown>) => openPanel(kind, { title, params });

  return (
    <div className="uw-home">
      <PageHeader
        title={workspace ? baseName(workspace) : "UW Studio"}
        lead={workspace ? "Bugün ne yapmak istiyorsun?" : "Bir mod klasörü aç ya da yeni bir mod başlat."}
        art={AREA_ART.home}
      >
        {workspace ? (
          <button type="button" className="uw-btn uw-btn-primary uw-btn-lg" disabled={!inTauri || busy} onClick={() => go("play", "Oyunda dene")}>
            Oyunda dene
          </button>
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
                if (e.key === "Enter" && inTauri && !creating) void createEmptyProject();
                if (e.key === "Escape") setShowNewForm(false);
              }}
              disabled={!inTauri || creating}
              placeholder="yeni-mod"
              autoFocus
            />
            <button type="button" className="uw-btn uw-btn-primary" disabled={!inTauri || creating} onClick={() => void createEmptyProject()}>
              {creating ? "Oluşturuluyor…" : "Yer seç ve oluştur"}
            </button>
            <button type="button" className="uw-btn uw-btn-ghost" disabled={creating} onClick={() => setShowNewForm(false)}>
              Vazgeç
            </button>
            {createError ? (
              <div role="alert" className="uw-home-error">
                {createError}
              </div>
            ) : null}
          </div>
        ) : null}
        {createdPath && !createError ? <p className="uw-home-note">Mod oluşturuldu.</p> : null}

        {workspace ? (
          <>
            <h2 className="uw-home-h">Ne yapmak istiyorsun?</h2>
            <div className="uw-task-grid">
              <TaskCard title="Birlik yap ya da değiştir" text="Asker, terfi ağacı, teçhizat" art={AREA_ART.armies} onClick={() => go("tables", "Birlikler", { tab: "troops" })} />
              <TaskCard title="Eşya yap ya da değiştir" text="Silah, zırh, at; fiyat ve güç" art={AREA_ART.items} onClick={() => go("tables", "Eşyalar", { tab: "items" })} />
              <TaskCard title="Haritaya yer koy" text="Şehir, kale, köy, krallık" art={AREA_ART.world} onClick={() => go("map", "Harita")} />
              <TaskCard title="Konuşma yaz" text="Kişilerle diyalog ve menüler" art={AREA_ART.story} onClick={() => go("dialog", "Konuşmalar ve menüler")} />
              <TaskCard title="Oyunun sayılarını değiştir" text="Ödül, maaş, ordu boyutu" art={AREA_ART.rules} onClick={() => go("tweak", "Oyunun sayıları")} />
              <TaskCard title="Modu paylaşıma hazırla" text="Hataları gör, paketle" art={AREA_ART.play} onClick={() => go("package", "Paylaşıma hazırla")} />
            </div>
            <div className="uw-dev uw-home-dev">
              {workspaceMode === "uw" ? (
                <>
                  <button type="button" className="uw-btn uw-btn-sm" disabled={!inTauri || busy} onClick={() => void runCheck()}>
                    Hataları denetle
                  </button>
                  <button type="button" className="uw-btn uw-btn-sm" disabled={!inTauri || busy} onClick={() => void runBuild()}>
                    Derle
                  </button>
                </>
              ) : null}
              {workspaceMode === "compiled" ? (
                <button type="button" className="uw-btn uw-btn-sm" disabled={!inTauri || busy} onClick={() => void runDecompile()}>
                  Decompile Et
                </button>
              ) : null}
              <span className="mono">{workspace}</span>
              {mod ? <span>{mod.recordCount.toLocaleString("tr-TR")} kayıt · {modeLabel}</span> : null}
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
