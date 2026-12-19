// Right inspector pane of the S25a Asset Atelier: [Data] / [View] tabs,
// Used-by (Kullananlar), Kullandıkları, warnings and read-only write buttons
// with explicit disabled reasons.

import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, ArrowUpRight, ExternalLink, Image as ImageIcon, MousePointerClick, Save } from "lucide-react";
import { dialogs, type AssetMaterialDetail, type BrfObjectKind } from "../../api";
import { useStudio } from "../../store";
import { useAssetEdit } from "./AssetEditContext";
import { NewObjectDialog, TextPromptDialog } from "./AssetDialogs";
import { buildMaterialOps, materialFormFromDoc, parseFlagsText, toggleFlagBit, type MaterialDraftForm, type SlotName } from "./editModel";
import {
  Btn,
  KvRow,
  LoadMore,
  Pill,
  SectionTitle,
  SeverityBadge,
  StatusBadge,
  inputStyle,
  usePager,
} from "./uiBits";
import { formatBytes, loadImagePreview } from "./imagePreview";
import { decodeMaterialFlags, meshFlagSummary } from "./materialFlags";
import {
  KIND_LABELS,
  type AssetEdge,
  type AssetGraph,
  type AssetNode,
  type AssetTab,
  type JumpTarget,
  type RecordRef,
} from "./types";

export interface InspectorProps {
  graph: AssetGraph;
  node: AssetNode | null;
  onSelectNode: (id: string) => void;
  onJumpTab: (tab: AssetTab, opts?: Partial<JumpTarget>) => void;
  onOpenDiagnostics: (code?: string) => void;
  onOpenRecord: (ref: RecordRef) => void;
  onOpenSource: (ref: RecordRef) => void;
  onOpenPhoto: (path: string) => void;
  onOpenExternal: (path: string) => void;
  onSaveActive?: () => void;
  onSaved?: () => void;
  onNotice?: (msg: string) => void;
}

function brfPathOf(node: AssetNode): string | null {
  return node.extra.brfPath ?? node.path ?? null;
}

/** Quick editable material form for the narrow Inspector pane. */
function MaterialQuickFields({
  graph,
  node,
  onNotice,
  onSaved,
  onJumpTab,
}: {
  graph: AssetGraph;
  node: AssetNode;
  onNotice: (msg: string) => void;
  onSaved: () => void;
  onJumpTab: InspectorProps["onJumpTab"];
}) {
  const edit = useAssetEdit();
  const { historyUndo, historyRedo, historyState } = useStudio();
  const path = brfPathOf(node);
  useEffect(() => {
    if (path) void edit.ensureSession(path);
  }, [path, edit]);
  const graphMat = node.extra.material;
  const ops = path ? edit.opsFor(path) : [];
  const effDoc = path ? edit.effectiveDoc(path) : null;
  const draftName = useMemo(() => {
    if (!graphMat) return null;
    let name = graphMat.name;
    for (const op of ops) {
      if (op.op === "setMaterial" && op.name === name && op.newName) name = op.newName;
      else if (op.op === "renameObject" && op.kind === "material" && op.oldName === name) name = op.newName;
    }
    return name;
  }, [graphMat, ops]);
  const display: AssetMaterialDetail | null =
    (effDoc && draftName ? effDoc.materials.find((m) => m.name === draftName) : null) ??
    (graphMat
      ? {
          name: graphMat.name,
          flags: graphMat.flags,
          shaderName: graphMat.shaderName,
          diffuseA: graphMat.diffuseA,
          diffuseB: graphMat.diffuseB,
          bump: graphMat.bump,
          environ: graphMat.environ,
          specular: graphMat.specular,
          specularCoeff: graphMat.specularCoeff,
          specularColor: graphMat.specularColor,
          unknownFlags: 0,
        }
      : null);
  const [form, setForm] = useState<MaterialDraftForm | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [dialog, setDialog] = useState<null | "rename" | "duplicate" | "new">(null);
  useEffect(() => {
    if (display) setForm(materialFormFromDoc(display));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [node.id, path, edit.refreshTick]);
  if (!node.extra.material || !display || !form) return <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>Materyal verisi yok.</div>;

  const applyOrSave = async (save: boolean) => {
    if (!path) return;
    const built = buildMaterialOps(display, form);
    if (built.errors.length > 0) {
      setErr(built.errors.join(" "));
      return;
    }
    setErr(null);
    if (built.ops.length > 0) {
      const ok = await edit.pushOps(path, built.ops, `Materyal: ${display.name} (${built.ops.length} alan)`);
      if (!ok) { setErr(edit.error ?? "Taslağa alınamadı."); return; }
    }
    if (!save) {
      onNotice("Materyal değişiklikleri taslağa alındı (Kaydet için Ctrl+S).");
      return;
    }
    if (edit.opsFor(path).length === 0) { onNotice("Kaydedilecek değişiklik yok."); return; }
    const rep = await edit.saveBrf(path);
    if (rep) {
      onSaved();
      onNotice(`Kaydedildi ve doğrulandı: ${rep.relPath} (yedek ${rep.backupId ?? "-"})`);
    } else if (edit.error) setErr(edit.error);
  };
  const fdec = decodeMaterialFlags(parseFlagsText(form.flagsText) ?? display.flags);
  const small = { height: 21, fontSize: "var(--fs-xs)" } as const;
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6 }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
          Ad
          <input value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} style={{ ...inputStyle, ...small, width: "100%" }} />
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
          Shader
          <input value={form.shaderName} onChange={(e) => setForm({ ...form, shaderName: e.target.value })} style={{ ...inputStyle, ...small, width: "100%" }} />
        </label>
      </div>
      <label style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
        Bayraklar (ham hex) — {fdec.hex}
        <input value={form.flagsText} onChange={(e) => setForm({ ...form, flagsText: e.target.value })} style={{ ...inputStyle, ...small, width: "100%" }} />
      </label>
      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "1px 8px" }}>
        {fdec.bits.slice(0, 14).map((b) => (
          <label key={b.bit} title={`bit ${b.bit}`} style={{ display: "flex", alignItems: "center", gap: 4, fontSize: "var(--fs-xs)", color: b.on ? "var(--text)" : "var(--faint)" }}>
            <input
              type="checkbox"
              checked={b.on}
              onChange={(e) => {
                const cur = parseFlagsText(form.flagsText) ?? display.flags;
                const next = toggleFlagBit(cur, b.bit, e.target.checked);
                setForm({ ...form, flagsText: `0x${next.toString(16).toUpperCase()}` });
              }}
              style={{ margin: 0 }}
            />
            <span className="mono">{b.label}</span>
          </label>
        ))}
      </div>
      {fdec.hiddenBitsOn.length > 0 && (
        <div style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>Gizli bitler: {fdec.hiddenBitsOn.join(", ")} (ham korunur)</div>
      )}
      <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
        {(["diffuseA", "diffuseB", "bump", "environ", "specular"] as SlotName[]).map((slot) => (
          <label key={slot} style={{ display: "grid", gridTemplateColumns: "62px 1fr", alignItems: "center", gap: 5, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
            {slot}
            <input
              value={form.slots[slot] ?? "none"}
              onChange={(e) => setForm({ ...form, slots: { ...form.slots, [slot]: e.target.value } })}
              style={{ ...inputStyle, ...small, width: "100%" }}
              title="Boş yuva none; doku adı yazın"
            />
          </label>
        ))}
      </div>
      <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 4 }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 1, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
          coeff
          <input value={form.coeffText} onChange={(e) => setForm({ ...form, coeffText: e.target.value })} style={{ ...inputStyle, ...small, width: "100%" }} />
        </label>
        {(["R", "G", "B"] as const).map((ch, i) => (
          <label key={ch} style={{ display: "flex", flexDirection: "column", gap: 1, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
            {ch}
            <input
              value={form.rgbText[i] ?? ""}
              onChange={(e) => {
                const next = [...form.rgbText] as [string, string, string];
                next[i] = e.target.value;
                setForm({ ...form, rgbText: next });
              }}
              style={{ ...inputStyle, ...small, width: "100%" }}
            />
          </label>
        ))}
      </div>
      {err && <div role="alert" style={{ fontSize: "var(--fs-xs)", color: "var(--error)", lineHeight: 1.4 }}>{err}</div>}
      <div style={{ display: "flex", gap: 4, flexWrap: "wrap" }}>
        <Btn onClick={() => void applyOrSave(false)} disabled={!path || edit.busy} title="Değişen alanları taslağa uygula (dosyaya yazmaz)">Taslağa al</Btn>
        <Btn primary onClick={() => void applyOrSave(true)} disabled={!path || edit.busy} title="Taslağı uygula ve yedekli + atomik kaydet (Ctrl+S)"><Save size={10} /> Kaydet</Btn>
        <Btn onClick={() => void historyUndo()} disabled={!historyState.canUndo || edit.busy} title={historyState.undoLabel ? `Geri al: ${historyState.undoLabel}` : "Geri al"}>Geri al</Btn>
        <Btn onClick={() => void historyRedo()} disabled={!historyState.canRedo || edit.busy} title={historyState.redoLabel ? `Yinele: ${historyState.redoLabel}` : "Yinele"}>Yinele</Btn>
      </div>
      <div style={{ display: "flex", gap: 4, flexWrap: "wrap" }}>
        <Btn onClick={() => setDialog("rename")} disabled={!path || edit.busy} title="Yeniden adlandır (mesh başvuruları güncellenir)">Adı değiştir (F2)</Btn>
        <Btn onClick={() => setDialog("duplicate")} disabled={!path || edit.busy} title="Yeni adla çoğalt">Çoğalt</Btn>
        <Btn onClick={() => setDialog("new")} disabled={!path || edit.busy} title="Bu BRF'ye yeni materyal ekle / başka BRF'den kopyala">+ Yeni / Override</Btn>
        <Btn
          onClick={async () => {
            if (!path) return;
            const ok = await dialogs.confirm(`"${display.name}" materyali ${node.scope} BRF'sinden silinecek (taslak). Kayıt ancak Kaydet ile diske yazılır.\n\nDevam edilsin mi?`, "Materyal silme onayı");
            if (!ok) return;
            const done = await edit.pushOps(path, [{ op: "deleteObject", kind: "material", name: display.name }], `Sil: materyal ${display.name}`);
            if (done) onNotice(`Silme taslağa alındı: ${display.name} (Kaydet ile diske yazılır).`);
          }}
          disabled={!path || edit.busy}
          title="Materyali sil (taslak; kayıt onayı ve yedek zorunlu)"
        >
          Sil (Del)
        </Btn>
        <Btn onClick={() => onJumpTab("materyal", { path: node.scope, material: node.name, nodeId: node.id })} title="Tam materyal formunda aç">Materyal sekmesi</Btn>
      </div>
      {dialog === "rename" && path && (
        <TextPromptDialog
          title={`Yeniden adlandır — ${display.name}`}
          label="Yeni ad"
          initial={display.name}
          confirmLabel="Adı değiştir"
          onConfirm={async (v) => {
            if (v === display.name) return;
            const ok = await edit.pushOps(path, [{ op: "renameObject", kind: "material", oldName: display.name, newName: v }], `Yeniden adlandır: materyal ${display.name} → ${v}`);
            if (!ok) throw new Error(edit.error ?? "Yeniden adlandırılamadı.");
          }}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === "duplicate" && path && (
        <TextPromptDialog
          title={`Materyali çoğalt — ${display.name}`}
          label="Yeni materyal adı"
          initial={`${display.name}_copy`}
          confirmLabel="Çoğalt"
          onConfirm={async (v) => {
            const ok = await edit.pushOps(path, [{ op: "duplicateObject", kind: "material", source: display.name, newName: v }], `Çoğalt: materyal ${display.name} → ${v}`);
            if (!ok) throw new Error(edit.error ?? "Çoğaltılamadı.");
          }}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === "new" && path && (
        <NewObjectDialog
          graph={graph}
          targetBrfPath={path}
          defaults={{ kind: "material", shader: display.shaderName }}
          existingNames={effDoc?.materials.map((m) => m.name) ?? []}
          onApply={async (op, label) => edit.pushOps(path, [op], label)}
          onClose={() => setDialog(null)}
        />
      )}
    </div>
  );
}

/** Raw flags editor for mesh / texture / shader objects (draft op). */
function FlagsQuick({
  node,
  kind,
  onNotice,
}: {
  node: AssetNode;
  kind: "mesh" | "texture" | "shader";
  onNotice: (msg: string) => void;
}) {
  const edit = useAssetEdit();
  const path = brfPathOf(node);
  useEffect(() => {
    if (path) void edit.ensureSession(path);
  }, [path, edit]);
  const eff = path ? edit.effectiveDoc(path) : null;
  const find = (): number => {
    if (!eff) return node.extra.flags ?? 0;
    if (kind === "mesh") return eff.meshes.find((m) => m.name === node.name)?.flags ?? node.extra.flags ?? 0;
    if (kind === "texture") return eff.textures.find((t) => t.name === node.name)?.flags ?? node.extra.flags ?? 0;
    return eff.shaders.find((s) => s.name === node.name)?.flags ?? node.extra.flags ?? 0;
  };
  const current = find();
  const [text, setText] = useState(`0x${(current >>> 0).toString(16).toUpperCase()}`);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    setText(`0x${(find() >>> 0).toString(16).toUpperCase()}`);
    setErr(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [node.id, path, edit.refreshTick]);
  return (
    <div style={{ marginTop: 7, padding: "5px 6px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", display: "flex", flexDirection: "column", gap: 4 }}>
      <div style={{ display: "flex", alignItems: "center", gap: 5, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
        <span>Bayraklar (ham)</span>
        <input value={text} onChange={(e) => setText(e.target.value)} style={{ ...inputStyle, height: 21, fontSize: "var(--fs-xs)", flex: 1, minWidth: 60 }} title="0x... ya da ondalık; bilinmeyen bitler korunur (mesh düzen bitleri dönüşüm gerektirir)" />
        <Btn
          disabled={!path || edit.busy}
          onClick={async () => {
            const parsed = parseFlagsText(text);
            if (parsed === null) { setErr("Bayrak değeri geçersiz (0x... veya ondalık)."); return; }
            if (!path) return;
            setErr(null);
            if (parsed === (current >>> 0)) { onNotice("Bayrak değeri değişmedi."); return; }
            const ok = await edit.pushOps(path, [{ op: "setFlags", kind, name: node.name, flags: parsed }], `Bayrak: ${kind} ${node.name} → 0x${parsed.toString(16).toUpperCase()}`);
            if (!ok) setErr(edit.error ?? "Taslağa alınamadı.");
            else onNotice(`Bayrak taslağa alındı: ${node.name} = 0x${parsed.toString(16).toUpperCase()}`);
          }}
          title="Ham bayrağı taslağa uygula (kayıt sırasında doğrulanır; mesh düzen bitleri uyumsuzsa kayıt reddedilir)"
        >
          Uygula
        </Btn>
      </div>
      {kind === "mesh" && (
        <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.4 }}>
          {meshFlagSummary(current).hex} · düzen bitleri (Warband 0x20000 / teğet 0x10000) köşe kaydıyla uyuşmazsa yazıcı reddeder; diğer bitler serbestçe değişir.
        </div>
      )}
      {err && <div role="alert" style={{ fontSize: "var(--fs-xs)", color: "var(--error)" }}>{err}</div>}
    </div>
  );
}

/** Rename / duplicate / delete / add actions for non-material BRF objects. */
function ObjectActions({
  graph,
  node,
  kind,
  onNotice,
  onSaved,
}: {
  graph: AssetGraph;
  node: AssetNode;
  kind: BrfObjectKind;
  onNotice: (msg: string) => void;
  onSaved: () => void;
}) {
  const edit = useAssetEdit();
  const path = brfPathOf(node);
  useEffect(() => {
    if (path) void edit.ensureSession(path);
  }, [path, edit]);
  const [dialog, setDialog] = useState<null | "rename" | "duplicate" | "new">(null);
  const effDoc = path ? edit.effectiveDoc(path) : null;
  const exists = (name: string): boolean => {
    if (!effDoc) return false;
    switch (kind) {
      case "mesh":
        return effDoc.meshes.some((e) => e.name === name);
      case "material":
        return effDoc.materials.some((e) => e.name === name);
      case "texture":
        return effDoc.textures.some((e) => e.name === name);
      case "shader":
        return effDoc.shaders.some((e) => e.name === name);
      case "skeleton":
        return effDoc.skeletons.some((e) => e.name === name);
      case "animation":
        return effDoc.animations.some((e) => e.name === name);
      case "body":
        return effDoc.bodies.some((e) => e.name === name);
    }
  };
  const names = (): string[] => {
    if (!effDoc) return [];
    switch (kind) {
      case "mesh":
        return effDoc.meshes.map((e) => e.name);
      case "material":
        return effDoc.materials.map((e) => e.name);
      case "texture":
        return effDoc.textures.map((e) => e.name);
      case "shader":
        return effDoc.shaders.map((e) => e.name);
      case "skeleton":
        return effDoc.skeletons.map((e) => e.name);
      case "animation":
        return effDoc.animations.map((e) => e.name);
      case "body":
        return effDoc.bodies.map((e) => e.name);
    }
  };
  return (
    <>
      <Btn disabled={!path || edit.busy} onClick={() => setDialog("rename")} title="Yeniden adlandır (taslak; çakışan ad reddedilir)">Adı değiştir (F2)</Btn>
      <Btn disabled={!path || edit.busy} onClick={() => setDialog("duplicate")} title="Yeni adla çoğalt (taslak)">Çoğalt</Btn>
      <Btn disabled={!path || edit.busy} onClick={() => setDialog("new")} title="Bu BRF'ye yeni nesne ekle / başka BRF'den kopyala">+ Yeni</Btn>
      <Btn
        disabled={!path || edit.busy}
        onClick={async () => {
          if (!path) return;
          const ok = await dialogs.confirm(`"${node.name}" ${kind} nesnesi ${node.scope} BRF'sinden silinecek (taslak). Kayıt ancak Kaydet ile diske yazılır; kayıt öncesi yedek alınır.\n\nDevam edilsin mi?`, "Silme onayı");
          if (!ok) return;
          const done = await edit.pushOps(path, [{ op: "deleteObject", kind, name: node.name }], `Sil: ${kind} ${node.name}`);
          if (done) { onNotice(`Silme taslağa alındı: ${node.name} (Kaydet ile diske yazılır).`); onSaved(); }
        }}
        title="Sil (onaylı; önce yedek)"
      >
        Sil (Del)
      </Btn>
      {dialog === "rename" && path && (
        <TextPromptDialog
          title={`Yeniden adlandır — ${node.name}`}
          label="Yeni ad"
          initial={node.name}
          confirmLabel="Adı değiştir"
          validate={(v) => (!v ? "Ad boş olamaz." : v !== node.name && exists(v) ? "Bu ad bu BRF'de zaten var." : null)}
          onConfirm={async (v) => {
            if (v === node.name) return;
            const ok = await edit.pushOps(path, [{ op: "renameObject", kind, oldName: node.name, newName: v }], `Yeniden adlandır: ${kind} ${node.name} → ${v}`);
            if (!ok) throw new Error(edit.error ?? "Yeniden adlandırılamadı.");
          }}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === "duplicate" && path && (
        <TextPromptDialog
          title={`Çoğalt — ${node.name}`}
          label="Yeni ad"
          initial={`${node.name}_copy`}
          confirmLabel="Çoğalt"
          validate={(v) => (!v ? "Ad boş olamaz." : exists(v) ? "Bu ad bu BRF'de zaten var." : null)}
          onConfirm={async (v) => {
            const ok = await edit.pushOps(path, [{ op: "duplicateObject", kind, source: node.name, newName: v }], `Çoğalt: ${kind} ${node.name} → ${v}`);
            if (!ok) throw new Error(edit.error ?? "Çoğaltılamadı.");
          }}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === "new" && path && (
        <NewObjectDialog
          graph={graph}
          targetBrfPath={path}
          defaults={{ kind, shader: kind === "mesh" ? node.extra.materialName ?? "" : "" }}
          existingNames={names()}
          onApply={(op, label) => edit.pushOps(path, [op], label)}
          onClose={() => setDialog(null)}
        />
      )}
    </>
  );
}

function nodeLabel(graph: AssetGraph, id: string): string {
  const n = graph.nodeById.get(id);
  if (!n) return id;
  return `${KIND_LABELS[n.kind]} · ${n.name}`;
}

function EdgeList({
  graph,
  edges,
  resetKey,
  onSelectNode,
  emptyText,
}: {
  graph: AssetGraph;
  edges: AssetEdge[];
  resetKey: string;
  onSelectNode: (id: string) => void;
  emptyText: string;
}) {
  const pager = usePager(edges, 12, resetKey);
  if (edges.length === 0) {
    return <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)", padding: "2px 0" }}>{emptyText}</div>;
  }
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
      {pager.visible.map((edge) => {
        const targetId = edge.from;
        const other = graph.nodeById.get(targetId);
        const field = edge.field;
        return (
          <button
            key={edge.id}
            type="button"
            title={edge.note ?? `${field} → ${nodeLabel(graph, edge.to)}`}
            onClick={() => onSelectNode(targetId)}
            style={{
              display: "flex",
              alignItems: "center",
              gap: 5,
              width: "100%",
              textAlign: "left",
              padding: "3px 5px",
              border: "1px solid var(--border)",
              borderRadius: 2,
              background: "var(--surface)",
              color: "var(--text)",
              cursor: "pointer",
              fontSize: "var(--fs-sm)",
            }}
          >
            <ArrowUpRight size={11} style={{ color: "var(--link)", flexShrink: 0 }} />
            <span className="mono" style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
              {other?.name ?? targetId}
            </span>
            <span style={{ color: "var(--faint)", fontSize: "var(--fs-xs)", flexShrink: 0 }}>
              {other ? KIND_LABELS[other.kind] : ""} · {field}
            </span>
          </button>
        );
      })}
      <LoadMore remaining={pager.remaining} onMore={pager.loadMore} label="Devamı" />
    </div>
  );
}

function UsesList({
  graph,
  edges,
  resetKey,
  onSelectNode,
}: {
  graph: AssetGraph;
  edges: AssetEdge[];
  resetKey: string;
  onSelectNode: (id: string) => void;
}) {
  const pager = usePager(edges, 12, resetKey);
  if (edges.length === 0) return null;
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
      {pager.visible.map((edge) => {
        const other = graph.nodeById.get(edge.to);
        if (!other) return null;
        return (
          <button
            key={edge.id}
            type="button"
            title={edge.note ?? `${edge.field} → ${other.name}`}
            onClick={() => onSelectNode(other.id)}
            style={{
              display: "flex",
              alignItems: "center",
              gap: 5,
              width: "100%",
              textAlign: "left",
              padding: "3px 5px",
              border: "1px solid var(--border)",
              borderRadius: 2,
              background: "var(--surface)",
              color: "var(--text)",
              cursor: "pointer",
              fontSize: "var(--fs-sm)",
            }}
          >
            <span style={{ color: "var(--muted)", flexShrink: 0, fontSize: "var(--fs-xs)" }}>{edge.field}</span>
            <span className="mono" style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
              {other.name}
            </span>
            <span style={{ color: "var(--faint)", fontSize: "var(--fs-xs)", flexShrink: 0 }}>{KIND_LABELS[other.kind]}</span>
          </button>
        );
      })}
      <LoadMore remaining={pager.remaining} onMore={pager.loadMore} />
    </div>
  );
}

function ShaderContent({ path, name }: { path: string | null; name: string }) {
  const edit = useAssetEdit();
  useEffect(() => {
    if (path) void edit.ensureSession(path);
  }, [path, edit]);
  const eff = path ? edit.effectiveDoc(path) : null;
  const sh = eff?.shaders.find((s) => s.name === name) ?? null;
  if (!sh) {
    return <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.5 }}>Bu BRF'de "{name}" adlı gölgelendirici bölümü yok (kardeş/başka BRF'de tanımlı olabilir).</div>;
  }
  return (
    <div style={{ fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.55 }}>
      <KvRow label="Bayrak" value={`0x${(sh.flags >>> 0).toString(16).toUpperCase()}`} title={sh.unknownFlags !== 0 ? `Gizli bitler: 0x${sh.unknownFlags.toString(16)}` : undefined} />
      <KvRow label="Requirements" value={String(sh.requirements)} />
      <KvRow label="Technique" value={sh.technique} />
      <KvRow label="Alternatifler" value={sh.alternates.length ? sh.alternates.join(", ") : "yok"} wrap />
      <KvRow label="Seçenekler" value={`${sh.options.length} adet (16 bayt)`} />
      {sh.options.length > 0 && (
        <div style={{ maxHeight: 130, overflow: "auto", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", padding: "3px 5px", marginTop: 3 }}>
          <table className="mono" style={{ borderCollapse: "collapse", fontSize: "var(--fs-xs)" }}>
            <thead><tr><th style={{ textAlign: "left", paddingRight: 8 }}>#</th><th style={{ textAlign: "left", paddingRight: 8 }}>map</th><th style={{ textAlign: "left", paddingRight: 8 }}>color</th><th style={{ textAlign: "left", paddingRight: 8 }}>alpha</th><th style={{ textAlign: "left" }}>flags</th></tr></thead>
            <tbody>
              {sh.options.map((o, i) => (
                <tr key={i}><td style={{ paddingRight: 8 }}>{i}</td><td style={{ paddingRight: 8 }}>{o.map}</td><td style={{ paddingRight: 8 }}>{o.colorOp}</td><td style={{ paddingRight: 8 }}>{o.alphaOp}</td><td>{o.flags}</td></tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <div style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", marginTop: 4 }}>Gölgelendirici içeriği salt okur; düzenleme P2.</div>
    </div>
  );
}

function DataPane({
  graph,
  node,
  onSelectNode,
  onJumpTab,
  onOpenRecord,
  onOpenSource,
  onOpenPhoto,
  onOpenExternal,
  onSaved,
  onNotice,
}: {
  graph: AssetGraph;
  node: AssetNode;
  onSelectNode: (id: string) => void;
  onJumpTab: InspectorProps["onJumpTab"];
  onOpenRecord: InspectorProps["onOpenRecord"];
  onOpenSource: InspectorProps["onOpenSource"];
  onOpenPhoto: InspectorProps["onOpenPhoto"];
  onOpenExternal: InspectorProps["onOpenExternal"];
  onSaved: () => void;
  onNotice: (msg: string) => void;
}) {
  const e = node.extra;
  switch (node.kind) {
    case "module": {
      const mod = e.moduleInfo;
      const flags = Object.entries(mod?.flags ?? {});
      return (
        <div>
          <KvRow label="Durum" value={mod?.found ? "bulundu" : "bulunamadı / seçilmedi"} mono={false} />
          <KvRow label="Dosya" value={mod?.rel ?? "—"} title={mod?.path} />
          <KvRow label="Satır" value={mod ? `${mod.lineCount}` : "—"} />
          <KvRow label="Mod kaynakları" value={`${mod?.loadModResources.length ?? 0} load_mod_resource`} />
          <KvRow label="Ortak kaynaklar" value={`${mod?.loadResources.length ?? 0} load_resource`} />
          {mod?.error && <KvRow label="Hata" value={mod.error} wrap mono={false} />}
          {flags.length > 0 && (
            <>
              <SectionTitle>module.ini anahtarları ({flags.length})</SectionTitle>
              <div
                style={{
                  maxHeight: 200,
                  overflow: "auto",
                  border: "1px solid var(--border)",
                  borderRadius: 2,
                  background: "var(--surface)",
                  padding: "4px 6px",
                }}
              >
                {flags.map(([k, v]) => (
                  <KvRow key={k} label={k} value={v} />
                ))}
              </div>
            </>
          )}
          {(mod?.loadModResources.length ?? 0) > 0 && (
            <>
              <SectionTitle>load_mod_resource sırası</SectionTitle>
              <div style={{ display: "flex", flexDirection: "column", gap: 1, fontSize: "var(--fs-sm)" }}>
                {mod!.loadModResources.slice(0, 12).map((r) => (
                  <span key={`${r.line}-${r.value}`} className="mono">
                    <span style={{ color: "var(--faint)" }}>{r.line}:</span> {r.value}
                  </span>
                ))}
                {mod!.loadModResources.length > 12 && (
                  <span style={{ color: "var(--faint)" }}>… +{mod!.loadModResources.length - 12} satır daha</span>
                )}
              </div>
            </>
          )}
          <div style={{ marginTop: 8, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.5 }}>
            module.ini salt okunur yorumlanır; bilinmeyen anahtarlar korunur ve hata üretmez. Düzenleme bu atölyenin kapsamı dışında (P2).
          </div>
        </div>
      );
    }
    case "brf": {
      const listed =
        e.listedInModuleIni === true
          ? `listeli · sıra ${e.moduleOrder ?? "?"} (${e.listedKind === "mod" ? "load_mod_resource" : "load_resource"})`
          : "listede değil (dosya adı sırasıyla)";
      return (
        <div>
          <KvRow label="Göreli yol" value={node.scope} title={node.scope} wrap />
          <KvRow label="Mutlak yol" value={node.path ?? "—"} title={node.path ?? ""} wrap />
          <KvRow label="rfver" value={e.rfver === null || e.rfver === undefined ? "yok (1.011?)" : String(e.rfver)} />
          <KvRow label="Warband" value={e.warband ? "evet" : "hayır"} mono={false} />
          <KvRow label="Boyut" value={e.sizeBytes !== undefined ? formatBytes(e.sizeBytes) : "—"} />
          <KvRow label="module.ini" value={listed} mono={false} wrap />
          <SectionTitle>Nesne sayıları</SectionTitle>
          {Object.entries(e.counts ?? {}).map(([k, v]) => (
            <KvRow key={k} label={k} value={String(v)} />
          ))}
          <div style={{ display: "flex", gap: 5, marginTop: 8, flexWrap: "wrap" }}>
            <Btn onClick={() => onJumpTab("3b", { path: node.scope, nodeId: node.id })}>3B'de göster</Btn>
            <Btn onClick={() => onJumpTab("materyal", { path: node.scope })}>Materyaller</Btn>
            <Btn onClick={() => onJumpTab("tanilama", { path: node.scope })}>Tanılama</Btn>
            {node.path && (
              <Btn onClick={() => onOpenExternal(node.path!)} title={node.path}>
                <ExternalLink size={11} /> Dışarıda aç
              </Btn>
            )}
          </div>
        </div>
      );
    }
    case "mesh": {
      const ms = meshFlagSummary(e.flags ?? 0);
      const bbox = e.bbox;
      return (
        <div>
          <KvRow label="BRF" value={node.scope} title={node.scope} wrap />
          <KvRow label="Malzeme" value={e.materialName || "—"} />
          <KvRow label="Bayrak" value={`${ms.hex} (taban ${ms.base}${ms.standardBase ? "" : " · standart dışı"})`} title={`Warband biti ${ms.warbandBit ? "açık" : "kapalı"}, teğet biti ${ms.tangentBit ? "açık" : "kapalı"}`} />
          <KvRow label="Köşe" value={String(e.vertexCount ?? "—")} />
          <KvRow label="Konum" value={String(e.positionCount ?? "—")} />
          <KvRow label="Üçgen" value={String(e.triangleCount ?? "—")} />
          <KvRow label="Ek kare" value={String(e.extraFrames ?? 0)} />
          <KvRow label="Deri grup" value={String(e.boneGroups ?? 0)} />
          <KvRow label="Teğet" value={e.hasTangents ? "var" : "yok"} mono={false} />
          <KvRow label="Warband düzeni" value={e.warbandFormat ? "evet" : "hayır (1.011)"} mono={false} />
          {bbox && (
            <KvRow
              label="bbox"
              value={`min [${bbox.min.map((v) => v.toFixed(2)).join(", ")}] · max [${bbox.max.map((v) => v.toFixed(2)).join(", ")}]`}
              wrap
            />
          )}
          {e.duplicateCount && e.duplicateCount > 1 && (
            <div style={{ marginTop: 6, fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
              Çift tanım: aynı ad {e.duplicateCount} kez; etkin olan ilk yüklenen tanım. İlk tanım: {graph.nodeById.get(e.effectiveId ?? "")?.scope ?? "—"}
            </div>
          )}
          {e.notes?.map((note, i) => (
            <div key={i} style={{ marginTop: 4, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              {note}
            </div>
          ))}
          <FlagsQuick node={node} kind="mesh" onNotice={onNotice} />
          <div style={{ display: "flex", gap: 5, marginTop: 8, flexWrap: "wrap" }}>
            <Btn onClick={() => onJumpTab("3b", { path: node.scope, mesh: node.name, nodeId: node.id })}>3B'de göster</Btn>
            <ObjectActions graph={graph} node={node} kind="mesh" onNotice={onNotice} onSaved={onSaved} />
          </div>
        </div>
      );
    }
    case "material": {
      const mat = e.material;
      const decoded = decodeMaterialFlags(mat?.flags ?? 0);
      return (
        <div>
          <KvRow label="BRF" value={node.scope} title={node.scope} wrap />
          <KvRow label="Ad" value={mat?.name ?? node.name} />
          <KvRow label="Bayraklar" value={`${decoded.hex} (ham korunur)`} />
          <KvRow label="Karışım" value={decoded.transparencyLabel} mono={false} />
          <KvRow label="Alfa testi" value={decoded.alphaTestLabel} mono={false} />
          <KvRow label="Render sırası" value={`${decoded.renderOrder}`} />
          {decoded.hiddenBitsOn.length > 0 && (
            <KvRow label="Gizli bitler" value={`${decoded.hiddenBitsOn.join(", ")} açık - ham korunur`} wrap mono={false} />
          )}
          {e.unknownShader && <div style={{ fontSize: "var(--fs-sm)", color: "var(--warning)", marginTop: 3 }}>Tanımsız shader — kaydetmede uyarı verir</div>}
          <SectionTitle>Düzenle (hızlı form)</SectionTitle>
          <MaterialQuickFields graph={graph} node={node} onNotice={onNotice} onSaved={onSaved} onJumpTab={onJumpTab} />
        </div>
      );
    }
    case "textureRef":
      return (
        <div>
          <KvRow label="BRF" value={node.scope} title={node.scope} wrap />
          <KvRow label="Sıra" value={String(e.index ?? "-")} />
          <KvRow label="Doku adı" value={node.name} wrap />
          <FlagsQuick node={node} kind="texture" onNotice={onNotice} />
          <div style={{ display: "flex", gap: 5, marginTop: 8, flexWrap: "wrap" }}>
            <Btn onClick={() => onJumpTab("doku", { path: node.scope, texture: node.name, nodeId: node.id })}>Doku sekmesinde göster</Btn>
            <ObjectActions graph={graph} node={node} kind="texture" onNotice={onNotice} onSaved={onSaved} />
          </div>
        </div>
      );
    case "textureFile": {
      const info = e.ddsInfo;
      return (
        <div>
          <KvRow label="Göreli yol" value={node.scope} title={node.scope} wrap />
          <KvRow label="Mutlak yol" value={node.path ?? "—"} title={node.path ?? ""} wrap />
          <KvRow label="Uzantı" value={(e.ext ?? "").toUpperCase()} />
          {e.ddsError && <div style={{ fontSize: "var(--fs-sm)", color: "var(--error)", lineHeight: 1.5 }}>DDS okunamadı: {e.ddsError}</div>}
          {info && (
            <>
              <KvRow label="Biçim" value={info.format} />
              <KvRow label="Boyut" value={`${info.width}×${info.height}`} />
              <KvRow label="Mip" value={`${info.mipCount} / ${info.expectedMaxMips}`} />
              <KvRow label="Disk" value={formatBytes(info.fileBytes)} />
              <KvRow label="DX10" value={info.dx10 ? "evet" : "hayır"} mono={false} />
              <KvRow label="Warband DX9" value={info.warbandCompatible ? "uyumlu" : "klasik değil"} mono={false} />
              {info.warnings.length > 0 && (
                <div style={{ marginTop: 4, fontSize: "var(--fs-sm)", color: "var(--warning)" }}>
                  {info.warnings.length} başlık uyarısı (Tanılama'da ayrıntılı)
                </div>
              )}
            </>
          )}
          {(e.referencedBy ?? []).length > 0 && (
            <>
              <SectionTitle>Yuvalarda kullanım ({e.referencedBy!.length})</SectionTitle>
              <div style={{ display: "flex", flexDirection: "column", gap: 1, fontSize: "var(--fs-sm)" }}>
                {e.referencedBy!.slice(0, 8).map((u, i) => (
                  <button
                    key={`${u.materialNodeId}-${u.slot}-${i}`}
                    type="button"
                    onClick={() => onSelectNode(u.materialNodeId)}
                    style={{ textAlign: "left", border: "none", background: "transparent", color: "var(--link)", cursor: "pointer", padding: 0, fontSize: "var(--fs-sm)" }}
                  >
                    {u.slot === "textureRef" ? `${u.brfRel} · doku bölümü` : `${u.brfRel} · ${u.materialName} / ${u.slot}`}
                  </button>
                ))}
                {e.referencedBy!.length > 8 && <span style={{ color: "var(--faint)" }}>… +{e.referencedBy!.length - 8} kullanım daha</span>}
              </div>
            </>
          )}
          <div style={{ display: "flex", gap: 5, marginTop: 8, flexWrap: "wrap" }}>
            <Btn onClick={() => onJumpTab("doku", { path: node.scope, texture: node.scope, nodeId: node.id })}>
              <ImageIcon size={11} /> Doku sekmesinde göster
            </Btn>
            {node.path && (
              <Btn onClick={() => onOpenPhoto(node.path!)} title="Photo tezgâhını bağımsız açar (yazma kullanıcı onayıyla Photo'da)">
                Photo'da aç
              </Btn>
            )}
            {node.path && (
              <Btn onClick={() => onOpenExternal(node.path!)} title={node.path}>
                <ExternalLink size={11} /> Dışarıda aç
              </Btn>
            )}
          </div>
          <div style={{ marginTop: 6, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.5 }}>
            Bağlamlı <b>Doku &gt; Düzenle</b> Doku sekmesinde açılır (fırça/filtre, biçim seçimi, yedekli kayıt, 3B tazeleme, orijinalle karşılaştırma). Bağımsız Photo kısayolu korunur.
          </div>
        </div>
      );
    }
    case "shader":
      return (
        <div>
          <KvRow label="BRF" value={node.scope} title={node.scope} wrap />
          <KvRow label="Sıra" value={String(e.index ?? "-")} />
          <KvRow label="Ad" value={node.name} />
          <SectionTitle>Gölgelendirici içeriği</SectionTitle>
          <ShaderContent path={brfPathOf(node)} name={node.name} />
          <FlagsQuick node={node} kind="shader" onNotice={onNotice} />
          <div style={{ display: "flex", gap: 5, marginTop: 8, flexWrap: "wrap" }}>
            <Btn onClick={() => onJumpTab("materyal", { path: node.scope })}>Materyal sekmesi</Btn>
            <ObjectActions graph={graph} node={node} kind="shader" onNotice={onNotice} onSaved={onSaved} />
          </div>
        </div>
      );
    case "skeleton":
    case "animation":
    case "body":
      return (
        <div>
          <KvRow label="BRF" value={node.scope} title={node.scope} wrap />
          <KvRow label="Sıra" value={String(e.index ?? "-")} />
          <KvRow label="Tür" value={KIND_LABELS[node.kind]} mono={false} />
          <div style={{ display: "flex", gap: 5, marginTop: 8, flexWrap: "wrap" }}>
            <Btn
              onClick={() =>
                onJumpTab(node.kind === "body" ? "carpisma" : "iskelet", { path: node.scope, nodeId: node.id })
              }
            >
              {node.kind === "body" ? "Çarpışma sekmesi" : "İskelet sekmesi"}
            </Btn>
            <ObjectActions graph={graph} node={node} kind={node.kind === "skeleton" ? "skeleton" : node.kind === "animation" ? "animation" : "body"} onNotice={onNotice} onSaved={onSaved} />
          </div>
        </div>
      );
    case "record": {
      const r = e.record;
      if (!r) return <div style={{ color: "var(--muted)", fontSize: "var(--fs-sm)" }}>Kayıt bilgisi yok.</div>;
      return (
        <div>
          <KvRow label="Tablo" value={r.table} />
          <KvRow label="Tür" value={r.kind} />
          <KvRow label="Kimlik" value={r.id} />
          <KvRow label="Dosya" value={r.file} title={r.file} wrap />
          <KvRow label="Satır" value={String(r.line)} />
          <KvRow label="Kip" value={r.mode ?? "new"} />
          {r.like && <KvRow label="Taban (like)" value={r.like} />}
          <KvRow label="Varlık alanları" value={(r.assetFields ?? []).join(", ") || "—"} wrap />
          {r.duplicateCount && r.duplicateCount > 1 && (
            <div style={{ marginTop: 4, fontSize: "var(--fs-sm)", color: "var(--warning)" }}>Aynı kimlik {r.duplicateCount} kez tanımlanmış.</div>
          )}
          {(r.missingCount ?? 0) > 0 && (
            <div style={{ marginTop: 4, fontSize: "var(--fs-sm)", color: "var(--error)" }}>
              {r.missingCount} varlık başvurusu çözülemedi (Tanılama'da ayrıntılı).
            </div>
          )}
          {e.record && (
            <div style={{ marginTop: 6, fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.5 }}>
              Yalnız projenin yazdığı (written) alanlar denetlenir; Native tabanından devralınan alanlar bu çalışma alanının dışındaki Native kaynaklarına aittir.
            </div>
          )}
          <div style={{ display: "flex", gap: 5, marginTop: 8, flexWrap: "wrap" }}>
            <Btn primary onClick={() => onOpenRecord(r)} title="Kayıt Atölyesi'nde aç">
              Kayıtta aç
            </Btn>
            <Btn onClick={() => onOpenSource(r)} title={`Kaynak dosyada ${r.file}:${r.line}`}>
              Kaynakta aç
            </Btn>
            <Btn onClick={() => onJumpTab("tanilama", { record: r })}>Tanılama</Btn>
          </div>
          <div style={{ marginTop: 6, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.5 }}>
            Kayıt Atölyesi'nde hedef kaydı seçme parametresi bu görevde başka panele dokunmadan eklenemedi; Kaynakta aç satırı doğrudan açar.
          </div>
        </div>
      );
    }
    case "audioFile": {
      return (
        <div>
          <KvRow label="Göreli yol" value={node.scope} title={node.scope} wrap />
          <KvRow label="Mutlak yol" value={node.path ?? "—"} title={node.path ?? ""} wrap />
          <KvRow label="Tür" value={e.audioKind === "music" ? "müzik" : "ses"} mono={false} />
          <KvRow label="Uzantı" value={(e.ext ?? "").toUpperCase()} />
          <div style={{ display: "flex", gap: 5, marginTop: 8, flexWrap: "wrap" }}>
            <Btn onClick={() => onJumpTab("ses", { path: node.scope, nodeId: node.id })}>Ses sekmesinde göster</Btn>
            {node.path && (
              <Btn onClick={() => onOpenExternal(node.path!)} title={node.path}>
                <ExternalLink size={11} /> Dışarıda aç
              </Btn>
            )}
          </div>
          <div style={{ marginTop: 6, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.5 }}>
            Ses oynatıcı ve dalga formu tasarımda kapalı (P1 / Dalga 3): yalnız MIT/Apache çözücüler; Symphonia (MPL-2.0) alınmaz.
          </div>
        </div>
      );
    }
  }
}

function InspectorThumb({ path }: { path: string }) {
  const [url, setUrl] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    setUrl(null);
    setError(null);
    loadImagePreview(path)
      .then((u) => {
        if (!cancelled) setUrl(u);
      })
      .catch((err: unknown) => {
        if (!cancelled) setError(String(err));
      });
    return () => {
      cancelled = true;
    };
  }, [path]);
  return (
    <div style={{ height: 110, marginBottom: 6, display: "grid", placeItems: "center", border: "1px solid var(--border)", borderRadius: 2, background: "repeating-conic-gradient(var(--surface) 0% 25%, var(--bg) 0% 50%) 50% / 12px 12px", overflow: "hidden" }}>
      {error ? (
        <span style={{ fontSize: "var(--fs-xs)", color: "var(--error)", padding: 6, textAlign: "center" }}>Önizleme yok</span>
      ) : url ? (
        <img src={url} alt="Doku önizlemesi" style={{ maxWidth: "100%", maxHeight: 108, objectFit: "contain", imageRendering: "pixelated" }} />
      ) : (
        <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>Yükleniyor…</span>
      )}
    </div>
  );
}

function ViewPane({
  graph,
  node,
  onSelectNode,
  onOpenDiagnostics,
  onOpenPhoto,
  onOpenExternal,
  onSaved,
  onNotice,
}: {
  graph: AssetGraph;
  node: AssetNode;
  onSelectNode: (id: string) => void;
  onOpenDiagnostics: (code?: string) => void;
  onOpenPhoto: (path: string) => void;
  onOpenExternal: (path: string) => void;
  onSaved?: () => void;
  onNotice?: (msg: string) => void;
}) {
  const edit = useAssetEdit();
  const { historyUndo, historyRedo, historyState } = useStudio();
  const nodeBrfPath = brfPathOf(node);
  const incoming = graph.usedBy.get(node.id) ?? [];
  const outgoing = graph.uses.get(node.id) ?? [];
  const warnings = useMemo(() => graph.diagnostics.filter((d) => d.nodeId === node.id), [graph, node.id]);
  const brfObjectsUsed = useMemo(() => {
    if (node.kind !== "brf") return [];
    return graph.nodes.filter((n) => n.scope === node.scope && ["mesh", "material", "textureRef", "shader", "skeleton", "animation", "body"].includes(n.kind) && (n.status === "used" || n.status === "duplicate"));
  }, [graph, node]);
  const e = node.extra;
  return (
    <div>
      {node.kind === "textureFile" && node.path && <InspectorThumb path={node.path} />}
      {node.kind === "textureFile" && (
        <div style={{ display: "flex", gap: 5, marginBottom: 6, flexWrap: "wrap" }}>
          {node.path && <Btn onClick={() => onOpenPhoto(node.path!)}>Photo'da aç</Btn>}
          {node.path && <Btn onClick={() => onOpenExternal(node.path!)}>Dışarıda aç</Btn>}
        </div>
      )}
      {node.kind === "material" && (
        <>
          <SectionTitle>Yuva özeti</SectionTitle>
          {(e.slots ?? []).map((s) => (
            <div key={s.slot} style={{ display: "flex", gap: 6, fontSize: "var(--fs-sm)", padding: "1px 0" }}>
              <span style={{ width: 62, color: "var(--muted)" }}>{s.slot}</span>
              <span className="mono" style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", color: s.filled && !s.resolvedRel ? "var(--error)" : "var(--text)" }}>
                {s.filled ? s.rawValue : "none"}
              </span>
              <span style={{ color: "var(--faint)", fontSize: "var(--fs-xs)" }}>{!s.filled ? "boş" : s.resolvedRel ? "bulundu" : "eksik"}</span>
            </div>
          ))}
        </>
      )}
      {node.kind === "brf" && (
        <>
          <SectionTitle>Bu dosyadaki kullanılan nesneler ({brfObjectsUsed.length})</SectionTitle>
          {brfObjectsUsed.length === 0 ? (
            <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>Kayıtlardan erişilen nesne yok.</div>
          ) : (
            <div style={{ display: "flex", flexWrap: "wrap", gap: 3, maxHeight: 110, overflow: "auto" }}>
              {brfObjectsUsed.slice(0, 40).map((o) => (
                <button
                  key={o.id}
                  type="button"
                  className="mono"
                  title={`${KIND_LABELS[o.kind]} · ${o.name}`}
                  onClick={() => onSelectNode(o.id)}
                  style={{ fontSize: "var(--fs-xs)", padding: "1px 5px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", color: "var(--text)", cursor: "pointer" }}
                >
                  {o.name}
                </button>
              ))}
              {brfObjectsUsed.length > 40 && <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>… +{brfObjectsUsed.length - 40}</span>}
            </div>
          )}
        </>
      )}

      <SectionTitle>Kullananlar — Used-by ({incoming.length})</SectionTitle>
      <EdgeList
        graph={graph}
        edges={incoming}
        resetKey={`in:${node.id}`}
        onSelectNode={onSelectNode}
        emptyText="Bu nesneyi kullanan kayıt ya da nesne yok."
      />

      {outgoing.length > 0 && (
        <>
          <SectionTitle>Kullandıkları ({outgoing.length})</SectionTitle>
          <UsesList graph={graph} edges={outgoing} resetKey={`out:${node.id}`} onSelectNode={onSelectNode} />
        </>
      )}

      <SectionTitle right={<span style={{ fontSize: "var(--fs-xs)", color: warnings.length > 0 ? "var(--warning)" : "var(--faint)" }}>{warnings.length}</span>}>
        Uyarılar ({warnings.length})
      </SectionTitle>
      {warnings.length === 0 ? (
        <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>Bu düğüm için doğrudan tanılama satırı yok.</div>
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: 3, maxHeight: 200, overflow: "auto" }}>
          {warnings.map((d) => (
            <div key={d.id} style={{ padding: "4px 6px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", fontSize: "var(--fs-sm)", lineHeight: 1.45 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 5, marginBottom: 2 }}>
                <SeverityBadge severity={d.severity} />
                <span className="mono" style={{ color: "var(--muted)", fontSize: "var(--fs-xs)" }}>{d.code}</span>
                <span style={{ flex: 1 }} />
                <button
                  type="button"
                  onClick={() => onOpenDiagnostics(d.code)}
                  style={{ border: "none", background: "transparent", color: "var(--link)", cursor: "pointer", fontSize: "var(--fs-xs)", padding: 0, display: "inline-flex", alignItems: "center", gap: 2 }}
                >
                  <MousePointerClick size={10} /> Tanılamada aç
                </button>
              </div>
              <div style={{ color: d.severity === "error" ? "var(--error)" : "var(--text)", wordBreak: "break-word" }}>{d.message}</div>
            </div>
          ))}
        </div>
      )}

      <div style={{ display: "flex", gap: 5, marginTop: 10, flexWrap: "wrap" }}>
        <Btn
          primary
          disabled={!nodeBrfPath || edit.busy || edit.opsFor(nodeBrfPath ?? "").length === 0}
          onClick={() => {
            if (!nodeBrfPath) return;
            void edit.saveBrf(nodeBrfPath).then((rep) => {
              if (rep) {
                onSaved?.();
                onNotice?.(`Kaydedildi ve doğrulandı: ${rep.relPath} (yedek ${rep.backupId ?? "-"})`);
              }
            });
          }}
          title={nodeBrfPath ? "Seçili BRF'nin taslaklarını kaydet (Ctrl+S)" : "Bu düğüm bir BRF dosyasına bağlı değil"}
        >
          <Save size={11} /> Kaydet Ctrl+S
        </Btn>
        <Btn disabled={!historyState.canUndo || edit.busy} onClick={() => void historyUndo().then(() => onSaved?.())} title={historyState.undoLabel ? `Geri al: ${historyState.undoLabel}` : "Geri alınacak adım yok"}>
          Geri al Ctrl+Z
        </Btn>
        <Btn disabled={!historyState.canRedo || edit.busy} onClick={() => void historyRedo().then(() => onSaved?.())} title={historyState.redoLabel ? `Yinele: ${historyState.redoLabel}` : "Yinelenecek adım yok"}>
          Yinele Ctrl+Y
        </Btn>
      </div>
      <div style={{ marginTop: 8, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.5 }}>
        <AlertTriangle size={11} style={{ verticalAlign: "-1px", marginRight: 3 }} />
        Taslak düzenlemeler bellekte tutulur; Kaydet doğrulama + zorunlu yedek (.uw-studio/backups/varlik/) + atomik yazım + geri okuma ile diske yazar. Kaydedilmiş adım Ctrl+Z ile yedekten geri yüklenir.
      </div>
    </div>
  );
}

export default function Inspector({
  graph,
  node,
  onSelectNode,
  onJumpTab,
  onOpenDiagnostics,
  onOpenRecord,
  onOpenSource,
  onOpenPhoto,
  onOpenExternal,
  onSaved,
  onNotice,
}: InspectorProps) {
  const [mode, setMode] = useState<"data" | "view">("data");
  const notice = onNotice ?? (() => {});
  const saved = onSaved ?? (() => {});

  if (!node) {
    return (
      <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, background: "var(--surface-subtle)" }}>
        <div style={{ padding: "8px 10px", borderBottom: "1px solid var(--border)", fontSize: "var(--fs-sm)", fontWeight: 700, letterSpacing: 0.5, textTransform: "uppercase", color: "var(--muted)" }}>
          Ayrıntılar
        </div>
        <div style={{ padding: "14px 12px", fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.65 }}>
          <div style={{ color: "var(--text-strong)", fontSize: "var(--fs-md)", fontWeight: 600, marginBottom: 4 }}>Bir nesne seçin</div>
          Soldaki katalogdan BRF, mesh, materyal, doku, kayıt ya da ses seçince alanları burada görünür. Çift tık ilgili sekmeye götürür.
          <div className="uw-dev" style={{ marginTop: 12, display: "grid", gridTemplateColumns: "1fr auto", gap: "2px 10px", fontSize: "var(--fs-sm)" }}>
            <span>Düğüm</span><span className="mono">{graph.stats.totalNodes}</span>
            <span>Kenar (çözülen)</span><span className="mono">{graph.stats.resolvedEdges}/{graph.stats.edges}</span>
            <span>BRF (taranan)</span><span className="mono">{graph.stats.brfScanned}/{graph.stats.brfFiles}</span>
            <span>Kayıt</span><span className="mono">{graph.stats.records}</span>
            <span>Hata / uyarı / bilgi</span><span className="mono">{graph.stats.errors} / {graph.stats.warnings} / {graph.stats.infos}</span>
            <span>Kullanılmayan nesne</span><span className="mono">{graph.stats.unusedObjects}</span>
            <span>Kullanılmayan DDS</span><span className="mono">{graph.stats.unusedDds}</span>
          </div>
          {graph.scanNotes.length > 0 && (
            <div style={{ marginTop: 12, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.5 }}>
              {graph.scanNotes.slice(0, 4).map((n, i) => (
                <div key={i}>• {n}</div>
              ))}
            </div>
          )}
        </div>
      </div>
    );
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0, background: "var(--surface-subtle)" }}>
      <div style={{ flexShrink: 0, padding: "7px 10px", borderBottom: "1px solid var(--border)", display: "flex", flexDirection: "column", gap: 5 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <span style={{ fontSize: "var(--fs-xs)", fontWeight: 700, letterSpacing: 0.5, textTransform: "uppercase", color: "var(--muted)", flexShrink: 0 }}>
            {KIND_LABELS[node.kind]}
          </span>
          <span style={{ flex: 1 }} />
          <StatusBadge status={node.status} />
        </div>
        <div className="mono" title={node.name} style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
          {node.name}
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
          <Pill active={mode === "data"} onClick={() => setMode("data")}>Data</Pill>
          <Pill active={mode === "view"} onClick={() => setMode("view")}>View</Pill>
          <span style={{ flex: 1 }} />
          <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", maxWidth: 170 }} title={node.scope}>
            {node.scope || "modül"}
          </span>
        </div>
      </div>
      <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: "8px 10px 14px" }}>
        {mode === "data" ? (
          <DataPane
            graph={graph}
            node={node}
            onSelectNode={onSelectNode}
            onJumpTab={onJumpTab}
            onOpenRecord={onOpenRecord}
            onOpenSource={onOpenSource}
            onOpenPhoto={onOpenPhoto}
            onOpenExternal={onOpenExternal}
            onSaved={saved}
            onNotice={notice}
          />
        ) : (
          <ViewPane
            graph={graph}
            node={node}
            onSelectNode={onSelectNode}
            onOpenDiagnostics={onOpenDiagnostics}
            onOpenPhoto={onOpenPhoto}
            onOpenExternal={onOpenExternal}
            onSaved={saved}
            onNotice={notice}
          />
        )}
      </div>
    </div>
  );
}
