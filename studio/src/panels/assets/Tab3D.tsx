// "3B" tab of the S25a Asset Atelier (read-only). Reuses the S26
// model3d viewer primitives (Viewport3D / scene3d / viewerMath / bridge)
// without editing the Model3d panel itself.

import { useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { Box, RefreshCw } from "lucide-react";
import { api, type AssetMaterialDetail } from "../../api";
import Viewport3D, { type ViewportMeshEntry } from "../model3d/Viewport3D";
import {
  DEFAULT_SCENE_OPTIONS,
  type PaintMode,
  type SceneOptions,
  type SceneTextureStates,
  type TextureSlotState,
} from "../model3d/scene3d";
import {
  buildSkinData,
  computeSkeletonPose,
  decodeBaseGeometry,
  describeBrfError,
  type BrfBodyOut,
} from "../model3d/viewerMath";
import {
  ensureTextureLoaded,
  getTextureCache,
  parseBrfBodies,
  parseBrfMeshViewWithFallback,
} from "../model3d/bridge";
import { Btn, inputStyle } from "./uiBits";
import type { AssetGraph, AssetNode, NodeKind } from "./types";

const OBJECT_KINDS: readonly NodeKind[] = ["mesh", "material", "textureRef", "shader", "skeleton", "animation", "body"];

const PAINT_MODES: { value: PaintMode; label: string }[] = [
  { value: "texture", label: "Doku (diffuseA)" },
  { value: "solid", label: "Düz renk" },
  { value: "vertexColor", label: "Köşe rengi" },
  { value: "skinning", label: "Rigging renkleri" },
  { value: "bump", label: "Bump (normal)" },
  { value: "specular", label: "Specular" },
];

function brfRelFromNode(node: AssetNode | null): string | null {
  if (!node) return null;
  if (node.kind === "brf") return node.scope;
  if (OBJECT_KINDS.includes(node.kind)) return node.scope;
  return null;
}

function slotState(
  path: string | null | undefined,
  expected: string | null | undefined,
  fresh?: Record<string, string>,
): TextureSlotState {
  const exp = expected?.trim();
  const hasExpected = !!exp && exp.toLowerCase() !== "none";
  if (!path) return hasExpected ? { state: "missing" } : { state: "none" };
  if (fresh && fresh[path]) return { state: "ok", url: fresh[path]! };
  const c = getTextureCache(path);
  if (!c || c === "loading") return { state: "loading" };
  if (c.status === "ok") return { state: "ok", url: c.url };
  return { state: "error" };
}

const miniToolbar: CSSProperties = {
  display: "flex",
  alignItems: "center",
  gap: 4,
  flexWrap: "wrap",
  padding: "4px 8px",
  borderBottom: "1px solid var(--border)",
  background: "var(--surface-subtle)",
  flexShrink: 0,
};

export default function Tab3D({
  graph,
  selectedNode,
  onSelectNode,
  refreshSignal = 0,
  activeBrfPath = null,
  materialOverrides = null,
}: {
  graph: AssetGraph;
  selectedNode: AssetNode | null;
  onSelectNode: (id: string) => void;
  refreshSignal?: number;
  activeBrfPath?: string | null;
  materialOverrides?: AssetMaterialDetail[] | null;
}) {
  const derivedRel = brfRelFromNode(selectedNode);
  const activeRel = useMemo(() => {
    if (!activeBrfPath) return null;
    const norm = activeBrfPath.replace(/\\/g, "/").toLowerCase();
    const hit = graph.nodes.find((n) => n.kind === "brf" && (n.path ?? "").replace(/\\/g, "/").toLowerCase() === norm);
    return hit?.scope ?? null;
  }, [activeBrfPath, graph]);
  const [brfRel, setBrfRel] = useState<string | null>(() => derivedRel ?? activeRel ?? graph.brfOrder[0] ?? null);
  useEffect(() => {
    if (derivedRel) {
      if (graph.brfOrder.includes(derivedRel)) setBrfRel(derivedRel);
      return;
    }
    if (activeRel && graph.brfOrder.includes(activeRel)) setBrfRel(activeRel);
  }, [derivedRel, activeRel, graph]);
  useEffect(() => {
    if (brfRel && !graph.brfOrder.includes(brfRel)) {
      setBrfRel(derivedRel && graph.brfOrder.includes(derivedRel) ? derivedRel : graph.brfOrder[0] ?? null);
    }
  }, [graph, brfRel, derivedRel]);

  const [internalMeshId, setInternalMeshId] = useState<string | null>(null);
  useEffect(() => {
    setInternalMeshId(null);
  }, [brfRel]);
  const [meshSearch, setMeshSearch] = useState("");
  const [hideLod, setHideLod] = useState(true);
  const [options, setOptions] = useState<SceneOptions>({ ...DEFAULT_SCENE_OPTIONS });
  const [focusSignal, setFocusSignal] = useState(0);
  const [texTick, setTexTick] = useState(0);
  const [freshTextures, setFreshTextures] = useState<Record<string, string>>({});
  const [viewportError, setViewportError] = useState<string | null>(null);
  const [viewLegacy, setViewLegacy] = useState(false);
  const [bodies, setBodies] = useState<{ path: string; data: BrfBodyOut[] } | null>(null);
  const [bodiesError, setBodiesError] = useState<string | null>(null);

  const meshes = useMemo(
    () =>
      graph.nodes
        .filter((n) => n.kind === "mesh" && n.scope === brfRel)
        .slice()
        .sort((a, b) => (a.extra.index ?? 0) - (b.extra.index ?? 0)),
    [graph, brfRel],
  );

  const selectedMeshNode =
    selectedNode && selectedNode.kind === "mesh" && selectedNode.scope === brfRel ? selectedNode : null;
  const internalNode = internalMeshId ? graph.nodeById.get(internalMeshId) ?? null : null;
  const activeMesh =
    selectedMeshNode ??
    (internalNode && internalNode.kind === "mesh" && internalNode.scope === brfRel ? internalNode : null) ??
    meshes[0] ??
    null;

  const visibleMeshes = useMemo(() => {
    const q = meshSearch.trim().toLocaleLowerCase("tr");
    return meshes.filter((m) => {
      if (hideLod && /\.lod\d+$/i.test(m.name)) return false;
      if (!q) return true;
      return `${m.name} ${m.extra.materialName ?? ""}`.toLocaleLowerCase("tr").includes(q);
    });
  }, [meshes, meshSearch, hideLod]);

  // Fetch full S26 view payload for the active mesh.
  const [viewState, setViewState] = useState<
    | { status: "idle" }
    | { status: "loading"; key: string }
    | { status: "ready"; key: string; view: Awaited<ReturnType<typeof parseBrfMeshViewWithFallback>>["view"] }
    | { status: "error"; key: string; error: string }
  >({ status: "idle" });
  const activePath = activeMesh?.path ?? null;
  const activeKey = activeMesh && activePath ? `${activePath}::${activeMesh.name}` : null;
  const activeName = activeMesh?.name ?? null;
  const viewRequestRef = useRef(0);

  useEffect(() => {
    if (!activePath || !activeName || !activeKey) {
      setViewState({ status: "idle" });
      return;
    }
    const req = ++viewRequestRef.current;
    setViewState({ status: "loading", key: activeKey });
    setViewLegacy(false);
    parseBrfMeshViewWithFallback(activePath, activeName)
      .then(({ view, legacy }) => {
        if (viewRequestRef.current !== req) return;
        setViewLegacy(legacy);
        setViewState({ status: "ready", key: activeKey, view });
      })
      .catch((e: unknown) => {
        if (viewRequestRef.current !== req) return;
        setViewState({ status: "error", key: activeKey, error: describeBrfError(e) });
      });
  }, [activePath, activeName, activeKey, refreshSignal]);

  const view = viewState.status === "ready" ? viewState.view : null;
  const derived = useMemo(() => {
    if (!view) return null;
    try {
      return { geometry: decodeBaseGeometry(view), skin: buildSkinData(view) };
    } catch (e: unknown) {
      return { error: e instanceof Error ? e.message : String(e) };
    }
  }, [view]);

  // Lazy texture conversion (DDS -> PNG via S24 backend) + bodies X-ray fetch.
  const texturePathsKey = useMemo(() => {
    if (!view) return "";
    const m = view.material;
    const paths = [
      m ? m.diffuseAPath : view.texturePath,
      m?.bumpPath ?? null,
      m?.specularPath ?? null,
    ].filter((p): p is string => !!p);
    return [...new Set(paths)].sort().join("|");
  }, [view]);

  useEffect(() => {
    if (!texturePathsKey) return;
    for (const p of texturePathsKey.split("|")) {
      if (p && !getTextureCache(p)) {
        ensureTextureLoaded(p, () => setTexTick((t) => t + 1));
      }
    }
  }, [texturePathsKey]);

  // After a save/undo/restore (refreshSignal) bypass the model3d texture cache
  // so edited DDS pixels appear immediately in the 3D preview.
  useEffect(() => {
    if (refreshSignal === 0 || !texturePathsKey) return;
    let cancelled = false;
    for (const p of texturePathsKey.split("|")) {
      if (!p) continue;
      api
        .imageToPngDataUrl(p)
        .then((url) => {
          if (cancelled) return;
          setFreshTextures((prev) => (prev[p] === url ? prev : { ...prev, [p]: url }));
        })
        .catch(() => {
          /* missing/invalid texture keeps its previous slot state */
        });
    }
    return () => {
      cancelled = true;
    };
  }, [refreshSignal, texturePathsKey]);

  useEffect(() => {
    if (!options.showBodies || !activePath) {
      setBodiesError(null);
      return;
    }
    if (bodies?.path === activePath) return;
    let cancelled = false;
    parseBrfBodies(activePath)
      .then((data) => {
        if (!cancelled) {
          setBodies({ path: activePath, data });
          setBodiesError(null);
        }
      })
      .catch((e: unknown) => {
        if (!cancelled) {
          setBodies(null);
          setBodiesError(describeBrfError(e));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [options.showBodies, activePath, bodies]);

  const entries = useMemo<ViewportMeshEntry[]>(() => {
    if (!view || !derived || "error" in derived || !activeKey) return [];
    // Live draft preview: material edits (pending, unsaved) override the
    // on-disk material's texture slots in the 3D preview.
    const override = materialOverrides?.find((m) => m.name === view.material?.name) ?? null;
    const slotValue = (key: "diffuseA" | "bump" | "specular", fallbackName: string | null | undefined): string | null | undefined =>
      override ? override[key] : fallbackName;
    const resolvePath = (
      value: string | null | undefined,
      fallbackPath: string | null | undefined,
      fallbackName: string | null | undefined,
    ): string | null => {
      const v = value?.trim();
      if (!v || v.toLowerCase() === "none") return null;
      const hit = graph.nodes.find(
        (n) => n.kind === "textureFile" && n.name.toLowerCase() === v.toLowerCase(),
      );
      if (hit?.path) return hit.path;
      if (fallbackPath && fallbackName && v.toLowerCase() === fallbackName.trim().toLowerCase()) return fallbackPath;
      return null;
    };
    const baseDiffuseName = view.material ? view.material.diffuseA : view.textureName;
    const diffuseName = slotValue("diffuseA", baseDiffuseName);
    const bumpName = slotValue("bump", view.material?.bump);
    const specName = slotValue("specular", view.material?.specular);
    const diffusePath = override
      ? resolvePath(diffuseName, view.material?.diffuseAPath ?? view.texturePath ?? null, baseDiffuseName)
      : view.material
        ? view.material.diffuseAPath
        : view.texturePath;
    const bumpPath = override
      ? resolvePath(bumpName, view.material?.bumpPath ?? null, view.material?.bump)
      : view.material?.bumpPath ?? null;
    const specPath = override
      ? resolvePath(specName, view.material?.specularPath ?? null, view.material?.specular)
      : view.material?.specularPath ?? null;
    const tex: SceneTextureStates = {
      diffuseA: slotState(diffusePath, diffuseName, freshTextures),
      bump: slotState(bumpPath, bumpName, freshTextures),
      specular: slotState(specPath, specName, freshTextures),
    };
    return [
      {
        key: activeKey,
        label: view.name,
        view,
        geometry: derived.geometry,
        skin: derived.skin,
        textures: tex,
      },
    ];
    // texTick/freshTextures refresh texture slot states once conversions settle.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, derived, activeKey, texTick, freshTextures, materialOverrides, graph]);

  const skeleton = useMemo(() => (view?.skeletons ?? [])[0] ?? null, [view]);
  const pose = useMemo(() => {
    if (!skeleton || !options.showSkeleton) return null;
    return computeSkeletonPose(skeleton, null, null);
  }, [skeleton, options.showSkeleton]);

  const derivedError = derived && "error" in derived ? derived.error : null;
  const loadingView = viewState.status === "loading" && viewState.key === activeKey;
  const viewError = viewState.status === "error" && viewState.key === activeKey ? viewState.error : null;

  const setOpt = <K extends keyof SceneOptions,>(key: K, value: SceneOptions[K]): void => {
    setOptions((o) => ({ ...o, [key]: value }));
  };

  const pickBrf = (rel: string): void => {
    setBrfRel(rel);
    const brfNodeId = `brf::${rel}`;
    if (graph.nodeById.has(brfNodeId)) onSelectNode(brfNodeId);
  };

  if (graph.brfOrder.length === 0) {
    return (
      <div style={{ height: "100%", display: "grid", placeItems: "center", padding: 24, textAlign: "center", color: "var(--muted)", fontSize: "var(--fs-md)", lineHeight: 1.7 }}>
        <div>
          <Box size={26} style={{ opacity: 0.5, marginBottom: 6 }} />
          <div style={{ color: "var(--text-strong)", fontSize: "var(--fs-md)", fontWeight: 600, marginBottom: 4 }}>Henüz BRF taranmadı</div>
          Tarama sürüyorsa bekleyin ya da Yeni'ye basın. Çalışma alanında Resource/ veya CommonRes/ altında .brf dosyası yoksa 3B önizleme boş kalır.
        </div>
      </div>
    );
  }

  return (
    <div style={{ display: "flex", height: "100%", minHeight: 0, minWidth: 0 }}>
      {/* Mesh list */}
      <div style={{ width: 214, flexShrink: 0, borderRight: "1px solid var(--border)", display: "flex", flexDirection: "column", minHeight: 0, background: "var(--surface-subtle)" }}>
        <div style={{ padding: "5px 7px", borderBottom: "1px solid var(--border)", display: "flex", flexDirection: "column", gap: 4 }}>
          <select
            aria-label="BRF dosyası"
            value={brfRel ?? ""}
            onChange={(ev) => pickBrf(ev.target.value)}
            style={{ ...inputStyle, width: "100%", height: 24 }}
            title="Açık BRF dosyası"
          >
            {graph.brfOrder.map((rel) => (
              <option key={rel} value={rel}>
                {rel}
              </option>
            ))}
          </select>
          <input
            value={meshSearch}
            onChange={(ev) => setMeshSearch(ev.target.value)}
            placeholder="Mesh ara…"
            style={{ ...inputStyle, width: "100%" }}
          />
          <div style={{ display: "flex", alignItems: "center", gap: 5, fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
            <label style={{ display: "inline-flex", alignItems: "center", gap: 3, cursor: "pointer" }} title=".lodN adlı mesh'leri listeden gizle">
              <input type="checkbox" checked={hideLod} onChange={(ev) => setHideLod(ev.target.checked)} style={{ margin: 0 }} />
              LOD gizle
            </label>
            <span style={{ flex: 1 }} />
            <span className="mono">{visibleMeshes.length}/{meshes.length}</span>
          </div>
        </div>
        <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: "3px 0" }}>
          {visibleMeshes.length === 0 ? (
            <div style={{ padding: "10px 8px", fontSize: "var(--fs-sm)", color: "var(--faint)", lineHeight: 1.5 }}>
              {meshes.length === 0 ? "Bu BRF'de mesh yok." : "Aramaya uyan mesh yok."}
            </div>
          ) : (
            visibleMeshes.map((m) => {
              const active = activeMesh?.id === m.id;
              const matName = m.extra.materialName ?? "";
              const matNode = graph.nodes.find((n) => n.kind === "material" && n.scope === m.scope && n.name === matName);
              const texMissing = matNode?.extra.slots?.some((s) => s.filled && !s.resolvedRel) ?? false;
              return (
                <button
                  key={m.id}
                  type="button"
                  title={`${m.name} — ${m.detail}`}
                  onClick={() => {
                    setInternalMeshId(m.id);
                    onSelectNode(m.id);
                  }}
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 5,
                    width: "100%",
                    textAlign: "left",
                    padding: "3px 8px",
                    border: "none",
                    borderLeft: active ? "2px solid var(--accent)" : "2px solid transparent",
                    background: active ? "var(--list-selected)" : "transparent",
                    color: active ? "var(--text-strong)" : "var(--text)",
                    cursor: "pointer",
                    fontSize: "var(--fs-sm)",
                  }}
                >
                  <span className="mono" style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontWeight: active ? 600 : 400 }}>
                    {m.name}
                  </span>
                  {m.status === "duplicate" && (
                    <span title="Çift tanım" style={{ width: 6, height: 6, borderRadius: "50%", background: "var(--syn-control)", flexShrink: 0 }} />
                  )}
                  {texMissing && (
                    <span title="Malzeme dokusu eksik" style={{ width: 6, height: 6, borderRadius: "50%", background: "var(--error)", flexShrink: 0 }} />
                  )}
                  <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)", flexShrink: 0 }}>
                    {m.extra.triangleCount ?? 0}△
                  </span>
                </button>
              );
            })
          )}
        </div>
      </div>

      {/* Viewport column */}
      <div style={{ flex: 1, minWidth: 0, minHeight: 0, display: "flex", flexDirection: "column" }}>
        <div style={miniToolbar}>
          <select
            aria-label="Çizim kipi"
            value={options.paintMode}
            onChange={(ev) => setOpt("paintMode", ev.target.value as PaintMode)}
            style={{ ...inputStyle, width: "auto" }}
            title="Malzeme çizim kipi"
          >
            {PAINT_MODES.map((p) => (
              <option key={p.value} value={p.value}>
                {p.label}
              </option>
            ))}
          </select>
          <Btn active={options.wireframe} onClick={() => setOpt("wireframe", !options.wireframe)} title="Tel kafes (W)">Tel kafes</Btn>
          <Btn active={options.showNormals} onClick={() => setOpt("showNormals", !options.showNormals)} title="Normal çizgileri (N)">Normaller</Btn>
          <Btn active={options.showSkeleton} disabled={!skeleton} onClick={() => setOpt("showSkeleton", !options.showSkeleton)} title={skeleton ? "İskelet çizgileri (K)" : "Bu BRF'de iskelet yok"}>İskelet</Btn>
          <Btn active={options.showBodies} onClick={() => setOpt("showBodies", !options.showBodies)} title="Çarpışma X-ray (X)">Çarpışma X-ray</Btn>
          <Btn active={options.showGrid} onClick={() => setOpt("showGrid", !options.showGrid)} title="Izgara / zemin (G)">Izgara</Btn>
          <Btn active={options.flipUvV} onClick={() => setOpt("flipUvV", !options.flipUvV)} title="UV v yönünü çevir (ham v varsayılanı)">UV çevir</Btn>
          <Btn onClick={() => setFocusSignal((n) => n + 1)} title="Kamerayı seçili mesh'e odakla (F)">Odakla</Btn>
          <span style={{ flex: 1 }} />
          {loadingView && (
            <span style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", display: "inline-flex", alignItems: "center", gap: 4 }}>
              <RefreshCw size={11} /> Mesh yükleniyor…
            </span>
          )}
          {viewLegacy && (
            <span title="Yeni parse_brf_mesh_view komutu yok; eski parse_brf_mesh yedeği kullanıldı" style={{ fontSize: "var(--fs-xs)", color: "var(--warning)" }}>
              eski backend yedeği
            </span>
          )}
        </div>

        <div style={{ flex: 1, minHeight: 0, position: "relative", background: "var(--bg)" }}>
          {!activeMesh ? (
            <div style={{ position: "absolute", inset: 0, display: "grid", placeItems: "center", color: "var(--muted)", fontSize: "var(--fs-md)" }}>
              Bu BRF'de gösterilecek mesh yok.
            </div>
          ) : viewError ? (
            <div style={{ position: "absolute", inset: 0, display: "grid", placeItems: "center", padding: 20 }}>
              <div role="alert" style={{ color: "var(--error)", fontSize: "var(--fs-md)", lineHeight: 1.6, maxWidth: 480, textAlign: "center" }}>
                {activeMesh.name}: {viewError}
              </div>
            </div>
          ) : derivedError ? (
            <div style={{ position: "absolute", inset: 0, display: "grid", placeItems: "center", padding: 20 }}>
              <div role="alert" style={{ color: "var(--error)", fontSize: "var(--fs-md)", lineHeight: 1.6, maxWidth: 480, textAlign: "center" }}>
                {activeMesh.name}: {derivedError}
              </div>
            </div>
          ) : entries.length === 0 ? (
            <div style={{ position: "absolute", inset: 0, display: "grid", placeItems: "center", color: "var(--muted)", fontSize: "var(--fs-md)" }}>
              3B görünüm hazırlanıyor…
            </div>
          ) : (
            <Viewport3D
              entries={entries}
              options={options}
              skeleton={options.showSkeleton ? skeleton : null}
              pose={pose}
              bodies={options.showBodies ? bodies?.data ?? null : null}
              focusSignal={focusSignal}
              onError={(msg) => setViewportError(msg)}
            />
          )}
          {viewportError && (
            <div role="alert" style={{ position: "absolute", left: 10, right: 10, bottom: 8, padding: "4px 8px", background: "var(--error-soft)", border: "1px solid var(--error)", color: "var(--error)", borderRadius: 2, fontSize: "var(--fs-sm)" }}>
              {viewportError}
            </div>
          )}
          {options.showBodies && bodiesError && (
            <div style={{ position: "absolute", left: 10, top: 8, padding: "3px 8px", background: "var(--warning-soft)", border: "1px solid var(--warning)", color: "var(--warning)", borderRadius: 2, fontSize: "var(--fs-sm)" }}>
              Çarpışma gövdeleri okunamadı: {bodiesError}
            </div>
          )}
        </div>

        <div style={{ flexShrink: 0, display: "flex", alignItems: "center", gap: 8, padding: "3px 8px", borderTop: "1px solid var(--border)", background: "var(--surface-subtle)", fontSize: "var(--fs-xs)", color: "var(--muted)", overflow: "hidden", whiteSpace: "nowrap" }}>
          <span className="mono" style={{ color: "var(--text)", overflow: "hidden", textOverflow: "ellipsis" }}>
            {activeMesh?.name ?? "—"}
          </span>
          <span>{activeMesh?.extra.triangleCount ?? 0} üçgen · {activeMesh?.extra.vertexCount ?? 0} köşe</span>
          <span>malzeme: {activeMesh?.extra.materialName || "—"}</span>
          {skeleton && <span>iskelet: {skeleton.name} ({skeleton.bones.length} kemik)</span>}
          {entries[0]?.textures.diffuseA.state === "missing" && (
            <span style={{ color: "var(--warning)" }}>doku dosyası bulunamadı (damalı desen)</span>
          )}
          <span style={{ flex: 1 }} />
          <span style={{ color: "var(--faint)" }}>S26 görüntüleyici · taslak materyal anında yansır</span>
        </div>
      </div>
    </div>
  );
}
