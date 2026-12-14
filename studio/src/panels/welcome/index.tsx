// Welcome panel: brand block, quick-action cards, mod stats and hints.

import { useEffect, useState, type CSSProperties } from "react";
import { FolderOpen, GraduationCap, Hammer, Info, Layers, Play, X, type LucideIcon } from "lucide-react";
import { api, dialogs, inTauri } from "../../api";
import { panelsByRail } from "../../lib/panels";
import { baseName } from "../../lib/paths";
import { forgetRecentFolder, loadRecentFolders, useStudio } from "../../store";
import bannerUrl from "../../assets/banner.jpg";

// The `uw new --empty` skeleton, byte for byte (crates/uw_cli/src/new.rs): the Studio writes
// the same three files through its own commands so the result matches the CLI exactly.
const EMPTY_UW_TOML =
  "# Core project on the empty base (no Native tables; `sal_d01`/asset and seed\n" +
  "# handling lives in the build; see docs/meclis/DEVIR.md known gaps).\n" +
  'base = "empty"\n';
const EMPTY_MAIN_UW =
  "// main.uw — entry of an empty-base project (`uw new --empty`).\n" +
  '// base = "empty" means there are no Native records to patch: the world starts\n' +
  "// from the empty seeds. Put feature code in features/*.uw and import it here.\n\n" +
  'on game.start {\n    display.message("empty-base mod loaded")\n}\n';

/** Folder-name rules shared with the explorer's new-folder flow (TitleBar): no separators
 *  or Windows-illegal characters, no trailing dot, never "." or "..". */
function projectNameError(name: string): string | undefined {
  const trimmed = name.trim();
  if (!trimmed) return "Bir proje adı yazın.";
  if (trimmed === "." || trimmed === "..") return "“.” ve “..” ad olarak kullanılamaz.";
  if (/[/\\:*?"<>|]/.test(trimmed)) return "Ad; / \\ : * ? \" < > | karakterlerini içeremez.";
  if (trimmed.endsWith(".")) return "Ad nokta ile bitemez.";
  return undefined;
}

const kbdStyle: CSSProperties = {
  fontFamily: "inherit",
  fontSize: 11,
  color: "var(--text)",
  background: "var(--surface)",
  border: "1px solid var(--input-border)",
  borderBottomWidth: 2,
  borderRadius: 6,
  padding: "0 5px",
  lineHeight: "18px",
};

function ActionCard({
  icon: Icon,
  title,
  desc,
  onClick,
  disabled,
  disabledHint,
  wide,
}: {
  icon: LucideIcon;
  title: string;
  desc: string;
  onClick: () => void;
  disabled?: boolean;
  disabledHint?: string;
  wide?: boolean;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      disabled={disabled}
      title={disabled ? disabledHint : undefined}
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        textAlign: "left",
        background: hover && !disabled ? "var(--surface-hover)" : "var(--surface)",
        border: "1px solid var(--border)",
        borderRadius: 6,
        padding: "10px 12px",
        display: "flex",
        flexDirection: wide ? "row" : "column",
        alignItems: wide ? "center" : "stretch",
        gap: wide ? 14 : 10,
        gridColumn: wide ? "span 2" : undefined,
        opacity: disabled ? 0.55 : 1,
        cursor: disabled ? "not-allowed" : "pointer",
        color: "var(--text)",
        font: "inherit",
      }}
    >
      <span
        aria-hidden
        style={{
          width: 20,
          height: 20,
          display: "grid",
          placeItems: "center",
          color: "var(--link)",
          flexShrink: 0,
        }}
      >
        <Icon size={16} strokeWidth={1.7} />
      </span>
      <span style={{ display: "flex", flexDirection: "column", gap: 3, minWidth: 0 }}>
        <span style={{ fontSize: 13, fontWeight: 600, color: "var(--text-strong)" }}>{title}</span>
        <span style={{ fontSize: 12, color: "var(--muted)", lineHeight: 1.45 }}>{desc}</span>
        {disabled && disabledHint ? (
          <span style={{ fontSize: 11.5, color: "var(--warning)", lineHeight: 1.4 }}>
            {disabledHint}
          </span>
        ) : null}
      </span>
    </button>
  );
}

export default function WelcomePanel() {
  const { workspace, workspaceMode, mod, jobLabel, openFolderDialog, openFolder, runDecompile, runCheck, runBuild, openPanel } =
    useStudio();
  // Son projeler (Tur20-Z3): store'daki MRU kaydı (en çok 5) ilk ekranda da tek tıkla açılır;
  // Explorer'daki listenin aynısı, burada güncel çalışma alanı hariç gösterilir.
  const [recentFolders, setRecentFolders] = useState<string[]>(() => loadRecentFolders());
  useEffect(() => {
    setRecentFolders(loadRecentFolders());
  }, [workspace]);
  const [projectName, setProjectName] = useState("yeni-mod");
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | undefined>(undefined);
  const [createdPath, setCreatedPath] = useState<string | undefined>(undefined);
  const busy = jobLabel !== null;
  // One shared reason ladder for every workspace-bound action: browser mode
  // first (the store silently no-ops there), then a running job, then the
  // missing workspace. Disabled cards show the reason instead of only a
  // title tooltip (which disabled buttons do not reliably display).
  const jobHint = !inTauri
    ? "Tarayıcıda çalışmaz — masaüstü uygulamasında açın"
    : busy
      ? `Bir iş çalışıyor: ${jobLabel} — bitmesini bekleyin`
      : !workspace
        ? "Önce bir klasör açın"
        : undefined;
  const jobDisabled = jobHint !== undefined;

  // "Boş proje oluştur": pick the parent folder, then write the exact `uw new --empty`
  // skeleton (uw.toml + main.uw + features/) through the file commands and open the result
  // as the workspace. Refuses a target that already carries a uw.toml (never overwrite).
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
      // Dolu mu? Yalnız "dosya yok" (os error 2) boş sayılır; yetki gibi
      // öbür okuma hataları boş sanılıp üzerine yazılmaz, kullanıcıya söylenir.
      let occupied = false;
      try {
        await api.readTextFile(`${dir}/uw.toml`);
        occupied = true;
      } catch (e) {
        const msg = String(e);
        if (!/(?:os error 2\b|no such file|cannot find|does not exist)/i.test(msg)) {
          setCreateError(`Klasör durumu okunamadı (${msg}) — proje oluşturulmadı.`);
          return;
        }
      }
      if (occupied) {
        setCreateError(`Bu klasör zaten dolu görünüyor: ${dir} — başka bir ad seçin.`);
        return;
      }
      // Yazım sırası geri-alma yerine geçer (ayrıca her yazım atomiktir):
      // uw.toml projenin "tamam" işaretidir ve EN SON yazılır. Ortada
      // kırılırsa uw.toml'siz yarım klasör kalır — dolu sayılmaz, aynı
      // adla yeniden deneme main.uw'yi baştan yazar, üzerine veri binmez.
      await api.createDir(`${dir}/features`);
      await api.writeTextFile(`${dir}/main.uw`, EMPTY_MAIN_UW);
      await api.writeTextFile(`${dir}/uw.toml`, EMPTY_UW_TOML);
      setCreatedPath(dir);
      await openFolder(dir);
    } catch (e) {
      setCreateError(`Proje oluşturulamadı: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setCreating(false);
    }
  };

  return (
    <div
      style={{
        height: "100%",
        overflowY: "auto",
        display: "block",
        background: "var(--bg)",
        position: "relative",
      }}
    >
      {/* Sahibinin parşömen banner'ı: altta zemine eriyen tam genişlik hero şeridi.
          (Eski daire mühür + dikdörtgen filigran kaldırıldı — kenarları belli oluyordu.) */}
      <div
        style={{
          width: "100%",
          maxWidth: 760,
          margin: "0 auto",
          padding: "36px 24px 32px",
          display: "flex",
          flexDirection: "column",
          position: "relative",
        }}
      >
        <div
          aria-hidden
          style={{
            alignSelf: "stretch",
            borderRadius: 8,
            overflow: "hidden",
            marginBottom: 16,
            WebkitMaskImage: "linear-gradient(to bottom, black 52%, transparent 98%)",
            maskImage: "linear-gradient(to bottom, black 52%, transparent 98%)",
          }}
        >
          <img
            src={bannerUrl}
            alt=""
            style={{ width: "100%", height: 172, objectFit: "cover", display: "block", opacity: 0.9 }}
          />
        </div>
        <h1
          style={{
            margin: 0,
            textAlign: "center",
            fontSize: 28,
            fontWeight: 650,
            letterSpacing: "-0.02em",
            color: "var(--text-strong)",
          }}
        >
          UW Studio
        </h1>
        <p
          style={{
            margin: "10px auto 0",
            textAlign: "center",
            fontSize: 14,
            lineHeight: 1.55,
            color: "var(--muted)",
            maxWidth: 520,
          }}
        >
          Warband modları için tek çalışma tezgâhı — kod editörü, tablo, karakter, diyalog, harita, 3B ve oyun testi bir arada.
        </p>

        {!inTauri && (
          <div
            style={{
              alignSelf: "center",
              marginTop: 16,
              display: "flex",
              alignItems: "center",
              gap: 6,
              padding: "4px 12px",
              borderRadius: 999,
              background: "var(--surface)",
              border: "1px solid var(--border-strong)",
              color: "var(--warning)",
              fontSize: 12,
            }}
          >
            <Info size={13} style={{ flexShrink: 0 }} />
            Tarayıcı önizlemesi — komutlar masaüstü uygulamasında çalışır
          </div>
        )}

        <div
          style={{
            display: "grid",
            gridTemplateColumns: "1fr 1fr",
            gap: 12,
            marginTop: 28,
          }}
        >
          <ActionCard
            icon={FolderOpen}
            title="Mod klasörü aç"
            desc=".txt'li derlenmiş mod veya UW proje klasörü"
            onClick={() => void openFolderDialog()}
            disabled={!inTauri}
            disabledHint={!inTauri ? "Tarayıcıda çalışmaz — masaüstü uygulamasında açın" : undefined}
          />
          {workspaceMode !== "uw" && (
            <ActionCard
              icon={Layers}
              title="Decompile et"
              desc="Derlenmiş Warband modunu (<mod>/uw/) okunabilir UW metnine çevirir"
              onClick={() => void runDecompile()}
              disabled={jobDisabled}
              disabledHint={jobHint}
            />
          )}
          <ActionCard
            icon={Play}
            title="Kontrol et"
            desc="uw check — tanıları Sorunlar panelinde gösterir"
            onClick={() => void runCheck()}
            disabled={jobDisabled || (workspace !== null && workspaceMode !== "uw")}
            disabledHint={jobHint ?? (workspace !== null && workspaceMode !== "uw" ? "Yalnız UW projelerinde çalışır" : undefined)}
          />
          <ActionCard
            icon={Hammer}
            title="Derle"
            desc="uw build — mod tablolarınızı üretir"
            onClick={() => void runBuild()}
            disabled={jobDisabled || (workspace !== null && workspaceMode !== "uw")}
            disabledHint={jobHint ?? (workspace !== null && workspaceMode !== "uw" ? "Yalnız UW projelerinde çalışır" : undefined)}
          />
          <ActionCard
            icon={GraduationCap}
            title="UW Akademi"
            desc="Adım adım UW dili ve modlama rehberi — klasör gerekmez"
            onClick={() => openPanel("academy", { title: "Akademi" })}
            wide
          />
        </div>

        {workspace && (
          <div style={{ marginTop: 22 }}>
            <div
              style={{
                fontSize: 11,
                fontWeight: 600,
                letterSpacing: "0.08em",
                textTransform: "uppercase",
                color: "var(--muted)",
                padding: "0 2px 8px",
              }}
            >
              Modlama araçları
            </div>
            <div
              style={{
                display: "grid",
                gridTemplateColumns: "repeat(auto-fill, minmax(170px, 1fr))",
                gap: 8,
              }}
            >
              {[...panelsByRail("primary-top"), ...panelsByRail("primary-mid").slice(0, 2)].map((p) => (
                <ActionCard
                  key={p.kind}
                  icon={p.icon}
                  title={p.title}
                  desc={p.hint}
                  onClick={() => openPanel(p.kind, { title: p.title })}
                />
              ))}
            </div>
          </div>
        )}

        <div
          style={{
            marginTop: 20,
            borderTop: "1px solid var(--border)",
            paddingTop: 16,
            display: "flex",
            flexDirection: "column",
            gap: 10,
          }}
        >
          <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
            <span style={{ fontSize: 13, fontWeight: 600, color: "var(--text-strong)" }}>
              Boş proje oluştur
            </span>
            <span style={{ fontSize: 12, color: "var(--muted)" }}>
              `uw new --empty` iskeleti: uw.toml + main.uw + features/
            </span>
          </div>
          <div style={{ display: "flex", gap: 8, alignItems: "stretch", flexWrap: "wrap" }}>
            <input
              aria-label="Proje klasör adı"
              value={projectName}
              onChange={(e) => setProjectName(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && inTauri && !creating) void createEmptyProject();
              }}
              disabled={!inTauri || creating}
              placeholder="yeni-mod"
              style={{
                flex: "1 1 160px",
                minWidth: 140,
                background: "var(--input-bg)",
                border: "1px solid var(--input-border)",
                borderRadius: 4,
                color: "var(--text)",
                font: "inherit",
                fontSize: 13,
                height: 28,
                padding: "0 10px",
              }}
            />
            <button
              type="button"
              onClick={() => void createEmptyProject()}
              disabled={!inTauri || creating}
              title={!inTauri ? "Tarayıcıda çalışmaz — masaüstü uygulamasında açın" : undefined}
              style={{
                background: "var(--accent)",
                border: "1px solid var(--accent)",
                borderRadius: 4,
                color: "#fff",
                font: "inherit",
                fontSize: 13,
                fontWeight: 600,
                height: 28,
                padding: "0 14px",
                cursor: !inTauri || creating ? "not-allowed" : "pointer",
                opacity: !inTauri || creating ? 0.55 : 1,
              }}
            >
              {creating ? "Oluşturuluyor…" : "Klasör seç ve oluştur"}
            </button>
          </div>
          {!inTauri && (
            <span style={{ fontSize: 11.5, color: "var(--warning)" }}>
              Tarayıcıda çalışmaz — masaüstü uygulamasında açın
            </span>
          )}
          {createError && (
            <span role="alert" style={{ fontSize: 12, color: "var(--error)", lineHeight: 1.45 }}>
              {createError}
            </span>
          )}
          {createdPath && !createError && (
            <span style={{ fontSize: 12, color: "var(--link)", lineHeight: 1.45 }}>
              Proje oluşturuldu ve açıldı: {createdPath}
            </span>
          )}
        </div>

        {mod && (
          <div style={{ marginTop: 24, textAlign: "center", fontSize: 13, color: "var(--text)" }}>
            {mod.blockCount} blok • {mod.recordCount} kayıt • {Object.keys(mod.tables ?? {}).length} tablo
          </div>
        )}
        {workspace && !mod && (
          <div style={{ marginTop: 20, textAlign: "center", fontSize: 12, color: "var(--muted)" }}>
            Açık çalışma alanı hazır — soldaki gezginden dosya açabilir veya yukarıdaki araçlarla düzenlemeye başlayabilirsiniz.
          </div>
        )}
        {workspace && (
          <div
            className="mono"
            title={workspace}
            style={{
              marginTop: 8,
              textAlign: "center",
              fontSize: 11.5,
              color: "var(--faint)",
              wordBreak: "break-all",
            }}
          >
            {workspace}
          </div>
        )}

        {inTauri && recentFolders.filter((p) => p !== workspace).length > 0 && (
          <div style={{ marginTop: 22, width: "100%", maxWidth: 560, alignSelf: "center" }}>
            <div
              style={{
                fontSize: 11,
                fontWeight: 600,
                letterSpacing: "0.08em",
                textTransform: "uppercase",
                color: "var(--muted)",
                padding: "0 2px 6px",
              }}
            >
              Son projeler
            </div>
            <div
              style={{
                border: "1px solid var(--border)",
                borderRadius: 6,
                background: "var(--surface)",
                overflow: "hidden",
              }}
            >
              {recentFolders
                .filter((p) => p !== workspace)
                .slice(0, 5)
                .map((p, i, arr) => (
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
                    onMouseEnter={(e) => {
                      e.currentTarget.style.background = "var(--surface-hover)";
                    }}
                    onMouseLeave={(e) => {
                      e.currentTarget.style.background = "transparent";
                    }}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 10,
                      padding: "8px 10px",
                      cursor: "pointer",
                      borderBottom: i + 1 < arr.length ? "1px solid var(--border)" : "none",
                    }}
                  >
                    <FolderOpen size={15} style={{ color: "var(--muted)", flexShrink: 0 }} />
                    <span
                      style={{
                        fontSize: 13,
                        fontWeight: 500,
                        color: "var(--text-strong)",
                        whiteSpace: "nowrap",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                      }}
                    >
                      {baseName(p)}
                    </span>
                    <span
                      className="mono"
                      style={{
                        marginLeft: "auto",
                        fontSize: 11,
                        color: "var(--faint)",
                        whiteSpace: "nowrap",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        maxWidth: 300,
                      }}
                    >
                      {p}
                    </span>
                    <button
                      type="button"
                      aria-label="Son projelerden kaldır"
                      title="Listeden kaldır"
                      onClick={(e) => {
                        e.stopPropagation();
                        setRecentFolders(forgetRecentFolder(p));
                      }}
                      style={{
                        display: "inline-flex",
                        alignItems: "center",
                        justifyContent: "center",
                        width: 22,
                        height: 22,
                        borderRadius: 4,
                        border: "none",
                        background: "transparent",
                        color: "var(--muted)",
                        cursor: "pointer",
                        flexShrink: 0,
                        padding: 0,
                      }}
                    >
                      <X size={13} />
                    </button>
                  </div>
                ))}
            </div>
          </div>
        )}

        <div style={{ marginTop: "auto", paddingTop: 40, textAlign: "center" }}>
          <div style={{ fontSize: 12, color: "var(--muted)", lineHeight: 1.9 }}>
            <kbd style={kbdStyle}>Ctrl+K</kbd> komut paleti • Monaco editör • Tablo, harita, diyalog ve 3B tek pencerede
          </div>
          <div style={{ marginTop: 4, fontSize: 11.5, color: "var(--faint)" }}>
            UW Studio kaynağı açık, ticari olmayan kullanıma ücretsiz bir geliştirme aracıdır (PolyForm Noncommercial); Warband dosyalarınız bilgisayarınızda kalır.
          </div>
        </div>
      </div>
    </div>
  );
}
