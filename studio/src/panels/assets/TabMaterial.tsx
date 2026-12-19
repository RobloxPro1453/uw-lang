// "Materyal" tab of the Asset Atelier (S25b): editable material list + form.
// Fields: name, shader (with existing-name suggestions + unknown warning),
// raw flags hex + decoded bit toggles (unknown bits preserved), 5 texture
// slots with texture-name autocomplete, coeff, specular RGB. "Taslağa al"
// pushes the changed fields through the shared S28 history stack; "Kaydet"
// applies the remaining form edits and runs the backup + atomic + verify save
// pipeline. Add / duplicate / delete / override, shader content (requirements,
// technique, alternates, 16-byte options) and validation actions are live.

import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, ArrowUpRight, Palette, Search, Save, ShieldCheck } from "lucide-react";
import { dialogs, type AssetMaterialDetail, type BrfEditOp } from "../../api";
import { useStudio } from "../../store";
import { decodeMaterialFlags } from "./materialFlags";
import { useAssetEdit } from "./AssetEditContext";
import { NewObjectDialog, TextPromptDialog } from "./AssetDialogs";
import {
  buildMaterialOps,
  materialFormFromDoc,
  parseFlagsText,
  toggleFlagBit,
  type MaterialDraftForm,
  type SlotName,
} from "./editModel";
import {
  Btn,
  LoadMore,
  SectionTitle,
  inputStyle,
  usePager,
} from "./uiBits";
import {
  MATERIAL_SLOTS,
  type AssetGraph,
  type AssetNode,
  type AssetTab,
  type JumpTarget,
} from "./types";

const LIST_PAGE = 60;

function relatedMaterialId(graph: AssetGraph, node: AssetNode | null): string | null {
  if (!node) return null;
  if (node.kind === "material") return node.id;
  if (node.kind === "mesh") {
    const edge = (graph.uses.get(node.id) ?? []).find((e) => e.kind === "mesh_material" && e.resolved);
    return edge?.to ?? null;
  }
  if (node.kind === "shader" || node.kind === "textureFile") {
    const edges = graph.usedBy.get(node.id) ?? [];
    for (const e of edges) {
      const from = graph.nodeById.get(e.from);
      if (from?.kind === "material") return from.id;
    }
    return null;
  }
  return null;
}

export default function TabMaterial({
  graph,
  selectedNode,
  onSelectNode,
  onJumpTab,
  onOpenDiagnostics,
  focus,
  onNotice,
  onSaved,
}: {
  graph: AssetGraph;
  selectedNode: AssetNode | null;
  onSelectNode: (id: string) => void;
  onJumpTab: (tab: AssetTab, opts?: Partial<JumpTarget>) => void;
  onOpenDiagnostics: (code?: string) => void;
  focus: JumpTarget | null;
  onNotice?: (msg: string) => void;
  onSaved?: () => void;
}) {
  const edit = useAssetEdit();
  const { historyUndo, historyRedo, historyState } = useStudio();
  const notice = onNotice ?? (() => {});

  const materialNodes = useMemo(
    () =>
      graph.nodes
        .filter((n) => n.kind === "material")
        .slice()
        .sort((a, b) => a.name.localeCompare(b.name) || a.scope.localeCompare(b.scope)),
    [graph],
  );

  const derivedId = useMemo(() => {
    const id = relatedMaterialId(graph, selectedNode);
    if (id && graph.nodeById.has(id)) return id;
    if (selectedNode?.kind === "brf") {
      const first = materialNodes.find((m) => m.scope === selectedNode.scope);
      return first?.id ?? null;
    }
    return null;
  }, [graph, selectedNode, materialNodes]);

  const [internalId, setInternalId] = useState<string | null>(null);
  useEffect(() => {
    if (derivedId) setInternalId(derivedId);
  }, [derivedId]);
  const active =
    (derivedId ? graph.nodeById.get(derivedId) ?? null : null) ??
    (internalId ? graph.nodeById.get(internalId) ?? null : null) ??
    materialNodes[0] ??
    null;

  const brfPath = active?.path ?? null;
  useEffect(() => {
    if (brfPath) void edit.ensureSession(brfPath);
  }, [brfPath, edit]);

  const [search, setSearch] = useState("");
  const filtered = useMemo(() => {
    const q = search.trim().toLocaleLowerCase("tr");
    if (!q) return materialNodes;
    return materialNodes.filter((m) => {
      const mat = m.extra.material;
      return `${m.name} ${m.scope} ${mat?.shaderName ?? ""} ${mat?.diffuseA ?? ""}`.toLocaleLowerCase("tr").includes(q);
    });
  }, [materialNodes, search]);
  const pager = usePager(filtered, LIST_PAGE, search);

  const pick = (m: AssetNode): void => {
    setInternalId(m.id);
    onSelectNode(m.id);
  };

  const graphMat = active?.extra.material ?? null;
  const ops = brfPath ? edit.opsFor(brfPath) : [];
  const effDoc = brfPath ? edit.effectiveDoc(brfPath) : null;
  // Follow a draft rename of this material so the effective document lookup
  // keeps pointing at the same object while the user edits its name.
  const draftName = useMemo(() => {
    if (!graphMat) return null;
    let name = graphMat.name;
    for (const op of ops) {
      if (op.op === "setMaterial" && op.name === name && op.newName) name = op.newName;
      else if (op.op === "renameObject" && op.kind === "material" && op.oldName === name) name = op.newName;
    }
    return name;
  }, [graphMat, ops]);
  const displayMat: AssetMaterialDetail | null =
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
  const [formError, setFormError] = useState<string | null>(null);
  const [dialog, setDialog] = useState<null | "duplicate" | "new" | "rename" | "override">(null);
  const [busyLocal, setBusyLocal] = useState(false);

  // Reset the form when the selected material changes or a save/undo/redo
  // refresh settles (refreshTick bumps after every draft push as well, which
  // re-syncs the form with the effective document).
  useEffect(() => {
    if (displayMat) {
      setForm(materialFormFromDoc(displayMat));
      setFormError(null);
    } else {
      setForm(null);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [active?.id, brfPath, edit.refreshTick]);

  const formDecoded = decodeMaterialFlags(parseFlagsText(form?.flagsText ?? "") ?? displayMat?.flags ?? 0);
  const slots = active?.extra.slots ?? [];
  const users = active ? (graph.usedBy.get(active.id) ?? []).filter((e) => e.kind === "mesh_material") : [];
  const warnings = active ? graph.diagnostics.filter((d) => d.nodeId === active.id) : [];
  const shaderNames = useMemo(() => {
    const s = new Set<string>();
    for (const n of graph.nodes) if (n.kind === "shader") s.add(n.name);
    if (effDoc) for (const sh of effDoc.shaders) s.add(sh.name);
    return [...s].sort();
  }, [graph, effDoc]);
  const textureChoices = useMemo(() => {
    const names = new Set<string>();
    for (const n of graph.nodes) if (n.kind === "textureFile") names.add(n.name);
    if (effDoc) for (const t of effDoc.textures) names.add(t.name);
    return [...names].sort();
  }, [graph, effDoc]);
  const shaderDetail = useMemo(() => {
    const name = form?.shaderName.trim() ?? displayMat?.shaderName ?? "";
    const local = effDoc?.shaders.find((s) => s.name === name) ?? null;
    const known = graph.nodes.some((n) => n.kind === "shader" && n.name === name);
    return { name, local, known };
  }, [effDoc, form?.shaderName, displayMat?.shaderName, graph]);

  const focusSlot = focus && focus.material === active?.name ? focus.slot : undefined;

  const setSlot = (slot: SlotName, value: string) => {
    setForm((f) => (f ? { ...f, slots: { ...f.slots, [slot]: value } } : f));
  };

  const applyDraft = async (): Promise<boolean> => {
    if (!brfPath || !form || !displayMat) return false;
    const built = buildMaterialOps(displayMat, form);
    if (built.errors.length > 0) {
      setFormError(built.errors.join(" "));
      return false;
    }
    setFormError(null);
    if (built.ops.length === 0) {
      notice("Formda değişiklik yok.");
      return true;
    }
    const ok = await edit.pushOps(brfPath, built.ops, `Materyal: ${displayMat.name}${built.ops[0] && "newName" in built.ops[0] && built.ops[0].newName ? ` → ${built.ops[0].newName}` : ""} (${built.ops.length} alan)`);
    if (!ok) {
      setFormError(edit.error ?? "Taslağa alınamadı.");
      return false;
    }
    notice(`Taslağa alındı: ${displayMat.name} (${built.ops.length} işlem). Kaydet için Ctrl+S.`);
    return true;
  };

  const saveNow = async () => {
    if (!brfPath || !form || !displayMat) return;
    setBusyLocal(true);
    try {
      // Include pending form edits in the same save (apply + save without a
      // separate click), then run the backed-up atomic save.
      const built = buildMaterialOps(displayMat, form);
      if (built.errors.length > 0) {
        setFormError(built.errors.join(" "));
        return;
      }
      if (built.ops.length > 0) {
        const ok = await edit.pushOps(brfPath, built.ops, `Materyal: ${displayMat.name}`);
        if (!ok) {
          setFormError(edit.error ?? "Taslak uygulanamadı.");
          return;
        }
      } else if (edit.opsFor(brfPath).length === 0) {
        notice("Kaydedilecek değişiklik yok.");
        return;
      }
      const rep = await edit.saveBrf(brfPath);
      if (rep) {
        onSaved?.();
        notice(`Kaydedildi ve doğrulandı: ${rep.relPath} (${rep.opsApplied} işlem, ${rep.warningCount} uyarı, yedek ${rep.backupId ?? "-"})`);
      }
    } finally {
      setBusyLocal(false);
    }
  };

  const applyOp = async (op: BrfEditOp, label: string): Promise<boolean> => {
    if (!brfPath) return false;
    const ok = await edit.pushOps(brfPath, [op], label);
    if (ok) notice(`Taslağa alındı: ${label}. Kaydet için Ctrl+S.`);
    return ok;
  };

  const deleteMaterial = async () => {
    if (!brfPath || !displayMat) return;
    const refUsers = users.length;
    const ok = await dialogs.confirm(
      `"${displayMat.name}" materyali ${active?.scope ?? ""} BRF'sinden silinecek (taslak).\n${refUsers > 0 ? `Bu materyali ${refUsers} mesh kullanıyor; mesh başvuruları eksik kalır.\n` : ""}Değişiklik ancak Kaydet ile diske yazılır; kayıt öncesi yedek alınır.\n\nDevam edilsin mi?`,
      "Materyal silme onayı",
    );
    if (!ok) return;
    const done = await applyOp({ op: "deleteObject", kind: "material", name: displayMat.name }, `Sil: materyal ${displayMat.name}`);
    if (done) onSaved?.();
  };

  const iconBtn = { height: 22, padding: "0 6px" } as const;

  return (
    <div style={{ display: "flex", height: "100%", minHeight: 0, minWidth: 0 }}>
      {/* Material list */}
      <div style={{ width: 224, flexShrink: 0, borderRight: "1px solid var(--border)", display: "flex", flexDirection: "column", minHeight: 0, background: "var(--surface-subtle)" }}>
        <div style={{ padding: "5px 7px", borderBottom: "1px solid var(--border)", display: "flex", flexDirection: "column", gap: 4 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 5 }}>
            <Palette size={13} style={{ color: "var(--muted)" }} />
            <span style={{ fontSize: "var(--fs-xs)", fontWeight: 700, letterSpacing: 0.4, textTransform: "uppercase", color: "var(--muted)" }}>
              Materyaller
            </span>
            <span style={{ flex: 1 }} />
            <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>{filtered.length}/{materialNodes.length}</span>
          </div>
          <div className="uw-search" style={{ height: 24 }}>
            <Search size={12} color="var(--muted)" style={{ flexShrink: 0 }} />
            <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Materyal / shader ara" />
          </div>
        </div>
        <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: "2px 0" }}>
          {filtered.length === 0 ? (
            <div style={{ padding: "10px 8px", fontSize: "var(--fs-sm)", color: "var(--faint)", lineHeight: 1.5 }}>
              {materialNodes.length === 0 ? "Taranan BRF'lerde materyal yok." : "Aramaya uyan materyal yok."}
            </div>
          ) : (
            pager.visible.map((m) => {
              const isActive = active?.id === m.id;
              const mm = m.extra.material;
              return (
                <button
                  key={m.id}
                  type="button"
                  title={`${m.scope} - ${m.detail}`}
                  onClick={() => pick(m)}
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: 1,
                    width: "100%",
                    textAlign: "left",
                    padding: "4px 8px",
                    border: "none",
                    borderLeft: isActive ? "2px solid var(--accent)" : "2px solid transparent",
                    background: isActive ? "var(--list-selected)" : "transparent",
                    color: "var(--text)",
                    cursor: "pointer",
                  }}
                >
                  <span style={{ display: "flex", alignItems: "center", gap: 5 }}>
                    <span
                      title={m.status}
                      style={{ width: 6, height: 6, borderRadius: "50%", background: m.status === "used" ? "var(--success)" : m.status === "duplicate" ? "var(--syn-control)" : "var(--faint)", flexShrink: 0 }}
                    />
                    <span className="mono" style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontSize: "var(--fs-sm)", fontWeight: isActive ? 600 : 400, color: isActive ? "var(--text-strong)" : "var(--text)" }}>
                      {m.name}
                    </span>
                    {(m.extra.missingCount ?? 0) > 0 && <AlertTriangle size={11} style={{ color: "var(--warning)", flexShrink: 0 }} />}
                  </span>
                  <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", paddingLeft: 11, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {mm?.shaderName || "-"} · {m.scope}
                  </span>
                </button>
              );
            })
          )}
          <LoadMore remaining={pager.remaining} onMore={pager.loadMore} label="Devamı" />
        </div>
      </div>

      {/* Editable material form */}
      <div style={{ flex: 1, minWidth: 0, minHeight: 0, overflow: "auto", padding: "8px 12px 16px" }}>
        {!active || !displayMat || !form ? (
          <div style={{ padding: "18px 4px", fontSize: "var(--fs-sm)", color: "var(--muted)", lineHeight: 1.65 }}>
            Materyal seçmek için soldaki listeden bir materyal seçin ya da katalogdan bir BRF / mesh işaretleyin.
          </div>
        ) : (
          <>
            <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", marginBottom: 6 }}>
              <Palette size={14} style={{ color: "var(--syn-fn)" }} />
              <span className="mono" style={{ fontSize: "var(--fs-md)", fontWeight: 600, color: "var(--text-strong)" }}>{displayMat.name}</span>
              <span className="uw-badge" title="BRF dosyası">{active.scope}</span>
              {!brfPath && <span className="uw-badge uw-badge-warning">BRF yolu bilinmiyor — kayıt kapalı</span>}
              {brfPath && ops.length > 0 && (
                <span className="uw-badge uw-badge-warning" title="Bu BRF için kaydedilmemiş taslak işlem sayısı">{ops.length} taslak işlem</span>
              )}
              {active.status === "duplicate" && (
                <span className="uw-badge uw-badge-accent" title="Aynı adlı birden çok materyal; ilk yüklenen etkin">çift tanım ×{active.extra.duplicateCount ?? 2}</span>
              )}
              <span style={{ flex: 1 }} />
              <Btn primary disabled={!brfPath || busyLocal || edit.busy} onClick={() => void saveNow()} title="Formdaki değişiklikleri taslağa alıp doğrulama + zorunlu yedek + atomik yazım + geri okuma ile kaydet (Ctrl+S)">
                <Save size={11} /> Kaydet Ctrl+S
              </Btn>
              <Btn
                disabled={!historyState.canUndo || edit.busy}
                onClick={() => void historyUndo().then(() => onSaved?.())}
                title={historyState.undoLabel ? `Geri al: ${historyState.undoLabel}` : "Geri alınacak adım yok"}
              >
                Geri al
              </Btn>
              <Btn
                disabled={!historyState.canRedo || edit.busy}
                onClick={() => void historyRedo().then(() => onSaved?.())}
                title={historyState.redoLabel ? `Yinele: ${historyState.redoLabel}` : "Yinelenecek adım yok"}
              >
                Yinele
              </Btn>
            </div>

            {active.status === "duplicate" && (
              <div style={{ marginBottom: 6, padding: "4px 8px", border: "1px solid var(--widget-border)", borderRadius: 2, background: "var(--warning-soft)", fontSize: "var(--fs-sm)", color: "var(--text)" }}>
                Aynı adlı {active.extra.duplicateCount ?? 2} materyal var; hızlı tarayıcıda ilk yüklenen tanım etkin (etkin: {graph.nodeById.get(active.extra.effectiveId ?? "")?.scope ?? "-"}). Gizli bitler ve ham değerler korunur.
              </div>
            )}

            <div style={{ display: "grid", gridTemplateColumns: "minmax(180px, 1fr) minmax(180px, 1fr)", gap: "5px 12px", marginBottom: 4 }}>
              <label style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                Ad (yeniden adlandırma mesh başvurularını günceller)
                <input value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} style={{ ...inputStyle, width: "100%" }} />
              </label>
              <label style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                Shader (mevcut adlardan seçin ya da yazın)
                <input list="asset-material-shaders" value={form.shaderName} onChange={(e) => setForm({ ...form, shaderName: e.target.value })} style={{ ...inputStyle, width: "100%" }} />
                <datalist id="asset-material-shaders">
                  {shaderNames.slice(0, 200).map((s) => (
                    <option key={s} value={s} />
                  ))}
                </datalist>
              </label>
            </div>
            <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap", fontSize: "var(--fs-sm)", color: "var(--muted)", marginBottom: 6 }}>
              <span>
                Shader kaydı:{" "}
                {shaderDetail.local ? (
                  <span style={{ color: "var(--success)" }}>{shaderDetail.local.name} · requirements {shaderDetail.local.requirements} · teknik {shaderDetail.local.technique}</span>
                ) : shaderDetail.known ? (
                  <span style={{ color: "var(--muted)" }}>{shaderDetail.name} (bu BRF'de değil, kardeş/başka BRF'de tanımlı)</span>
                ) : (
                  <span style={{ color: "var(--warning)" }}>tanımsız — brf.unknown_shader uyarısı verir</span>
                )}
              </span>
              <span style={{ color: "var(--faint)" }}>· shader içeriği salt okur (düzenleme P2)</span>
            </div>

            {shaderDetail.local && (
              <details style={{ marginBottom: 6, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                <summary style={{ cursor: "pointer", color: "var(--link)" }}>
                  Shader içeriği: bayrak 0x{(shaderDetail.local.flags >>> 0).toString(16).toUpperCase()} · tekrar {shaderDetail.local.alternates.length} · seçenek {shaderDetail.local.options.length}
                  {shaderDetail.local.unknownFlags !== 0 ? ` · gizli bitler 0x${(shaderDetail.local.unknownFlags >>> 0).toString(16).toUpperCase()}` : ""}
                </summary>
                <div style={{ marginTop: 4, padding: "4px 6px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", lineHeight: 1.55 }}>
                  <div>Requirements: <span className="mono">{shaderDetail.local.requirements}</span> · Technique: <span className="mono">{shaderDetail.local.technique}</span></div>
                  <div>Alternatifler: <span className="mono">{shaderDetail.local.alternates.length ? shaderDetail.local.alternates.join(", ") : "yok"}</span></div>
                  {shaderDetail.local.options.length > 0 && (
                    <table className="mono" style={{ borderCollapse: "collapse", marginTop: 3, fontSize: "var(--fs-xs)" }}>
                      <thead><tr><th style={{ textAlign: "left", paddingRight: 8 }}>#</th><th style={{ textAlign: "left", paddingRight: 8 }}>map</th><th style={{ textAlign: "left", paddingRight: 8 }}>color_op</th><th style={{ textAlign: "left", paddingRight: 8 }}>alpha_op</th><th style={{ textAlign: "left" }}>flags</th></tr></thead>
                      <tbody>
                        {shaderDetail.local.options.map((o, i) => (
                          <tr key={i}><td style={{ paddingRight: 8 }}>{i}</td><td style={{ paddingRight: 8 }}>{o.map}</td><td style={{ paddingRight: 8 }}>{o.colorOp}</td><td style={{ paddingRight: 8 }}>{o.alphaOp}</td><td>{o.flags}</td></tr>
                        ))}
                      </tbody>
                    </table>
                  )}
                </div>
              </details>
            )}

            <SectionTitle
              right={
                <input
                  aria-label="Ham bayrak değeri (hex)"
                  value={form.flagsText}
                  onChange={(e) => setForm({ ...form, flagsText: e.target.value })}
                  style={{ ...inputStyle, width: 110, height: 21, fontSize: "var(--fs-xs)" }}
                  title="Ham bayrak değeri (0x... ya da ondalık). Bilinmeyen/gizli bitler korunur."
                />
              }
            >
              Bayraklar — {formDecoded.hex}
            </SectionTitle>
            <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(190px, 1fr))", gap: "2px 10px", padding: "5px 8px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)" }}>
              {formDecoded.bits.map((b) => (
                <label key={b.bit} title={`bit ${b.bit} · maske 0x${(1 << b.bit).toString(16)}${b.on ? " (açık)" : ""}`} style={{ display: "flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)", color: b.on ? "var(--text)" : "var(--faint)" }}>
                  <input
                    type="checkbox"
                    checked={b.on}
                    onChange={(e) => {
                      const cur = parseFlagsText(form.flagsText) ?? displayMat.flags;
                      const next = toggleFlagBit(cur, b.bit, e.target.checked);
                      setForm({ ...form, flagsText: `0x${next.toString(16).toUpperCase()}` });
                    }}
                    style={{ margin: 0 }}
                  />
                  <span className="mono">{b.label}</span>
                </label>
              ))}
              <label style={{ display: "flex", alignItems: "center", gap: 5, fontSize: "var(--fs-sm)", color: "var(--faint)" }}>
                <input type="checkbox" checked={formDecoded.hasRenderOrder} disabled readOnly style={{ margin: 0 }} />
                <span className="mono">render_order = {formDecoded.renderOrder}</span>
              </label>
            </div>
            <div style={{ display: "flex", gap: 14, flexWrap: "wrap", margin: "5px 0 2px", fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
              <span>Karışım: <span style={{ color: "var(--text)" }}>{formDecoded.transparencyLabel}</span></span>
              <span>Alfa testi: <span style={{ color: "var(--text)" }}>{formDecoded.alphaTestLabel}</span></span>
              {formDecoded.hiddenBitsOn.length > 0 && (
                <span style={{ color: "var(--warning)" }}>Gizli bitler açık: {formDecoded.hiddenBitsOn.join(", ")} — ham korunur, sıfırlanmaz</span>
              )}
            </div>

            <SectionTitle>Doku yuvaları (5) — boş yuva "none"</SectionTitle>
            <datalist id="asset-material-textures">
              {textureChoices.slice(0, 300).map((t) => (
                <option key={t} value={t} />
              ))}
            </datalist>
            <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
              {MATERIAL_SLOTS.map((slotMeta) => {
                const slotName = slotMeta.id as SlotName;
                const s = slots.find((x) => x.slot === slotName);
                const rawForm = (form.slots[slotName] ?? "none").trim() || "none";
                const isNone = rawForm.toLowerCase() === "none";
                // Resolution preview follows the graph for the *saved* value;
                // draft changes show as pending until saved.
                const state: "none" | "ok" | "missing" | "pending" =
                  s && rawForm === (s.filled ? s.rawValue : "none")
                    ? !s.filled
                      ? "none"
                      : s.resolvedRel
                        ? "ok"
                        : "missing"
                    : isNone
                      ? "none"
                      : "pending";
                const targetTex = s?.resolvedRel ? graph.nodes.find((n) => n.kind === "textureFile" && n.scope === s.resolvedRel) ?? null : null;
                const isFocused = focusSlot === slotName;
                return (
                  <div
                    key={slotName}
                    style={{
                      display: "grid",
                      gridTemplateColumns: "72px minmax(140px, 1fr) auto auto",
                      alignItems: "center",
                      gap: 6,
                      padding: "3px 6px",
                      border: isFocused ? "1px solid var(--accent)" : "1px solid var(--border)",
                      borderRadius: 2,
                      background: state === "missing" ? "var(--error-soft)" : "var(--surface)",
                    }}
                  >
                    <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>{slotMeta.label}</span>
                    <input
                      aria-label={`${slotMeta.label} doku yuvası`}
                      list="asset-material-textures"
                      value={rawForm}
                      onChange={(e) => setSlot(slotName, e.target.value)}
                      disabled={!brfPath}
                      style={{ ...inputStyle, width: "100%", height: 22, fontSize: "var(--fs-sm)" }}
                      title="Doku adı (mevcut doku dosyalarından otomatik tamamlama); boş yuva none"
                    />
                    <span style={{ fontSize: "var(--fs-xs)", minWidth: 92, maxWidth: 220, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", color: state === "ok" ? "var(--success)" : state === "missing" ? "var(--error)" : state === "pending" ? "var(--warning)" : "var(--faint)" }} title={state === "ok" ? s?.resolvedRel ?? "" : state === "missing" ? (s?.tried.join(" · ") ?? "") : ""}>
                      {state === "ok" ? `✓ ${s?.resolvedRel}` : state === "missing" ? "! dosya yok" : state === "pending" ? "kaydedince çözülür" : "boş (none)"}
                    </span>
                    <span style={{ display: "inline-flex", gap: 3 }}>
                      {targetTex && (
                        <button
                          type="button"
                          title={`Doku sekmesinde aç: ${targetTex.scope}`}
                          onClick={() => onSelectNode(targetTex.id)}
                          style={{ display: "grid", placeItems: "center", width: 22, height: 22, border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface-subtle)", color: "var(--link)", cursor: "pointer" }}
                        >
                          <ArrowUpRight size={12} />
                        </button>
                      )}
                      {!isNone && (
                        <Btn
                          onClick={() => onJumpTab("doku", { path: active.scope, material: active.name, slot: slotName, nodeId: active.id })}
                          title="Doku sekmesinde bu malzeme/yuva bağlamını göster"
                          style={iconBtn}
                        >
                          Doku
                        </Btn>
                      )}
                      {!isNone && (
                        <Btn onClick={() => setSlot(slotName, "none")} title="Yuvayı boşalt: kaydederken 'none' yazılır (asla sıfır uzunluk)" style={iconBtn}>
                          none
                        </Btn>
                      )}
                    </span>
                    {state === "missing" && s && s.tried.length > 0 && (
                      <div style={{ gridColumn: "1 / -1", fontSize: "var(--fs-xs)", color: "var(--muted)", fontFamily: "var(--font-mono, monospace)", lineHeight: 1.45, wordBreak: "break-word" }}>
                        Denenen yollar ({s.tried.length}): {s.tried.slice(0, 4).join(" · ")}{s.tried.length > 4 ? " …" : ""}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>

            <div style={{ display: "grid", gridTemplateColumns: "repeat(4, minmax(90px, 1fr))", gap: 8, marginTop: 8 }}>
              <label style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                coeff
                <input value={form.coeffText} onChange={(e) => setForm({ ...form, coeffText: e.target.value })} style={{ ...inputStyle, width: "100%" }} />
              </label>
              {(["R", "G", "B"] as const).map((ch, i) => (
                <label key={ch} style={{ display: "flex", flexDirection: "column", gap: 2, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
                  spec {ch}
                  <input
                    value={form.rgbText[i] ?? ""}
                    onChange={(e) => {
                      const next = [...form.rgbText] as [string, string, string];
                      next[i] = e.target.value;
                      setForm({ ...form, rgbText: next });
                    }}
                    style={{ ...inputStyle, width: "100%" }}
                  />
                </label>
              ))}
            </div>

            {formError && (
              <div role="alert" style={{ marginTop: 6, padding: "4px 8px", border: "1px solid var(--error)", borderRadius: 2, background: "var(--error-soft)", color: "var(--error)", fontSize: "var(--fs-sm)", lineHeight: 1.45 }}>
                {formError}
              </div>
            )}

            <div style={{ display: "flex", gap: 5, marginTop: 8, flexWrap: "wrap" }}>
              <Btn primary disabled={!brfPath || edit.busy} onClick={() => void applyDraft()} title="Değişen alanları taslağa uygula (paylaşılan Ctrl+Z geçmişine girer; dosyaya henüz yazılmaz)">
                Taslağa al
              </Btn>
              <Btn disabled={!brfPath || edit.busy} onClick={() => setDialog("rename")} title="Materyali yeniden adlandır (mesh başvuruları güncellenir)">
                Adı değiştir
              </Btn>
              <Btn disabled={!brfPath || edit.busy} onClick={() => setDialog("duplicate")} title="Seçili materyali yeni adla çoğalt">
                Kopyala / Çoğalt
              </Btn>
              <Btn disabled={!brfPath || edit.busy} onClick={() => setDialog("new")} title="Bu BRF'ye yeni materyal ekle">
                + Yeni
              </Btn>
              <Btn disabled={!brfPath || edit.busy} onClick={() => setDialog("override")} title="Başka bir BRF'den materyal kopyala (aynı adla eklersen override gibi davranır)">
                Override… (başka BRF'den)
              </Btn>
              <Btn disabled={!brfPath || edit.busy} onClick={() => void deleteMaterial()} title="Materyali sil (yalnız kayıtla diske yazılır; onay ister)">
                Sil
              </Btn>
              <Btn
                disabled={!brfPath}
                onClick={async () => {
                  const ok = await edit.validateBrf(brfPath!);
                  if (ok) {
                    notice(`Doğrulama: ${ok.errorCount} hata, ${ok.warningCount} uyarı; geri okuma ${ok.roundTripOk ? "tamam" : "başarısız"}`);
                  }
                }}
                title="Seçili BRF'yi doğrula (yapısal/semantik + bellekte geri okuma)"
              >
                <ShieldCheck size={11} /> Doğrula
              </Btn>
              <Btn
                disabled={!brfPath}
                onClick={() => onJumpTab("3b", { path: active.scope, nodeId: active.id })}
                title="3B sekmesinde bu BRF'yi aç — taslak materyal değişiklikleri anında yansır"
              >
                3B'de göster (anında önizleme)
              </Btn>
            </div>

            <SectionTitle>Bu materyali kullanan mesh'ler ({users.length})</SectionTitle>
            {users.length === 0 ? (
              <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>Hiçbir mesh bu materyale bağlı değil.</div>
            ) : (
              <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
                {users.slice(0, 24).map((edge) => {
                  const mesh = graph.nodeById.get(edge.from);
                  if (!mesh) return null;
                  return (
                    <button
                      key={edge.id}
                      type="button"
                      className="mono"
                      title={`${edge.from}${edge.note ? ` - ${edge.note}` : ""}`}
                      onClick={() => onSelectNode(mesh.id)}
                      style={{ fontSize: "var(--fs-xs)", padding: "1px 6px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)", color: "var(--link)", cursor: "pointer" }}
                    >
                      {mesh.name}
                    </button>
                  );
                })}
                {users.length > 24 && <span style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", alignSelf: "center" }}>+{users.length - 24} mesh daha</span>}
              </div>
            )}

            <SectionTitle>Bu materyalin tanılaması ({warnings.length})</SectionTitle>
            {warnings.length === 0 ? (
              <div style={{ fontSize: "var(--fs-sm)", color: "var(--faint)" }}>Doğrudan tanılama satırı yok.</div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                {warnings.slice(0, 6).map((d) => (
                  <div key={d.id} style={{ display: "flex", alignItems: "flex-start", gap: 5, fontSize: "var(--fs-sm)", lineHeight: 1.45, padding: "3px 5px", border: "1px solid var(--border)", borderRadius: 2, background: "var(--surface)" }}>
                    <span style={{ color: d.severity === "error" ? "var(--error)" : d.severity === "warning" ? "var(--warning)" : "var(--link)", fontWeight: 700, fontSize: "var(--fs-xs)", minWidth: 42 }}>{d.severity === "error" ? "HATA" : d.severity === "warning" ? "UYARI" : "BİLGİ"}</span>
                    <span style={{ flex: 1, minWidth: 0, color: d.severity === "error" ? "var(--error)" : "var(--text)", wordBreak: "break-word" }}>{d.message}</span>
                    <button type="button" onClick={() => onOpenDiagnostics(d.code)} style={{ border: "none", background: "transparent", color: "var(--link)", fontSize: "var(--fs-xs)", cursor: "pointer", padding: 0, flexShrink: 0 }}>
                      Tanılamada
                    </button>
                  </div>
                ))}
                {warnings.length > 6 && (
                  <button type="button" onClick={() => onOpenDiagnostics()} style={{ border: "none", background: "transparent", color: "var(--link)", fontSize: "var(--fs-xs)", cursor: "pointer", padding: 0, textAlign: "left" }}>
                    +{warnings.length - 6} tanılama satırı daha
                  </button>
                )}
              </div>
            )}

            <div style={{ marginTop: 8, fontSize: "var(--fs-xs)", color: "var(--faint)", lineHeight: 1.5 }}>
              Boş yuvalar daima <span className="mono">"none"</span> yazılır; <span className="mono">specular</span> asla sıfır uzunlukta olmaz. Gizli/tanınmayan bitler ham sayıda korunur. Ad değişikliği mesh başvurularını tek işlemde günceller.
            </div>

            {dialog === "duplicate" && brfPath && (
              <TextPromptDialog
                title={`Materyali çoğalt — ${displayMat.name}`}
                label="Yeni materyal adı"
                initial={`${displayMat.name}_copy`}
                confirmLabel="Çoğalt (taslak)"
                validate={(v) => (!v ? "Ad boş olamaz." : effDoc?.materials.some((m) => m.name === v) ? "Bu ad bu BRF'de zaten var." : null)}
                onConfirm={async (v) => {
                  const ok = await applyOp({ op: "duplicateObject", kind: "material", source: displayMat.name, newName: v }, `Çoğalt: materyal ${displayMat.name} → ${v}`);
                  if (!ok) throw new Error(edit.error ?? "Çoğaltılamadı.");
                }}
                onClose={() => setDialog(null)}
              />
            )}
            {dialog === "rename" && brfPath && (
              <TextPromptDialog
                title={`Materyali yeniden adlandır — ${displayMat.name}`}
                label="Yeni ad"
                initial={displayMat.name}
                confirmLabel="Adı değiştir (taslak)"
                hint="Kaydetmede bu materyali kullanan tüm mesh'lerin malzeme başvuruları güncellenir."
                validate={(v) => (!v ? "Ad boş olamaz." : v !== displayMat.name && effDoc?.materials.some((m) => m.name === v) ? "Bu ad bu BRF'de zaten var." : null)}
                onConfirm={async (v) => {
                  if (v === displayMat.name) return;
                  const ok = await applyOp({ op: "renameObject", kind: "material", oldName: displayMat.name, newName: v }, `Yeniden adlandır: materyal ${displayMat.name} → ${v}`);
                  if (!ok) throw new Error(edit.error ?? "Yeniden adlandırılamadı.");
                }}
                onClose={() => setDialog(null)}
              />
            )}
            {(dialog === "new" || dialog === "override") && brfPath && (
              <NewObjectDialog
                graph={graph}
                targetBrfPath={brfPath}
                defaults={{
                  kind: "material",
                  shader: form.shaderName,
                  forceCopy: dialog === "override",
                  name: dialog === "new" ? "" : `${displayMat.name}_kopya`,
                }}
                existingNames={effDoc?.materials.map((m) => m.name) ?? []}
                onApply={(op, label) => applyOp(op, label)}
                onClose={() => setDialog(null)}
              />
            )}
          </>
        )}
      </div>
    </div>
  );
}

void decodeMaterialFlags;
