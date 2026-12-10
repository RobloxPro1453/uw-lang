// Welcome panel: brand block, quick-action cards, mod stats and hints.

import { useState, type CSSProperties } from "react";
import { FolderOpen, Hammer, Info, Layers, Play, Workflow, type LucideIcon } from "lucide-react";
import { inTauri } from "../../api";
import { useStudio } from "../../store";
import sealUrl from "../../assets/seal.png";
import bannerUrl from "../../assets/banner.jpg";

const kbdStyle: CSSProperties = {
  fontFamily: "inherit",
  fontSize: 11,
  color: "var(--text)",
  background: "var(--surface)",
  border: "1px solid var(--input-border)",
  borderBottomWidth: 2,
  borderRadius: 4,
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
        border: `1px solid ${hover && !disabled ? "var(--accent)" : "var(--border)"}`,
        borderRadius: 6,
        padding: 16,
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
          width: 32,
          height: 32,
          borderRadius: 6,
          background: "var(--input-bg)",
          border: "1px solid var(--widget-border)",
          color: "var(--link)",
          display: "grid",
          placeItems: "center",
          flexShrink: 0,
        }}
      >
        <Icon size={17} strokeWidth={1.7} />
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
  const { workspace, mod, jobLabel, openFolderDialog, runDecompile, runCheck, runBuild, openPanel } =
    useStudio();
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
      {/* Sahibinin parşömen banner'ı, düşük opaklıkta marka dokusu olarak */}
      <div
        aria-hidden
        style={{
          position: "absolute",
          inset: 0,
          backgroundImage: `url(${bannerUrl})`,
          backgroundSize: "cover",
          backgroundPosition: "center",
          opacity: 0.13,
          pointerEvents: "none",
        }}
      />
      <div
        style={{
          width: "100%",
          maxWidth: 640,
          margin: "0 auto",
          padding: "44px 24px 32px",
          display: "flex",
          flexDirection: "column",
          position: "relative",
        }}
      >
        <img
          src={sealUrl}
          alt="UW mührü"
          width={108}
          height={108}
          style={{
            alignSelf: "center",
            borderRadius: "50%",
            objectFit: "cover",
            boxShadow: "0 10px 36px rgba(0,0,0,0.5), 0 0 0 1px var(--border-strong)",
            marginBottom: 18,
          }}
        />
        <h1
          style={{
            margin: 0,
            textAlign: "center",
            fontSize: 28,
            fontWeight: 600,
            letterSpacing: "-0.01em",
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
          Warband modları için yaşam alanı — kod, akış, decompile, kayıtlar, banner görselleri ve 3B tek pencerede.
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
          <ActionCard
            icon={Layers}
            title="Decompile et"
            desc="<mod>/uw/ altına temiz UW metni üretir"
            onClick={() => void runDecompile()}
            disabled={jobDisabled}
            disabledHint={jobHint}
          />
          <ActionCard
            icon={Play}
            title="Kontrol et"
            desc="uw check — tanıları Sorunlar panelinde gösterir"
            onClick={() => void runCheck()}
            disabled={jobDisabled}
            disabledHint={jobHint}
          />
          <ActionCard
            icon={Hammer}
            title="Derle"
            desc="uw build — mod tablolarınızı üretir"
            onClick={() => void runBuild()}
            disabled={jobDisabled}
            disabledHint={jobHint}
          />
          <ActionCard
            icon={Workflow}
            title="Flow demosunu aç"
            desc="Örnek akışı şemada gezin — klasör gerekmez"
            onClick={() => openPanel("flow", { title: "Flow", params: { demo: true } })}
            disabled={!inTauri}
            disabledHint={!inTauri ? "Tarayıcıda çalışmaz — masaüstü uygulamasında açın" : undefined}
            wide
          />
        </div>

        {mod && (
          <div style={{ marginTop: 24, textAlign: "center", fontSize: 13, color: "var(--text)" }}>
            {mod.blockCount} blok • {mod.recordCount} kayıt • {Object.keys(mod.tables ?? {}).length} tablo
          </div>
        )}
        {workspace && !mod && (
          <div style={{ marginTop: 24, textAlign: "center", fontSize: 12, color: "var(--muted)" }}>
            Bu klasörde yüklü decompile çıktısı yok — “Decompile et” ile üretebilirsiniz.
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

        <div style={{ marginTop: "auto", paddingTop: 40, textAlign: "center" }}>
          <div style={{ fontSize: 12, color: "var(--muted)", lineHeight: 1.9 }}>
            <kbd style={kbdStyle}>Ctrl+K</kbd> komut paleti • Monaco editör • Flow, decompile ve kayıtlar tek pencerede
          </div>
          <div style={{ marginTop: 4, fontSize: 11.5, color: "var(--faint)" }}>
            UW Studio kaynağı açık, ticari olmayan kullanıma ücretsiz bir geliştirme aracıdır (PolyForm Noncommercial); Warband dosyalarınız bilgisayarınızda kalır.
          </div>
        </div>
      </div>
    </div>
  );
}
