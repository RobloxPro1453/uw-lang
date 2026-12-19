// Story Atelier - menu forms: header/text/flags/background for project and
// Native menus, option editor, new option, new menu wizard and the shared
// backup list/restore section.

import { useEffect, useId, useState } from "react";
import type { CSSProperties, KeyboardEvent } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import {
  ArrowDown,
  ArrowUp,
  Copy,
  EyeOff,
  History,
  Plus,
  RotateCcw,
  Save,
  Trash2,
  X,
} from "lucide-react";
import { inTauri } from "../../api";
import {
  errorBoxStyle,
  fieldInputStyle,
  fieldLabelStyle,
  fmtTimestamp,
  isIdent,
  meshDisplayName,
  MNFlAG_HELP,
  monoInputStyle,
  noteStyle,
  sectionTitleStyle,
  storyApi,
  warningBoxStyle,
  type MenuEntry,
  type MenuOptionRow,
  type SaveFn,
  type StoryBackupEntry,
  type StoryEdit,
} from "./story";

const MNF_OPTIONS = [
  "mnf.join_battle",
  "mnf.auto_enter",
  "mnf.enable_hot_keys",
  "mnf.disable_all_keys",
  "mnf.scale_picture",
];

function onCtrlEnter(e: KeyboardEvent, submit: () => void) {
  if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
    e.preventDefault();
    e.stopPropagation();
    submit();
  }
}

async function confirmPlain(message: string): Promise<boolean> {
  if (!inTauri) return window.confirm(message);
  try {
    return await ask(message, { title: "Hikâye Atölyesi", kind: "warning" });
  } catch {
    return false;
  }
}

export function MeshPicker(props: {
  value: string;
  onChange: (v: string) => void;
  meshes: string[] | null;
  label?: string;
}) {
  const { value, onChange, meshes, label } = props;
  const listId = useId();
  const clean = meshDisplayName(value.trim());
  const missing = meshes !== null && clean.length > 0 && !meshes.some((m) => meshDisplayName(m) === clean);
  return (
    <div>
      <label style={fieldLabelStyle}>{label ?? "Arka plan mesh'i (mesh.<ad>)"}</label>
      <input
        value={value}
        onChange={(e) => onChange(e.target.value)}
        list={listId}
        className="mono"
        style={monoInputStyle}
        placeholder="ör. pic_camp (boş = kaldır)"
        aria-label="Arka plan mesh adı"
      />
      <datalist id={listId}>
        {(meshes ?? []).map((m) => (
          <option key={m} value={m} />
        ))}
      </datalist>
      <div style={noteStyle}>
        {meshes === null
          ? "Mesh listesi yükleniyor… (kit/BRF)"
          : missing
            ? `⚠ Bu mesh proje/kit atlasında çözülemedi: mesh.${clean}. Yazılırsa oyun "get_object failed for mesh" uyarısı basabilir.`
            : `${meshes.length} mesh arasında aranabilir. Gerçek arka planı set_background_mesh çizer; mesh_name alanı kullanılmaz.`}
      </div>
    </div>
  );
}

function FlagsEditor(props: {
  flags: Set<string>;
  onToggle: (flag: string) => void;
  color: string;
  onColor: (c: string) => void;
}) {
  const { flags, onToggle, color, onColor } = props;
  return (
    <div>
      <label style={fieldLabelStyle}>Bayraklar (<span className="mono">mnf.*</span>)</label>
      <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
        {MNF_OPTIONS.map((f) => (
          <label key={f} title={MNFlAG_HELP[f] ?? ""} style={{ display: "flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)", color: "var(--text)" }}>
            <input type="checkbox" checked={flags.has(f)} onChange={() => onToggle(f)} />
            <span className="mono">{f}</span>
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{MNFlAG_HELP[f] ?? ""}</span>
          </label>
        ))}
      </div>
      <label style={fieldLabelStyle}>Metin rengi (<span className="mono">text_color(#RRGGBB)</span>, boş = yok)</label>
      <div style={{ display: "flex", gap: 5, alignItems: "center" }}>
        <span style={{ width: 20, height: 20, borderRadius: 2, border: "1px solid var(--border-strong)", background: /^#[0-9a-fA-F]{6}$/.test(color.trim()) ? color.trim() : "transparent" }} />
        <input value={color} onChange={(e) => onColor(e.target.value)} className="mono" style={{ ...monoInputStyle, flex: 1 }} placeholder="#000000" aria-label="Metin rengi" />
      </div>
    </div>
  );
}

function FlagsReadonly(props: { flags: string[]; textColor: string | null }) {
  return (
    <div>
      <div style={fieldLabelStyle}>Bayraklar (Native · salt okur)</div>
      <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
        {props.flags.length === 0 ? <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Bayrak yok</span> : null}
        {props.flags.map((f) => (
          <span key={f} className="uw-pill" title={MNFlAG_HELP[f] ?? ""}>{f}</span>
        ))}
      </div>
      {props.textColor ? (
        <div style={{ display: "flex", alignItems: "center", gap: 5, marginTop: 4, fontSize: "var(--fs-sm)" }}>
          <span style={{ width: 12, height: 12, background: props.textColor, border: "1px solid var(--border-strong)" }} />
          <span className="mono">{props.textColor}</span>
        </div>
      ) : null}
      <div style={noteStyle}>Native menü bayrakları/veri rengi kayıt alanıdır; UW <span className="mono">flags</span> yalnız proje menülerinde yazılır.</div>
    </div>
  );
}

export function MenuHeaderForm(props: {
  entry: MenuEntry;
  files: string[];
  writeFile: string;
  setWriteFile: (f: string) => void;
  onSave: SaveFn;
  meshes: string[] | null;
  onOpenSource: (file: string, line: number) => void;
}) {
  const { entry, files, writeFile, setWriteFile, onSave, meshes, onOpenSource } = props;
  const decl = entry.decl;
  const [text, setText] = useState(decl?.text ?? entry.text);
  const [flags, setFlags] = useState<Set<string>>(new Set(decl?.flags ?? entry.flags));
  const [color, setColor] = useState(decl?.text_color ?? entry.textColor ?? "");
  const [mesh, setMesh] = useState(entry.backgroundMesh ?? "");
  const [ovText, setOvText] = useState(entry.overrideMenu?.text ?? "");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setText(decl?.text ?? entry.text);
    setFlags(new Set(decl?.flags ?? entry.flags));
    setColor(decl?.text_color ?? entry.textColor ?? "");
    setMesh(entry.backgroundMesh ?? "");
    setOvText(entry.overrideMenu?.text ?? "");
    setError(null);
  }, [entry.key, entry.file, entry.line, decl?.text, decl?.text_color, entry.overrideMenu?.text, entry.overrideMenu?.line, entry.backgroundMesh, entry.flags.join(","), decl?.flags.join(","), entry.text, entry.textColor]);

  const run = async (edit: StoryEdit, opts?: { confirm?: string; successMsg?: string }) => {
    if (saving) return;
    setError(null);
    setSaving(true);
    try {
      const err = await onSave(edit, opts);
      if (err) setError(err);
    } finally {
      setSaving(false);
    }
  };

  const bgConfirms = (meshName: string | null): string | undefined => {
    const parts: string[] = [];
    if (entry.backgroundConditional) {
      parts.push(
        "Bu menüde koşullu ya da birden çok arka plan tespit edildi; tek mesh yazmak hepsini ezebilir. Bilinçli ezilsin mi?",
      );
    }
    const clean = meshName ? meshDisplayName(meshName) : "";
    if (clean && meshes !== null && !meshes.some((m) => meshDisplayName(m) === clean)) {
      parts.push(`Bu mesh proje/kit atlasında çözülemedi: mesh.${clean}. Yine de yazılsın mı?`);
    }
    return parts.length ? parts.join("\n\n") : undefined;
  };

  if (!entry.native && decl) {
    const target = { scope: "project", origin: { file: decl.file, line: decl.line } };
    return (
      <div>
        <div style={{ display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
          <span className="uw-pill">UW menü</span>
          <span className="mono" style={{ fontSize: "var(--fs-md)", color: "var(--text-strong)" }}>menu.{decl.name}</span>
          <button type="button" className="mono" style={linkBtn} onClick={() => onOpenSource(decl.file, decl.line)}>{decl.file}:{decl.line}</button>
        </div>
        <label style={fieldLabelStyle}>Menü metni</label>
        <textarea value={text} onChange={(e) => setText(e.target.value)} rows={3} style={{ ...fieldInputStyle, resize: "vertical" }} aria-label="Menü metni" />
        <button type="button" className="uw-btn uw-btn-primary" disabled={saving} style={{ marginTop: 5 }} onClick={() => void run({ kind: "menu.edit_text", target, text }, { successMsg: `Menü metni kaydedildi: ${decl.name}` })}>
          <Save size={12} /> Başlığı kaydet
        </button>
        <FlagsEditor
          flags={flags}
          onToggle={(f) => {
            const next = new Set(flags);
            if (next.has(f)) next.delete(f);
            else next.add(f);
            setFlags(next);
          }}
          color={color}
          onColor={setColor}
        />
        <button type="button" className="uw-btn uw-btn-primary" disabled={saving} style={{ marginTop: 5 }} onClick={() => void run({ kind: "menu.edit_flags", target, flags: [...flags], textColor: color.trim() || null }, { successMsg: `Bayraklar kaydedildi: ${decl.name}` })}>
          <Save size={12} /> Bayrakları kaydet
        </button>
        <div style={{ marginTop: 8, borderTop: "1px solid var(--border)", paddingTop: 4 }}>
          <MeshPicker value={mesh} onChange={setMesh} meshes={meshes} />
          {entry.backgroundConditional ? (
            <div style={warningBoxStyle}>Bu menüde koşullu/birden çok arka plan tespit edildi; tek mesh yazmak hepsini ezebilir.</div>
          ) : null}
          <div style={{ display: "flex", gap: 4, marginTop: 5 }}>
            <button
              type="button"
              className="uw-btn uw-btn-primary"
              disabled={saving}
              onClick={() => void run({ kind: "menu.set_background", target, mesh: mesh.trim() || null }, { confirm: bgConfirms(mesh.trim() || null), successMsg: mesh.trim() ? `Arka plan yazıldı: mesh.${meshDisplayName(mesh.trim())}` : "Arka plan kaldırıldı" })}
            >
              <Save size={12} /> Arka planı uygula
            </button>
            <button type="button" className="uw-btn" disabled={saving || !mesh.trim()} onClick={() => { setMesh(""); void run({ kind: "menu.set_background", target, mesh: null }, { confirm: bgConfirms(null), successMsg: "Arka plan kaldırıldı" }); }}>
              Kaldır
            </button>
          </div>
        </div>
        <details style={{ marginTop: 8 }}>
          <summary style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", cursor: "pointer" }}>Gelişmiş: kayıt <span className="mono">mesh_name</span> alanı</summary>
          <div style={noteStyle}>
            <span className="mono">mesh_name = {decl.mesh_name ?? "none"}</span> — Kit bu alanı kullanmıyor; <span className="mono">none</span> olmalı.
            Arka plan için Arka Plan seçicisini kullanın.
          </div>
        </details>
        {error ? <div style={errorBoxStyle}>{error}</div> : null}
        <div style={noteStyle}>Her kayıt adayı derleme ayrıştırıcısıyla doğrular, yedek alır ve atomik yazar.</div>
      </div>
    );
  }

  const targetNative = { scope: "native", menu: entry.name };
  const ov = entry.overrideMenu;
  const hookFile = entry.enterHooks[0]?.file;
  return (
    <div>
      <div style={{ display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
        <span className="uw-pill">Native menü</span>
        <span className="mono" style={{ fontSize: "var(--fs-md)", color: "var(--text-strong)" }}>menu.{entry.name}</span>
        {entry.source ? <span className="mono" style={{ marginLeft: "auto", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>{entry.source}</span> : null}
      </div>
      {entry.overrideMenu ? (
        <div style={noteStyle}>
          Başlık ezik (kaynak: <span className="mono">{entry.overrideMenu.file}:{entry.overrideMenu.line}</span>). Yeni metin:
        </div>
      ) : (
        <div style={noteStyle}>Native başlığı salt okur. Yeni metin yazarsanız <span className="mono">override menu.{entry.name} "…"</span> eklenir.</div>
      )}
      <div style={{ background: "var(--bg)", border: "1px solid var(--border)", borderRadius: 2, padding: "5px 7px", marginTop: 5, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
        Özgün: {entry.text || "(boş)"}
      </div>
      <label style={fieldLabelStyle}>Yeni başlık / menü metni</label>
      <textarea value={ovText} onChange={(e) => setOvText(e.target.value)} rows={3} style={{ ...fieldInputStyle, resize: "vertical" }} placeholder={entry.text} aria-label="Native menü metni override" />
      {!ov ? <FileSelectInline value={writeFile} onChange={setWriteFile} files={files} label="Override yazılacak dosya (.uw)" /> : null}
      <div style={{ display: "flex", gap: 4, marginTop: 5, flexWrap: "wrap" }}>
        <button
          type="button"
          className="uw-btn uw-btn-primary"
          disabled={saving || !ovText.trim()}
          onClick={() => void run({ kind: "menu.edit_text", file: ov?.file ?? writeFile, target: targetNative, text: ovText }, { successMsg: `Menü başlığı ezildi: ${entry.name}` })}
        >
          <Save size={12} /> Başlığı ez
        </button>
        {ov ? (
          <button
            type="button"
            className="uw-btn"
            disabled={saving}
            onClick={() => void run({ kind: "menu.remove_override", file: ov.file, target: targetNative }, { confirm: "Native menü başlığındaki UW override silinecek; özgün başlık dönecek. Devam edilsin mi?", successMsg: `Native başlık override kaldırıldı: ${entry.name}` })}
          >
            <RotateCcw size={12} /> Native başlığı geri al
          </button>
        ) : null}
      </div>
      <div style={{ marginTop: 8, borderTop: "1px solid var(--border)", paddingTop: 4 }}>
        <div style={fieldLabelStyle}>Şu anki arka plan (Native açılış kodu + proje kancası)</div>
        <div style={{ fontSize: "var(--fs-sm)", color: entry.backgroundMesh ? "var(--text)" : "var(--muted)", marginBottom: 4 }}>
          {entry.backgroundMesh ? <span className="mono">mesh.{meshDisplayName(entry.backgroundMesh)}</span> : "Native / tanımsız"}
          {entry.backgroundConditional ? " · koşullu/çoklu olabilir" : ""}
        </div>
        {entry.backgroundConditional ? (
          <div style={warningBoxStyle}>Native menüde koşullu ya da birden çok arka plan olabilir; tek mesh yazmak hepsini ezebilir.</div>
        ) : null}
        <MeshPicker value={mesh} onChange={setMesh} meshes={meshes} />
        {!hookFile ? <FileSelectInline value={writeFile} onChange={setWriteFile} files={files} label="Kanca yazılacak dosya (.uw)" /> : <div style={noteStyle}>Mevcut kanca kaynağı: <span className="mono">{hookFile}</span> (on menu.{entry.name}.enter)</div>}
        <div style={{ display: "flex", gap: 4, marginTop: 5 }}>
          <button
            type="button"
            className="uw-btn uw-btn-primary"
            disabled={saving || (!hookFile && !mesh.trim())}
            onClick={() => void run({ kind: "menu.set_background", file: hookFile ?? writeFile, target: targetNative, mesh: mesh.trim() || null }, { confirm: bgConfirms(mesh.trim() || null), successMsg: mesh.trim() ? `Native menüye on menu.${entry.name}.enter arka planı yazıldı` : "Native menü arka planı kaldırıldı" })}
          >
            <Save size={12} /> Arka planı uygula
          </button>
          <button
            type="button"
            className="uw-btn"
            disabled={saving || !hookFile}
            title={!hookFile ? "Native arka planı kaldırmak için önce on menu.<m>.enter kancası gerekir" : "UW kancasındaki arka planı kaldır"}
            onClick={() => { setMesh(""); void run({ kind: "menu.set_background", file: hookFile ?? writeFile, target: targetNative, mesh: null }, { confirm: bgConfirms(null), successMsg: "Native menü arka planı kaldırıldı" }); }}
          >
            Kaldır
          </button>
        </div>
        <div style={noteStyle}>
          Native menüye arka plan <span className="mono">on menu.{entry.name}.enter {"{"} game.background_mesh = mesh.… {"}"}</span> olarak eklenir; koşullu Native arka planlarını ezme riski için onay istenir.
        </div>
      </div>
      <div style={{ marginTop: 8, borderTop: "1px solid var(--border)", paddingTop: 4 }}>
        <FlagsReadonly flags={entry.flags} textColor={entry.textColor} />
        <details style={{ marginTop: 6 }}>
          <summary style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", cursor: "pointer" }}>Gelişmiş: kayıt <span className="mono">mesh_name</span> alanı</summary>
          <div style={noteStyle}>
            <span className="mono">mesh_name = {entry.meshName ?? "none"}</span> — Kit bu alanı kullanmıyor; <span className="mono">none</span> olmalı.
          </div>
        </details>
      </div>
      {error ? <div style={errorBoxStyle}>{error}</div> : null}
    </div>
  );
}

function FileSelectInline(props: { value: string; onChange: (f: string) => void; files: string[]; label: string }) {
  const { value, onChange, files, label } = props;
  return (
    <label style={fieldLabelStyle}>
      {label}
      <select value={files.includes(value) ? value : files[0] ?? value} onChange={(e) => onChange(e.target.value)} style={{ ...fieldInputStyle, marginTop: 2 }}>
        {files.length === 0 ? <option value={value}>{value}</option> : null}
        {files.map((f) => <option key={f} value={f}>{f}</option>)}
      </select>
    </label>
  );
}

export function MenuOptionForm(props: {
  entry: MenuEntry;
  option: MenuOptionRow;
  originalText?: string;
  siblingIds: string[];
  files: string[];
  writeFile: string;
  setWriteFile: (f: string) => void;
  onSave: SaveFn;
  onDelete: () => void;
  onDuplicate: () => void;
  onMove: (dir: "up" | "down") => void;
  canMoveUp: boolean;
  canMoveDown: boolean;
  onOpenSource: (file: string, line: number) => void;
}) {
  const { entry, option, originalText, siblingIds, files, writeFile, setWriteFile, onSave, onDelete, onDuplicate, onMove, canMoveUp, canMoveDown, onOpenSource } = props;
  const isNativeOpt = option.kind === "native" || option.kind === "override";
  const ov = option.override;
  const ext = option.extend;
  const proj = option.projectOption;
  const initPlace = proj?.place ?? ext?.place ?? null;
  const [text, setText] = useState(option.text);
  const [when, setWhen] = useState(option.when ?? "");
  const [body, setBody] = useState(option.body);
  const [wrap, setWrap] = useState(false);
  const [placeKind, setPlaceKind] = useState(initPlace?.kind ?? "end");
  const [placeAnchor, setPlaceAnchor] = useState(initPlace?.anchor ?? "");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setText(option.text);
    setWhen(option.when ?? "");
    setBody(option.body);
    setWrap(!!ov?.body?.includes("native()"));
    setPlaceKind(initPlace?.kind ?? "end");
    setPlaceAnchor(initPlace?.anchor ?? "");
    setError(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [option.key, option.text, option.when, option.body, ov?.line, ext?.line, proj?.line]);

  const run = async (edit: StoryEdit, opts?: { confirm?: string; successMsg?: string }) => {
    if (saving) return;
    setError(null);
    setSaving(true);
    try {
      const err = await onSave(edit, opts);
      if (err) setError(err);
    } finally {
      setSaving(false);
    }
  };

  if (isNativeOpt) {
    const menuName = entry.name;
    const optionId = ov?.optionId ?? option.id;
    const file = ov?.file ?? writeFile;
    const save = () => {
      const edit: StoryEdit = {
        kind: "menu.override_native_option",
        file,
        menu: menuName,
        optionId,
        mode: wrap ? "wrap" : "edit",
        text,
      };
      if (ov) {
        edit.when = when.trim() || null;
        edit.body = body.trim() || null;
      } else {
        if (when.trim()) edit.when = when.trim();
        if (body.trim()) edit.body = body.trim();
      }
      void run(edit, { successMsg: `Native seçenek düzenlendi: menu.${menuName}.${optionId}` });
    };
    return (
      <form onSubmit={(e) => { e.preventDefault(); save(); }} onKeyDown={(e) => onCtrlEnter(e, save)} style={{ display: "flex", flexDirection: "column" }}>
        <div style={{ display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
          <span className="uw-pill">NATIVE SEÇENEK</span>
          {ov ? <span className="uw-pill" style={{ color: "var(--warning)", borderColor: "var(--warning)" }}>{ov.disable ? "GİZLİ" : "EZİLDİ"}</span> : null}
          <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)" }}>menu.{menuName}.{optionId}</span>
        </div>
        {ov ? <div style={noteStyle}>Kaynak: <span className="mono">{ov.file}:{ov.line}</span> {ov.disable ? "· when false ile gizlenmiş" : ""}</div> : null}
        <div style={{ background: "var(--bg)", border: "1px solid var(--border)", borderRadius: 2, padding: "6px 8px", marginTop: 5 }}>
          <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginBottom: 2 }}>Native özgün seçenek (salt okur)</div>
          <div style={{ fontSize: "var(--fs-md)", color: "var(--text)" }}>{originalText ?? option.text}</div>
          {option.conditionSummary ? <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 3 }}>koşul: {option.conditionSummary}</div> : null}
        </div>
        <label style={fieldLabelStyle}>UW metni</label>
        <textarea value={text} onChange={(e) => setText(e.target.value)} rows={2} style={{ ...fieldInputStyle, resize: "vertical" }} aria-label="Native seçenek metni" />
        <label style={fieldLabelStyle}>Koşul (<span className="mono">when</span>, isteğe bağlı)</label>
        <textarea value={when} onChange={(e) => setWhen(e.target.value)} rows={2} className="mono" style={{ ...monoInputStyle, resize: "vertical" }} placeholder={ov ? "boş = override koşulu kaldırılır" : "boş = Native koşulu korunur"} aria-label="Native seçenek koşulu" />
        <label style={fieldLabelStyle}>Gövde (UW kodu; <span className="mono">native()</span> Native gövdesini korur)</label>
        <textarea value={body} onChange={(e) => setBody(e.target.value)} rows={3} className="mono" style={{ ...monoInputStyle, resize: "vertical" }} placeholder={ov ? "boş = override gövdesi kaldırılır" : "boş = Native gövdesi korunur"} aria-label="Native seçenek gövdesi" />
        <label style={{ display: "flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)", marginTop: 6, color: "var(--text)" }}>
          <input type="checkbox" checked={wrap} onChange={(e) => setWrap(e.target.checked)} />
          Sarmala (<span className="mono">native()</span> ekle)
        </label>
        {!ov ? <FileSelectInline value={writeFile} onChange={setWriteFile} files={files} label="Override yazılacak dosya (.uw)" /> : null}
        {error ? <div style={errorBoxStyle}>{error}</div> : null}
        <div style={{ display: "flex", gap: 4, marginTop: 8, flexWrap: "wrap" }}>
          <button type="submit" className="uw-btn uw-btn-primary" disabled={saving} style={{ flex: 1 }}>
            <Save size={12} /> {saving ? "Kaydediliyor…" : ov ? "Kaydet (Ctrl+Enter)" : "Ez (kaydet)"}
          </button>
          <button
            type="button"
            className="uw-btn"
            disabled={saving}
            onClick={() => void run({ kind: "menu.override_native_option", file, menu: menuName, optionId, mode: "disable" }, { successMsg: `Native seçenek gizlendi: menu.${menuName}.${optionId}` })}
            title="Native seçeneği when false ile gizle (silinmez)"
          >
            <EyeOff size={12} /> Gizle
          </button>
        </div>
        <div style={{ display: "flex", gap: 4, marginTop: 4, flexWrap: "wrap" }}>
          {ov ? (
            <button
              type="button"
              className="uw-btn"
              disabled={saving}
              onClick={() => void run({ kind: "menu.override_native_option", file: ov.file, menu: menuName, optionId, mode: "remove" }, { confirm: "Bu Native seçenekteki UW override kaydı silinecek; özgün Native seçenek dönecek. Devam edilsin mi?", successMsg: `Override kaldırıldı: menu.${menuName}.${optionId}` })}
            >
              <RotateCcw size={12} /> Native hâline döndür
            </button>
          ) : null}
        </div>
        <div style={noteStyle}>Native seçenek sırası çapa ile belirlenir; mevcut Native seçenek taşınamaz. Yeni seçenek için aşağıdaki “Yeni seçenek” formu before/after çapası alır.</div>
      </form>
    );
  }

  // Project menu option or an extend/new menu option (UW source).

  const isExtend = !!ext;
  const canPlace = !(ext && ext.syntax === "extend");
  const initialPlaceSerialized = `${initPlace?.kind ?? "end"}:${initPlace?.anchor ?? ""}`;
  const currentPlaceSerialized = `${placeKind}:${placeKind === "end" ? "" : placeAnchor}`;
  const placeChanged = canPlace && initialPlaceSerialized !== currentPlaceSerialized;
  const save = () => {
    setError(null);
    if (!canPlace && placeKind !== "end") {
      setError("extend sözdiziminde sıra çapası desteklenmez.");
      return;
    }
    if (placeChanged && placeKind !== "end" && !placeAnchor) {
      setError("Önce/sonra için bir çapa seçenek seçin.");
      return;
    }
    const edit: StoryEdit = {
      kind: "menu.edit_option",
      origin: { file: option.originFile, line: option.originLine },
      expected: { menu: entry.name, optionId: proj?.id ?? ext?.id ?? option.id },
      text,
      when: when.trim() || null,
      body: body.trim() || null,
    };
    if (placeChanged) {
      edit.place = placeKind === "end" ? null : { kind: placeKind, anchor: placeAnchor };
    }
    void run(edit, { successMsg: `Seçenek kaydedildi: ${entry.name}.${option.id}` });
  };

  return (
    <form onSubmit={(e) => { e.preventDefault(); save(); }} onKeyDown={(e) => onCtrlEnter(e, save)} style={{ display: "flex", flexDirection: "column" }}>
      <div style={{ display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
        <span className="uw-pill">{isExtend ? (ext?.syntax === "new" ? "YENİ (new menu…)" : "EXTEND") : "UW SEÇENEK"}</span>
        <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)" }}>{entry.name}.{option.id}</span>
        {option.originFile && option.originLine ? (
          <button type="button" className="mono" style={{ ...linkBtn, marginLeft: "auto" }} onClick={() => onOpenSource(option.originFile as string, option.originLine as number)}>
            {option.originFile}:{option.originLine}
          </button>
        ) : null}
      </div>
      <label style={fieldLabelStyle}>Seçenek metni</label>
      <textarea value={text} onChange={(e) => setText(e.target.value)} rows={2} style={{ ...fieldInputStyle, resize: "vertical" }} aria-label="Seçenek metni" />
      <label style={fieldLabelStyle}>Koşul (<span className="mono">when</span>)</label>
      <textarea value={when} onChange={(e) => setWhen(e.target.value)} rows={2} className="mono" style={{ ...monoInputStyle, resize: "vertical" }} placeholder="boş = koşulsuz" aria-label="Seçenek koşulu" />
      <label style={fieldLabelStyle}>Gövde (seçilince çalışan UW kodu)</label>
      <textarea value={body} onChange={(e) => setBody(e.target.value)} rows={4} className="mono" style={{ ...monoInputStyle, resize: "vertical" }} placeholder="boş = gövde yok" aria-label="Seçenek gövdesi" />
      {isExtend ? (
        <div style={noteStyle}>
          {ext?.syntax === "new" ? (
            <>Kaynak sözdizimi: <span className="mono">new menu.{entry.name}.{option.id} {initPlace ? `${initPlace.kind} menu.${entry.name}.${initPlace.anchor}` : ""}</span> — çapa değişince yeniden yazılır.</>
          ) : (
            <>Kaynak sözdizimi: <span className="mono">extend menu.{entry.name} {"{"} option … {"}"}</span> — sıra sonda; çapa desteklenmez.</>
          )}
        </div>
      ) : null}
      <label style={fieldLabelStyle}>Sıra / çapa</label>
      <div style={{ display: "flex", gap: 4 }}>
        <select value={placeKind} disabled={!canPlace} onChange={(e) => setPlaceKind(e.target.value)} style={{ ...fieldInputStyle, flex: 1 }} aria-label="Seçenek sırası">
          <option value="end">Sonda (varsayılan)</option>
          <option value="before">… seçeneğinden önce</option>
          <option value="after">… seçeneğinden sonra</option>
        </select>
        {placeKind !== "end" ? (
          <select value={placeAnchor} disabled={!canPlace} onChange={(e) => setPlaceAnchor(e.target.value)} style={{ ...fieldInputStyle, flex: 1 }} aria-label="Çapa seçenek">
            <option value="">— çapa seç —</option>
            {siblingIds.filter((s) => s !== option.id).map((s) => <option key={s} value={s}>{s}</option>)}
          </select>
        ) : null}
      </div>
      {error ? <div style={errorBoxStyle}>{error}</div> : null}
      <div style={{ display: "flex", gap: 4, marginTop: 8, flexWrap: "wrap" }}>
        <button type="submit" className="uw-btn uw-btn-primary" disabled={saving} style={{ flex: 1 }}>
          <Save size={12} /> {saving ? "Kaydediliyor…" : "Kaydet (Ctrl+Enter)"}
        </button>
        <button type="button" className="uw-btn" onClick={() => { setText(option.text); setWhen(option.when ?? ""); setBody(option.body); setPlaceKind(initPlace?.kind ?? "end"); setPlaceAnchor(initPlace?.anchor ?? ""); setError(null); }}>
          <RotateCcw size={12} /> Geri Al
        </button>
      </div>
      <div style={{ display: "flex", gap: 4, marginTop: 4, flexWrap: "wrap" }}>
        <button type="button" className="uw-btn" disabled={!canMoveUp || saving} onClick={() => onMove("up")} title="Yukarı taşı (Alt+↑)"><ArrowUp size={12} /></button>
        <button type="button" className="uw-btn" disabled={!canMoveDown || saving} onClick={() => onMove("down")} title="Aşağı taşı (Alt+↓)"><ArrowDown size={12} /></button>
        <button type="button" className="uw-btn" onClick={onDuplicate} title="Kopyala / çoğalt (Ctrl+D)"><Copy size={12} /> Kopyala</button>
        <button type="button" className="uw-btn" onClick={onDelete} title="Sil (Delete) — onay + yedek"><Trash2 size={12} /> Sil</button>
      </div>
      <div style={noteStyle}>
        Biçim: <span className="mono">{proj ? `option ${option.id} "…" when … { … }` : ext?.syntax === "new" ? `new menu.${entry.name}.${option.id} …` : `extend menu.${entry.name} { option ${option.id} … }`}</span>.
      </div>
    </form>
  );
}

export interface AddOptionInitial {
  optionId: string;
  text: string;
  when: string;
  body: string;
}

export function AddOptionForm(props: {
  entry: MenuEntry;
  initial?: AddOptionInitial;
  files: string[];
  writeFile: string;
  setWriteFile: (f: string) => void;
  onSave: SaveFn;
  onDone: () => void;
  onCancel: () => void;
}) {
  const { entry, initial, files, writeFile, setWriteFile, onSave, onDone, onCancel } = props;
  const [optionId, setOptionId] = useState(initial?.optionId ?? "");
  const [text, setText] = useState(initial?.text ?? "");
  const [when, setWhen] = useState(initial?.when ?? "");
  const [body, setBody] = useState(initial?.body ?? "");
  const [placeKind, setPlaceKind] = useState("end");
  const [placeAnchor, setPlaceAnchor] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const submit = async () => {
    if (saving) return;
    setError(null);
    if (!isIdent(optionId)) {
      setError("Seçenek kimliği ASCII harf, rakam veya _ ile yazılmalı (ör. ride_out).");
      return;
    }
    if (entry.options.some((o) => o.id === optionId.trim())) {
      setError(`Bu menüde "${optionId.trim()}" kimlikli bir seçenek zaten var.`);
      return;
    }
    if ((placeKind === "before" || placeKind === "after") && !placeAnchor) {
      setError("Önce/sonra için bir çapa seçenek seçin.");
      return;
    }
    const place = placeKind === "end" ? null : { kind: placeKind, anchor: placeAnchor };
    let edit: StoryEdit;
    if (entry.native) {
      edit = {
        kind: "menu.add_option",
        file: writeFile,
        target: { scope: "native", menu: entry.name },
        optionId: optionId.trim(),
        text,
        when: when.trim() || null,
        body: body.trim() || null,
        place,
      };
    } else if (entry.decl) {
      edit = {
        kind: "menu.add_option",
        target: { scope: "project", origin: { file: entry.decl.file, line: entry.decl.line } },
        optionId: optionId.trim(),
        text,
        when: when.trim() || null,
        body: body.trim() || null,
        place,
      };
    } else {
      setError("Menü kaynağı bulunamadı.");
      return;
    }
    setSaving(true);
    try {
      const err = await onSave(edit, { successMsg: `Seçenek eklendi: ${entry.name}.${optionId.trim()}` });
      if (err) setError(err);
      else {
        setOptionId("");
        setText("");
        setWhen("");
        setBody("");
        onDone();
      }
    } finally {
      setSaving(false);
    }
  };

  return (
    <form onSubmit={(e) => { e.preventDefault(); void submit(); }} onKeyDown={(e) => onCtrlEnter(e, () => void submit())} style={{ display: "flex", flexDirection: "column" }}>
      <div style={sectionTitleStyle}><Plus size={12} style={{ verticalAlign: -1 }} /> Yeni seçenek — <span className="mono">{entry.name}</span> ({entry.native ? "Native" : "UW"})</div>
      <div style={noteStyle}>
        {entry.native
          ? "Native menüye çapalı seçenek: before/after seçilirse `new menu.<m>.<seçenek> before|after menu.<m>.<çapa>` yazılır; seçilmezse `extend menu.<m> { option … }` sona ekler."
          : "Proje menüsünün içine `option <id> \"…\" when … { … }` olarak eklenir."}
      </div>
      <label style={fieldLabelStyle}>Seçenek kimliği (ASCII)</label>
      <input value={optionId} onChange={(e) => setOptionId(e.target.value)} className="mono" style={monoInputStyle} placeholder="ör. ride_out" aria-label="Seçenek kimliği" />
      <label style={fieldLabelStyle}>Metin</label>
      <textarea value={text} onChange={(e) => setText(e.target.value)} rows={2} style={{ ...fieldInputStyle, resize: "vertical" }} aria-label="Yeni seçenek metni" />
      <label style={fieldLabelStyle}>Koşul (<span className="mono">when</span>, isteğe bağlı)</label>
      <textarea value={when} onChange={(e) => setWhen(e.target.value)} rows={2} className="mono" style={{ ...monoInputStyle, resize: "vertical" }} placeholder="boş = koşulsuz" aria-label="Yeni seçenek koşulu" />
      <label style={fieldLabelStyle}>Gövde (UW kodu, isteğe bağlı)</label>
      <textarea value={body} onChange={(e) => setBody(e.target.value)} rows={3} className="mono" style={{ ...monoInputStyle, resize: "vertical" }} placeholder="ör. display.message(&quot;Merhaba&quot;)" aria-label="Yeni seçenek gövdesi" />
      <label style={fieldLabelStyle}>Yerleşim / çapa</label>
      <div style={{ display: "flex", gap: 4 }}>
        <select value={placeKind} onChange={(e) => setPlaceKind(e.target.value)} style={{ ...fieldInputStyle, flex: 1 }} aria-label="Yeni seçenek sırası">
          <option value="end">Sonda (varsayılan)</option>
          <option value="before">… seçeneğinden önce</option>
          <option value="after">… seçeneğinden sonra</option>
        </select>
        {placeKind !== "end" ? (
          <select value={placeAnchor} onChange={(e) => setPlaceAnchor(e.target.value)} style={{ ...fieldInputStyle, flex: 1 }} aria-label="Yeni seçenek çapası">
            <option value="">— çapa seç —</option>
            {entry.options.map((o) => <option key={o.id} value={o.id}>{o.id}</option>)}
          </select>
        ) : null}
      </div>
      {entry.native ? <FileSelectInline value={writeFile} onChange={setWriteFile} files={files} label="Yazılacak dosya (.uw)" /> : null}
      {error ? <div style={errorBoxStyle}>{error}</div> : null}
      <div style={{ display: "flex", gap: 5, marginTop: 8 }}>
        <button type="submit" className="uw-btn uw-btn-primary" disabled={saving} style={{ flex: 1 }}>
          <Save size={12} /> {saving ? "Ekleniyor…" : "Ekle (Ctrl+Enter)"}
        </button>
        <button type="button" className="uw-btn" onClick={onCancel}><X size={12} /> Vazgeç</button>
      </div>
    </form>
  );
}

export function NewMenuForm(props: {
  files: string[];
  writeFile: string;
  setWriteFile: (f: string) => void;
  onSave: SaveFn;
  meshes: string[] | null;
  onDone: (name: string) => void;
  onCancel: () => void;
}) {
  const { files, writeFile, setWriteFile, onSave, meshes, onDone, onCancel } = props;
  const [name, setName] = useState("");
  const [text, setText] = useState("");
  const [flags, setFlags] = useState<Set<string>>(new Set());
  const [color, setColor] = useState("");
  const [background, setBackground] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const submit = async () => {
    if (saving) return;
    setError(null);
    if (!isIdent(name)) {
      setError("Menü adı ASCII harf/rakam/_ olmalı ve harf/_ ile başlamalı (ör. town_story).");
      return;
    }
    if (color.trim() && !/^#[0-9a-fA-F]{6}$/.test(color.trim())) {
      setError("Renk #RRGGBB biçiminde olmalı.");
      return;
    }
    const mesh = background.trim().replace(/^mesh\./, "");
    if (mesh && !isIdent(mesh)) {
      setError("Arka plan mesh adı ASCII harf/rakam/_ olmalı (ör. pic_camp).");
      return;
    }
    const edit: StoryEdit = {
      kind: "menu.create",
      file: writeFile,
      name: name.trim(),
      text,
      flags: [...flags],
      textColor: color.trim() || null,
      backgroundMesh: mesh || null,
      options: [],
    };
    setSaving(true);
    try {
      const err = await onSave(edit, { successMsg: `Yeni menü oluşturuldu: ${name.trim()}` });
      if (err) setError(err);
      else onDone(name.trim());
    } finally {
      setSaving(false);
    }
  };

  return (
    <form onSubmit={(e) => { e.preventDefault(); void submit(); }} onKeyDown={(e) => onCtrlEnter(e, () => void submit())} style={{ display: "flex", flexDirection: "column" }}>
      <div style={sectionTitleStyle}><Plus size={12} style={{ verticalAlign: -1 }} /> Yeni menü</div>
      <div style={noteStyle}>Kaynak: <span className="mono">menu &lt;ad&gt; {"{"} text = "…" flags = (…) on enter {"{"} … {"}"} option … {"}"}</span>. Açılışta oyun içinde çağırmak için <span className="mono">menu.&lt;ad&gt;.jump()</span> gerekir.</div>
      <label style={fieldLabelStyle}>Menü adı (ASCII)</label>
      <input value={name} onChange={(e) => setName(e.target.value)} className="mono" style={monoInputStyle} placeholder="ör. town_story" aria-label="Yeni menü adı" />
      <label style={fieldLabelStyle}>Menü metni</label>
      <textarea value={text} onChange={(e) => setText(e.target.value)} rows={3} style={{ ...fieldInputStyle, resize: "vertical" }} aria-label="Yeni menü metni" />
      <FlagsEditor
        flags={flags}
        onToggle={(f) => {
          const next = new Set(flags);
          if (next.has(f)) next.delete(f);
          else next.add(f);
          setFlags(next);
        }}
        color={color}
        onColor={setColor}
      />
      <MeshPicker value={background} onChange={setBackground} meshes={meshes} label="Arka plan resmi (isteğe bağlı, on enter içine yazılır)" />
      <FileSelectInline value={writeFile} onChange={setWriteFile} files={files} label="Yazılacak dosya (.uw)" />
      {error ? <div style={errorBoxStyle}>{error}</div> : null}
      <div style={{ display: "flex", gap: 5, marginTop: 8 }}>
        <button type="submit" className="uw-btn uw-btn-primary" disabled={saving} style={{ flex: 1 }}>
          <Save size={12} /> {saving ? "Oluşturuluyor…" : "Menüyü oluştur (Ctrl+Enter)"}
        </button>
        <button type="button" className="uw-btn" onClick={onCancel}><X size={12} /> Vazgeç</button>
      </div>
    </form>
  );
}

export function BackupSection(props: {
  workspace: string | null;
  file: string;
  refreshToken: number;
  onRestored: () => void;
  pushConsole: (line: string) => void;
}) {
  const { workspace, file, refreshToken, onRestored, pushConsole } = props;
  const [entries, setEntries] = useState<StoryBackupEntry[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    if (!open || !workspace || !file) return;
    let alive = true;
    storyApi
      .backups(workspace, file)
      .then((m) => {
        if (alive) {
          setEntries([...m.entries].reverse());
          setError(null);
        }
      })
      .catch((e) => {
        if (alive) setError(e instanceof Error ? e.message : String(e));
      });
    return () => {
      alive = false;
    };
  }, [open, workspace, file, refreshToken]);

  if (!workspace) return null;

  return (
    <div style={{ borderTop: "1px solid var(--border)", marginTop: 10, paddingTop: 6 }}>
      <button type="button" className="uw-btn" style={{ height: 23, fontSize: "var(--fs-sm)" }} aria-pressed={open} onClick={() => setOpen((v) => !v)}>
        <History size={12} /> Yedekler ({file.split("/").pop()})
      </button>
      {open ? (
        <div style={{ marginTop: 5 }}>
          {error ? <div style={errorBoxStyle}>{error}</div> : null}
          {entries.length === 0 && !error ? <div style={noteStyle}>Bu dosya için henüz yedek yok. Her kayıt son 20 yedeği tutar.</div> : null}
          {entries.slice(0, 8).map((e) => (
            <div key={e.backup} style={{ display: "flex", alignItems: "center", gap: 5, padding: "3px 0", borderBottom: "1px solid var(--border)", fontSize: "var(--fs-xs)" }}>
              <span style={{ color: "var(--text)", whiteSpace: "nowrap" }}>{fmtTimestamp(e.timestamp)}</span>
              <span className="mono" style={{ color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", flex: 1 }} title={e.editKind}>{e.editKind}</span>
              <span style={{ color: "var(--faint)" }}>{e.bytes}B</span>
              <button
                type="button"
                className="uw-btn"
                style={{ height: 20, fontSize: "var(--fs-xs)", padding: "0 5px" }}
                disabled={busy}
                onClick={async () => {
                  const ok = await confirmPlain(
                    `"${file}" dosyası ${fmtTimestamp(e.timestamp)} tarihli yedeğe geri alınacak (${e.editKind}).\nMevcut içerik de yedeklenir. Devam edilsin mi?`,
                  );
                  if (!ok) return;
                  setBusy(true);
                  try {
                    await storyApi.restoreBackup(workspace, file, e.backup);
                    pushConsole(`Hikâye yedeği geri alındı: ${file} (${e.backup})`);
                    onRestored();
                  } catch (err) {
                    setError(err instanceof Error ? err.message : String(err));
                  } finally {
                    setBusy(false);
                  }
                }}
              >
                <RotateCcw size={10} /> Geri al
              </button>
            </div>
          ))}
        </div>
      ) : null}
    </div>
  );
}

const linkBtn: CSSProperties = {
  border: "none",
  background: "transparent",
  color: "var(--link)",
  fontSize: "var(--fs-xs)",
  cursor: "pointer",
  textDecoration: "underline",
  padding: 0,
};
