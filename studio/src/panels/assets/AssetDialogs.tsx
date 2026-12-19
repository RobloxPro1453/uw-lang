// Small modal dialogs for Asset Atelier writes: backups/restore, new BRF,
// new/duplicate/override object, rename prompt and raster -> DDS.

import { useEffect, useMemo, useState, type CSSProperties, type ReactNode } from "react";
import { AlertTriangle, X } from "lucide-react";
import { api, dialogs, type AssetBackupEntry, type BrfEditOp, type BrfObjectKind } from "../../api";
import { Btn, LoadMore, SectionTitle, inputStyle, usePager } from "./uiBits";
import { OBJECT_KINDS, TEXTURE_FORMATS, textureFormatWithMips } from "./editModel";
import { basenameOf, joinWorkspace } from "./AssetEditContext";
import { formatBytes } from "./imagePreview";
import type { AssetGraph } from "./types";

const overlayStyle: CSSProperties = {
  position: "fixed",
  inset: 0,
  zIndex: 2000,
  background: "rgba(0,0,0,0.45)",
  display: "grid",
  placeItems: "center",
  padding: 16,
};

function Modal({
  title,
  onClose,
  width = 460,
  children,
}: {
  title: string;
  onClose: () => void;
  width?: number;
  children: ReactNode;
}) {
  return (
    <div style={overlayStyle} role="dialog" aria-modal="true" aria-label={title} onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div style={{ width: "100%", maxWidth: width, maxHeight: "86vh", display: "flex", flexDirection: "column", background: "var(--surface-subtle)", border: "1px solid var(--widget-border)", borderRadius: 4, boxShadow: "0 10px 40px rgba(0,0,0,0.4)" }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "8px 12px", borderBottom: "1px solid var(--border)", flexShrink: 0 }}>
          <span style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)", flex: 1 }}>{title}</span>
          <button type="button" aria-label="Kapat" title="Kapat" onClick={onClose} style={{ border: "none", background: "transparent", color: "var(--muted)", cursor: "pointer", display: "inline-flex", padding: 2 }}>
            <X size={14} />
          </button>
        </div>
        <div style={{ padding: "10px 12px", overflow: "auto", minHeight: 0 }}>{children}</div>
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Backups & restore
// ---------------------------------------------------------------------------

export function BackupsDialog({
  workspace,
  backups,
  onRefresh,
  onRestore,
  onClose,
  busy,
}: {
  workspace: string;
  backups: AssetBackupEntry[];
  onRefresh: () => Promise<void>;
  onRestore: (id: string) => Promise<boolean>;
  onClose: () => void;
  busy: boolean;
}) {
  useEffect(() => {
    void onRefresh();
  }, [onRefresh]);
  const pager = usePager(backups, 20, `${backups.length}`);
  const [error, setError] = useState<string | null>(null);
  const restore = async (entry: AssetBackupEntry) => {
    setError(null);
    const ok = await dialogs.confirm(
      `${entry.originalRel} dosyası ${entry.createdAt} tarihli yedeğe döndürülecek.\nMevcut hâl önce "pre_restore" yedeği olarak saklanır, yazım atomik ve doğrulamalıdır.\n\nDevam edilsin mi?`,
      "Yedekten geri yükle",
    );
    if (!ok) return;
    const done = await onRestore(entry.id);
    if (!done) setError("Geri yükleme başarısız; ayrıntı konsolda.");
  };
  return (
    <Modal title="Varlık yedekleri (.uw-studio/backups/varlik/)" onClose={onClose} width={640}>
      <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.5, marginBottom: 8 }}>
        Her dosya için son 20 yedek saklanır (<span className="mono">varlik/manifest.json</span>). Geri yükleme mevcut içeriği önce{" "}
        <span className="mono">pre_restore</span> yedeğine alır. Çalışma alanı: <span className="mono">{workspace}</span>
      </div>
      <div style={{ display: "flex", gap: 6, marginBottom: 8 }}>
        <Btn onClick={() => void onRefresh()} disabled={busy}>Yenile</Btn>
        <span style={{ flex: 1 }} />
        <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", alignSelf: "center" }}>{backups.length} yedek</span>
      </div>
      {backups.length === 0 ? (
        <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", padding: "10px 2px" }}>Henüz yedek yok. İlk kayıt yedek oluşturur.</div>
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          {pager.visible.map((b) => (
            <div key={b.id} style={{ display: "flex", alignItems: "center", gap: 8, padding: "5px 7px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", fontSize: "var(--fs-sm)" }}>
              <div style={{ flex: 1, minWidth: 0 }}>
                <div className="mono" style={{ color: "var(--text)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={b.id}>{b.originalRel}</div>
                <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={b.id}>
                  {b.createdAt} · {b.kind} · {b.reason} · {formatBytes(b.bytes)} · sha {b.sha256.slice(0, 10)}…
                </div>
              </div>
              <Btn primary disabled={busy} onClick={() => void restore(b)} title="Bu yedeği geri yükle (önce mevcut hâl yedeklenir)">Geri yükle</Btn>
            </div>
          ))}
          <LoadMore remaining={pager.remaining} onMore={pager.loadMore} label="Devamı" />
        </div>
      )}
      {error && <div role="alert" style={{ marginTop: 8, fontSize: "var(--fs-sm)", color: "var(--error)" }}>{error}</div>}
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Text prompt (rename / duplicate / copy file)
// ---------------------------------------------------------------------------

export function TextPromptDialog({
  title,
  label,
  initial,
  confirmLabel = "Uygula",
  hint,
  validate,
  onConfirm,
  onClose,
}: {
  title: string;
  label: string;
  initial: string;
  confirmLabel?: string;
  hint?: string;
  validate?: (value: string) => string | null;
  onConfirm: (value: string) => void | Promise<void>;
  onClose: () => void;
}) {
  const [value, setValue] = useState(initial);
  const [error, setError] = useState<string | null>(null);
  const [work, setWork] = useState(false);
  const submit = async () => {
    const v = value.trim();
    const problem = validate?.(v) ?? (v ? null : "Değer boş olamaz.");
    if (problem) {
      setError(problem);
      return;
    }
    setWork(true);
    setError(null);
    try {
      await onConfirm(v);
      onClose();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setWork(false);
    }
  };
  return (
    <Modal title={title} onClose={onClose} width={420}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          {label}
          <input autoFocus value={value} onChange={(e) => setValue(e.target.value)} style={{ ...inputStyle, width: "100%" }} />
        </label>
        {hint && <div style={{ marginTop: 6, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.45 }}>{hint}</div>}
        {error && <div role="alert" style={{ marginTop: 8, fontSize: "var(--fs-sm)", color: "var(--error)" }}>{error}</div>}
        <div style={{ display: "flex", gap: 6, justifyContent: "flex-end", marginTop: 12 }}>
          <Btn onClick={onClose}>Vazgeç</Btn>
          <Btn primary disabled={work}>{work ? "Uygulanıyor…" : confirmLabel}</Btn>
        </div>
      </form>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// New BRF file
// ---------------------------------------------------------------------------

export function NewBrfDialog({
  workspace,
  graph,
  onCreate,
  onClose,
}: {
  workspace: string;
  graph: AssetGraph;
  onCreate: (relOrAbs: string, templatePath: string | null) => Promise<boolean>;
  onClose: () => void;
}) {
  const [rel, setRel] = useState("Resource/yeni.brf");
  const [template, setTemplate] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [work, setWork] = useState(false);
  const brfs = useMemo(() => graph.nodes.filter((n) => n.kind === "brf" && n.path), [graph]);
  const submit = async () => {
    const r = rel.trim().replace(/\\/g, "/");
    if (!r) { setError("Dosya yolu boş olamaz."); return; }
    if (!/\.brf$/i.test(r)) { setError("Dosya adı .brf ile bitmeli."); return; }
    if (/^([a-zA-Z]:|\/)/.test(r)) { setError("Çalışma alanına göreli bir yol yazın (ör. Resource/yeni.brf)."); return; }
    if (/Module_system 1\.171/i.test(r) || /(^|\/)\.uw-studio(\/|$)/i.test(r)) { setError("Bu klasöre yazılamaz."); return; }
    setWork(true);
    setError(null);
    try {
      const ok = await onCreate(r, template || null);
      if (!ok) setError("Dosya oluşturulamadı; ayrıntı konsolda / durum çubuğunda.");
      else onClose();
    } finally {
      setWork(false);
    }
  };
  return (
    <Modal title="Yeni BRF dosyası" onClose={onClose} width={480}>
      <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.5, marginBottom: 8 }}>
        Yeni dosya çalışma alanı içinde atomik oluşturulur (boş Warband belgesi ya da seçili BRF'nin birebir kopyası). Var olan dosyanın üzerine yazmaz.
      </div>
      <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
        Çalışma alanına göreli yol
        <input value={rel} onChange={(e) => setRel(e.target.value)} style={{ ...inputStyle, width: "100%" }} placeholder="Resource/yeni.brf" />
      </label>
      <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)", marginTop: 8 }}>
        Şablon (isteğe bağlı)
        <select value={template} onChange={(e) => setTemplate(e.target.value)} style={{ ...inputStyle, width: "100%" }}>
          <option value="">Boş Warband belgesi (rfver 1 + end)</option>
          {brfs.map((b) => (
            <option key={b.id} value={b.path ?? ""}>{b.scope}</option>
          ))}
        </select>
      </label>
      <div style={{ marginTop: 8, fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
        Hedef: <span className="mono">{joinWorkspace(workspace, rel || "Resource/yeni.brf")}</span>
      </div>
      {error && <div role="alert" style={{ marginTop: 8, fontSize: "var(--fs-sm)", color: "var(--error)" }}>{error}</div>}
      <div style={{ display: "flex", gap: 6, justifyContent: "flex-end", marginTop: 12 }}>
        <Btn onClick={onClose}>Vazgeç</Btn>
        <Btn primary disabled={work} onClick={() => void submit()}>{work ? "Oluşturuluyor…" : "Oluştur"}</Btn>
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Add / duplicate / override object
// ---------------------------------------------------------------------------

export interface NewObjectDefaults {
  kind: BrfObjectKind;
  name?: string;
  shader?: string;
  fromPath?: string | null;
  fromName?: string | null;
  forceCopy?: boolean;
}

export function NewObjectDialog({
  graph,
  targetBrfPath,
  defaults,
  existingNames,
  onApply,
  onClose,
}: {
  graph: AssetGraph;
  targetBrfPath: string;
  defaults: NewObjectDefaults;
  existingNames: string[];
  onApply: (op: BrfEditOp, label: string) => Promise<boolean>;
  onClose: () => void;
}) {
  const [mode, setMode] = useState<"blank" | "copy">(defaults.forceCopy || (defaults.fromPath && defaults.fromName) ? "copy" : "blank");
  const [kind, setKind] = useState<BrfObjectKind>(defaults.kind);
  const [name, setName] = useState(defaults.name ?? "");
  const [shader, setShader] = useState(defaults.shader ?? "");
  const [flagsText, setFlagsText] = useState("0x0");
  const [diffuseA, setDiffuseA] = useState("none");
  const [sourcePath, setSourcePath] = useState(defaults.fromPath ?? "");
  const [sourceName, setSourceName] = useState(defaults.fromName ?? "");
  const [error, setError] = useState<string | null>(null);
  const [work, setWork] = useState(false);

  const brfs = useMemo(() => graph.nodes.filter((n) => n.kind === "brf" && n.path), [graph]);
  const shaderNames = useMemo(() => {
    const s = new Set<string>();
    for (const n of graph.nodes) if (n.kind === "shader") s.add(n.name);
    return [...s].sort();
  }, [graph]);
  const textureNames = useMemo(() => {
    const s = new Set<string>();
    for (const n of graph.nodes) if (n.kind === "textureFile") s.add(n.name);
    return [...s].sort();
  }, [graph]);
  const sourceObjects = useMemo(() => {
    if (!sourcePath) return [];
    const srcNode = graph.nodes.find((n) => n.kind === "brf" && n.path === sourcePath);
    const scope = srcNode?.scope;
    const kindMap: Record<BrfObjectKind, string> = {
      mesh: "mesh",
      material: "material",
      texture: "textureRef",
      shader: "shader",
      skeleton: "skeleton",
      animation: "animation",
      body: "body",
    };
    return graph.nodes
      .filter((n) => n.scope === scope && n.kind === kindMap[kind])
      .map((n) => n.name)
      .sort();
  }, [graph, sourcePath, kind]);

  const isCopy = mode === "copy";
  const needsTemplate = kind === "skeleton" || kind === "animation" || kind === "body";

  useEffect(() => {
    if (needsTemplate) setMode("copy");
  }, [needsTemplate]);

  const submit = async () => {
    const n = name.trim();
    if (!n) { setError("Ad boş olamaz."); return; }
    if (existingNames.includes(n)) { setError(`Bu BRF'de "${n}" zaten var; farklı bir ad seçin ya da önce silin.`); return; }
    const sp = isCopy ? (sourcePath || defaults.fromPath || "") : "";
    const sn = isCopy ? sourceName.trim() : "";
    if (isCopy && (!sp || !sn)) { setError("Kopyalama için kaynak BRF ve kaynak nesne seçin."); return; }
    let op: BrfEditOp;
    if (isCopy) {
      op = { op: "addObject", kind, name: n, fromPath: sp, fromName: sn };
    } else {
      const flagsTrim = flagsText.trim();
      let flags: number | null = 0;
      if (flagsTrim && flagsTrim !== "0") {
        const parsed = /^0x[0-9a-f]+$/i.test(flagsTrim) ? Number.parseInt(flagsTrim.slice(2), 16) : /^[0-9]+$/.test(flagsTrim) ? Number.parseInt(flagsTrim, 10) : NaN;
        if (!Number.isFinite(parsed) || parsed < 0 || parsed > 0xffffffff) { setError("Bayrak değeri geçersiz (0x20 veya ondalık)."); return; }
        flags = parsed >>> 0;
      }
      if (kind === "material") {
        if (!shader.trim()) { setError("Yeni materyal için shader adı gerekli."); return; }
        op = { op: "addObject", kind: "material", name: n, shader: shader.trim(), flags, diffuseA: diffuseA.trim() || "none" };
      } else if (kind === "texture") {
        op = { op: "addObject", kind: "texture", name: n, flags };
      } else if (kind === "shader") {
        op = { op: "addObject", kind: "shader", name: n, flags };
      } else if (kind === "mesh") {
        if (!shader.trim()) { setError("Yeni boş mesh için malzeme adı gerekli (ya da kopyalama kullanın)."); return; }
        op = { op: "addObject", kind: "mesh", name: n, shader: shader.trim(), flags };
      } else {
        setError("Bu tür yalnız şablon kopyasıyla eklenebilir.");
        return;
      }
    }
    setWork(true);
    setError(null);
    try {
      const label = isCopy ? `Kopyala/override: ${kind} ${n}` : `Yeni ${kind}: ${n}`;
      const ok = await onApply(op, label);
      if (!ok) setError("Taslağa eklenemedi; ayrıntı konsolda.");
      else onClose();
    } finally {
      setWork(false);
    }
  };

  return (
    <Modal title={`Nesne ekle / kopyala — ${basenameOf(targetBrfPath)}`} onClose={onClose} width={540}>
      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          Tür
          <select value={kind} onChange={(e) => setKind(e.target.value as BrfObjectKind)} style={{ ...inputStyle, width: "100%" }}>
            {OBJECT_KINDS.map((k) => (
              <option key={k} value={k}>{k}</option>
            ))}
          </select>
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          Kaynak
          <select value={mode} onChange={(e) => setMode(e.target.value as "blank" | "copy")} style={{ ...inputStyle, width: "100%" }} disabled={needsTemplate}>
            <option value="blank">Boş yeni nesne</option>
            <option value="copy">Başka BRF'den kopyala (override)</option>
          </select>
        </label>
      </div>
      {isCopy && (
        <div style={{ marginTop: 8, padding: "6px 8px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)" }}>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
            <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              Kaynak BRF
              <select
                value={sourcePath}
                onChange={(e) => {
                  setSourcePath(e.target.value);
                  setSourceName("");
                  const srcNode = graph.nodes.find((n) => n.kind === "brf" && n.path === e.target.value);
                  if (srcNode) setName("");
                }}
                style={{ ...inputStyle, width: "100%" }}
              >
                <option value="">Seçin…</option>
                {brfs.map((b) => (
                  <option key={b.id} value={b.path ?? ""}>{b.scope}</option>
                ))}
              </select>
            </label>
            <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              Kaynak nesne
              <select
                value={sourceName}
                onChange={(e) => {
                  setSourceName(e.target.value);
                  if (e.target.value) setName((prev) => prev || e.target.value);
                }}
                style={{ ...inputStyle, width: "100%" }}
              >
                <option value="">Seçin…</option>
                {sourceObjects.slice(0, 400).map((n) => (
                  <option key={n} value={n}>{n}</option>
                ))}
              </select>
              {sourceObjects.length > 400 && <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>İlk 400 nesne listelendi; adı yazıp aşağıdan da girebilirsiniz.</span>}
            </label>
          </div>
          <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)", marginTop: 6 }}>
            Kaynak nesne adı (elle)
            <input value={sourceName} onChange={(e) => setSourceName(e.target.value)} style={{ ...inputStyle, width: "100%" }} placeholder="ör. native_mat" />
          </label>
          <div style={{ marginTop: 4, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.45 }}>
            Kaynak nesnenin tüm alanları hedef BRF'ye kopyalanır. Hedefte aynı ad yoksa aynı adla eklemek, kayıtlarda "override" gibi davranır.
          </div>
        </div>
      )}
      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8, marginTop: 8 }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          Ad
          <input autoFocus value={name} onChange={(e) => setName(e.target.value)} style={{ ...inputStyle, width: "100%" }} placeholder="benzersiz_ad" />
        </label>
        {!isCopy && (
          <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
            Bayraklar (hex)
            <input value={flagsText} onChange={(e) => setFlagsText(e.target.value)} style={{ ...inputStyle, width: "100%" }} placeholder="0x0" />
          </label>
        )}
      </div>
      {!isCopy && (kind === "material" || kind === "mesh") && (
        <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)", marginTop: 8 }}>
          {kind === "material" ? "Shader (mevcut listeden)" : "Malzeme adı"}
          <input list="asset-new-shader-list" value={shader} onChange={(e) => setShader(e.target.value)} style={{ ...inputStyle, width: "100%" }} />
          <datalist id="asset-new-shader-list">
            {shaderNames.slice(0, 200).map((s) => (
              <option key={s} value={s} />
            ))}
          </datalist>
        </label>
      )}
      {!isCopy && kind === "material" && (
        <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)", marginTop: 8 }}>
          diffuseA (boş = none)
          <input list="asset-new-tex-list" value={diffuseA} onChange={(e) => setDiffuseA(e.target.value)} style={{ ...inputStyle, width: "100%" }} />
          <datalist id="asset-new-tex-list">
            {textureNames.slice(0, 200).map((s) => (
              <option key={s} value={s} />
            ))}
          </datalist>
        </label>
      )}
      {error && <div role="alert" style={{ marginTop: 8, fontSize: "var(--fs-sm)", color: "var(--error)" }}>{error}</div>}
      <div style={{ display: "flex", gap: 6, justifyContent: "flex-end", marginTop: 12 }}>
        <Btn onClick={onClose}>Vazgeç</Btn>
        <Btn primary disabled={work} onClick={() => void submit()}>{work ? "Ekleniyor…" : "Taslağa ekle"}</Btn>
      </div>
      <div style={{ marginTop: 8, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.45 }}>
        Eklenen nesne kutucuğa (taslak) girer; dosyaya yazmak için Kaydet (Ctrl+S). Kayıt öncesi doğrulama, yedek ve atomik yazım zorunludur.
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Raster -> DDS dialog
// ---------------------------------------------------------------------------

export function RasterToDdsDialog({
  workspace,
  defaultDir,
  onSave,
  onClose,
}: {
  workspace: string;
  defaultDir: string;
  onSave: (path: string, pngDataUrl: string, format: string) => Promise<boolean>;
  onClose: () => void;
}) {
  const [src, setSrc] = useState("");
  const [targetRel, setTargetRel] = useState(`${defaultDir}/yeni_doku.dds`);
  const [format, setFormat] = useState(TEXTURE_FORMATS[0]?.id ?? "dds:dxt1");
  const [mips, setMips] = useState(true);
  const [info, setInfo] = useState<{ width: number; height: number } | null>(null);
  const [preview, setPreview] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [work, setWork] = useState(false);

  const pickSource = async () => {
    setError(null);
    try {
      const chosen = await dialogs.pickFile("Kaynak görsel", [
        { name: "Görseller", extensions: ["png", "jpg", "jpeg", "bmp", "tga", "dds"] },
      ]);
      if (!chosen) return;
      setSrc(chosen);
      const url = await api.imageToPngDataUrl(chosen);
      setPreview(url);
      const img = new Image();
      img.onload = () => setInfo({ width: img.naturalWidth, height: img.naturalHeight });
      img.src = url;
      const stem = basenameOf(chosen).replace(/\.[^.]+$/, "").replace(/[^a-zA-Z0-9_.-]+/g, "_") || "doku";
      setTargetRel(`${defaultDir}/${stem}.dds`);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const submit = async () => {
    if (!src || !preview) { setError("Önce kaynak görsel seçin."); return; }
    const rel = targetRel.trim().replace(/\\/g, "/");
    if (!/\.dds$/i.test(rel)) { setError("Hedef .dds ile bitmeli."); return; }
    if (/^([a-zA-Z]:|\/)/.test(rel)) { setError("Hedef çalışma alanına göreli olmalı."); return; }
    if (/Module_system 1\.171/i.test(rel) || /(^|\/)\.uw-studio(\/|$)/i.test(rel)) { setError("Bu klasöre yazılamaz."); return; }
    setWork(true);
    setError(null);
    try {
      const ok = await onSave(joinWorkspace(workspace, rel), preview, textureFormatWithMips(format, mips));
      if (!ok) setError("Dönüştürme/kayıt başarısız; ayrıntı konsolda.");
      else onClose();
    } finally {
      setWork(false);
    }
  };

  return (
    <Modal title="Görsel → DDS" onClose={onClose} width={500}>
      <div style={{ display: "flex", gap: 8, alignItems: "center", marginBottom: 8 }}>
        <Btn onClick={() => void pickSource()} primary={!src}>{src ? "Kaynağı değiştir" : "Kaynak görsel seç…"}</Btn>
        <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={src}>{src || "PNG / JPG / BMP / TGA / DDS"}</span>
      </div>
      {preview && (
        <div style={{ height: 110, display: "grid", placeItems: "center", background: "repeating-conic-gradient(var(--surface) 0% 25%, var(--bg) 0% 50%) 50% / 12px 12px", border: "1px solid var(--border)", borderRadius: 2, marginBottom: 8 }}>
          <img src={preview} alt="Kaynak önizleme" style={{ maxWidth: "100%", maxHeight: 106, objectFit: "contain", imageRendering: "pixelated" }} />
        </div>
      )}
      <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
        Hedef (çalışma alanına göreli)
        <input value={targetRel} onChange={(e) => setTargetRel(e.target.value)} style={{ ...inputStyle, width: "100%" }} />
      </label>
      <div style={{ display: "grid", gridTemplateColumns: "1fr auto", gap: 8, alignItems: "end", marginTop: 8 }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 3, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          Biçim
          <select value={format} onChange={(e) => setFormat(e.target.value as typeof format)} style={{ ...inputStyle, width: "100%" }}>
            {TEXTURE_FORMATS.map((f) => (
              <option key={f.id} value={f.id}>{f.label}</option>
            ))}
          </select>
        </label>
        <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)", color: "var(--muted)", paddingBottom: 4 }}>
          <input type="checkbox" checked={mips} onChange={(e) => setMips(e.target.checked)} /> Tam mip zinciri
        </label>
      </div>
      <div style={{ marginTop: 6, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.5 }}>
        {info ? `${info.width}×${info.height} → ${format}${mips ? " + mip" : " (tek mip)"} · ` : ""}
        {TEXTURE_FORMATS.find((f) => f.id === format)?.note}
      </div>
      <div style={{ marginTop: 6, fontSize: "var(--fs-xs)", color: "var(--muted)", lineHeight: 1.5 }}>
        Hedef çalışma alanı içinde atomik yazılır; dosya varsa SHA-256 parmak izi denetlenir, yedeklenir ve hedef yalnız açıkça izin verilmişse ezilir. Var olan dosyayı hedeflemek için önce silin ya da farklı ad seçin.
      </div>
      {error && <div role="alert" style={{ marginTop: 8, fontSize: "var(--fs-sm)", color: "var(--error)" }}>{error}</div>}
      <div style={{ display: "flex", gap: 6, justifyContent: "flex-end", marginTop: 12 }}>
        <Btn onClick={onClose}>Vazgeç</Btn>
        <Btn primary disabled={work || !src} onClick={() => void submit()}>{work ? "Dönüştürülüyor…" : "DDS oluştur"}</Btn>
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Confirm delete
// ---------------------------------------------------------------------------

export function useConfirmDelete() {
  return async (message: string) => dialogs.confirm(message, "Silme onayı");
}

export const DialogSectionTitle = SectionTitle;
export const warningIcon = AlertTriangle;
