// Story Atelier - dialog forms: add line, edit UW line, override/hide Native
// lines and the read-only card for raw `new dialog` records.

import { useEffect, useState } from "react";
import type { FormEvent, KeyboardEvent } from "react";
import { Code2, Copy, EyeOff, Plus, RotateCcw, Save, Trash2, ArrowUp, ArrowDown, X } from "lucide-react";
import {
  errorBoxStyle,
  fieldInputStyle,
  fieldLabelStyle,
  isIdent,
  monoInputStyle,
  nativeSpeakerLabel,
  noteStyle,
  opsSummary,
  sectionTitleStyle,
  warningBoxStyle,
  type NativeDialogLine,
  type PreviewDraft,
  type SaveFn,
  type StoryDialogLine,
  type StoryEdit,
  type StoryNewDialog,
  type StoryOverrideDecl,
} from "./story";

function onCtrlEnter(e: KeyboardEvent, submit: () => void) {
  if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
    e.preventDefault();
    e.stopPropagation();
    submit();
  }
}

export function FileSelect(props: {
  value: string;
  onChange: (f: string) => void;
  files: string[];
  label?: string;
}) {
  const { value, onChange, files, label } = props;
  return (
    <label style={fieldLabelStyle}>
      {label ?? "Yazılacak dosya (.uw)"}
      <select
        value={files.includes(value) ? value : files[0] ?? value}
        onChange={(e) => onChange(e.target.value)}
        style={{ ...fieldInputStyle, marginTop: 2 }}
      >
        {files.length === 0 ? <option value={value}>{value}</option> : null}
        {files.map((f) => (
          <option key={f} value={f}>{f}</option>
        ))}
      </select>
    </label>
  );
}

export interface AddLineInitial {
  player: boolean;
  to: string;
  text: string;
  when: string;
  body: string;
  file?: string;
}

export function AddLineForm(props: {
  state: string;
  initial?: AddLineInitial;
  nativeLoaded: boolean;
  nativeNpcCount: number | null;
  ensureNativeLines: (state: string) => Promise<NativeDialogLine[]>;
  files: string[];
  writeFile: string;
  setWriteFile: (f: string) => void;
  onSave: SaveFn;
  onDraft: (d: PreviewDraft | null) => void;
  onDone: () => void;
  onCancel: () => void;
}) {
  const { state, initial, nativeLoaded, nativeNpcCount, ensureNativeLines, files, writeFile, setWriteFile, onSave, onDraft, onDone, onCancel } = props;
  const [player, setPlayer] = useState(initial?.player ?? false);
  const [to, setTo] = useState(initial?.to ?? "close_window");
  const [text, setText] = useState(initial?.text ?? "");
  const [when, setWhen] = useState(initial?.when ?? "");
  const [body, setBody] = useState(initial?.body ?? "");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    onDraft({ kind: "line", state, player, to, text, when, body });
  }, [state, player, to, text, when, body, onDraft]);
  useEffect(() => () => onDraft(null), [onDraft]);

  const submit = async () => {
    if (saving) return;
    setError(null);
    if (!isIdent(to)) {
      setError("Hedef durum adı ASCII harf, rakam veya _ ile yazılmalı (ör. close_window, lord_pretalk).");
      return;
    }
    const lines: string[] = [];
    if (!player) {
      let count: number | null = nativeLoaded ? nativeNpcCount ?? 0 : null;
      if (count === null) {
        // Make sure the shadowing count is measured before a talk line is written.
        const fetched = await ensureNativeLines(state);
        count = fetched.filter((l) => !l.speaker.flags.includes("plyr")).length;
      }
      lines.push(
        `Bu satır "${state}" durumunda Native satırlarının önüne girer; koşulu tutan ilk NPC satırı bu olur.`,
        `Bu durumda gölgelenebilecek Native NPC satırı: ${count}.`,
      );
      if (count === 0) lines[lines.length - 1] += " (bu durumda Native NPC satırı yok)";
      if (!when.trim()) lines.push("Koşul boş: koşulsuz tüm konuşmaları gölgeler.");
    } else {
      lines.push("Bu bir oyuncu (reply) seçeneğidir; Native NPC satırlarını gölgelemez.");
    }
    lines.push(
      "Satır eklemek çeviri dlga_<giriş>:<çıkış>.<N> anahtarlarının .N sırasını kaydırabilir; Çeviri panelinden kontrol edin.",
      "Devam edilsin mi?",
    );
    const edit: StoryEdit = {
      kind: "dialog.add_line",
      file: writeFile,
      from: state,
      to: to.trim(),
      player,
      text,
      when: when.trim() || null,
      body: body.trim() || null,
    };
    setSaving(true);
    try {
      const err = await onSave(edit, { confirm: lines.join("\n"), translate: true });
      if (err) setError(err);
      else {
        onDraft(null);
        onDone();
      }
    } finally {
      setSaving(false);
    }
  };

  const submitWithEvent = (e?: FormEvent) => {
    e?.preventDefault();
    void submit();
  };

  const npcCount = nativeLoaded ? nativeNpcCount : null;

  return (
    <form onSubmit={submitWithEvent} onKeyDown={(e) => onCtrlEnter(e, () => void submit())} style={{ display: "flex", flexDirection: "column" }}>
      <div style={sectionTitleStyle}><Plus size={12} style={{ verticalAlign: -1 }} /> Yeni satır — <span className="mono">{state}</span></div>
      <div style={{ display: "flex", gap: 4 }}>
        <button type="button" className="uw-btn" aria-pressed={!player} style={{ flex: 1, height: 24 }} onClick={() => setPlayer(false)}>NPC (talk)</button>
        <button type="button" className="uw-btn" aria-pressed={player} style={{ flex: 1, height: 24 }} onClick={() => setPlayer(true)}>Oyuncu (reply)</button>
      </div>
      {!player ? (
        <div style={warningBoxStyle}>
          <strong>NPC gölgeleme:</strong> Bu satır <span className="mono">{state}</span> durumunda Native satırlarının önüne girer; koşulu tutan ilk NPC satırı bu olur.
          <div style={{ marginTop: 2 }}>
            Senden sonra gölgelenebilecek Native NPC satırı: <strong>{nativeLoaded ? npcCount ?? 0 : "yükleniyor…"}</strong>
            {npcCount === 0 ? " (bu durumda Native NPC satırı yok)" : ""}
          </div>
          {!when.trim() ? <div style={{ marginTop: 2 }}>Koşul boş: koşulsuz tüm konuşmaları gölgeler.</div> : null}
        </div>
      ) : (
        <div style={{ ...warningBoxStyle, color: "var(--link)", borderColor: "var(--border-strong)", background: "var(--accent-soft)" }}>
          Oyuncuya ek seçenek olur; gölgeleme yoktur. Yine de dar bir <span className="mono">when</span> önerilir.
        </div>
      )}
      <label style={fieldLabelStyle}>Hedef durum (<span className="mono">-&gt;</span>)</label>
      <input value={to} onChange={(e) => setTo(e.target.value)} className="mono" style={monoInputStyle} placeholder="close_window" aria-label="Hedef durum" />
      <label style={fieldLabelStyle}>Metin</label>
      <textarea value={text} onChange={(e) => setText(e.target.value)} rows={3} style={{ ...fieldInputStyle, resize: "vertical" }} placeholder="Konuşma metni…" aria-label="Satır metni" />
      <label style={fieldLabelStyle}>Koşul (<span className="mono">when</span>, isteğe bağlı UW kodu)</label>
      <textarea value={when} onChange={(e) => setWhen(e.target.value)} rows={2} className="mono" style={{ ...monoInputStyle, resize: "vertical" }} placeholder="ör. global.g_talk_troop == troop.player" aria-label="Koşul" />
      <label style={fieldLabelStyle}>Gövde (isteğe bağlı UW kodu; blok içine yazılır)</label>
      <textarea value={body} onChange={(e) => setBody(e.target.value)} rows={3} className="mono" style={{ ...monoInputStyle, resize: "vertical" }} placeholder="ör. visits += 1" aria-label="Gövde" />
      <FileSelect value={writeFile} onChange={setWriteFile} files={files} />
      <div style={noteStyle}>Satır kaynak sırasına göre eklenir; yedek alınır ve aday metin derleme ayrıştırıcısıyla doğrulanır.</div>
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

export function LineInspector(props: {
  line: StoryDialogLine;
  onSave: SaveFn;
  onDelete: () => void;
  onMove: (dir: "up" | "down") => void;
  onDuplicate: () => void;
  onDraft: (d: PreviewDraft | null) => void;
  onOpenSource: (file: string, line: number) => void;
}) {
  const { line, onSave, onDelete, onMove, onDuplicate, onDraft, onOpenSource } = props;
  const [to, setTo] = useState(line.to);
  const [text, setText] = useState(line.text);
  const [when, setWhen] = useState(line.when ?? "");
  const [body, setBody] = useState(line.body);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const lineKey = `uw:${line.file}:${line.line}`;

  useEffect(() => {
    onDraft({ kind: "line", state: line.state, lineKey, player: line.player, to, text, when, body });
  }, [line.state, lineKey, line.player, to, text, when, body, onDraft]);
  useEffect(() => () => onDraft(null), [onDraft]);

  const reset = () => {
    setTo(line.to);
    setText(line.text);
    setWhen(line.when ?? "");
    setBody(line.body);
    setError(null);
  };

  const submit = async () => {
    if (saving) return;
    setError(null);
    if (!isIdent(to)) {
      setError("Hedef durum adı ASCII harf, rakam veya _ ile yazılmalı.");
      return;
    }
    const edit: StoryEdit = {
      kind: "dialog.edit_line",
      origin: { file: line.file, line: line.line },
      expected: { from: line.state, to: line.to, player: line.player },
      to: to.trim(),
      text,
      when: when.trim() || null,
      body: body.trim() || null,
    };
    setSaving(true);
    try {
      const err = await onSave(edit, { successMsg: `Satır kaydedildi: ${line.file}:${line.line}` });
      if (err) setError(err);
    } finally {
      setSaving(false);
    }
  };

  return (
    <form onSubmit={(e) => { e.preventDefault(); void submit(); }} onKeyDown={(e) => onCtrlEnter(e, () => void submit())} style={{ display: "flex", flexDirection: "column" }}>
      <div style={{ display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
        <span className="uw-pill">{line.player ? "OYUNCU · reply" : "NPC · talk"}</span>
        <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)" }}>{line.state} → {line.to}</span>
        <button
          type="button"
          className="mono"
          title="Kaynak dosyada aç"
          style={{ marginLeft: "auto", border: "none", background: "transparent", color: "var(--link)", fontSize: "var(--fs-xs)", cursor: "pointer", textDecoration: "underline" }}
          onClick={() => onOpenSource(line.file, line.line)}
        >
          {line.file}:{line.line}
        </button>
      </div>
      <label style={fieldLabelStyle}>Metin</label>
      <textarea value={text} onChange={(e) => setText(e.target.value)} rows={4} style={{ ...fieldInputStyle, resize: "vertical" }} aria-label="Satır metni" />
      <label style={fieldLabelStyle}>Hedef durum (<span className="mono">-&gt;</span>)</label>
      <input value={to} onChange={(e) => setTo(e.target.value)} className="mono" style={monoInputStyle} aria-label="Hedef durum" />
      <label style={fieldLabelStyle}>Koşul (<span className="mono">when</span>)</label>
      <textarea value={when} onChange={(e) => setWhen(e.target.value)} rows={2} className="mono" style={{ ...monoInputStyle, resize: "vertical" }} placeholder="boş = koşulsuz" aria-label="Koşul" />
      <label style={fieldLabelStyle}>Gövde</label>
      <textarea value={body} onChange={(e) => setBody(e.target.value)} rows={4} className="mono" style={{ ...monoInputStyle, resize: "vertical" }} placeholder="boş = gövde yok" aria-label="Gövde" />
      {error ? <div style={errorBoxStyle}>{error}</div> : null}
      <div style={{ display: "flex", gap: 4, marginTop: 8, flexWrap: "wrap" }}>
        <button type="submit" className="uw-btn uw-btn-primary" disabled={saving} style={{ flex: 1 }}>
          <Save size={12} /> {saving ? "Kaydediliyor…" : "Kaydet (Ctrl+Enter)"}
        </button>
        <button type="button" className="uw-btn" onClick={reset} title="Formu geri al"><RotateCcw size={12} /> Geri Al</button>
      </div>
      <div style={{ display: "flex", gap: 4, marginTop: 4, flexWrap: "wrap" }}>
        <button type="button" className="uw-btn" onClick={() => onMove("up")} title="Yukarı taşı (Alt+↑)"><ArrowUp size={12} /></button>
        <button type="button" className="uw-btn" onClick={() => onMove("down")} title="Aşağı taşı (Alt+↓)"><ArrowDown size={12} /></button>
        <button type="button" className="uw-btn" onClick={onDuplicate} title="Kopyala / çoğalt (Ctrl+D)"><Copy size={12} /> Kopyala</button>
        <button type="button" className="uw-btn" onClick={onDelete} title="Sil (Delete) — onay + yedek"><Trash2 size={12} /> Sil</button>
      </div>
      <div style={noteStyle}>
        Kaydetme, diskteki dosya özetini (SHA-256) doğrular; dosya dışarıdan değiştiyse yazmayı reddeder.
        Her kayıt <span className="mono">.uw-studio/backups/hikaye/</span> altına yedek bırakır.
      </div>
    </form>
  );
}

export function NativeLineInspector(props: {
  state: string;
  line: NativeDialogLine;
  override?: StoryOverrideDecl;
  files: string[];
  writeFile: string;
  setWriteFile: (f: string) => void;
  onSave: SaveFn;
  onViewNative: () => void;
}) {
  const { state, line, override, files, writeFile, setWriteFile, onSave, onViewNative } = props;
  const [text, setText] = useState(override?.text ?? line.text);
  const [when, setWhen] = useState(override?.when ?? "");
  const [body, setBody] = useState(override?.body ?? "");
  const [wrap, setWrap] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const disabled = !!override?.disable;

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

  const submitEdit = async () => {
    const edit: StoryEdit = {
      kind: "dialog.override_native",
      file: override?.file ?? writeFile,
      state,
      index: line.native_index,
      mode: wrap ? "wrap" : "edit",
      text,
    };
    if (override) {
      edit.when = when.trim() || null;
      edit.body = body.trim() || null;
    } else {
      if (when.trim()) edit.when = when.trim();
      if (body.trim()) edit.body = body.trim();
    }
    await run(edit, { successMsg: `Native satır düzenlendi: dialog.${state}[${line.native_index}]` });
  };

  const target = `dialog.${state}[${line.native_index}]`;
  return (
    <form onSubmit={(e) => { e.preventDefault(); void submitEdit(); }} onKeyDown={(e) => onCtrlEnter(e, () => void submitEdit())} style={{ display: "flex", flexDirection: "column" }}>
      <div style={{ display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
        <span className="uw-pill">NATIVE</span>
        {override ? <span className="uw-pill" style={{ color: "var(--warning)", borderColor: "var(--warning)" }}>{disabled ? "GİZLİ" : "EZİLDİ"}</span> : null}
        <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)" }}>{target}</span>
      </div>
      <div style={{ ...noteStyle, marginTop: 4 }}>
        Konuşan: {nativeSpeakerLabel(line.speaker)} · hedef: <span className="mono">{line.to}</span> · kaynak: <span className="mono">{line.source}</span>
      </div>
      {disabled ? (
        <div style={warningBoxStyle}>
          Bu Native satır <span className="mono">when false</span> ile gizlenmiş (kaynak: {override?.file}:{override?.line}).
        </div>
      ) : null}
      <div style={{ background: "var(--bg)", border: "1px solid var(--border)", borderRadius: 2, padding: "6px 8px", marginTop: 6 }}>
        <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginBottom: 2 }}>Native özgün satır (salt okur)</div>
        <div style={{ fontSize: "var(--fs-md)", color: "var(--text)", whiteSpace: "pre-wrap" }}>{line.text}</div>
        {line.condition.length > 0 ? (
          <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 4, whiteSpace: "pre-wrap" }}>when: {opsSummary(line.condition)}</div>
        ) : null}
        {line.does.length > 0 ? (
          <div className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", marginTop: 2, whiteSpace: "pre-wrap" }}>gövde: {opsSummary(line.does)}</div>
        ) : null}
      </div>
      {override && override.text && override.text !== line.text && !disabled ? (
        <div style={{ ...noteStyle, color: "var(--warning)" }}>
          UW metni: “{override.text}” <span style={{ color: "var(--faint)" }}>(özgün: “{line.text}”)</span>
        </div>
      ) : null}
      <label style={fieldLabelStyle}>UW metni (ez)</label>
      <textarea value={text} onChange={(e) => setText(e.target.value)} rows={3} style={{ ...fieldInputStyle, resize: "vertical" }} aria-label="Native satır metni" />
      <label style={fieldLabelStyle}>Koşul (<span className="mono">when</span>, isteğe bağlı UW kodu)</label>
      <textarea
        value={when}
        onChange={(e) => setWhen(e.target.value)}
        rows={2}
        className="mono"
        style={{ ...monoInputStyle, resize: "vertical" }}
        placeholder={override ? "boş = override koşulu kaldırılır" : "boş = Native koşulu korunur"}
        aria-label="Native satır koşulu"
      />
      <label style={fieldLabelStyle}>Gövde (UW kodu; Native gövdesini korumak için <span className="mono">native()</span>)</label>
      <textarea
        value={body}
        onChange={(e) => setBody(e.target.value)}
        rows={3}
        className="mono"
        style={{ ...monoInputStyle, resize: "vertical" }}
        placeholder={override ? "boş = override gövdesi kaldırılır" : "boş = Native gövdesi korunur"}
        aria-label="Native satır gövdesi"
      />
      <label style={{ display: "flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)", marginTop: 6, color: "var(--text)" }}>
        <input type="checkbox" checked={wrap} onChange={(e) => setWrap(e.target.checked)} />
        Sarmala: gövde başına <span className="mono">native()</span> eklenir (Native gövdesi korunur)
      </label>
      {!override ? (
        <FileSelect value={writeFile} onChange={setWriteFile} files={files} label="Override yazılacak dosya (.uw)" />
      ) : (
        <div style={noteStyle}>Mevcut override kaynağı: <span className="mono">{override.file}:{override.line}</span></div>
      )}
      <div style={noteStyle}>
        {override
          ? "Bu alanları boşaltmak override koşulunu/gövdesini kaldırır; Native satırın kendisi asla silinmez."
          : "Metni/koşulu/gövdeyi değiştirmek Native satırı silmez; yalnız UW override kaydı yazılır. Koşul boşsa Native koşulu korunur."}
      </div>
      {error ? <div style={errorBoxStyle}>{error}</div> : null}
      <div style={{ display: "flex", gap: 4, marginTop: 8, flexWrap: "wrap" }}>
        <button type="submit" className="uw-btn uw-btn-primary" disabled={saving} style={{ flex: 1 }}>
          <Save size={12} /> {saving ? "Kaydediliyor…" : disabled ? "Geri aç / Kaydet" : override ? "Kaydet" : "Ez (kaydet)"}
        </button>
        <button
          type="button"
          className="uw-btn"
          disabled={saving}
          onClick={() => void run({ kind: "dialog.override_native", file: override?.file ?? writeFile, state, index: line.native_index, mode: "disable" }, { successMsg: `Native satır gizlendi: ${target}` })}
          title="Native satırı when false ile gizle (silinmez)"
        >
          <EyeOff size={12} /> Gizle
        </button>
      </div>
      <div style={{ display: "flex", gap: 4, marginTop: 4, flexWrap: "wrap" }}>
        {override ? (
          <button
            type="button"
            className="uw-btn"
            disabled={saving}
            onClick={() =>
              void run(
                { kind: "dialog.override_native", file: override.file, state, index: line.native_index, mode: "remove" },
                { confirm: "Bu Native satırdaki UW override kaydı silinecek; satır özgün Native hâline dönecek. Devam edilsin mi?", successMsg: `Override kaldırıldı: ${target}` },
              )
            }
          >
            <RotateCcw size={12} /> Native hâline döndür
          </button>
        ) : null}
        <button type="button" className="uw-btn" onClick={onViewNative} title="Native kodu görüntüle (atlas)">
          <Code2 size={12} /> Kaynağı aç
        </button>
      </div>
    </form>
  );
}

export function NewDialogCard(props: { decl: StoryNewDialog; onOpenTables: () => void }) {
  const { decl, onOpenTables } = props;
  return (
    <div style={{ padding: 10, display: "flex", flexDirection: "column", gap: 6 }}>
      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
        <span className="uw-pill">UW diyalog kaydı (ham)</span>
        <span className="mono" style={{ fontSize: "var(--fs-md)", color: "var(--text-strong)" }}>new dialog.{decl.id}</span>
        <span className="mono" style={{ marginLeft: "auto", fontSize: "var(--fs-xs)", color: "var(--faint)" }}>{decl.file}:{decl.line}</span>
      </div>
      <div style={noteStyle}>
        P0'da <span className="mono">new dialog.&lt;id&gt;</span> kaydı salt okur karttır: koşul/sonuç blokları kayıt katmanında ham metindir ve
        akış grafına düğüm olarak girmez. Tipli graf düzenlemesi P1'dedir.
      </div>
      <pre className="mono uw-scroll" style={{ margin: 0, padding: 8, background: "var(--surface)", border: "1px solid var(--border)", borderRadius: 2, fontSize: "var(--fs-sm)", color: "var(--text)", whiteSpace: "pre-wrap", maxHeight: 360 }}>{decl.raw}</pre>
      <div>
        <button type="button" className="uw-btn" onClick={onOpenTables}>Tablo Editörü'nde aç</button>
      </div>
    </div>
  );
}
