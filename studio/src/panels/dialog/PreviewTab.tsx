// Story Atelier - Preview tab: honest static imitation of the in-game menu and
// dialog screens. Conditions are never executed; the user can assume a
// condition true/false per item and the preview marks every such assumption.
// `uw_sim` has no dialog machine yet (V11), so "step by step" is a disabled hint.

import { useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { ArrowLeft, ChevronRight, Eye, Play, RotateCcw, Search } from "lucide-react";
import type { FlowGraphDoc } from "../../api";
import {
  clip,
  includesTr,
  mergeNativeLines,
  meshDisplayName,
  nativeSpeakerLabel,
  type DialogStateMeta,
  type MenuEntry,
  type MenuOptionRow,
  type NativeDialogLine,
  type PreviewDraft,
  type StoryIndex,
} from "./story";

type Assumption = "true" | "false";
type AssumptionMap = Record<string, Assumption | undefined>;

export interface PreviewTabProps {
  compact: boolean;
  index: StoryIndex | null;
  doc?: FlowGraphDoc | null;
  states: DialogStateMeta[];
  menus: MenuEntry[];
  nativeLines: Record<string, NativeDialogLine[]>;
  ensureNativeLines: (state: string) => Promise<NativeDialogLine[]>;
  previewMode: "dialog" | "menu";
  setPreviewMode: (m: "dialog" | "menu") => void;
  targetState: string | null;
  setTargetState: (s: string | null) => void;
  targetMenuKey: string | null;
  setTargetMenuKey: (k: string | null) => void;
  assumptions: AssumptionMap;
  setAssumption: (key: string, value: Assumption | undefined) => void;
  draft: PreviewDraft | null;
  onRefresh: () => void;
}

function splitHoles(text: string): Array<{ kind: "text" | "hole" | "nl"; value: string }> {
  const out: Array<{ kind: "text" | "hole" | "nl"; value: string }> = [];
  const lines = text.replace(/\r\n/g, "\n").split("^");
  lines.forEach((line, li) => {
    if (li > 0) out.push({ kind: "nl", value: "\n" });
    const re = /\{[^{}]*\}/g;
    let last = 0;
    let m: RegExpExecArray | null;
    while ((m = re.exec(line))) {
      if (m.index > last) out.push({ kind: "text", value: line.slice(last, m.index) });
      out.push({ kind: "hole", value: m[0] });
      last = m.index + m[0].length;
    }
    if (last < line.length) out.push({ kind: "text", value: line.slice(last) });
  });
  return out;
}

function holesOf(text: string): string[] {
  return splitHoles(text)
    .filter((p) => p.kind === "hole")
    .map((p) => p.value);
}

function RenderText({ text }: { text: string }) {
  const parts = splitHoles(text ?? "");
  return (
    <>
      {parts.map((p, i) => {
        if (p.kind === "nl") return <br key={i} />;
        if (p.kind === "hole") {
          return (
            <span
              key={i}
              title="Metin deliği: çözülmez, oyun içinde dolar"
              className="mono"
              style={{
                color: "var(--warning)",
                background: "var(--warning-soft)",
                border: "1px solid var(--warning)",
                borderRadius: 2,
                padding: "0 3px",
                fontSize: "0.9em",
              }}
            >
              {p.value}
            </span>
          );
        }
        return <span key={i}>{p.value}</span>;
      })}
    </>
  );
}

function assumptionLabel(a: Assumption | undefined): string {
  if (a === "true") return "varsayıldı ✓";
  if (a === "false") return "varsayıldı ✗";
  return "değerlendirilmedi";
}

function AssumptionControl(props: {
  id: string;
  label: string;
  hint: string;
  value: Assumption | undefined;
  onChange: (v: Assumption | undefined) => void;
}) {
  const { id, label, hint, value, onChange } = props;
  return (
    <div style={{ padding: "5px 0", borderBottom: "1px solid var(--border)" }}>
      <div style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)" }} title={label}>{clip(label, 54)}</div>
      <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 1 }} title={hint}>koşul: {clip(hint, 64)}</div>
      <div style={{ display: "flex", gap: 3, marginTop: 4 }}>
        <button
          type="button"
          className="uw-btn"
          aria-pressed={value === "true"}
          aria-label={`${id} doğru varsay`}
          style={btnSmall(value === "true" ? "var(--success)" : undefined)}
          onClick={() => onChange(value === "true" ? undefined : "true")}
        >
          Doğru varsay
        </button>
        <button
          type="button"
          className="uw-btn"
          aria-pressed={value === "false"}
          aria-label={`${id} yanlış varsay`}
          style={btnSmall(value === "false" ? "var(--error)" : undefined)}
          onClick={() => onChange(value === "false" ? undefined : "false")}
        >
          Yanlış varsay
        </button>
        <button
          type="button"
          className="uw-btn"
          aria-pressed={value === undefined}
          style={btnSmall(value === undefined ? "var(--muted)" : undefined)}
          onClick={() => onChange(undefined)}
        >
          Değerlendirilmedi
        </button>
      </div>
    </div>
  );
}

function btnSmall(color?: string): CSSProperties {
  return {
    height: 21,
    fontSize: "var(--fs-xs)",
    padding: "0 5px",
    borderColor: color ?? undefined,
    color: color ?? undefined,
  };
}

/** Effective option rows for a menu (project decl / Native flow / extends / overrides merged in main). */
function useEffectiveMenu(
  entry: MenuEntry | null,
  draft: PreviewDraft | null,
): { text: string; backgroundMesh: string | null; options: MenuOptionRow[]; isDraft: boolean } {
  const isDraft = !!entry && draft?.kind === "menu" && draft.menuKey === entry.key;
  const text = isDraft && draft?.text !== undefined ? draft.text : entry?.text ?? "";
  const backgroundMesh =
    isDraft && draft?.backgroundMesh !== undefined ? draft.backgroundMesh : entry?.backgroundMesh ?? null;
  const draftOpt = entry && draft?.kind === "option" && draft.menuKey === entry.key ? draft : null;
  let options = entry?.options ?? [];
  if (draftOpt) {
    if (options.some((o) => o.key === draftOpt.optionKey)) {
      options = options.map((o) =>
        o.key === draftOpt.optionKey
          ? { ...o, text: draftOpt.text ?? o.text, when: (draftOpt.when ?? "").trim() ? draftOpt.when ?? null : null, body: draftOpt.body ?? o.body }
          : o,
      );
    } else {
      options = [
        ...options,
        {
          key: `draft:${draftOpt.optionKey ?? "new"}`,
          id: draftOpt.optionKey ?? "yeni",
          text: draftOpt.text ?? "",
          when: (draftOpt.when ?? "").trim() ? draftOpt.when ?? null : null,
          body: draftOpt.body ?? "",
          conditionSummary: "",
          goesTo: [],
          kind: "new",
          edited: true,
          hidden: false,
          conditional: !!(draftOpt.when ?? "").trim(),
        },
      ];
    }
  }
  return { text, backgroundMesh, options, isDraft };
}

export default function PreviewTab(props: PreviewTabProps) {
  const {
    compact,
    index,
    states,
    menus,
    nativeLines,
    ensureNativeLines,
    previewMode,
    setPreviewMode,
    targetState,
    setTargetState,
    targetMenuKey,
    setTargetMenuKey,
    assumptions,
    setAssumption,
    draft,
    onRefresh,
  } = props;

  const [query, setQuery] = useState("");
  const [ended, setEnded] = useState<string | null>(null);
  const [menuPage, setMenuPage] = useState(0);
  const [navNote, setNavNote] = useState<string | null>(null);
  const historyRef = useRef<Array<{ mode: "dialog" | "menu"; target: string }>>([]);

  const selectedState = targetState ?? states[0]?.state ?? null;
  const selectedMenu = useMemo(
    () => menus.find((m) => m.key === targetMenuKey) ?? menus[0] ?? null,
    [menus, targetMenuKey],
  );

  useEffect(() => {
    if (previewMode === "dialog" && selectedState) {
      void ensureNativeLines(selectedState);
    }
  }, [previewMode, selectedState, ensureNativeLines]);

  useEffect(() => {
    setMenuPage(0);
    setNavNote(null);
    setEnded(null);
  }, [selectedState, targetMenuKey, previewMode]);

  const navigate = (mode: "dialog" | "menu", target: string) => {
    const cur = previewMode === "dialog" ? selectedState : selectedMenu?.key ?? null;
    if (cur) historyRef.current.push({ mode: previewMode, target: cur });
    if (mode === "dialog") {
      if (target === "close_window" || target === "__end__") {
        setPreviewMode("dialog");
        setEnded(target);
        // Close window ends the conversation: show the end card under the state header.
        if (target === "__end__") setEnded("close_window");
        return;
      }
      setEnded(null);
      setPreviewMode("dialog");
      setTargetState(target);
    } else {
      setEnded(null);
      setPreviewMode("menu");
      setTargetMenuKey(target);
    }
  };

  const goBack = () => {
    const prev = historyRef.current.pop();
    if (!prev) return;
    setEnded(null);
    setPreviewMode(prev.mode);
    if (prev.mode === "dialog") setTargetState(prev.target);
    else setTargetMenuKey(prev.target);
  };

  const uwLines = useMemo(
    () => (selectedState ? (index?.dialogs ?? []).filter((l) => l.state === selectedState) : []),
    [index, selectedState],
  );

  const nativeMerged = useMemo(() => {
    if (!selectedState) return [];
    const cached = nativeLines[selectedState] ?? [];
    return mergeNativeLines(selectedState, cached, index);
  }, [selectedState, nativeLines, index]);

  // Draft line merged into the state's UW lines (edit replaces by origin, add appends).
  const effectiveUwLines = useMemo(() => {
    if (!selectedState || draft?.kind !== "line" || draft.state !== selectedState) return uwLines;
    const base = uwLines.map((l) => ({ ...l, isDraft: false }));
    const keyOf = (file: string, line: number) => `uw:${file}:${line}`;
    if (draft.lineKey && base.some((l) => keyOf(l.file, l.line) === draft.lineKey)) {
      return base.map((l) =>
        keyOf(l.file, l.line) === draft.lineKey
          ? {
              ...l,
              isDraft: true,
              text: draft.text ?? l.text,
              to: draft.to ?? l.to,
              player: draft.player ?? l.player,
              when: (draft.when ?? "").trim() ? draft.when ?? null : null,
              body: draft.body ?? l.body,
            }
          : l,
      );
    }
    if (!draft.lineKey) {
      return [
        ...base,
        {
          state: selectedState,
          to: draft.to ?? "close_window",
          player: draft.player ?? false,
          text: draft.text ?? "",
          when: (draft.when ?? "").trim() ? draft.when ?? null : null,
          body: draft.body ?? "",
          has_body: !!(draft.body ?? "").trim(),
          file: "(taslak)",
          line: 0,
          end_line: 0,
          isDraft: true,
        },
      ];
    }
    return base.map((l) => ({ ...l, isDraft: false }));
  }, [uwLines, draft, selectedState]);

  // Dialog rows in true engine order: UW lines first, then Native lines (overrides merged).
  type PreviewLine = {
    key: string;
    origin: "uw" | "native";
    player: boolean;
    speakerLabel: string;
    text: string;
    originalText?: string;
    to: string;
    when: string | null;
    conditionSummary: string;
    conditional: boolean;
    body: string;
    source: string;
    isDraft?: boolean;
    hidden: boolean;
    override?: { text?: string | null; disable?: boolean };
  };

  const npcLines: PreviewLine[] = useMemo(() => {
    if (!selectedState) return [];
    const out: PreviewLine[] = [];
    for (const l of effectiveUwLines) {
      if (l.player) continue;
      out.push({
        key: `${selectedState}:npc:uw:${l.file}:${l.line}`,
        origin: "uw",
        player: false,
        speakerLabel: "Karşı taraf (talk)",
        text: l.text,
        to: l.to,
        when: l.when,
        conditionSummary: l.when ?? "",
        conditional: !!l.when,
        body: l.body,
        source: `${l.file}:${l.line}`,
        isDraft: (l as { isDraft?: boolean }).isDraft,
        hidden: false,
      });
    }
    for (const { line, override } of nativeMerged) {
      if (line.speaker.flags.includes("plyr")) continue;
      const hidden = !!override?.disable;
      const text = override?.text ?? line.text;
      const when = override?.when ?? null;
      out.push({
        key: `${selectedState}:npc:native:${line.native_index}`,
        origin: "native",
        player: false,
        speakerLabel: nativeSpeakerLabel(line.speaker),
        text,
        originalText: line.text,
        to: line.to,
        when,
        conditionSummary: when ?? line.condition.map((o) => `${o.op}(${o.args.join(", ")})`).join(" · "),
        conditional: !!when || line.condition.length > 0,
        body: override?.body ?? "",
        source: line.source,
        hidden,
        override: override ? { text: override.text, disable: override.disable } : undefined,
      });
    }
    return out;
  }, [selectedState, effectiveUwLines, nativeMerged]);

  const replyLines: PreviewLine[] = useMemo(() => {
    if (!selectedState) return [];
    const out: PreviewLine[] = [];
    for (const l of effectiveUwLines) {
      if (!l.player) continue;
      out.push({
        key: `${selectedState}:reply:uw:${l.file}:${l.line}`,
        origin: "uw",
        player: true,
        speakerLabel: "Oyuncu (reply)",
        text: l.text,
        to: l.to,
        when: l.when,
        conditionSummary: l.when ?? "",
        conditional: !!l.when,
        body: l.body,
        source: `${l.file}:${l.line}`,
        isDraft: (l as { isDraft?: boolean }).isDraft,
        hidden: false,
      });
    }
    for (const { line, override } of nativeMerged) {
      if (!line.speaker.flags.includes("plyr")) continue;
      const hidden = !!override?.disable;
      out.push({
        key: `${selectedState}:reply:native:${line.native_index}`,
        origin: "native",
        player: true,
        speakerLabel: "Oyuncu (Native)",
        text: override?.text ?? line.text,
        originalText: line.text,
        to: line.to,
        when: override?.when ?? null,
        conditionSummary: override?.when ?? line.condition.map((o) => `${o.op}(${o.args.join(", ")})`).join(" · "),
        conditional: !!override?.when || line.condition.length > 0,
        body: override?.body ?? "",
        source: line.source,
        hidden,
        override: override ? { text: override.text, disable: override.disable } : undefined,
      });
    }
    return out;
  }, [selectedState, effectiveUwLines, nativeMerged]);

  const visibleNpc = npcLines.filter((l) => !l.hidden && assumptions[l.key] !== "false");
  const hiddenByAssumptionNpc = npcLines.filter((l) => !l.hidden && assumptions[l.key] === "false");
  const visibleReplies = replyLines.filter((l) => !l.hidden && assumptions[l.key] !== "false");

  const firstNpc = visibleNpc[0] ?? null;
  const firstUnconditional =
    firstNpc && (!firstNpc.conditional || assumptions[firstNpc.key] === "true");

  // Menu preview
  const effMenu = useEffectiveMenu(selectedMenu, draft);
  const menuVisibleOptions = effMenu.options
    .filter((o) => !o.hidden && assumptions[`${selectedMenu?.key}:opt:${o.id}`] !== "false")
    .map((o) => ({ ...o, when: (draft?.kind === "option" && draft.menuKey === selectedMenu?.key && draft.optionKey === o.key) ? (draft.when ?? "").trim() ? draft.when ?? null : null : o.when }));
  // The in-game menu shows at most 16 entries per page; extra options are
  // split into pages reached through the 16th "DEVAMI" entry.
  const MENU_PAGE_ITEMS = 14;
  const pageStart = menuPage * MENU_PAGE_ITEMS;
  const pageOptions = menuVisibleOptions.slice(pageStart, pageStart + MENU_PAGE_ITEMS);
  const remainingCount = menuVisibleOptions.length - (pageStart + pageOptions.length);
  const showMore = remainingCount > 0;

  const menuClickOption = (opt: MenuOptionRow) => {
    const target = opt.goesTo.find((g) => g.to);
    if (!target) {
      setNavNote(`Statik önizleme: "${opt.text}" seçildi; bu seçeneğin grafikte bilinen hedefi yok. İşlemler çalıştırılmaz.`);
      return;
    }
    let dest = target.to;
    if (dest.startsWith("mnu_") || dest.startsWith("menu_")) {
      const found = menus.find(
        (m) =>
          m.flowNode?.id === dest ||
          m.key === `native:${dest.replace(/^menu_/, "")}` ||
          m.key === `project:${dest.replace(/^mnu_/, "")}` ||
          dest.endsWith(`_${m.name}`),
      );
      if (found) {
        navigate("menu", found.key);
        return;
      }
    }
    if (dest.startsWith("dialog:")) {
      navigate("dialog", dest.slice(7));
      return;
    }
    dest = dest.replace(/^dialog:/, "");
    if (states.some((s) => s.state === dest)) {
      navigate("dialog", dest);
      return;
    }
    setNavNote(`Statik gezinme: hedef "${target.to}" (${target.op}) bu önizlemede açılamadı; işlemler çalıştırılmaz.`);
  };

  const dialogSource = useMemo(() => {
    const parts: string[] = [];
    for (const l of [...effectiveUwLines, ...(selectedState ? (index?.overrideDialogs ?? []).filter((o) => o.state === selectedState) : [])]) {
      if ("file" in l && l.file) parts.push(l.file);
    }
    if (selectedState) {
      const inIndex = index?.dialogs.some((l) => l.state === selectedState) || index?.overrideDialogs.some((o) => o.state === selectedState);
      if (!inIndex) parts.push("Native (atlas)");
    }
    return [...new Set(parts)].join(", ") || "—";
  }, [effectiveUwLines, selectedState, index]);

  const targetList = previewMode === "dialog"
    ? states.map((s) => ({ key: s.state, label: s.state, sub: `${s.uwCount} UW · ${s.nativeCount} Native`, state: s }))
    : menus.map((m) => ({ key: m.key, label: m.name, sub: `${m.native ? "Native" : "UW"} · ${m.options.length} seçenek`, menu: m }));

  const filteredTargets = targetList.filter(
    (t) => !query.trim() || includesTr(t.label, query) || includesTr(t.sub, query),
  );

  const assumptionsForCurrent: Array<{ key: string; label: string; hint: string }> = useMemo(() => {
    if (previewMode === "dialog") {
      return [...npcLines, ...replyLines]
        .filter((l) => !l.hidden && l.conditional)
        .map((l) => ({
          key: l.key,
          label: `${l.origin === "uw" ? "UW" : "Native"} ${l.player ? "oyuncu" : "NPC"}: ${clip(l.text, 46)}`,
          hint: l.conditionSummary || l.when || "koşullu",
        }));
    }
    const e = selectedMenu;
    if (!e) return [];
    return effMenu.options
      .filter((o) => !o.hidden && (o.conditional || !!o.when))
      .map((o) => ({
        key: `${e.key}:opt:${o.id}`,
        label: `${o.kind === "native" ? "Native" : "UW"} seçenek: ${clip(o.text || o.id, 46)}`,
        hint: o.when || o.conditionSummary || "koşullu",
      }));
  }, [previewMode, npcLines, replyLines, selectedMenu, effMenu.options]);

  const dialogHoles = useMemo(() => {
    const seen = new Set<string>();
    const out: Array<{ token: string; from: string }> = [];
    const add = (text: string, from: string) => {
      for (const h of holesOf(text)) {
        const k = `${from}:${h}`;
        if (!seen.has(k)) {
          seen.add(k);
          out.push({ token: h, from });
        }
      }
    };
    if (previewMode === "dialog") {
      if (firstNpc) add(firstNpc.text, "aday #1");
      for (const r of visibleReplies) add(r.text, "cevap");
    } else {
      add(effMenu.text, "menü metni");
      for (const o of effMenu.options) add(o.text, `seçenek ${o.id}`);
    }
    return out;
  }, [previewMode, firstNpc, visibleReplies, effMenu]);

  const stageStyle: CSSProperties = {
    background: "linear-gradient(160deg, #15110d 0%, #221a12 55%, #120e0a 100%)",
    color: "#efe2c8",
    borderRadius: 3,
    border: "1px solid var(--border-strong)",
    position: "relative",
    overflow: "hidden",
    width: "100%",
    aspectRatio: compact ? undefined : "16 / 9",
    minHeight: compact ? 190 : 320,
    display: "flex",
    flexDirection: "column",
  };

  const header = (
    <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", padding: "6px 10px", borderBottom: "1px solid var(--border)", background: "var(--surface)" }}>
      <Eye size={13} color="var(--accent)" />
      <span style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>Önizleme — taklit; koşullar değerlendirilmedi</span>
      <span className="uw-pill">statik</span>
      <span style={{ marginLeft: "auto", display: "inline-flex", gap: 4 }}>
        <button type="button" className="uw-btn" aria-pressed={previewMode === "dialog"} style={{ height: 22, fontSize: "var(--fs-xs)" }} onClick={() => setPreviewMode("dialog")}>Diyalog</button>
        <button type="button" className="uw-btn" aria-pressed={previewMode === "menu"} style={{ height: 22, fontSize: "var(--fs-xs)" }} onClick={() => setPreviewMode("menu")}>Menü</button>
        <button type="button" className="uw-btn" style={{ height: 22, fontSize: "var(--fs-xs)" }} disabled title="Yakında: uw_sim diyalog desteği gerekli (V11)">
          <Play size={11} /> Adım adım dene — yakında
        </button>
      </span>
    </div>
  );

  const stage = (
    <div style={stageStyle}>
      <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "6px 10px", fontSize: "var(--fs-sm)", color: "#c9b795", borderBottom: "1px solid rgba(255,255,255,0.08)" }}>
        <span style={{ fontWeight: 600 }}>
          {previewMode === "dialog" ? `Durum: dialog.${selectedState ?? "?"}` : `Menü: ${selectedMenu?.name ?? "?"}`}
        </span>
        <span style={{ opacity: 0.75 }}>
          {previewMode === "dialog" ? "Sıra: UW satırları → Native satırları" : selectedMenu?.native ? "Kaynak: Native menü" : "Kaynak: UW menü"}
        </span>
        {previewMode === "dialog" && draft?.kind === "line" && draft.state === selectedState ? <span className="uw-pill">taslak</span> : null}
        {effMenu.isDraft ? <span className="uw-pill">taslak</span> : null}
        <span style={{ marginLeft: "auto" }}>
          {previewMode === "dialog" ? dialogSource : selectedMenu?.file ? `${selectedMenu.file}:${selectedMenu.line}` : selectedMenu?.source ?? ""}
        </span>
      </div>
      {previewMode === "dialog" ? (
        ended === "close_window" ? (
          <div style={{ flex: 1, display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center", padding: 18, textAlign: "center" }}>
            <div style={{ fontSize: "var(--fs-lg)", fontWeight: 600 }}>Konuşma biter — close_window</div>
            <div style={{ fontSize: "var(--fs-sm)", opacity: 0.75, marginTop: 6 }}>Statik gezinme: sohbet burada kapanır; işlemler çalıştırılmaz.</div>
            <button type="button" className="uw-btn" style={{ marginTop: 10 }} onClick={() => { setEnded(null); historyRef.current.pop(); }}>
              <RotateCcw size={12} /> Önizlemeye dön
            </button>
          </div>
        ) : !selectedState ? (
          <div style={{ flex: 1, display: "flex", alignItems: "center", justifyContent: "center", opacity: 0.7, fontSize: "var(--fs-md)" }}>
            Önizlenecek bir diyalog durumu seçin.
          </div>
        ) : (
          <div className="uw-scroll" style={{ flex: 1, padding: "12px 16px", display: "flex", flexDirection: "column", gap: 10 }}>
            {firstNpc ? (
              <div style={{ background: "rgba(0,0,0,0.28)", border: "1px solid rgba(255,255,255,0.12)", borderRadius: 3, padding: "10px 12px" }}>
                <div style={{ display: "flex", alignItems: "center", gap: 6, fontSize: "var(--fs-xs)", color: "#c9b795", marginBottom: 4 }}>
                  <span>{firstNpc.speakerLabel}</span>
                  <span style={{ marginLeft: "auto" }}>
                    aday #1 ({firstNpc.origin === "uw" ? "UW" : "Native"})
                  </span>
                  {firstNpc.conditional ? (
                    <span className="uw-pill" title={firstNpc.conditionSummary}>koşullu: {assumptionLabel(assumptions[firstNpc.key])}</span>
                  ) : null}
                  {firstNpc.isDraft ? <span className="uw-pill">taslak</span> : null}
                </div>
                <div style={{ fontSize: "var(--fs-lg)", lineHeight: 1.55 }}>
                  <RenderText text={firstNpc.text} />
                </div>
                {firstNpc.conditional && firstNpc.conditionSummary ? (
                  <div className="mono" style={{ fontSize: "var(--fs-xs)", opacity: 0.65, marginTop: 5 }}>when {firstNpc.conditionSummary}</div>
                ) : null}
                <div style={{ fontSize: "var(--fs-xs)", opacity: 0.65, marginTop: 5 }}>hedef: {firstNpc.to} · {firstNpc.source}</div>
              </div>
            ) : (
              <div style={{ background: "rgba(0,0,0,0.28)", border: "1px solid rgba(255,255,255,0.12)", borderRadius: 3, padding: "10px 12px", fontSize: "var(--fs-md)", opacity: 0.85 }}>
                Bu durumda gösterilecek NPC (talk) satırı yok. Native satırları yükleniyor ya da durum yalnız oyuncu cevaplarından oluşuyor.
              </div>
            )}
            <div>
              <div style={{ fontSize: "var(--fs-sm)", opacity: 0.8, marginBottom: 4 }}>— cevap seçenekleri (reply) —</div>
              {visibleReplies.length === 0 ? (
                <div style={{ fontSize: "var(--fs-sm)", opacity: 0.6 }}>Eşleşen oyuncu cevabı yok.</div>
              ) : (
                <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                  {visibleReplies.map((r) => (
                    <button
                      key={r.key}
                      type="button"
                      onClick={() => navigate("dialog", r.to)}
                      style={{
                        textAlign: "left",
                        background: "rgba(255,255,255,0.04)",
                        border: "1px solid rgba(255,255,255,0.1)",
                        borderRadius: 2,
                        padding: "5px 8px",
                        color: "#efe2c8",
                        cursor: "pointer",
                        fontSize: "var(--fs-md)",
                      }}
                    >
                      <span style={{ color: "#d8b46a" }}>▸ </span>
                      <RenderText text={r.text} />
                      <span style={{ float: "right", fontSize: "var(--fs-xs)", opacity: 0.65 }}>({r.to})</span>
                      <span style={{ display: "block", fontSize: "var(--fs-xs)", opacity: 0.6, marginTop: 1 }}>
                        {r.origin === "uw" ? "UW" : "Native"} · {r.speakerLabel}
                        {r.conditional ? ` · koşullu: ${assumptionLabel(assumptions[r.key])}` : ""}
                        {r.isDraft ? " · taslak" : ""}
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </div>
            {visibleNpc.length > 1 || hiddenByAssumptionNpc.length > 0 ? (
              <div style={{ fontSize: "var(--fs-sm)", opacity: 0.8 }}>
                Sıradaki adaylar:
                {visibleNpc.slice(1).map((l, i) => {
                  const shadowed = firstUnconditional && firstNpc?.origin === "uw" && l.origin === "native";
                  return (
                    <div key={l.key} style={{ marginTop: 3, opacity: shadowed ? 0.55 : 0.9 }}>
                      • [{l.origin === "uw" ? "UW" : "NATIVE"}] “{clip(l.text, 68)}”
                      {l.conditional ? ` · koşullu: ${assumptionLabel(assumptions[l.key])}` : ""}
                      {shadowed ? " · bu satır gölgelendi" : i >= 0 ? "" : ""}
                    </div>
                  );
                })}
                {hiddenByAssumptionNpc.map((l) => (
                  <div key={`h-${l.key}`} style={{ marginTop: 3, opacity: 0.45, textDecoration: "line-through" }}>
                    • [{l.origin === "uw" ? "UW" : "NATIVE"}] “{clip(l.text, 60)}” — varsayılan yanlış
                  </div>
                ))}
              </div>
            ) : null}
          </div>
        )
      ) : !selectedMenu ? (
        <div style={{ flex: 1, display: "flex", alignItems: "center", justifyContent: "center", opacity: 0.7, fontSize: "var(--fs-md)" }}>
          Önizlenecek bir menü seçin.
        </div>
      ) : (
        <div className="uw-scroll" style={{ flex: 1, padding: "12px 16px", display: "flex", flexDirection: "column", gap: 10 }}>
          <div style={{ position: "relative", minHeight: 150, border: "1px solid rgba(255,255,255,0.1)", borderRadius: 3, background: "rgba(0,0,0,0.28)", padding: "10px 12px" }}>
            {effMenu.backgroundMesh ? (
              <div style={{ position: "absolute", right: 8, top: 6, fontSize: "var(--fs-xs)", color: "#c9b795", border: "1px solid rgba(255,255,255,0.2)", borderRadius: 2, padding: "1px 5px" }}>
                arka plan: mesh.{meshDisplayName(effMenu.backgroundMesh)} · doku taklit
              </div>
            ) : (
              <div style={{ position: "absolute", right: 8, top: 6, fontSize: "var(--fs-xs)", color: "#c9b795", opacity: 0.7 }}>arka plan: yok</div>
            )}
            <div style={{ fontSize: "var(--fs-lg)", lineHeight: 1.55, paddingRight: 120, marginTop: 4 }}>
              <RenderText text={effMenu.text || "(menü metni boş)"} />
            </div>
            <div style={{ display: "flex", flexWrap: "wrap", gap: 4, marginTop: 10 }}>
              {(selectedMenu.flags ?? []).map((f) => (
                <span key={f} style={{ fontSize: "var(--fs-xs)", color: "#d8b46a", border: "1px solid #8a6a35", borderRadius: 2, padding: "0 4px" }}>{f}</span>
              ))}
              {selectedMenu.textColor ? (
                <span style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: "var(--fs-xs)", color: "#d8b46a" }}>
                  <span style={{ width: 10, height: 10, background: selectedMenu.textColor, border: "1px solid #fff3", display: "inline-block" }} />
                  yazı rengi {selectedMenu.textColor}
                </span>
              ) : null}
              {selectedMenu.backgroundConditional ? (
                <span style={{ fontSize: "var(--fs-xs)", color: "#e0a35a", border: "1px solid #a46c2a", borderRadius: 2, padding: "0 4px" }}>
                  koşullu arka planlar olabilir; tek mesh hepsini ezebilir
                </span>
              ) : null}
            </div>
          </div>
          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            {menuPage > 0 ? (
              <button type="button" className="uw-btn" style={{ alignSelf: "flex-start", background: "rgba(255,255,255,0.06)", color: "#efe2c8" }} onClick={() => setMenuPage((p) => Math.max(0, p - 1))}>
                ← Geri
              </button>
            ) : null}
            {pageOptions.map((o) => (
              <button
                key={o.key}
                type="button"
                onClick={() => menuClickOption(o)}
                style={{
                  textAlign: "left",
                  background: "rgba(255,255,255,0.04)",
                  border: "1px solid rgba(255,255,255,0.1)",
                  borderRadius: 2,
                  padding: "5px 8px",
                  color: "#efe2c8",
                  cursor: "pointer",
                  fontSize: "var(--fs-md)",
                }}
              >
                <span style={{ color: "#d8b46a" }}>▸ </span>
                <RenderText text={o.text || o.id} />
                <span style={{ fontSize: "var(--fs-xs)", opacity: 0.65, marginLeft: 6 }}>
                  {o.kind === "native" ? "Native" : o.kind === "override" ? "Native (ezik)" : "UW"}
                  {o.hidden ? " · gizli" : ""}
                  {o.conditional || o.when ? ` · koşullu: ${assumptionLabel(assumptions[`${selectedMenu.key}:opt:${o.id}`])}` : ""}
                  {o.edited ? " · değişti" : ""}
                </span>
              </button>
            ))}
            {showMore ? (
              <button type="button" className="uw-btn" style={{ alignSelf: "flex-start", background: "rgba(255,255,255,0.06)", color: "#efe2c8" }} onClick={() => setMenuPage((p) => p + 1)}>
                DEVAMI ({remainingCount} seçenek) <ChevronRight size={12} />
              </button>
            ) : null}
            {menuVisibleOptions.length === 0 ? <div style={{ fontSize: "var(--fs-sm)", opacity: 0.6 }}>Görünür seçenek yok.</div> : null}
          </div>
          {navNote ? <div style={{ fontSize: "var(--fs-sm)", color: "#e0c58f", borderTop: "1px solid rgba(255,255,255,0.1)", paddingTop: 6 }}>{navNote}</div> : null}
        </div>
      )}
      <div style={{ padding: "5px 10px", fontSize: "var(--fs-xs)", color: "#b8a584", borderTop: "1px solid rgba(255,255,255,0.08)", display: "flex", gap: 10, flexWrap: "wrap" }}>
        <span>Statik: işlemler çalıştırılmaz; metin delikleri çözülmez.</span>
        <span>Yazı tipi/kutu oyun içi birebir değildir (taklit).</span>
        <span>uw_sim diyalog desteği yok (V11).</span>
      </div>
    </div>
  );

  const inspector = (
    <div style={{ width: compact ? "100%" : 300, flexShrink: 0, borderLeft: compact ? "none" : "1px solid var(--border)", borderTop: compact ? "1px solid var(--border)" : "none", background: "var(--surface)", display: "flex", flexDirection: "column", minHeight: 0 }}>
      <div style={{ padding: "7px 10px", borderBottom: "1px solid var(--border)", fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)" }}>
        Koşul varsayımları <span style={{ fontWeight: 400, color: "var(--muted)" }}>(kullanıcı varsayımı; kaynağa yazılmaz)</span>
      </div>
      <div className="uw-scroll" style={{ padding: "4px 10px 10px", flex: 1, maxHeight: compact ? 180 : undefined }}>
        {assumptionsForCurrent.length === 0 ? (
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", paddingTop: 6 }}>Bu hedefte koşullu satır/seçenek yok.</div>
        ) : (
          assumptionsForCurrent.map((a) => (
            <AssumptionControl
              key={a.key}
              id={a.key}
              label={a.label}
              hint={a.hint}
              value={assumptions[a.key]}
              onChange={(v) => setAssumption(a.key, v)}
            />
          ))
        )}
        <div style={{ fontSize: "var(--fs-sm)", fontWeight: 600, color: "var(--text-strong)", marginTop: 10, marginBottom: 4 }}>
          Metin delikleri ({dialogHoles.length})
        </div>
        {dialogHoles.length === 0 ? (
          <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Bu görünümde delik yok.</div>
        ) : (
          <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
            {dialogHoles.map((h, i) => (
              <span key={`${h.from}-${h.token}-${i}`} className="mono" title={h.from} style={{ fontSize: "var(--fs-xs)", color: "var(--warning)", border: "1px solid var(--warning)", borderRadius: 2, padding: "0 4px" }}>
                {h.token}
              </span>
            ))}
          </div>
        )}
        <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 10, lineHeight: 1.45 }}>
          Delikler <span className="mono">{"{sN}"}</span> / <span className="mono">{"{regN}"}</span> gibi jetonlardır; çözülmez.
          <span className="mono"> ^</span> satır sonu varsayımıyla çizilir (oyun deneyiyle doğrulanmadı).
          Koşullar gerçekten çalıştırılmaz; gerçek yürütme uw_sim diyalog makinesiyle ayrı iştir (V11).
        </div>
      </div>
    </div>
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, background: "var(--bg)", position: "relative" }}>
      {header}
      <div style={{ display: "flex", flex: 1, minHeight: 0 }}>
        {!compact ? (
          <div style={{ width: 224, flexShrink: 0, borderRight: "1px solid var(--border)", display: "flex", flexDirection: "column", minHeight: 0 }}>
            <div style={{ padding: 6, borderBottom: "1px solid var(--border)", display: "flex", gap: 4, alignItems: "center" }}>
              <Search size={12} color="var(--muted)" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => e.stopPropagation()}
                placeholder={previewMode === "dialog" ? "Durum ara…" : "Menü ara…"}
                aria-label="Önizleme hedefi ara"
                style={{ flex: 1, minWidth: 0, height: 22, border: "1px solid var(--border-strong)", borderRadius: 2, background: "var(--bg)", color: "var(--text)", fontSize: "var(--fs-sm)", padding: "0 6px" }}
              />
            </div>
            <div className="uw-scroll uw-pane-list" style={{ flex: 1 }}>
              {filteredTargets.slice(0, 400).map((t) => {
                const active = previewMode === "dialog" ? t.key === selectedState : t.key === selectedMenu?.key;
                return (
                  <button
                    key={t.key}
                    type="button"
                    onClick={() => {
                      historyRef.current.push({ mode: previewMode, target: active ? t.key : (previewMode === "dialog" ? selectedState ?? t.key : selectedMenu?.key ?? t.key) });
                      setEnded(null);
                      if (previewMode === "dialog") setTargetState(t.key);
                      else setTargetMenuKey(t.key);
                    }}
                    aria-pressed={active}
                    style={{
                      display: "block",
                      width: "100%",
                      textAlign: "left",
                      padding: "5px 8px",
                      border: "none",
                      borderLeft: active ? "2px solid var(--accent)" : "2px solid transparent",
                      background: active ? "var(--accent-soft)" : "transparent",
                      color: "var(--text)",
                      cursor: "pointer",
                    }}
                  >
                    <div className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{t.label}</div>
                    <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>{t.sub}</div>
                  </button>
                );
              })}
              {filteredTargets.length > 400 ? (
                <div style={{ padding: 8, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>İlk 400 hedef gösteriliyor; aramayla daraltın.</div>
              ) : null}
            </div>
          </div>
        ) : null}
        <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", minHeight: 0 }}>
          <div className="uw-toolbar" style={{ gap: 6, flexWrap: "wrap" }}>
            <button type="button" className="uw-btn" disabled={historyRef.current.length === 0} onClick={goBack} title="Önceki adıma dön">
              <ArrowLeft size={12} /> Geri
            </button>
            <select
              value={previewMode === "dialog" ? selectedState ?? "" : selectedMenu?.key ?? ""}
              onChange={(e) => {
                setEnded(null);
                if (previewMode === "dialog") setTargetState(e.target.value || null);
                else setTargetMenuKey(e.target.value || null);
              }}
              aria-label="Önizleme hedefi"
              style={{ height: 24, maxWidth: 280, border: "1px solid var(--border-strong)", borderRadius: 2, background: "var(--surface)", color: "var(--text)", fontSize: "var(--fs-sm)" }}
            >
              {(previewMode === "dialog" ? states : menus).slice(0, 300).map((t) => {
                const key = previewMode === "dialog" ? (t as DialogStateMeta).state : (t as MenuEntry).key;
                const label = previewMode === "dialog" ? `dialog.${(t as DialogStateMeta).state}` : `menu.${(t as MenuEntry).name}`;
                return <option key={key} value={key}>{label}</option>;
              })}
            </select>
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
              {historyRef.current.length > 0 ? `geçmiş: ${historyRef.current.length} adım` : "geçmiş boş"}
            </span>
            <button type="button" className="uw-btn" style={{ marginLeft: "auto" }} onClick={onRefresh} title="F5: önizlemeyi tazele">
              <RotateCcw size={12} /> Tazele
            </button>
          </div>
          <div className={compact ? "uw-scroll" : "uw-scroll"} style={{ flex: 1, minHeight: 0, padding: 10, display: "flex", flexDirection: "column", gap: 8 }}>
            {stage}
            {compact ? inspector : null}
          </div>
        </div>
        {!compact ? inspector : null}
      </div>
    </div>
  );
}
