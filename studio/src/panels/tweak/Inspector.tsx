import { useState } from "react";
import { copyToClipboard } from "../../components/ContextMenu";
import {
  categoryLabel,
  formatKitSite,
  isEditable,
  isSettingChanged,
  kindLabel,
  sampleCalculation,
  sectionLabel,
  templateBlocker,
  unitSuffix,
  uwFormLabel,
  type GridValues,
  type Setting,
  type TemplateMeta,
  type TweakLoadOk,
} from "./model";
import { SafetyBadge } from "./Row";

export interface InspectorProps {
  setting: Setting | null;
  load: TweakLoadOk;
  values: GridValues;
  templates: TemplateMeta[];
  onReset(): void;
  onConflict(id: string): void;
  onOpenSite(file: string, line: number): void;
  onOpenTarget(): void;
}

export default function Inspector({
  setting,
  load,
  values,
  templates,
  onReset,
  onConflict,
  onOpenSite,
  onOpenTarget,
}: InspectorProps) {
  const [copied, setCopied] = useState<string | null>(null);

  if (!setting) {
    return (
      <aside className="tweak-inspector" aria-label="Seçili ayar">
        <div className="tweak-inspector-empty">
          <div className="tweak-inspector-empty-title">Seçili ayar yok</div>
          <div className="tweak-muted">
            Listeden bir satır seçin; açıklama, kit kanıtı, formül ve çakışmalar burada görünür.
          </div>
        </div>
      </aside>
    );
  }

  const editable = isEditable(setting);
  const changed = isSettingChanged(setting, values);
  const template = setting.uw_template
    ? templates.find((t) => t.name === setting.uw_template) ?? null
    : null;
  const blocker = editable ? templateBlocker(setting, templates, load) : null;
  const current = editable ? values[setting.id] ?? setting.default ?? null : setting.default;
  const unit = unitSuffix(setting.kind);

  const copy = async (label: string, text: string) => {
    const ok = await copyToClipboard(text);
    setCopied(ok ? label : null);
    if (ok) window.setTimeout(() => setCopied(null), 1400);
  };

  return (
    <aside className="tweak-inspector" aria-label="Seçili ayar">
      <div className="tweak-inspector-head">
        <div className="tweak-inspector-title">{setting.title_tr}</div>
        <div className="tweak-inspector-id-row">
          <code className="tweak-code-id">{setting.id}</code>
          <button
            type="button"
            className="tweak-icon-btn"
            title="Kimliği kopyala"
            aria-label="Ayar kimliğini kopyala"
            onClick={() => void copy("id", setting.id)}
          >
            {copied === "id" ? "✓" : "⧉"}
          </button>
        </div>
        <div className="tweak-badges-row">
          <SafetyBadge safety={setting.safety} />
          <span
            className={`tweak-pill ${setting.verified === "unverified" ? "muted" : "ok"}`}
            title="Kit 1.171 kaynağına göre doğrulama durumu"
          >
            {setting.verified === "kit_line"
              ? "kit satırı doğrulandı"
              : setting.verified === "catalog_mismatch"
                ? "katalog farkı — kit esas"
                : "doğrulanmamış"}
          </span>
          <span className="tweak-pill">{kindLabel(setting.kind)}</span>
          {changed && <span className="tweak-pill warn">taslakta değişti</span>}
        </div>
      </div>

      <div className="tweak-inspector-body">
        {(setting.desc_tr || setting.effect_tr) && (
          <section className="tweak-section">
            <div className="tweak-section-title">Ne yapar</div>
            <p className="tweak-para">{setting.desc_tr || setting.effect_tr}</p>
            {setting.effect_tr && setting.effect_tr !== setting.desc_tr && (
              <p className="tweak-para tweak-muted">{setting.effect_tr}</p>
            )}
          </section>
        )}

        {(setting.verified === "catalog_mismatch" || setting.catalog_note) && (
          <div className="tweak-callout warn" role="note">
            <strong>Katalog farkı:</strong> TweakMB-Reborn 1.174:{" "}
            <code>{setting.catalog_default}</code> · kit 1.171:{" "}
            <code>{setting.default ?? "—"}</code> — kit esas alındı.
            {setting.catalog_note && <div className="tweak-callout-sub">{setting.catalog_note}</div>}
          </div>
        )}

        <section className="tweak-section uw-dev">
          <div className="tweak-section-title">Ayar bilgisi</div>
          <dl className="tweak-props">
            <dt>Kategori</dt>
            <dd>
              {categoryLabel(setting.category)} › {sectionLabel(setting.section)}
            </dd>
            <dt>Varsayılan</dt>
            <dd>
              {setting.default !== null ? `${setting.default}${unit}` : "—"}{" "}
              <span className="tweak-muted">(kit 1.171)</span>
            </dd>
            <dt>Katalog</dt>
            <dd>
              {setting.catalog_default || "—"}{" "}
              <span className="tweak-muted">(TweakMB-Reborn 1.174)</span>
            </dd>
            <dt>Şimdiki</dt>
            <dd>
              {current !== null ? `${current}${unit}` : "—"}{" "}
              {editable ? <span className="tweak-muted">(taslak)</span> : <span className="tweak-muted">(salt okunur)</span>}
            </dd>
            <dt>Aralık</dt>
            <dd>
              {setting.range
                ? `${setting.range.min}…${setting.range.max} · adım ${setting.range.step}`
                : "—"}{" "}
              {setting.safety_reason && (
                <span className="tweak-muted">· {setting.safety_reason}</span>
              )}
            </dd>
            <dt>Tür / birim</dt>
            <dd>{kindLabel(setting.kind)}</dd>
            <dt>Örnek hesap</dt>
            <dd>{sampleCalculation(setting, current)}</dd>
            <dt>UW biçimi</dt>
            <dd>{uwFormLabel(setting.uw_form)}</dd>
          </dl>
        </section>

        <section className="tweak-section uw-dev">
          <div className="tweak-section-title">Kit kanıtı</div>
          {setting.kit_target && (
            <div className="tweak-kv">
              <span className="tweak-muted">Hedef</span>
              <code className="tweak-code-inline">{setting.kit_target}</code>
            </div>
          )}
          {setting.kit_sites.length > 0 ? (
            <ul className="tweak-site-list">
              {setting.kit_sites.map((site) => {
                const parsed = formatKitSite(site);
                const available = parsed !== null && load.kitDir !== null;
                return (
                  <li key={site}>
                    <button
                      type="button"
                      className="tweak-link-btn"
                      disabled={!available}
                      title={
                        parsed && load.kitDir
                          ? `Editörde aç: ${load.kitDir}/${parsed.file}:${parsed.line}`
                          : "Kit klasörü bulunamadı"
                      }
                      onClick={() => {
                        if (parsed) onOpenSite(parsed.file, parsed.line);
                      }}
                    >
                      {site}
                    </button>
                  </li>
                );
              })}
            </ul>
          ) : (
            <div className="tweak-muted">Kit satırı kanıtı yok (doğrulanmamış kayıt).</div>
          )}
          {load.kitStatus !== "ok" && (
            <div className="tweak-callout subtle">
              {load.kitStatus === "missing"
                ? "Kit klasörü (Module_system 1.171) bulunamadı; kanıt satırları açılamaz."
                : "Kit sürümü değişmiş görünüyor; şablonlar yeniden doğrulanmalı."}
            </div>
          )}
        </section>

        <section className="tweak-section uw-dev">
          <div className="tweak-section-title">UW nasıl yazılır</div>
          {editable ? (
            blocker ? (
              <div className="tweak-callout warn">
                <strong>Yazılamaz:</strong> {blocker}
                {template && (
                  <div className="tweak-callout-sub">
                    Şablon: <code>{template.name}</code> ·{" "}
                    {template.status === "enabled" ? "etkin" : "devre dışı"}
                  </div>
                )}
              </div>
            ) : template ? (
              <>
                <div className="tweak-callout ok">
                  <strong>Yazılabilir:</strong> <code>{template.name}</code> ·{" "}
                  {uwFormLabel(template.uwForm)} · kit {template.kitSpan}
                </div>
                <pre className="tweak-template-body" tabIndex={0} aria-label="Şablon gövdesi">
                  {template.body.trim()}
                </pre>
              </>
            ) : (
              <div className="tweak-callout subtle">
                Bu ayar kit satırında doğrulandı (G) ve taslakta düzenlenebilir; ancak henüz elle
                doğrulanmış UW şablonu yok. Şablon yazılana kadar <strong>Uygula</strong> bu ayarı
                yazmaz (fail-closed).
              </div>
            )
          ) : (
            <div className="tweak-callout subtle">
              {setting.safety === "R"
                ? "Riskli (R): otomatik gövde yok — salt okunur bilgi. Birden çok yer, dev gövde veya 1.174–1.171 farkı nedeniyle bu sürümde düzenlenemez."
                : "Değiştirilemez (D): kitte karşılığı yok / WFAS kaydı — salt okunur bilgi olarak gösterilir."}
            </div>
          )}
        </section>

        <section className="tweak-section uw-dev">
          <div className="tweak-section-title">
            Çakışmalar {setting.conflicts.length > 0 ? `(${setting.conflicts.length})` : ""}
          </div>
          {setting.conflicts.length > 0 ? (
            <>
              <div className="tweak-muted">Aynı hedefi / gövdeyi paylaşan ayarlar birlikte yazılır:</div>
              <div className="tweak-conflict-list">
                {setting.conflicts.map((id) => (
                  <button
                    key={id}
                    type="button"
                    className="tweak-chip-btn"
                    title={`Bu ayara git: ${id}`}
                    onClick={() => onConflict(id)}
                  >
                    {id}
                  </button>
                ))}
              </div>
            </>
          ) : (
            <div className="tweak-muted">Bu ayarın çakışma listesi yok.</div>
          )}
        </section>

        <section className="tweak-section">
          <div className="tweak-section-title">Oyun testi</div>
          <p className="tweak-para">{setting.test_tr || "Bu ayar için önerilen test adımı yazılmamış."}</p>
          <p className="tweak-para tweak-muted">
            Kayıt etkisi: sessiz (override yeni slot/global açmaz) — eski kayıtta davranış oyun
            deneyiyle doğrulanmalıdır.
          </p>
        </section>
      </div>

      <div className="tweak-inspector-foot">
        <button
          type="button"
          className="tweak-btn"
          disabled={!load.target.exists}
          title={
            load.target.exists
              ? `${load.target.rel} dosyasını editörde aç`
              : `${load.target.rel} henüz yazılmadı; önce Uygula`
          }
          onClick={onOpenTarget}
        >
          Kodu Aç
        </button>
        <button
          type="button"
          className="tweak-btn"
          disabled={!editable || !changed}
          title={
            !editable
              ? "Salt okunur ayar sıfırlanamaz"
              : !changed
                ? "Bu ayar zaten varsayılanda"
                : "Taslaktaki değeri kit varsayılanına çek (yazmak için Uygula)"
          }
          onClick={onReset}
        >
          Bu ayarı sıfırla
        </button>
      </div>
    </aside>
  );
}
