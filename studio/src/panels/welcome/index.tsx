// Minimalist Swiss-Enterprise Start Screen:
// Generous negative space, zero nested card boxes, zero decorative colors,
// zero alert banners. Built strictly around what a Warband modder does first:
// open a mod folder, resume a recent project, create a blank project, or jump to a workspace.

import { useEffect, useState } from "react";
import { ArrowRight, X } from "lucide-react";
import { api, dialogs, inTauri } from "../../api";
import { baseName } from "../../lib/paths";
import { forgetRecentFolder, loadRecentFolders, useStudio, type PanelKind } from "../../store";
import BrandLogo from "../../components/BrandLogo";
import pkg from "../../../package.json";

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

function QuickLink({
  title,
  desc,
  onClick,
}: {
  title: string;
  desc: string;
  onClick: () => void;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        width: "100%",
        textAlign: "left",
        display: "flex",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 12,
        padding: "10px 0",
        border: "none",
        borderBottom: "1px solid var(--border)",
        background: "transparent",
        cursor: "pointer",
      }}
    >
      <span style={{ display: "flex", flexDirection: "column", gap: 2, minWidth: 0 }}>
        <span
          style={{
            fontSize: "var(--fs-md)",
            fontWeight: 500,
            color: hover ? "var(--text-strong)" : "var(--text)",
          }}
        >
          {title}
        </span>
        <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>{desc}</span>
      </span>
      <ArrowRight
        size={13}
        style={{
          color: hover ? "var(--text-strong)" : "var(--faint)",
          flexShrink: 0,
        }}
      />
    </button>
  );
}

export default function WelcomePanel() {
  const {
    workspace,
    workspaceMode,
    mod,
    jobLabel,
    theme,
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

  const open = (kind: PanelKind, title: string) => openPanel(kind, { title });

  const modeLabel =
    workspaceMode === "uw"
      ? "UW Projesi"
      : workspaceMode === "decompile"
        ? "Decompile"
        : workspaceMode === "compiled"
          ? "Derlenmiş Mod"
          : "Klasör";

  return (
    <div
      className={theme === "warband" ? "uw-warband-parchment" : undefined}
      style={{
        height: "100%",
        overflowY: "auto",
        background: "var(--bg)",
        display: "flex",
        justifyContent: "center",
      }}
    >
      <div
        style={{
          width: "100%",
          maxWidth: 780,
          padding: "56px 32px 48px",
          display: "flex",
          flexDirection: "column",
        }}
      >
        {/* Minimal Institutional Header with Authentic Woodcut Logo */}
        <div style={{ display: "flex", alignItems: "center", gap: 16 }}>
          <BrandLogo theme={theme} size={theme === "warband" ? 64 : 56} />
          <div>
            <div style={{ display: "flex", alignItems: "baseline", gap: 10 }}>
              <h1
                className="uw-display-title"
                style={{
                  margin: 0,
                  fontSize: theme === "warband" ? 26 : 23,
                  fontWeight: 600,
                  color: "var(--text-strong)",
                  lineHeight: 1.15,
                }}
              >
                UW Studio
              </h1>
              <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
                {pkg.version}
              </span>
            </div>
            <p style={{ margin: "5px 0 0", fontSize: "var(--fs-md)", color: "var(--muted)" }}>
              Mount &amp; Blade: Warband mod geliştirme ortamı.
            </p>
          </div>
        </div>

        {/* Primary Actions — clean, quiet, unboxed */}
        <div style={{ display: "flex", alignItems: "center", gap: 8, marginTop: 22, flexWrap: "wrap" }}>
          <button
            type="button"
            className="uw-btn uw-btn-primary"
            disabled={!inTauri}
            title={!inTauri ? "Masaüstü uygulamasında çalışır" : undefined}
            onClick={() => void openFolderDialog()}
            style={{ height: 28, padding: "0 14px" }}
          >
            Klasör Aç…
          </button>
          <button
            type="button"
            className="uw-btn"
            disabled={!inTauri}
            title={!inTauri ? "Masaüstü uygulamasında çalışır" : undefined}
            onClick={() => {
              setShowNewForm((v) => !v);
              setCreateError(undefined);
            }}
            style={{ height: 28, padding: "0 12px" }}
          >
            Yeni Proje
          </button>
          {!inTauri && (
            <span style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", marginLeft: 4 }}>
              Dosya ve derleme komutları masaüstü uygulamasında etkindir.
            </span>
          )}
        </div>

        {/* Inline New Project Row (only visible when requested) */}
        {showNewForm && (
          <div
            style={{
              marginTop: 14,
              paddingTop: 14,
              borderTop: "1px solid var(--border)",
              display: "flex",
              flexDirection: "column",
              gap: 8,
            }}
          >
            <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
              <input
                className="uw-input"
                aria-label="Proje klasör adı"
                value={projectName}
                onChange={(e) => setProjectName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && inTauri && !creating) void createEmptyProject();
                  if (e.key === "Escape") setShowNewForm(false);
                }}
                disabled={!inTauri || creating}
                placeholder="yeni-mod"
                autoFocus
                style={{ width: 240, userSelect: "text" }}
              />
              <button
                type="button"
                className="uw-btn uw-btn-primary"
                disabled={!inTauri || creating}
                onClick={() => void createEmptyProject()}
              >
                {creating ? "Oluşturuluyor…" : "Konum Seç ve Oluştur"}
              </button>
              <button
                type="button"
                className="uw-btn uw-btn-ghost"
                disabled={creating}
                onClick={() => setShowNewForm(false)}
              >
                Vazgeç
              </button>
            </div>
            <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
              Boş taban iskeleti (<code className="mono">uw.toml</code>, <code className="mono">main.uw</code>) ve
              başlangıç için boş bir <code className="mono">features/</code> klasörü oluşturulur.
            </div>
            {createError && (
              <div role="alert" style={{ fontSize: "var(--fs-md)", color: "var(--error)" }}>
                {createError}
              </div>
            )}
          </div>
        )}

        {createdPath && !createError && (
          <div style={{ marginTop: 10, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
            Proje oluşturuldu: <span className="mono">{createdPath}</span>
          </div>
        )}

        {/* Hairline / Medieval Charter Section Divider */}
        {theme === "warband" ? (
          <div
            aria-hidden
            style={{
              display: "flex",
              alignItems: "center",
              gap: 10,
              margin: "28px 0 24px",
              color: "#8a6d3f",
              fontSize: "var(--fs-xs)",
            }}
          >
            <span style={{ flex: 1, height: 1, background: "linear-gradient(90deg, transparent, #9c7f4d 20%, #9c7f4d)" }} />
            <span>◆</span>
            <span style={{ flex: 1, height: 1, background: "linear-gradient(90deg, #9c7f4d, #9c7f4d 80%, transparent)" }} />
          </div>
        ) : (
          <hr style={{ border: "none", borderTop: "1px solid var(--border)", margin: "28px 0 24px" }} />
        )}

        {/* Two Clean Borderless Columns */}
        <div
          style={{
            display: "grid",
            gridTemplateColumns: "minmax(0, 1.25fr) minmax(240px, 1fr)",
            gap: 48,
            alignItems: "start",
          }}
        >
          {/* Left: Active Workspace + Recent Projects */}
          <div style={{ minWidth: 0, display: "flex", flexDirection: "column", gap: 24 }}>
            {workspace && (
              <section>
                <div className="uw-section-title" style={{ marginBottom: 10 }}>
                  Açık Proje
                </div>
                <div style={{ display: "flex", alignItems: "baseline", gap: 8 }}>
                  <span style={{ fontSize: "var(--fs-lg)", fontWeight: 600, color: "var(--text-strong)" }}>
                    {baseName(workspace)}
                  </span>
                  <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>{modeLabel}</span>
                </div>
                <div
                  className="mono"
                  title={workspace}
                  style={{
                    fontSize: "var(--fs-sm)",
                    color: "var(--faint)",
                    marginTop: 3,
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                >
                  {workspace}
                </div>
                {mod && (
                  <div className="uw-num" style={{ fontSize: "var(--fs-md)", color: "var(--muted)", marginTop: 6 }}>
                    {mod.blockCount.toLocaleString("tr-TR")} blok · {mod.recordCount.toLocaleString("tr-TR")} kayıt ·{" "}
                    {Object.keys(mod.tables ?? {}).length} tablo
                  </div>
                )}
                <div style={{ display: "flex", gap: 6, marginTop: 12, flexWrap: "wrap" }}>
                  {workspaceMode === "uw" && (
                    <>
                      <button
                        type="button"
                        className="uw-btn uw-btn-sm"
                        disabled={!inTauri || busy}
                        onClick={() => void runCheck()}
                      >
                        Kontrol Et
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
                  )}
                  {workspaceMode === "compiled" && (
                    <button
                      type="button"
                      className="uw-btn uw-btn-sm"
                      disabled={!inTauri || busy}
                      onClick={() => void runDecompile()}
                    >
                      Decompile Et
                    </button>
                  )}
                </div>
              </section>
            )}

            <section>
              <div className="uw-section-title" style={{ marginBottom: 6 }}>
                Son Projeler
              </div>
              {inTauri && recentVisible.length > 0 ? (
                <div>
                  {recentVisible.map((p) => (
                    <div
                      key={p}
                      role="button"
                      tabIndex={0}
                      title={p}
                      onClick={() => void openFolder(p)}
                      onKeyDown={(e) => {
                        if (e.target !== e.currentTarget) return;
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          void openFolder(p);
                        }
                      }}
                      className="uw-list-row"
                      style={{ padding: "8px 4px", borderLeft: "none" }}
                    >
                      <span
                        style={{
                          fontSize: "var(--fs-md)",
                          fontWeight: 500,
                          color: "var(--text-strong)",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {baseName(p)}
                      </span>
                      <span
                        className="mono"
                        style={{
                          marginLeft: "auto",
                          fontSize: "var(--fs-sm)",
                          color: "var(--faint)",
                          whiteSpace: "nowrap",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          maxWidth: 240,
                        }}
                      >
                        {p}
                      </span>
                      <button
                        type="button"
                        aria-label="Listeden kaldır"
                        title="Listeden kaldır"
                        className="uw-btn uw-btn-ghost uw-btn-sm"
                        style={{ width: 20, height: 20, padding: 0 }}
                        onClick={(e) => {
                          e.stopPropagation();
                          setRecentFolders(forgetRecentFolder(p));
                        }}
                      >
                        <X size={11} />
                      </button>
                    </div>
                  ))}
                </div>
              ) : (
                <p style={{ margin: "10px 0 0", fontSize: "var(--fs-md)", color: "var(--muted)", lineHeight: 1.55 }}>
                  Henüz açılmış bir proje yok. Bir Warband mod klasörü veya UW projesi açarak başlayabilirsiniz.
                </p>
              )}
            </section>
          </div>

          {/* Right: Direct Modder Entry Points */}
          <section style={{ minWidth: 0 }}>
            <div className="uw-section-title" style={{ marginBottom: 2 }}>
              Araçlar
            </div>
            <QuickLink
              title="Harita Editörü"
              desc="Calradia yerleşimleri, 3B arazi ve bölgeler"
              onClick={() => open("map", "Harita Editörü")}
            />
            <QuickLink
              title="Tablo Editörü"
              desc="Asker, eşya, parti ve görev kayıtları"
              onClick={() => open("tables", "Tablo Editörü")}
            />
            <QuickLink
              title="3B Model (BRF)"
              desc="BRF ağ ve DDS doku inceleyici"
              onClick={() => open("model3d", "3B Model")}
            />
            <QuickLink
              title="Çeviri"
              desc="Oyun içi metin ve languages/*.csv yönetimi"
              onClick={() => open("translate", "Çeviri")}
            />
            <QuickLink
              title="Sözlük (Atlas)"
              desc="Warband motor işlemleri ve Native kayıtları"
              onClick={() => open("atlas", "Atlas")}
            />
            <QuickLink
              title="UW Akademi"
              desc="Dil temelleri ve derleme akışı"
              onClick={() => open("academy", "Akademi")}
            />
          </section>
        </div>

        {/* Minimal Footer Hint */}
        <div style={{ marginTop: 40, fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
          Tüm komut ve araçlara hızlı erişim için <kbd>Ctrl+K</kbd>
        </div>
      </div>
    </div>
  );
}
