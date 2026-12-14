// Flow — menü akışı grafiği (@xyflow/react v12), sade dille yeniden.
//
// Akıllı savunmacı okuma: FlowData (uw-flow/1) düğümleri/kenarları hem
// [from,to,...] tuple'ları hem {from,to}/{source,target} nesneleri olabilir.
// Arka ucun (L1) eklediği İSTEĞE BAĞLI alanlar (düğüm level/cluster, özet
// entries/orphans/clusters) varsa kullanılır; yoksa hepsi burada TypeScript
// ile hesaplanır (BFS katmanları, ad önekinden aile/küme, erişilebilirlik).
//
// Görünüm: soldan sağa katmanlı yerleşim. Büyük grafiklerde (>60 düğüm)
// varsayılan "Genel bakış (kümeler)": her aile bir üst düğüm (küme kartı),
// tıklanınca o küme açılır; açık kümede aynı kart başlık olarak kalır ve
// tıklayınca küme daralır. Düğüm tıklaması odak modunu açar (komşular parlak,
// gerisi soluk). Sağ panel ham kimlik dump'ı yerine düz Türkçe cümleler kurar.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Controls,
  Handle,
  Position,
  ReactFlow,
  ReactFlowProvider,
  useReactFlow,
  type Edge,
  type Node,
  type NodeChange,
  type NodeProps,
  type NodeTypes,
} from "@xyflow/react";
import type { IDockviewPanelProps } from "dockview-react";
import { Crosshair, Eye, FileCode2, Layers, Loader2, Maximize2, Search, Workflow, X } from "lucide-react";
import { api, type FlowData } from "../../api";
import { useStudio } from "../../store";

type FlowNodeData = FlowData["nodes"][number];
type MenuNodeData = {
  flowNode: FlowNodeData;
  title: string;
  kindLabel: string;
  dimmed: boolean;
  matched: boolean;
  isEntry: boolean;
};
type MenuFlowNode = Node<MenuNodeData, "uwMenu">;

type ClusterNodeData = {
  clusterKey: string;
  title: string;
  nodeCount: number;
  internalEdges: number;
  externalEdges: number;
  sampleNames: string[];
  dimmed: boolean;
  matched: boolean;
  expandedHint: boolean;
  /** true: bu kart, açık kümenin başlığıdır (tıklayınca küme daralır). */
  expanded: boolean;
  /** DTO `FlowClusterMeta.kinds` (yoksa üyelerden türetilir). */
  kinds: string[];
};
type ClusterFlowNode = Node<ClusterNodeData, "uwCluster">;

type DisplayNode = MenuFlowNode | ClusterFlowNode;

const LARGE_GRAPH = 60;
const CLUSTER_PREFIX = "cluster:";
const MENU_W = 260;
const MENU_H_EST = 168;
const CLUSTER_H_EST = 150;
// Açık küme başlığı da aynı ClusterCard'dır (ipucu metni dışında birebir);
// 118, kartın asgari gerçek boyunun (dolgu+başlık+istatistik+örnek adlar+
// ipucu) altında kalıyordu ve alttaki düğüme taşabiliyordu.
const CLUSTER_HDR_H_EST = 150;
const LEVEL_X = 330;

// ---------------------------------------------------------------------------
// Küçük yardımcılar
// ---------------------------------------------------------------------------

const bareOf = (id: string) => id.replace(/^(menu_|mnu_)/, "");

/** `town_arena_fight` -> "Town arena fight" (ilk harf büyük, tr uyumlu). */
function humanizeId(id: string): string {
  const bare = bareOf(id).trim();
  if (!bare) return id;
  const spaced = bare
    .replace(/([a-zçğıöşü\d])([A-ZÇĞİÖŞÜ])/g, "$1 $2")
    .replace(/[_-]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  if (!spaced) return id;
  const first = spaced.charAt(0).toLocaleUpperCase("tr-TR");
  return first + spaced.slice(1);
}

function truncate(s: string, max: number): string {
  const t = s.trim();
  return t.length > max ? `${t.slice(0, Math.max(0, max - 1))}…` : t;
}

/** Oyun metinlerindeki artıkları sadeleştir (boşluklar, {..} yer tutucuları kalsın). */
function cleanText(s: string): string {
  return s.replace(/\s+/g, " ").trim();
}

function lowerTr(s: string): string {
  try {
    return s.toLocaleLowerCase("tr-TR").toLowerCase();
  } catch {
    return s.toLowerCase();
  }
}

interface KindInfo {
  label: string;
  color: string;
  desc: string;
  known: boolean;
}

function kindInfo(kind: string): KindInfo {
  const k = (kind ?? "").toLowerCase();
  if (k.includes("mission") || k.includes("scene") || k.includes("battle"))
    return { label: "Sahne şablonu", color: "var(--syn-control)", desc: "Bu bir savaş/sahne şablonudur; oyun başladığında bu sahne kurulur.", known: true };
  if (k.includes("menu") || k.includes("mnu"))
    return { label: "Menü", color: "var(--accent)", desc: "Bu, oyuncunun ekranda gördüğü bir menüdür; seçenekleriyle gezinip başka ekranlara geçilir.", known: true };
  if (k.includes("dialog") || k.includes("speech") || k.includes("talk") || k.includes("conversation"))
    return { label: "Konuşma", color: "var(--syn-control)", desc: "Bu bir konuşma düğümüdür; karakterlerle yapılan diyaloglar buradan ilerler.", known: true };
  if (k.includes("script"))
    return { label: "Betik", color: "var(--syn-fn)", desc: "Bu, arka planda çalışan bir betiktir; oyuncu onu doğrudan görmez ama oyun kuralları onunla işler.", known: true };
  if (k.includes("trigger"))
    return { label: "Tetikleyici", color: "var(--warning)", desc: "Bu bir tetikleyicidir; belirli koşullar oluşunca oyun bunu kendiliğinden çalıştırır.", known: true };
  if (k.includes("present"))
    return { label: "Sunum ekranı", color: "var(--syn-type)", desc: "Bu, oyuncunun gördüğü bir sunum ekranıdır; üzerinde düğmeler ve yazılar bulunur.", known: true };
  if (k.includes("quest"))
    return { label: "Görev şablonu", color: "var(--syn-string)", desc: "Bu bir görev şablonudur; görevler bu kalıpla oyuna eklenir.", known: true };
  if (k.includes("tableau"))
    return { label: "Özel ekran", color: "var(--syn-type)", desc: "Bu, oyuncunun gördüğü özel bir ekrandır.", known: true };
  if (k.includes("page") || k.includes("info"))
    return { label: "Bilgi sayfası", color: "var(--syn-type)", desc: "Bu bir bilgi sayfasıdır; oyuncuya açıklayıcı metin gösterir.", known: true };
  return { label: "Bilinmeyen tür", color: "var(--muted)", desc: "Bu düğümün türü tanınamadı; ham bilgileri aşağıdaki \"Teknik ayrıntılar\" bölümünde katlı duruyor.", known: false };
}

/** Kenar ucu referansını (sayı / indeks metni / düğüm id'si / çıplak ad) düğüm id'sine çözer. */
function resolveRef(
  ref: unknown,
  nodes: FlowNodeData[],
  byIndex: Map<number, string>,
  byId: Set<string>,
  byBare: Map<string, string>,
): string | null {
  if (typeof ref === "number") return byIndex.get(ref) ?? nodes[ref]?.id ?? null;
  if (typeof ref === "string" && ref.length > 0) {
    if (byId.has(ref)) return ref;
    if (/^-?\d+$/.test(ref.trim())) {
      const hit = byIndex.get(Number(ref.trim())) ?? nodes[Number(ref.trim())]?.id;
      if (hit) return hit;
    }
    return byBare.get(bareOf(ref)) ?? null;
  }
  if (ref && typeof ref === "object") {
    const r = ref as Record<string, unknown>;
    const inner = r.id ?? r.to ?? r.node ?? r.index;
    if (inner !== undefined && inner !== ref) return resolveRef(inner, nodes, byIndex, byId, byBare);
  }
  return null;
}

function edgeEnds(raw: unknown): [unknown, unknown] | null {
  if (Array.isArray(raw)) return raw.length >= 2 ? [raw[0], raw[1]] : null;
  if (raw && typeof raw === "object") {
    const r = raw as Record<string, unknown>;
    const from = r.from ?? r.source ?? r.from_index ?? r.fromIndex ?? r.start;
    const to = r.to ?? r.target ?? r.to_index ?? r.toIndex ?? r.end;
    return from !== undefined && to !== undefined ? [from, to] : null;
  }
  return null;
}

/** Kenar bir koşul bloğundan mı geliyor (`via_condition`, uw-flow/1 eklenti alanı)?
 *  Tuple kenarlarda üçüncü öğeye, nesne kenarlarda alanın kendisine bakılır;
 *  alan yoksa (eski arka uç) kenar koşul-dışı sayılır. */
function edgeViaCondition(raw: unknown): boolean {
  if (Array.isArray(raw)) {
    const third = raw[2];
    return !!third && typeof third === "object" && (third as Record<string, unknown>).via_condition === true;
  }
  if (raw && typeof raw === "object") {
    return (raw as Record<string, unknown>).via_condition === true;
  }
  return false;
}

function asRec(v: unknown): Record<string, unknown> | null {
  return v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, unknown>) : null;
}

function numOf(v: unknown): number | undefined {
  return typeof v === "number" && Number.isFinite(v) ? v : undefined;
}

function strOf(v: unknown): string | undefined {
  return typeof v === "string" && v.length > 0 ? v : undefined;
}

/** Düğümden isteğe bağlı arka-uç alanını okur (level/cluster vb.). */
function nodeField(n: FlowNodeData, keys: string[]): unknown {
  const rec = n as unknown as Record<string, unknown>;
  for (const k of keys) if (rec[k] !== undefined) return rec[k];
  return undefined;
}

// ---------------------------------------------------------------------------
// Grafik modeli: düğümler, kenarlar, katmanlar, kümeler, istatistikler
// (arka uç alanları varsa onlardan, yoksa hesaplanarak)
// ---------------------------------------------------------------------------

interface ClusterInfo {
  key: string;
  title: string;
  memberIds: string[];
  internalEdges: number;
  externalEdges: number;
  level: number;
  /** DTO (`FlowClusterMeta`) alanları; arka uç yoksa üyelerden türetilir / tanımsız kalır. */
  kinds: string[];
  minLevel?: number;
  maxLevel?: number;
  backendNodeCount?: number;
}

interface GraphModel {
  nodes: FlowNodeData[];
  byId: Map<string, FlowNodeData>;
  byBare: Map<string, string>;
  pairs: Array<[string, string]>;
  /** Çift başına: kenarlardan en az biri koşul bloğundan mı (`via_condition`). */
  pairViaCondition: Map<string, boolean>;
  outMap: Map<string, string[]>;
  inMap: Map<string, string[]>;
  levelOf: Map<string, number>;
  clusterOf: Map<string, string>;
  clusters: ClusterInfo[];
  clusterByKey: Map<string, ClusterInfo>;
  entries: string[];
  entrySet: Set<string>;
  orphanSet: Set<string>;
  nodeWord: string;
  stats: { nodes: number; edges: number; entries: number; orphans: number };
  firstId: string | null;
}

function dedupeSorted(ids: string[]): string[] {
  return [...new Set(ids)].sort((a, b) => a.localeCompare(b));
}

function buildModel(data: FlowData): GraphModel {
  const seenNodeIds = new Set<string>();
  const nodes = (Array.isArray(data.nodes) ? data.nodes : []).filter((n) => {
    if (!n || typeof n.id !== "string" || n.id.length === 0) return false;
    if (seenNodeIds.has(n.id)) return false;
    seenNodeIds.add(n.id);
    return true;
  });
  const byId = new Map<string, FlowNodeData>(nodes.map((n) => [n.id, n]));
  const byIndex = new Map<number, string>();
  const byIdSet = new Set<string>(nodes.map((n) => n.id));
  const byBare = new Map<string, string>();
  for (const n of nodes) {
    if (typeof n.index === "number" && !byIndex.has(n.index)) byIndex.set(n.index, n.id);
    const b = bareOf(n.id);
    if (!byBare.has(b)) byBare.set(b, n.id);
  }

  // Kenarlar (çiftler, paraleller tekilleştirilmiş). Koşul bilgisi tekilleştirmede
  // kaybolmaz: aynı çift için koşuldan gelen tek kenar bile çifti koşullu yapar.
  const seenPair = new Set<string>();
  const pairs: Array<[string, string]> = [];
  const pairViaCondition = new Map<string, boolean>();
  for (const raw of Array.isArray(data.edges) ? data.edges : []) {
    const ends = edgeEnds(raw);
    if (!ends) continue;
    const from = resolveRef(ends[0], nodes, byIndex, byIdSet, byBare);
    const to = resolveRef(ends[1], nodes, byIndex, byIdSet, byBare);
    if (!from || !to) continue;
    const key = `${from}→${to}`;
    const viaCondition = edgeViaCondition(raw);
    if (seenPair.has(key)) {
      if (viaCondition) pairViaCondition.set(key, true);
      continue;
    }
    seenPair.add(key);
    pairs.push([from, to]);
    pairViaCondition.set(key, viaCondition);
  }

  const outMap = new Map<string, string[]>(nodes.map((n) => [n.id, []]));
  const inMap = new Map<string, string[]>(nodes.map((n) => [n.id, []]));
  for (const [from, to] of pairs) {
    outMap.get(from)?.push(to);
    inMap.get(to)?.push(from);
  }
  for (const [id, arr] of outMap) outMap.set(id, dedupeSorted(arr));
  for (const [id, arr] of inMap) inMap.set(id, dedupeSorted(arr));

  // BFS katmanları (indegree-0 kökler; yoksa ilk düğüm).
  const bfsDepth = new Map<string, number>();
  {
    let roots = nodes.filter((n) => (inMap.get(n.id)?.length ?? 0) === 0).map((n) => n.id);
    if (roots.length === 0 && nodes.length > 0) roots = [nodes[0].id];
    const queue: string[] = [];
    for (const r of roots) if (!bfsDepth.has(r)) { bfsDepth.set(r, 0); queue.push(r); }
    for (let head = 0; head < queue.length; head++) {
      const cur = queue[head];
      const d = bfsDepth.get(cur) ?? 0;
      for (const next of outMap.get(cur) ?? []) {
        if (!bfsDepth.has(next)) { bfsDepth.set(next, d + 1); queue.push(next); }
      }
    }
    const maxD = bfsDepth.size > 0 ? Math.max(...bfsDepth.values()) : -1;
    for (const n of nodes) if (!bfsDepth.has(n.id)) bfsDepth.set(n.id, maxD + 1);
  }

  // Katman: arka uç level/depth veriyorsa (çoğunlukta) onu kullan, eksikleri BFS ile doldur.
  const LEVEL_KEYS = ["level", "depth", "layer", "step"];
  const withLevel = nodes.filter((n) => numOf(nodeField(n, LEVEL_KEYS)) !== undefined).length;
  const levelOf = new Map<string, number>();
  const useBackendLevel = nodes.length > 0 && withLevel >= Math.ceil(nodes.length / 2);
  for (const n of nodes) {
    const backend = useBackendLevel ? numOf(nodeField(n, LEVEL_KEYS)) : undefined;
    levelOf.set(n.id, backend !== undefined ? Math.max(0, Math.round(backend)) : (bfsDepth.get(n.id) ?? 0));
  }

  // Arka uç özeti (varsa): entries / orphans / küme başlıkları.
  const drec = data as unknown as Record<string, unknown>;
  const summaryRec = asRec(drec.summary) ?? asRec(drec.graph_summary) ?? asRec(drec.graphSummary) ?? asRec(drec.stats);
  const sumOrTop = (keys: string[]): unknown => {
    for (const src of [summaryRec, drec]) {
      if (!src) continue;
      for (const k of keys) if (src[k] !== undefined) return src[k];
    }
    return undefined;
  };

  const entryIdsBackend: string[] = [];
  const rawEntries = sumOrTop(["entries", "entry_points", "entryPoints", "start_nodes", "startNodes", "starts", "roots"]);
  if (Array.isArray(rawEntries)) {
    for (const e of rawEntries) {
      const id = resolveRef(e, nodes, byIndex, byIdSet, byBare);
      if (id) entryIdsBackend.push(id);
    }
  }
  // Giriş bayrakları da DTO'da var (düğüm `is_entry`); özet listesi yoksa ona bak.
  const flaggedEntries = nodes.filter((n) => n.is_entry === true).map((n) => n.id);
  const entries = entryIdsBackend.length > 0
    ? dedupeSorted(entryIdsBackend)
    : flaggedEntries.length > 0
      ? dedupeSorted(flaggedEntries)
      : nodes.filter((n) => (inMap.get(n.id)?.length ?? 0) === 0).map((n) => n.id);
  const entrySet = new Set(entries);

  // Erişilebilirlik + yetimler: girişlerden ulaşılamayanlar ve hiç bağlantısızlar.
  const reachable = new Set<string>();
  {
    const queue = [...entries];
    for (const e of entries) reachable.add(e);
    let head = 0;
    while (head < queue.length) {
      const cur = queue[head++];
      for (const next of outMap.get(cur) ?? []) {
        if (!reachable.has(next)) { reachable.add(next); queue.push(next); }
      }
    }
  }
  const orphanSet = new Set<string>();
  if (nodes.length > 1) {
    // Yetim bilgisi de DTO'da var: özetin `orphans` listesi önce, sonra düğüm
    // `is_orphan` bayrakları; ikisi de yoksa yukarıdaki erişilebilirlik hesabı.
    const summaryOrphans: string[] = [];
    const rawOrphans = sumOrTop(["orphans"]);
    if (Array.isArray(rawOrphans)) {
      for (const e of rawOrphans) {
        const id = resolveRef(e, nodes, byIndex, byIdSet, byBare);
        if (id) summaryOrphans.push(id);
      }
    }
    const flaggedOrphans = nodes.filter((n) => n.is_orphan === true).map((n) => n.id);
    const hasBackendOrphanField = nodes.some((n) => n.is_orphan !== undefined);
    // Backend sonucu varlığına göre seçilir, sayısına göre değil: açıkça
    // verilen boş yetim listesi (herkes false) istemci çıkarımına düşmez.
    if (Array.isArray(rawOrphans)) {
      for (const id of summaryOrphans) orphanSet.add(id);
    } else if (hasBackendOrphanField) {
      for (const id of flaggedOrphans) orphanSet.add(id);
    } else {
      for (const n of nodes) {
        const isolated = (inMap.get(n.id)?.length ?? 0) === 0 && (outMap.get(n.id)?.length ?? 0) === 0;
        if (isolated || !reachable.has(n.id)) orphanSet.add(n.id);
      }
    }
  }

  // Küme üst bilgisi (arka uç özeti/top-level `clusters` dizisinden, varsa):
  // DTO alanları `id/label/node_count/kinds/min_level/max_level` (`FlowClusterMeta`).
  interface BackendClusterMeta {
    label?: string;
    nodeCount?: number;
    kinds: string[];
    minLevel?: number;
    maxLevel?: number;
  }
  const backendClusterMetas = new Map<string, BackendClusterMeta>();
  const rawClusters = sumOrTop(["clusters", "families", "groups"]);
  if (Array.isArray(rawClusters)) {
    for (const c of rawClusters) {
      const rec = asRec(c);
      if (!rec) continue;
      const key = strOf(rec.key ?? rec.id ?? rec.name ?? rec.cluster);
      if (!key) continue;
      const kinds = Array.isArray(rec.kinds)
        ? rec.kinds.filter((k): k is string => typeof k === "string" && k.length > 0)
        : [];
      backendClusterMetas.set(key, {
        label: strOf(rec.title ?? rec.label ?? rec.name),
        nodeCount: numOf(rec.node_count ?? rec.nodeCount),
        kinds,
        minLevel: numOf(rec.min_level ?? rec.minLevel),
        maxLevel: numOf(rec.max_level ?? rec.maxLevel),
      });
    }
  }

  // Küme üyeliği: arka uç alanı varsa o; yoksa adın ilk parçasından aile.
  const CLUSTER_KEYS = ["cluster", "cluster_id", "clusterId", "family", "family_id", "group", "category"];
  const clusterOf = new Map<string, string>();
  const hasBackendCluster = nodes.some((n) => strOf(nodeField(n, CLUSTER_KEYS)) !== undefined || numOf(nodeField(n, CLUSTER_KEYS)) !== undefined);
  const rawFamilyKey = (n: FlowNodeData): string => {
    if (hasBackendCluster) {
      const v = nodeField(n, CLUSTER_KEYS);
      const s = strOf(v) ?? (numOf(v) !== undefined ? String(numOf(v)) : undefined);
      if (s) return s;
    }
    const parts = bareOf(n.id).split(/[_-]+/).filter(Boolean);
    return parts.length > 0 ? parts[0] : bareOf(n.id);
  };
  // Büyük aileleri ikinci parçayla böl (örn. tek başına %40'tan büyük aile).
  const firstPass = new Map<string, string[]>();
  for (const n of nodes) {
    const k = rawFamilyKey(n);
    const arr = firstPass.get(k) ?? [];
    arr.push(n.id);
    firstPass.set(k, arr);
  }
  const bigThreshold = Math.max(20, Math.ceil(nodes.length * 0.4));
  for (const n of nodes) {
    let k = rawFamilyKey(n);
    if (!hasBackendCluster && (firstPass.get(k)?.length ?? 0) > bigThreshold) {
      const parts = bareOf(n.id).split(/[_-]+/).filter(Boolean);
      if (parts.length >= 2) k = `${parts[0]}_${parts[1]}`;
    }
    clusterOf.set(n.id, k);
  }
  // Tek kişilik aileleri tek "diğer" kümesinde topla (okunabilirlik).
  // Arka uç küme kimliği verdiyse ona dokunma: DTO'daki küme/etiket/sayı
  // bilgisi olduğu gibi kullanılsın (sessizce birleştirmek onu bozar).
  const counts = new Map<string, number>();
  for (const k of clusterOf.values()) counts.set(k, (counts.get(k) ?? 0) + 1);
  if (!hasBackendCluster && counts.size > 1) {
    for (const n of nodes) {
      const k = clusterOf.get(n.id) ?? "";
      if ((counts.get(k) ?? 0) <= 1) clusterOf.set(n.id, "__other");
    }
  }

  const clusterMap = new Map<string, ClusterInfo>();
  for (const n of nodes) {
    const key = clusterOf.get(n.id) ?? "__other";
    let c = clusterMap.get(key);
    if (!c) {
      const meta = backendClusterMetas.get(key);
      c = {
        key,
        title: meta?.label ?? (key === "__other" ? "Diğer düğümler" : humanizeId(key)),
        memberIds: [],
        internalEdges: 0,
        externalEdges: 0,
        level: levelOf.get(n.id) ?? 0,
        kinds: meta?.kinds ?? [],
        minLevel: meta?.minLevel,
        maxLevel: meta?.maxLevel,
        backendNodeCount: meta?.nodeCount,
      };
      clusterMap.set(key, c);
    }
    c.memberIds.push(n.id);
    const lv = levelOf.get(n.id) ?? 0;
    c.level = Math.min(c.level, lv);
    if (c.minLevel === undefined || lv < c.minLevel) c.minLevel = lv;
    if (c.maxLevel === undefined || lv > c.maxLevel) c.maxLevel = lv;
  }
  // DTO küme üst bilgisi yerleşim düzeyini de belirlesin; tür listesi yoksa üyelerden türet.
  for (const c of clusterMap.values()) {
    const meta = backendClusterMetas.get(c.key);
    if (meta?.minLevel !== undefined) { c.level = meta.minLevel; c.minLevel = meta.minLevel; }
    if (meta?.maxLevel !== undefined) c.maxLevel = meta.maxLevel;
    if (c.kinds.length === 0) {
      const ks = new Set<string>();
      for (const mid of c.memberIds) {
        const k = byId.get(mid)?.kind;
        if (k) ks.add(k);
      }
      c.kinds = [...ks].sort((a, b) => a.localeCompare(b));
    }
  }
  for (const [from, to] of pairs) {
    const cf = clusterOf.get(from);
    const ct = clusterOf.get(to);
    if (cf !== undefined && cf === ct) {
      const c = clusterMap.get(cf);
      if (c) c.internalEdges += 1;
    } else {
      if (cf) { const c = clusterMap.get(cf); if (c) c.externalEdges += 1; }
      if (ct) { const c = clusterMap.get(ct); if (c) c.externalEdges += 1; }
    }
  }
  const clusters = [...clusterMap.values()].sort((a, b) => a.title.localeCompare(b.title, "tr"));

  // İstatistik sözcüğü: çoğunluk menü ise "menü", değilse "düğüm".
  const menuCount = nodes.filter((n) => (n.kind ?? "").toLowerCase().includes("menu")).length;
  const nodeWord = nodes.length > 0 && menuCount >= nodes.length / 2 ? "menü" : "düğüm";

  const entriesStat = numOf(sumOrTop(["entry_count", "entries_count", "entryCount"])) ?? entries.length;
  const orphansStat = numOf(sumOrTop(["orphan_count", "orphans_count", "orphanCount", "unreachable_count", "unreachable"])) ?? orphanSet.size;

  return {
    nodes,
    byId,
    byBare,
    pairs,
    pairViaCondition,
    outMap,
    inMap,
    levelOf,
    clusterOf,
    clusters,
    clusterByKey: clusterMap,
    entries,
    entrySet,
    orphanSet,
    nodeWord,
    stats: { nodes: nodes.length, edges: pairs.length, entries: entriesStat, orphans: orphansStat },
    firstId: nodes[0]?.id ?? null,
  };
}

// ---------------------------------------------------------------------------
// Katmanlı yerleşim (sol -> sağ)
// ---------------------------------------------------------------------------

interface RepInfo {
  id: string;
  kind: "node" | "cluster";
  level: number;
  height: number;
  sortKey: string;
  members: string[];
  /** Açık kümenin başlık kartı: kendi sütununun en üstüne sabitlenir. */
  header?: boolean;
}

function layoutReps(
  reps: RepInfo[],
  repEdges: ReadonlyArray<readonly [string, string]> = [],
): Map<string, { x: number; y: number }> {
  const pos = new Map<string, { x: number; y: number }>();
  const byLevel = new Map<number, RepInfo[]>();
  for (const r of reps) {
    const arr = byLevel.get(r.level) ?? [];
    arr.push(r);
    byLevel.set(r.level, arr);
  }
  const levels = [...byLevel.entries()].sort((a, b) => a[0] - b[0]).map(([, arr]) => arr);
  // İlk sıra: açık küme başlığı en üstte, gerisi adına göre (başlangıç düzeni).
  for (const arr of levels) {
    arr.sort((a, b) => {
      if (!!a.header !== !!b.header) return a.header ? -1 : 1;
      return a.sortKey.localeCompare(b.sortKey, "tr");
    });
  }
  // Kenar kesişimlerini azaltan barycenter taramaları (Sugiyama-lite):
  // her katman, komşularının önceki/sonraki katmandaki ortalama konumuna
  // göre yeniden sıralanır. Başlık kartları sabit üstte kalır.
  const repIds = new Set(reps.map((r) => r.id));
  const preds = new Map<string, string[]>();
  const succs = new Map<string, string[]>();
  for (const [from, to] of repEdges) {
    if (!repIds.has(from) || !repIds.has(to) || from === to) continue;
    const p = preds.get(to) ?? [];
    p.push(from);
    preds.set(to, p);
    const s = succs.get(from) ?? [];
    s.push(to);
    succs.set(from, s);
  }
  const indexIn = new Map<string, number>();
  const rebuildIndex = (arr: RepInfo[]) => {
    arr.forEach((r, i) => indexIn.set(r.id, i));
  };
  const sweep = (li: number, neighborLevel: number, neighbors: Map<string, string[]>) => {
    const arr = levels[li];
    const neighborArr = levels[neighborLevel];
    if (!arr || !neighborArr) return;
    rebuildIndex(neighborArr);
    const headers = arr.filter((r) => r.header);
    const rest = arr.filter((r) => !r.header);
    if (rest.length < 2) return;
    const keys = new Map<string, number>();
    rest.forEach((r, i) => {
      const own = arr.indexOf(r);
      const seen = (neighbors.get(r.id) ?? []).filter((n) => indexIn.has(n));
      const bary =
        seen.length > 0
          ? seen.reduce((sum, n) => sum + (indexIn.get(n) ?? own), 0) / seen.length
          : own;
      keys.set(r.id, bary * 100000 + i * 0.001);
    });
    rest.sort((a, b) => (keys.get(a.id) ?? 0) - (keys.get(b.id) ?? 0));
    arr.splice(0, arr.length, ...headers, ...rest);
  };
  for (let round = 0; round < 3; round++) {
    for (let li = 1; li < levels.length; li++) sweep(li, li - 1, preds);
    for (let li = levels.length - 2; li >= 0; li--) sweep(li, li + 1, succs);
  }

  for (const [level, arr] of [...byLevel.entries()].sort((a, b) => a[0] - b[0])) {
    let y = 0;
    for (const r of arr) {
      pos.set(r.id, { x: level * LEVEL_X, y });
      // Başlıktan sonraki sıradan boşluğa ek bir 26: kart metni sararsa
      // (örnek adlar / türler) bile alttaki düğüme taşma payı kalsın.
      y += r.height + 26 + (r.header ? 26 : 0);
    }
  }
  return pos;
}

/** Bir düğümün ham id'sinden görünen temsilci id'sine (küme modu). */
function repIdFor(nodeId: string, model: GraphModel, expanded: Set<string>): string {
  const ck = model.clusterOf.get(nodeId);
  if (ck !== undefined && !expanded.has(ck)) return CLUSTER_PREFIX + ck;
  return nodeId;
}

// ---------------------------------------------------------------------------
// Düğüm kartları
// ---------------------------------------------------------------------------

function MenuNodeCard({ data, selected }: NodeProps<MenuFlowNode>) {
  const node = data.flowNode;
  const options = node.options ?? [];
  const shown = options.slice(0, 3);
  const extra = options.length - shown.length;
  const stub = node.stub === true;
  const summary = cleanText(node.summary_tr?.trim() || node.text?.trim() || "");
  const ki = kindInfo(node.kind);
  return (
    <div
      title={`${data.title} — ${node.id}`}
      style={{
        width: MENU_W,
        background: "var(--surface)",
        border: `1px ${stub ? "dashed" : "solid"} ${selected ? "var(--accent)" : data.matched ? "var(--warning)" : "var(--border)"}`,
        borderRadius: 4,
        padding: "9px 11px",
        boxShadow: selected
          ? "0 0 0 1px var(--accent), 0 4px 16px var(--shadow)"
          : data.matched
            ? "0 0 0 1px var(--warning), 0 2px 8px var(--shadow)"
            : "0 2px 8px var(--shadow)",
        color: "var(--text)",
        cursor: "pointer",
        opacity: data.dimmed ? 0.16 : 1,
        transition: "opacity .15s ease",
      }}
    >
      <Handle type="target" position={Position.Left} style={{ background: "var(--accent)", border: "none", width: 8, height: 8 }} />
      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
        <span style={{ width: 8, height: 8, borderRadius: "50%", background: ki.color, flexShrink: 0 }} />
        <span style={{ fontSize: 10, fontWeight: 600, textTransform: "uppercase", letterSpacing: "0.04em", color: "var(--muted)" }}>
          {data.kindLabel}
        </span>
        {data.isEntry && (
          <span title="Oyunun buradan başladığı (giriş) düğümlerden biri" style={{ fontSize: 10, padding: "0 5px", lineHeight: "15px", borderRadius: 2, border: "1px solid var(--success)", color: "var(--success)" }}>
            başlangıç
          </span>
        )}
        {stub && (
          <span title="Bu düğüm için decompile verisi eksik" style={{ marginLeft: "auto", fontSize: 10, lineHeight: "14px", padding: "0 5px", borderRadius: 2, border: "1px dashed var(--warning)", color: "var(--warning)", background: "var(--btn-secondary)", flexShrink: 0 }}>
            eksik
          </span>
        )}
      </div>
      <div
        title={data.title}
        style={{ marginTop: 4, fontWeight: 600, fontSize: 13, color: "var(--text-strong)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}
      >
        {data.title}
      </div>
      <div style={{ marginTop: 5, display: "flex", flexDirection: "column", gap: 3 }}>
        {shown.map((opt, i) => {
          const to = opt.goes_to?.[0]?.to;
          const label = opt.text?.trim() ? truncate(cleanText(opt.text), 38) : humanizeId(opt.id);
          return (
            <div key={`${opt.id}-${i}`} style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12 }}>
              <span title={opt.text?.trim() || opt.id} style={{ flex: 1, minWidth: 0, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis", color: "var(--text)" }}>
                {label}
              </span>
              {to && (
                <span title={to} style={{ flexShrink: 0, fontSize: 11, color: "var(--muted)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis", maxWidth: 90 }}>
                  → {truncate(humanizeId(to), 18)}
                </span>
              )}
            </div>
          );
        })}
        {extra > 0 && <div style={{ fontSize: 11, color: "var(--muted)" }}>+{extra} seçenek daha</div>}
        {options.length === 0 && summary && (
          <div title={summary} style={{ fontSize: 12, color: "var(--muted)", display: "-webkit-box", WebkitLineClamp: 2, WebkitBoxOrient: "vertical", overflow: "hidden" }}>
            {summary}
          </div>
        )}
        {options.length === 0 && !summary && <div style={{ fontSize: 11, color: "var(--faint)" }}>Seçenek yok</div>}
      </div>
      <Handle type="source" position={Position.Right} style={{ background: "var(--accent)", border: "none", width: 8, height: 8 }} />
    </div>
  );
}

function ClusterCard({ data, selected }: NodeProps<ClusterFlowNode>) {
  return (
    <div
      title={`${data.title} — ${data.nodeCount} düğüm`}
      style={{
        width: 280,
        background: "var(--surface)",
        border: `1px solid ${selected ? "var(--accent)" : data.matched ? "var(--warning)" : "var(--border-strong)"}`,
        borderRadius: 4,
        padding: "12px 14px",
        boxShadow: selected ? "0 0 0 1px var(--accent), 0 4px 18px var(--shadow)" : "0 3px 12px var(--shadow)",
        color: "var(--text)",
        cursor: "pointer",
        opacity: data.dimmed ? 0.16 : 1,
        transition: "opacity .15s ease",
      }}
    >
      <Handle type="target" position={Position.Left} style={{ background: "var(--syn-type)", border: "none", width: 8, height: 8 }} />
      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
        <Layers size={13} style={{ color: "var(--syn-type)", flexShrink: 0 }} />
        <span style={{ fontSize: 10, fontWeight: 600, textTransform: "uppercase", letterSpacing: "0.04em", color: "var(--muted)" }}>
          Küme (aile)
        </span>
      </div>
      <div title={data.title} style={{ marginTop: 5, fontWeight: 600, fontSize: 15, color: "var(--text-strong)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
        {data.title}
      </div>
      <div style={{ marginTop: 4, fontSize: 12, color: "var(--muted)", lineHeight: 1.5 }}>
        {data.nodeCount} düğüm · içinde {data.internalEdges} bağlantı
        {data.externalEdges > 0 ? ` · dışarı ${data.externalEdges} bağlantı` : ""}
      </div>
      {data.kinds.length > 0 && (
        <div style={{ marginTop: 3, fontSize: 11, color: "var(--faint)", lineHeight: 1.5 }}>
          {[...new Set(data.kinds.map((k) => kindInfo(k).label))].join(" · ")}
        </div>
      )}
      {data.sampleNames.length > 0 && (
        <div style={{ marginTop: 5, fontSize: 11, color: "var(--faint)", lineHeight: 1.5 }}>
          {data.sampleNames.map((s) => truncate(s, 26)).join(" · ")}
        </div>
      )}
      <div style={{ marginTop: 7, fontSize: 11, fontWeight: 600, color: "var(--link)" }}>
        {data.expanded ? "Daraltmak için tıklayın" : "Açmak için tıklayın"}
      </div>
      <Handle type="source" position={Position.Right} style={{ background: "var(--syn-type)", border: "none", width: 8, height: 8 }} />
    </div>
  );
}

const nodeTypes: NodeTypes = { uwMenu: MenuNodeCard, uwCluster: ClusterCard };

const chipStyle: React.CSSProperties = {
  fontSize: 11,
  lineHeight: "18px",
  padding: "0 6px",
  borderRadius: 2,
  background: "var(--btn-secondary)",
  border: "1px solid var(--border)",
  color: "var(--muted)",
  flexShrink: 0,
};

function barBtn(active: boolean, disabled = false): React.CSSProperties {
  return {
    display: "inline-flex",
    alignItems: "center",
    gap: 5,
    height: 26,
    padding: "0 8px",
    borderRadius: 4,
    border: "1px solid var(--widget-border)",
    background: active ? "var(--accent)" : "var(--btn-secondary)",
    color: active ? "#fff" : disabled ? "var(--faint)" : "var(--text)",
    fontSize: 12,
    cursor: disabled ? "default" : "pointer",
    whiteSpace: "nowrap",
  };
}

const sectionHeadStyle: React.CSSProperties = {
  fontSize: 11,
  fontWeight: 600,
  textTransform: "uppercase",
  letterSpacing: "0.04em",
  color: "var(--faint)",
  marginBottom: 5,
};

const sentenceStyle: React.CSSProperties = { fontSize: 12, color: "var(--text)", lineHeight: 1.55 };

// ---------------------------------------------------------------------------
// Sağ detay paneli (düz Türkçe cümleler; ham bilgi katlı "Teknik ayrıntılar"da)
// ---------------------------------------------------------------------------

interface OutRow {
  key: string;
  sentence: string;
  targetId: string | null;
  targetTitle: string;
  targetRaw: string;
  optionId?: string;
  conditional?: boolean;
  /** Hedef kenar koşul bloğundan mı geliyor (`via_condition`). */
  viaCondition?: boolean;
}

function NodeDetail({
  node,
  model,
  onFocusNode,
  onOpenBlock,
}: {
  node: FlowNodeData;
  model: GraphModel;
  onFocusNode: (id: string) => void;
  onOpenBlock: (label: string) => void;
}) {
  const title = humanizeId(node.id);
  const ki = kindInfo(node.kind);
  const options = node.options ?? [];
  const summary = cleanText(node.summary_tr?.trim() || node.text?.trim() || "");
  const isEntry = model.entrySet.has(node.id);
  const isOrphan = model.orphanSet.has(node.id);
  const inbound = model.inMap.get(node.id) ?? [];
  const outboundIds = model.outMap.get(node.id) ?? [];
  const level = model.levelOf.get(node.id);
  const clusterKey = model.clusterOf.get(node.id);
  const cluster = clusterKey ? model.clusterByKey.get(clusterKey) : undefined;
  const enterLabel = `menus/${bareOf(node.id)}/enter`;

  const resolveTarget = (to: string): string | null => {
    if (model.byId.has(to)) return to;
    return model.byBare.get(bareOf(to)) ?? null;
  };

  const rows: OutRow[] = [];
  for (const g of node.on_enter_goes_to ?? []) {
    const tid = resolveTarget(g.to);
    rows.push({
      key: `enter-${g.to}`,
      sentence: `Menü açılır açılmaz oyuncu "${tid ? humanizeId(tid) : humanizeId(g.to)}" ekranına gider.`,
      targetId: tid,
      targetTitle: tid ? humanizeId(tid) : humanizeId(g.to),
      targetRaw: g.to,
    });
  }
  options.forEach((opt, oi) => {
    const label = opt.text?.trim() ? cleanText(opt.text) : humanizeId(opt.id);
    const targets = opt.goes_to ?? [];
    if (targets.length === 0) {
      rows.push({
        key: `opt-${opt.id}-${oi}-none`,
        sentence: `“${truncate(label, 90)}” seçilirse başka bir ekrana gidilmez.`,
        targetId: null,
        targetTitle: "",
        targetRaw: "",
        optionId: opt.id,
        conditional: opt.conditional,
      });
    }
    for (const g of targets) {
      const tid = resolveTarget(g.to);
      const tTitle = tid ? humanizeId(tid) : humanizeId(g.to);
      rows.push({
        key: `opt-${opt.id}-${oi}-${g.to}`,
        sentence: `“${truncate(label, 90)}” seçilirse oyuncu "${tTitle}" ekranına gider.`,
        targetId: tid,
        targetTitle: tTitle,
        targetRaw: g.to,
        optionId: opt.id,
        conditional: opt.conditional,
        viaCondition: tid ? model.pairViaCondition.get(`${node.id}→${tid}`) === true : false,
      });
    }
  });

  const playerSees = node.stub === true
    ? "Bu düğümün görünen metni decompile çıktısında eksik görünüyor; yine de bağlantıları aşağıda listeleniyor."
    : summary
      ? summary
      : options.length > 0
        ? `Bu ekranda oyuncuya ${options.length} seçenek sunulur. Bunlardan ilk ${Math.min(options.length, 4)} tanesi: ${options.slice(0, 4).map((o) => `"${truncate(o.text?.trim() ? cleanText(o.text) : humanizeId(o.id), 40)}"`).join(", ")}${options.length > 4 ? "…" : "."}`
        : "Bu düğümde oyuncuya gösterilen bir metin bulunamadı.";

  const chipBtn = (targetId: string, label: string, rawTitle: string): React.ReactNode => (
    <button
      key={targetId + label}
      type="button"
      title={rawTitle}
      onClick={() => onFocusNode(targetId)}
      style={{
        padding: "3px 8px",
        borderRadius: 10,
        border: "1px solid var(--widget-border)",
        background: "var(--btn-secondary)",
        color: "var(--text)",
        fontSize: 12,
        maxWidth: "100%",
        overflow: "hidden",
        textOverflow: "ellipsis",
        whiteSpace: "nowrap",
      }}
    >
      {label}
    </button>
  );

  return (
    <div>
      <div style={{ fontSize: 16, fontWeight: 600, color: "var(--text-strong)", lineHeight: 1.35, wordBreak: "break-word" }}>
        {title}
      </div>
      <div className="mono" title={node.id} style={{ marginTop: 2, fontSize: 11, color: "var(--faint)", wordBreak: "break-all" }}>
        {node.id}
      </div>
      <div style={{ marginTop: 6, display: "flex", flexWrap: "wrap", gap: 4 }}>
        <span style={chipStyle}>{ki.label}</span>
        {isEntry && <span style={{ ...chipStyle, color: "var(--success)", borderColor: "var(--success)" }}>başlangıç noktası</span>}
        {isOrphan && (
          <span title="Bu düğüme hiçbir yerden ulaşılamıyor (ya da hiç bağlantısı yok)" style={{ ...chipStyle, color: "var(--warning)", borderColor: "var(--warning)" }}>
            yetim düğüm
          </span>
        )}
        {node.stub === true && <span style={{ ...chipStyle, color: "var(--warning)", borderColor: "var(--warning)" }}>içeriği eksik</span>}
      </div>

      <div style={{ marginTop: 12 }}>
        <div style={sectionHeadStyle}>Bu ne?</div>
        <div style={sentenceStyle}>{ki.desc}</div>
      </div>

      <div style={{ marginTop: 12 }}>
        <div style={sectionHeadStyle}>Oyuncu burada ne görür?</div>
        <div style={sentenceStyle} title={summary || undefined}>{playerSees}</div>
      </div>

      <div style={{ marginTop: 12 }}>
        <div style={sectionHeadStyle}>Buraya nereden gelinir?</div>
        {inbound.length === 0 ? (
          <div style={sentenceStyle}>
            {isEntry
              ? "Buraya başka bir düğümden gelinmez; oyuncu genellikle doğrudan buradan başlar."
              : "Buraya gelen bir bağlantı bulunamadı; bu düğüm başka yerden kapalı olabilir."}
          </div>
        ) : (
          <>
            <div style={{ ...sentenceStyle, marginBottom: 6 }}>
              Oyuncu buraya {inbound.length === 1 ? "şu düğümden" : `${inbound.length} düğümden`} gelir:
            </div>
            <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
              {inbound.slice(0, 24).map((src) => chipBtn(src, humanizeId(src), src))}
              {inbound.length > 24 && <span style={{ fontSize: 11, color: "var(--muted)" }}>+{inbound.length - 24} tane daha</span>}
            </div>
          </>
        )}
      </div>

      <div style={{ marginTop: 12 }}>
        <div style={sectionHeadStyle}>Buradan nereye gidilir?</div>
        {rows.length === 0 && outboundIds.length === 0 ? (
          <div style={sentenceStyle}>Buradan başka bir ekrana giden bağlantı bulunamadı.</div>
        ) : rows.length === 0 ? (
          <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
            {outboundIds.slice(0, 24).map((t) => chipBtn(t, humanizeId(t), t))}
          </div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 7 }}>
            {rows.map((row) => (
              <div key={row.key} style={{ border: "1px solid var(--border)", borderRadius: 4, background: "var(--bg)", padding: "7px 9px" }}>
                <div style={{ display: "flex", alignItems: "flex-start", gap: 6 }}>
                  <div style={{ flex: 1, minWidth: 0, ...sentenceStyle }}>{row.sentence}</div>
                  {row.conditional && (
                    <span title="Bu seçenek her zaman görünmez; belirli koşullarda belirir" style={{ ...chipStyle, flexShrink: 0 }}>koşullu</span>
                  )}
                  {row.viaCondition && (
                    <span title="Bu bağlantı sonucun kendisinden değil, koşul bloğundan geliyor (kesikli çizgiyle aynı anlam)" style={{ ...chipStyle, flexShrink: 0, borderStyle: "dashed" }}>koşuldan</span>
                  )}
                </div>
                <div style={{ marginTop: 5, display: "flex", flexWrap: "wrap", gap: 4, alignItems: "center" }}>
                  {row.targetId ? (
                    chipBtn(row.targetId, `→ ${row.targetTitle}`, row.targetRaw)
                  ) : row.targetRaw ? (
                    <span className="mono" title={row.targetRaw} style={{ fontSize: 11, color: "var(--faint)" }}>→ {row.targetRaw}</span>
                  ) : (
                    <span style={{ fontSize: 11, color: "var(--faint)" }}>Hedef yok</span>
                  )}
                  {row.optionId && (
                    <button
                      type="button"
                      onClick={() => onOpenBlock(`menus/${bareOf(node.id)}/option ${row.optionId}/consequence`)}
                      title={`menus/${bareOf(node.id)}/option ${row.optionId}/consequence`}
                      style={{ marginLeft: "auto", display: "inline-flex", alignItems: "center", gap: 4, padding: "2px 7px", borderRadius: 2, border: "1px solid var(--widget-border)", background: "var(--btn-secondary)", color: "var(--text)", fontSize: 11 }}
                    >
                      <FileCode2 size={11} /> Decompile'de aç
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
        <div style={{ marginTop: 6, fontSize: 11, color: "var(--faint)" }}>
          {options.length} seçenek · {outboundIds.length} bağlantı
          {node.on_enter_goes_to && node.on_enter_goes_to.length > 0 ? ` · girişte ${node.on_enter_goes_to.length} otomatik geçiş` : ""}
        </div>
      </div>

      <button
        type="button"
        onClick={() => onOpenBlock(enterLabel)}
        style={{
          marginTop: 14,
          width: "100%",
          padding: "7px 10px",
          borderRadius: 2,
          border: "none",
          background: "var(--accent)",
          color: "#fff",
          fontSize: 12,
          fontWeight: 600,
          textAlign: "left",
          display: "flex",
          alignItems: "center",
          gap: 8,
        }}
      >
        <FileCode2 size={14} style={{ flexShrink: 0 }} />
        <span style={{ minWidth: 0 }}>
          <span style={{ display: "block" }}>Decompile'de aç</span>
          <span className="mono" style={{ display: "block", fontSize: 10, fontWeight: 400, color: "rgba(255,255,255,0.8)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
            {enterLabel}
          </span>
        </span>
      </button>

      <details className="uw-flow-details" style={{ marginTop: 14, borderTop: "1px solid var(--border)", paddingTop: 8 }}>
        <summary style={{ fontSize: 12, color: "var(--muted)", cursor: "pointer", userSelect: "none" }}>Teknik ayrıntılar</summary>
        <div className="mono" style={{ marginTop: 6, fontSize: 11, color: "var(--faint)", lineHeight: 1.7, wordBreak: "break-all" }}>
          <div>kind: {node.kind}</div>
          {typeof node.index === "number" && <div>index: #{node.index}</div>}
          <div>id: {node.id}</div>
          {level !== undefined && <div>level: {level}</div>}
          {cluster && <div>cluster: {cluster.key} ({cluster.title})</div>}
          <div>inbound: {inbound.length} · outbound: {outboundIds.length}</div>
          <div>block: {enterLabel}</div>
          {node.stub === true && <div>stub: true</div>}
        </div>
      </details>

      <div style={{ marginTop: 10, fontSize: 11, color: "var(--faint)", lineHeight: 1.5 }}>
        İpucu: düğmeye çift tıklarsanız giriş bloğu Decompile'de açılır.
      </div>
    </div>
  );
}

function ClusterDetail({
  cluster,
  model,
  expanded,
  onToggleExpand,
  onFocusNode,
}: {
  cluster: ClusterInfo;
  model: GraphModel;
  expanded: boolean;
  onToggleExpand: (key: string) => void;
  onFocusNode: (id: string) => void;
}) {
  const memberSet = new Set(cluster.memberIds);
  const inClusters = new Set<string>();
  const outClusters = new Set<string>();
  for (const [from, to] of model.pairs) {
    const cf = model.clusterOf.get(from);
    const ct = model.clusterOf.get(to);
    if (cf === cluster.key && ct && ct !== cluster.key) outClusters.add(ct);
    if (ct === cluster.key && cf && cf !== cluster.key) inClusters.add(cf);
  }
  const chip = (key: string) => {
    const c = model.clusterByKey.get(key);
    if (!c) return null;
    return (
      <span key={key} title={`${c.memberIds.length} düğüm`} style={{ ...chipStyle, padding: "2px 8px", borderRadius: 10, fontSize: 12 }}>
        {c.title}
      </span>
    );
  };
  return (
    <div>
      <div style={{ display: "flex", alignItems: "center", gap: 7 }}>
        <Layers size={16} style={{ color: "var(--syn-type)", flexShrink: 0 }} />
        <div style={{ fontSize: 16, fontWeight: 600, color: "var(--text-strong)", minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={cluster.title}>
          {cluster.title}
        </div>
      </div>
      <div style={{ marginTop: 10 }}>
        <div style={sectionHeadStyle}>Bu ne?</div>
        <div style={sentenceStyle}>
          Bu bir kümedir (aile): adları birbirine benzeyen {cluster.memberIds.length} düğüm tek kartta toplandı, grafik
          ilk bakışta okunabilir kalsın diye. İçlerinde {cluster.internalEdges} bağlantı var; dışarıya{" "}
          {cluster.externalEdges} bağlantı gidiyor.
        </div>
      </div>
      <button
        type="button"
        onClick={() => onToggleExpand(cluster.key)}
        style={{ marginTop: 12, width: "100%", padding: "7px 10px", borderRadius: 2, border: "none", background: "var(--accent)", color: "#fff", fontSize: 12, fontWeight: 600 }}
      >
        {expanded ? "Bu kümeyi daralt" : "Bu kümeyi aç"}
      </button>
      {inClusters.size > 0 && (
        <div style={{ marginTop: 12 }}>
          <div style={sectionHeadStyle}>Buraya başka kümelerden gelen bağlar</div>
          <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>{[...inClusters].map(chip)}</div>
        </div>
      )}
      {outClusters.size > 0 && (
        <div style={{ marginTop: 12 }}>
          <div style={sectionHeadStyle}>Buradan başka kümelere gidilir</div>
          <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>{[...outClusters].map(chip)}</div>
        </div>
      )}
      <div style={{ marginTop: 12 }}>
        <div style={sectionHeadStyle}>İçindeki düğümler ({cluster.memberIds.length})</div>
        <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
          {cluster.memberIds.slice(0, 60).map((id) =>
            memberSet.has(id) ? (
              <button
                key={id}
                type="button"
                title={id}
                onClick={() => onFocusNode(id)}
                style={{ padding: "3px 8px", borderRadius: 10, border: "1px solid var(--widget-border)", background: "var(--btn-secondary)", color: "var(--text)", fontSize: 12, maxWidth: "100%", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}
              >
                {humanizeId(id)}
              </button>
            ) : null,
          )}
          {cluster.memberIds.length > 60 && <span style={{ fontSize: 11, color: "var(--muted)" }}>+{cluster.memberIds.length - 60} tane daha</span>}
        </div>
      </div>
      <details className="uw-flow-details" style={{ marginTop: 14, borderTop: "1px solid var(--border)", paddingTop: 8 }}>
        <summary style={{ fontSize: 12, color: "var(--muted)", cursor: "pointer", userSelect: "none" }}>Teknik ayrıntılar</summary>
        <div className="mono" style={{ marginTop: 6, fontSize: 11, color: "var(--faint)", lineHeight: 1.7, wordBreak: "break-all" }}>
          <div>cluster: {cluster.key}</div>
          <div>level: {cluster.level}</div>
          {cluster.backendNodeCount !== undefined && <div>node_count (DTO): {cluster.backendNodeCount}</div>}
          {cluster.kinds.length > 0 && <div>kinds: {cluster.kinds.join(", ")}</div>}
          {cluster.minLevel !== undefined && cluster.maxLevel !== undefined && (
            <div>levels: {cluster.minLevel}–{cluster.maxLevel}</div>
          )}
          <div>internal edges: {cluster.internalEdges} · external: {cluster.externalEdges}</div>
        </div>
      </details>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Panel
// ---------------------------------------------------------------------------

function FlowInner(props: IDockviewPanelProps) {
  const store = useStudio();
  const rf = useReactFlow();
  const params = (props.params ?? {}) as { demo?: unknown };
  const demo = params.demo === true;

  const [flowData, setFlowData] = useState<FlowData | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [focusOn, setFocusOn] = useState(false);
  const [focusDepth, setFocusDepth] = useState<1 | 2>(1);
  const [mode, setMode] = useState<"clusters" | "all">("all");
  const [expanded, setExpanded] = useState<string[]>([]);
  const [query, setQuery] = useState("");
  const [reloadKey, setReloadKey] = useState(0);
  // Sürüklenen konumlar userPosRef'e yazılır; bu sayaç kontrollü xyflow
  // akışının yeni konumları görmesi için görünümü yeniden üretir.
  const [posVersion, setPosVersion] = useState(0);

  const fitSigRef = useRef<string | null>(null);
  const userPosRef = useRef<Map<string, { x: number; y: number }>>(new Map());
  const posRef = useRef<Map<string, { x: number; y: number }>>(new Map());
  const mountedRef = useRef(true);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const hasMod = store.mod !== null;
  const workspace = store.workspace;
  const jobRunning = store.jobLabel !== null;
  const modFolder = store.mod?.folder ?? null;

  // Yeni mod/demo değişince sürüklenen konumlar ve seçim tazelenir.
  const prevModKeyRef = useRef<string | null>(null);
  useEffect(() => {
    const key = `${demo ? "demo" : modFolder ?? "none"}`;
    if (prevModKeyRef.current === key) return;
    prevModKeyRef.current = key;
    userPosRef.current = new Map();
    fitSigRef.current = null;
  }, [demo, modFolder]);

  const model = useMemo(() => (flowData ? buildModel(flowData) : null), [flowData]);

  useEffect(() => {
    let cancelled = false;
    if (!demo && !hasMod) {
      setFlowData(null);
      setLoading(false);
      setError(null);
      setSelectedId(null);
      setFocusOn(false);
      setQuery("");
      return;
    }
    setLoading(true);
    setError(null);
    (demo ? api.flowDemo() : api.flowFromMod())
      .then((data) => {
        if (cancelled) return;
        setFlowData(data);
        setSelectedId(null);
        setFocusOn(false);
        setQuery("");
        setExpanded([]);
        const n = Array.isArray(data?.nodes) ? data.nodes.length : 0;
        setMode(n > LARGE_GRAPH ? "clusters" : "all");
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setFlowData(null);
        setError(String(e));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [demo, hasMod, store.mod, reloadKey]);

  const expandedSet = useMemo(() => new Set(expanded), [expanded]);

  // ---- Görünür temsilciler (düğüm kartları + küme kartları) ve kenarlar ----
  const view = useMemo(() => {
    const empty = { reps: [] as RepInfo[], displayNodes: [] as DisplayNode[], displayEdges: [] as Edge[] };
    if (!model || model.nodes.length === 0) return empty;

    const reps: RepInfo[] = [];
    if (mode === "all") {
      for (const n of model.nodes) {
        reps.push({ id: n.id, kind: "node", level: model.levelOf.get(n.id) ?? 0, height: MENU_H_EST, sortKey: humanizeId(n.id), members: [n.id] });
      }
    } else {
      for (const c of model.clusters) {
        if (expandedSet.has(c.key)) {
          // Açık kümenin başlık kartı: canvas'tan tek tıklamayla daraltılır
          // (daraltılmış hâldeki tek meta-düğümle aynı kimlik/kart).
          reps.push({ id: CLUSTER_PREFIX + c.key, kind: "cluster", level: c.level, height: CLUSTER_HDR_H_EST, sortKey: c.title, members: c.memberIds, header: true });
          for (const mid of c.memberIds) {
            const n = model.byId.get(mid);
            if (!n) continue;
            reps.push({ id: mid, kind: "node", level: model.levelOf.get(mid) ?? 0, height: MENU_H_EST, sortKey: humanizeId(mid), members: [mid] });
          }
        } else {
          reps.push({ id: CLUSTER_PREFIX + c.key, kind: "cluster", level: c.level, height: CLUSTER_H_EST, sortKey: c.title, members: c.memberIds });
        }
      }
    }
    // "Tüm düğümler" modunda uçlar düğüm kimlikleridir; küme çevirisi
    // yalnız küme modunda uygulanır (yoksa aynı kümedeki iki düğümün
    // kenarı kendine döner ve silinirdi).
    const repEnd = (id: string): string =>
      mode === "all" ? id : repIdFor(id, model, expandedSet);
    const isIndividualRep = (nodeId: string): boolean => {
      if (mode === "all") return true;
      const ck = model.clusterOf.get(nodeId);
      return ck === undefined || expandedSet.has(ck);
    };
    // Barycenter sıralaması için temsilci kenarları (düğüm çiftlerinden).
    const repEdgeSeen = new Set<string>();
    const repEdges: Array<[string, string]> = [];
    for (const [from, to] of model.pairs) {
      const rfId = repEnd(from);
      const rtId = repEnd(to);
      if (rfId === rtId) continue;
      const key = `${rfId}→${rtId}`;
      if (repEdgeSeen.has(key)) continue;
      repEdgeSeen.add(key);
      repEdges.push([rfId, rtId]);
    }
    const layout = layoutReps(reps, repEdges);
    const repById = new Map(reps.map((r) => [r.id, r]));

    // Küme kenarları: uçları temsilciye çevir, aynı çifti tekilleştir (sayı saklı).
    // Küme kenarı, altındaki kenarlardan biri koşulluysa kesikli çizilir.
    const agg = new Map<string, { from: string; to: string; count: number; viaCondition: boolean }>();
    for (const [from, to] of model.pairs) {
      const rfId = repEnd(from);
      const rtId = repEnd(to);
      // Eşit uçlar: yalnız daraltılmış küme içi bağlantı atlanır; tekil
      // düğümün kendi geçişi (A→A) grafikte kalır.
      if (rfId === rtId && !isIndividualRep(from)) continue;
      const key = `${rfId}→${rtId}`;
      const viaCondition = model.pairViaCondition.get(`${from}→${to}`) === true;
      const prev = agg.get(key);
      if (prev) {
        prev.count += 1;
        if (viaCondition) prev.viaCondition = true;
      } else agg.set(key, { from: rfId, to: rtId, count: 1, viaCondition });
    }

    // Odak komşuluğu (temsilci grafi üzerinde, yönsüz BFS).
    const focusRepId = selectedId
      ? model.byId.has(selectedId)
        ? repEnd(selectedId)
        : repById.has(selectedId)
          ? selectedId
          : null
      : null;
    let bright: Set<string> | null = null;
    if (focusOn && focusRepId && repById.has(focusRepId)) {
      const adj = new Map<string, string[]>(reps.map((r) => [r.id, []]));
      for (const e of agg.values()) {
        adj.get(e.from)?.push(e.to);
        adj.get(e.to)?.push(e.from);
      }
      // Açık küme başlığı seçiliyse odak, başlık + üyelerinden başlasın
      // (başlık kartının kendi kenarı yok; üyeler üzerinden komşulara yayılır).
      const seedMembers = focusRepId.startsWith(CLUSTER_PREFIX)
        ? (model.clusterByKey.get(focusRepId.slice(CLUSTER_PREFIX.length))?.memberIds ?? [])
        : [];
      const seeds = [focusRepId, ...seedMembers.filter((m) => repById.has(m))];
      bright = new Set(seeds);
      let frontier = [...seeds];
      for (let d = 0; d < focusDepth; d++) {
        const next: string[] = [];
        for (const cur of frontier) {
          for (const nb of adj.get(cur) ?? []) {
            if (!bright.has(nb)) { bright.add(nb); next.push(nb); }
          }
        }
        frontier = next;
        if (frontier.length === 0) break;
      }
    }

    // Arama eşleşmeleri (gerçek düğümler üzerinden; kümeye yansıtılır).
    const q = lowerTr(query.trim());
    const matchIds = new Set<string>();
    if (q) {
      for (const n of model.nodes) {
        const hay = [
          n.id,
          humanizeId(n.id),
          n.text ?? "",
          n.summary_tr ?? "",
          ...(n.options ?? []).flatMap((o) => [o.id, o.text ?? ""]),
        ].map(lowerTr).join(" \n ");
        if (hay.includes(q)) matchIds.add(n.id);
      }
    }

    const displayNodes: DisplayNode[] = reps.map((r) => {
      const base = userPosRef.current.get(r.id) ?? layout.get(r.id) ?? { x: 0, y: 0 };
      const dimmed = bright ? !bright.has(r.id) : false;
      const isSel = selectedId === r.id;
      if (r.kind === "cluster") {
        const clusterKey = r.id.slice(CLUSTER_PREFIX.length);
        const c = model.clusterByKey.get(clusterKey);
        const matched = r.members.some((m) => matchIds.has(m));
        // Odakta: başlık kartı, üyeleri parlaksa parlasın (bağlantısız başlık tek başına soluk kalmasın).
        const clusterDimmed = bright ? !(bright.has(r.id) || r.members.some((m) => bright.has(m))) : false;
        const dn: ClusterFlowNode = {
          id: r.id,
          type: "uwCluster",
          position: base,
          selected: isSel,
          data: {
            clusterKey,
            title: c?.title ?? humanizeId(clusterKey),
            nodeCount: c?.backendNodeCount ?? c?.memberIds.length ?? r.members.length,
            internalEdges: c?.internalEdges ?? 0,
            externalEdges: c?.externalEdges ?? 0,
            sampleNames: (c?.memberIds ?? r.members).slice(0, 4).map((id) => humanizeId(id)),
            dimmed: clusterDimmed,
            matched,
            expandedHint: true,
            expanded: expandedSet.has(clusterKey),
            kinds: c?.kinds ?? [],
          },
        };
        return dn;
      }
      const n = model.byId.get(r.id);
      if (!n) {
        return {
          id: r.id, type: "uwMenu", position: base, selected: isSel,
          data: { flowNode: { id: r.id, kind: "", index: 0, text: "" }, title: humanizeId(r.id), kindLabel: "", dimmed, matched: matchIds.has(r.id), isEntry: false },
        } as MenuFlowNode;
      }
      const mn: MenuFlowNode = {
        id: r.id,
        type: "uwMenu",
        position: base,
        selected: isSel,
        data: {
          flowNode: n,
          title: humanizeId(n.id),
          kindLabel: kindInfo(n.kind).label,
          dimmed,
          matched: matchIds.has(r.id),
          isEntry: model.entrySet.has(n.id),
        },
      };
      return mn;
    });

    const displayEdges: Edge[] = [...agg.values()].map((e, i) => {
      const inBright = bright ? bright.has(e.from) && bright.has(e.to) : false;
      const dimmed = bright ? !inBright : false;
      return {
        id: `e${i}-${e.from}->${e.to}`,
        source: e.from,
        target: e.to,
        animated: false,
        label: e.count > 1 ? String(e.count) : undefined,
        labelStyle: { fontSize: 10, fill: "var(--muted)" },
        style: {
          stroke: inBright ? "var(--accent)" : "var(--muted)",
          strokeWidth: inBright ? 2 : 1.2,
          opacity: dimmed ? 0.07 : inBright ? 1 : 0.75,
          // Koşul bloğundan gelen kenar kesikli: sonucun kendisinden değil,
          // "yalnız şu koşulda görünür/konuşulur" hazırlığından geliyor.
          ...(e.viaCondition ? { strokeDasharray: "6 4" } : {}),
        },
      };
    });

    return { reps, displayNodes, displayEdges };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- posVersion yalnızca konum tazeleme anahtarı
  }, [model, mode, expandedSet, selectedId, focusOn, focusDepth, query, posVersion]);

  // Konumlar merkezi işlem için ref'e (render sonrası).
  useEffect(() => {
    posRef.current = new Map(view.displayNodes.map((n) => [n.id, n.position]));
  }, [view.displayNodes]);

  // Görünüm kimliği değişince sığdır (ilk açılış, mod/küme durumu değişimi).
  const viewSig = `${mode}|${expanded.join(",")}|${view.displayNodes.length}|${view.displayNodes[0]?.id ?? ""}|${model?.firstId ?? ""}`;
  useEffect(() => {
    if (!model || view.displayNodes.length === 0) return;
    if (fitSigRef.current === viewSig) return;
    fitSigRef.current = viewSig;
    let raf2 = 0;
    const raf1 = requestAnimationFrame(() => {
      raf2 = requestAnimationFrame(() => {
        if (!mountedRef.current) return;
        // fitView promise döndürür: senkron try/catch rejeksiyonu yakalamaz,
        // reddi açıkça yut (panel kapandıysa sessiz geç).
        rf.fitView({ padding: 0.2 }).catch(() => { /* panel kapandıysa sessiz geç */ });
      });
    });
    return () => {
      cancelAnimationFrame(raf1);
      if (raf2) cancelAnimationFrame(raf2);
    };
  }, [model, view.displayNodes.length, viewSig, rf]);

  const onNodesChange = useCallback((changes: NodeChange<DisplayNode>[]) => {
    let moved = false;
    for (const c of changes) {
      if (c.type === "position" && c.position) {
        userPosRef.current.set(c.id, { x: c.position.x, y: c.position.y });
        moved = true;
      }
    }
    if (moved) setPosVersion((v) => v + 1);
  }, []);

  const toggleExpand = useCallback((key: string) => {
    setExpanded((prev) => (prev.includes(key) ? prev.filter((k) => k !== key) : [...prev, key]));
  }, []);

  const selectNode = useCallback((id: string | null) => {
    setSelectedId(id);
    setFocusOn(id !== null);
  }, []);

  const centerOn = useCallback(
    (repId: string) => {
      let raf2 = 0;
      const raf1 = requestAnimationFrame(() => {
        raf2 = requestAnimationFrame(() => {
          if (!mountedRef.current) return;
          const p = posRef.current.get(repId);
          if (!p) return;
          rf.setCenter(p.x + MENU_W / 2, p.y + 80, { zoom: Math.max(rf.getZoom(), 0.9), duration: 350 })
            .catch(() => { /* panel kapandıysa sessiz geç */ });
        });
      });
      void raf1;
      void raf2;
    },
    [rf],
  );

  /** Bir gerçek düğüme odaklanır: gerekirse kümesi açılır, seçilir, merkezlenir. */
  const focusNodeById = useCallback(
    (id: string) => {
      if (!model) return;
      const ck = model.clusterOf.get(id);
      if (mode === "clusters" && ck !== undefined && !expandedSet.has(ck)) {
        setExpanded((prev) => (prev.includes(ck) ? prev : [...prev, ck]));
      }
      selectNode(id);
      centerOn(id);
    },
    [model, mode, expandedSet, selectNode, centerOn],
  );

  const searchMatches = useMemo(() => {
    const q = lowerTr(query.trim());
    if (!q || !model) return [] as FlowNodeData[];
    const out: FlowNodeData[] = [];
    for (const n of model.nodes) {
      const hay = lowerTr([n.id, humanizeId(n.id), n.text ?? "", n.summary_tr ?? "", ...(n.options ?? []).flatMap((o) => [o.id, o.text ?? ""])].join(" \n "));
      if (hay.includes(q)) out.push(n);
      if (out.length >= 40) break;
    }
    return out;
  }, [model, query]);

  const selectedEntity = useMemo(() => {
    if (!selectedId || !model) return null as null | { type: "node"; node: FlowNodeData } | { type: "cluster"; cluster: ClusterInfo };
    if (selectedId.startsWith(CLUSTER_PREFIX)) {
      const c = model.clusterByKey.get(selectedId.slice(CLUSTER_PREFIX.length));
      return c ? ({ type: "cluster", cluster: c } as const) : null;
    }
    const n = model.byId.get(selectedId);
    return n ? ({ type: "node", node: n } as const) : null;
  }, [model, selectedId]);

  const fitAll = useCallback(() => {
    rf.fitView({ padding: 0.2 }).catch(() => { /* panel kapandıysa sessiz geç */ });
  }, [rf]);

  const statsText = model && model.stats.nodes > 0
    ? `${model.stats.nodes} ${model.nodeWord} · ${model.stats.edges} bağlantı · ${model.stats.entries} başlangıç noktası · ${model.stats.orphans} yetim düğüm`
    : "";

  // Grafikte koşuldan gelen kenar var mı (varsa açıklaması (legend) gösterilir)?
  const hasConditionEdges = model ? [...model.pairViaCondition.values()].some(Boolean) : false;

  const emptyNoMod = !demo && !hasMod;
  const openBlock = useCallback((label: string) => store.openDecompileBlock(label), [store]);

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", background: "var(--bg)", color: "var(--text)" }}>
      <style>{`
        @keyframes uw-flow-spin{to{transform:rotate(360deg)}}
        .uw-flow-spinner{animation:uw-flow-spin 1s linear infinite}
        .uw-flow-details summary::-webkit-details-marker{display:none}
        .uw-flow-search-row:hover{background:var(--surface-hover)}
      `}</style>

      {/* Başlık çubuğu */}
      <div
        style={{
          minHeight: 36,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "4px 10px",
          flexWrap: "wrap",
          background: "var(--chrome)",
          borderBottom: "1px solid var(--border)",
        }}
      >
        <Workflow size={14} style={{ color: "var(--muted)", flexShrink: 0 }} />
        <span style={{ fontWeight: 600, color: "var(--text-strong)", whiteSpace: "nowrap" }}>Flow — menü akışı</span>
        {statsText && (
          <span
            title="Başlangıç noktası: hiçbir yerden girilmeyen, oyuncunun başladığı düğümler. Yetim düğüm: hiçbir yerden ulaşılamayan ya da hiç bağlantısı olmayan düğümler."
            style={{ fontSize: 12, color: "var(--muted)", whiteSpace: "nowrap" }}
          >
            {statsText}
          </span>
        )}
        <span style={{ flex: 1 }} />
        {model && model.stats.nodes > 0 && (
          <span style={{ display: "inline-flex", borderRadius: 2, overflow: "hidden", border: "1px solid var(--widget-border)" }} role="group" aria-label="Görünüm modu">
            <button type="button" onClick={() => setMode("clusters")} style={{ ...barBtn(mode === "clusters"), border: "none", borderRadius: 0 }} title="Kümeler hâlinde genel bakış (büyük modlarda varsayılan)">
              Genel bakış (kümeler)
            </button>
            <button type="button" onClick={() => setMode("all")} style={{ ...barBtn(mode === "all"), border: "none", borderRadius: 0 }} title="Bütün düğümleri tek tek göster">
              Tüm düğümler
            </button>
          </span>
        )}
        <span style={chipStyle}>{demo ? "Demo" : "Mod"}</span>
        <button type="button" onClick={fitAll} disabled={!model || model.stats.nodes === 0} title="Görünümü sığdır" style={barBtn(false, !model || model.stats.nodes === 0)}>
          <Maximize2 size={12} /> Sığdır
        </button>
      </div>

      {emptyNoMod ? (
        <div style={{ flex: 1, display: "flex", alignItems: "center", justifyContent: "center", padding: 24 }}>
          <div style={{ maxWidth: 440, textAlign: "center", padding: "8px 4px" }}>
            <Workflow size={32} style={{ color: "var(--faint)", marginBottom: 12 }} />
            {workspace ? (
              <>
                <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.55, marginBottom: 6 }}>
                  Henüz bu klasörde çözülmüş (decompile) bir mod yok. Menü akışını görmek için bir mod
                  klasörü açın ya da önce çözme işlemini çalıştırın — akış, çözülen menülerden çizilir.
                </div>
                <div className="mono" title={workspace} style={{ fontSize: 11, color: "var(--faint)", marginBottom: 14, wordBreak: "break-all" }}>{workspace}</div>
                <div style={{ display: "flex", gap: 8, justifyContent: "center", flexWrap: "wrap" }}>
                  <button type="button" disabled={jobRunning} onClick={() => void store.runDecompile()} title={jobRunning ? "Bir iş zaten çalışıyor" : "uw decompile — <klasör>/uw altına UW metni üretir"} style={{ height: 32, padding: "0 16px", borderRadius: 4, border: "none", background: "var(--accent)", color: "#fff", fontWeight: 600, fontSize: 12, cursor: jobRunning ? "default" : "pointer", opacity: jobRunning ? 0.55 : 1 }}>
                    {jobRunning ? "Çalışıyor…" : "Decompile çalıştır"}
                  </button>
                  <button type="button" onClick={() => void store.openFolderDialog()} title="Derlenmiş bir mod / Native taban klasörü aç" style={{ height: 32, padding: "0 16px", borderRadius: 4, border: "1px solid var(--widget-border)", background: "var(--btn-secondary)", color: "var(--text)", fontSize: 12, cursor: "pointer" }}>
                    Mod / Native klasörü aç
                  </button>
                </div>
              </>
            ) : (
              <>
                <div style={{ fontSize: 13, color: "var(--muted)", lineHeight: 1.55, marginBottom: 16 }}>
                  Önce bir mod klasörü açın — menü akışı, çözülmüş moddan çizilip burada gösterilir.
                  Büyük modlarda önce kümeler hâlinde genel bakış açılır; bir karta tıklayınca
                  düğümleri tek tek görünür.
                </div>
                <button type="button" onClick={() => void store.openFolderDialog()} style={{ height: 32, padding: "0 16px", borderRadius: 4, border: "none", background: "var(--accent)", color: "#fff", fontWeight: 600, fontSize: 12 }}>
                  Mod klasörü aç
                </button>
              </>
            )}
          </div>
        </div>
      ) : (
        <div style={{ flex: 1, position: "relative", minHeight: 0 }}>
          <ReactFlow
            nodes={view.displayNodes}
            edges={view.displayEdges}
            onNodesChange={onNodesChange}
            nodeTypes={nodeTypes}
            onlyRenderVisibleElements
            minZoom={0.1}
            maxZoom={2}
            colorMode={store.theme}
            proOptions={{ hideAttribution: false }}
            onNodeClick={(_e, node) => {
              if (node.type === "uwCluster") {
                // Küme kartı (meta-düğüm / açık küme başlığı) her tıklamada aç/kapa yapar.
                const key = node.id.slice(CLUSTER_PREFIX.length);
                toggleExpand(key);
                selectNode(node.id);
              } else {
                selectNode(node.id);
              }
            }}
            onNodeDoubleClick={(_e, node) => {
              if (node.type !== "uwCluster") store.openDecompileBlock(`menus/${bareOf(node.id)}/enter`);
            }}
            onPaneClick={() => selectNode(null)}
            onSelectionChange={({ nodes: selectedNodes }) => {
              // Klavye seçimi (Enter/Space) click çağrısını tetiklemez;
              // seçim değişimini de detaya yansıt.
              if (selectedNodes.length === 1) selectNode(selectedNodes[0]?.id ?? null);
            }}
          >
            <Controls showInteractive={false} />
          </ReactFlow>

          {/* Kenar açıklaması: kesikli çizgi = koşuldan gelen bağlantı */}
          {!loading && !error && hasConditionEdges && (
            <div
              title="Kesikli çizgi: bağlantı bir koşul bloğundan geliyor — seçenek/diyalog satırı ancak o koşul tutarsa görünür/söylenir (ör. koşulun çağırdığı betik). Düz çizgi: sonuç / otomatik geçiş bağlantısı."
              style={{ position: "absolute", left: 54, bottom: 12, zIndex: 6, display: "flex", flexDirection: "column", gap: 4, background: "var(--surface)", border: "1px solid var(--widget-border)", borderRadius: 4, padding: "6px 9px", boxShadow: "0 2px 8px var(--shadow)", fontSize: 11, color: "var(--muted)" }}
            >
              <span style={{ display: "flex", alignItems: "center", gap: 7 }}>
                <span style={{ width: 26, borderTop: "2px dashed var(--muted)", flexShrink: 0 }} />
                koşuldan (yalnız koşul tutarsa)
              </span>
              <span style={{ display: "flex", alignItems: "center", gap: 7 }}>
                <span style={{ width: 26, borderTop: "2px solid var(--muted)", flexShrink: 0 }} />
                sonuç / otomatik geçiş
              </span>
            </div>
          )}

          {/* Sol üst araçlar: arama + odak */}
          {!loading && !error && model && model.stats.nodes > 0 && (
            <div style={{ position: "absolute", top: 10, left: 10, zIndex: 6, display: "flex", flexDirection: "column", gap: 6, maxWidth: 300 }}>
              <div style={{ position: "relative" }}>
                <Search size={13} style={{ position: "absolute", left: 8, top: "50%", transform: "translateY(-50%)", color: "var(--faint)", pointerEvents: "none" }} />
                <input
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && searchMatches.length > 0) focusNodeById(searchMatches[0].id);
                    if (e.key === "Escape") setQuery("");
                  }}
                  placeholder="Menü veya düğüm ara…"
                  spellCheck={false}
                  style={{ width: 240, height: 28, padding: "0 24px 0 28px", borderRadius: 2, border: "1px solid var(--input-border)", background: "var(--input-bg)", color: "var(--text)", fontSize: 12, outline: "none", boxShadow: "0 2px 8px var(--shadow)" }}
                />
                {query.length > 0 && (
                  <button type="button" title="Aramayı temizle" onClick={() => setQuery("")} style={{ position: "absolute", right: 4, top: "50%", transform: "translateY(-50%)", display: "flex", alignItems: "center", justifyContent: "center", width: 20, height: 20, border: "none", background: "transparent", color: "var(--muted)" }}>
                    <X size={12} />
                  </button>
                )}
                {query.trim().length > 0 && (
                  <div style={{ position: "absolute", top: "calc(100% + 4px)", left: 0, width: 288, maxHeight: 260, overflowY: "auto", background: "var(--surface)", border: "1px solid var(--widget-border)", borderRadius: 4, boxShadow: "0 6px 20px var(--shadow)", padding: 4 }}>
                    {searchMatches.length === 0 ? (
                      <div style={{ padding: "8px 10px", fontSize: 12, color: "var(--muted)" }}>Eşleşen düğüm bulunamadı.</div>
                    ) : (
                      <>
                        <div style={{ padding: "4px 8px 5px", fontSize: 11, color: "var(--faint)" }}>
                          {searchMatches.length} eşleşme — tıklayınca düğüme gidilir
                        </div>
                        {searchMatches.slice(0, 12).map((n) => (
                          <button
                            key={n.id}
                            type="button"
                            className="uw-flow-search-row"
                            title={n.id}
                            onClick={() => focusNodeById(n.id)}
                            style={{ width: "100%", display: "flex", flexDirection: "column", gap: 1, padding: "5px 8px", borderRadius: 2, border: "none", background: "transparent", cursor: "pointer", textAlign: "left", color: "var(--text)" }}
                          >
                            <span style={{ fontSize: 12, fontWeight: 600, color: "var(--text-strong)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", maxWidth: "100%" }}>{humanizeId(n.id)}</span>
                            <span className="mono" style={{ fontSize: 10, color: "var(--faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", maxWidth: "100%" }}>{n.id}</span>
                          </button>
                        ))}
                      </>
                    )}
                  </div>
                )}
              </div>

              {selectedId && (
                <div style={{ display: "flex", flexWrap: "wrap", gap: 5, alignItems: "center", background: "var(--surface)", border: "1px solid var(--widget-border)", borderRadius: 4, padding: 6, boxShadow: "0 2px 8px var(--shadow)", maxWidth: 300 }}>
                  <button type="button" title="Seçili düğümün komşularına odaklan" onClick={() => setFocusOn(true)} style={barBtn(focusOn)}>
                    <Crosshair size={12} /> Komşulara odaklan
                  </button>
                  <span style={{ display: "inline-flex", borderRadius: 2, overflow: "hidden", border: "1px solid var(--widget-border)" }} role="group" aria-label="Odak derinliği">
                    <button type="button" onClick={() => setFocusDepth(1)} style={{ ...barBtn(focusDepth === 1), border: "none", borderRadius: 0 }}>1 adım</button>
                    <button type="button" onClick={() => setFocusDepth(2)} style={{ ...barBtn(focusDepth === 2), border: "none", borderRadius: 0 }}>2 adım</button>
                  </span>
                  <button type="button" title="Odaklamayı kaldır, her şeyi normal göster" onClick={() => setFocusOn(false)} style={barBtn(false)}>
                    <Eye size={12} /> Tümünü göster
                  </button>
                </div>
              )}

              {mode === "clusters" && expanded.length > 0 && (
                <div>
                  <button type="button" title="Açık kümeleri yeniden tek karta indir" onClick={() => setExpanded([])} style={barBtn(false)}>
                    Kümeleri daralt ({expanded.length} açık)
                  </button>
                </div>
              )}
            </div>
          )}

          {loading && (!model || model.stats.nodes === 0) && (
            <div style={{ position: "absolute", inset: 0, display: "flex", alignItems: "center", justifyContent: "center", gap: 8, color: "var(--muted)", fontSize: 13, pointerEvents: "none" }}>
              <Loader2 className="uw-flow-spinner" size={18} /> Flow yükleniyor…
            </div>
          )}

          {error && !loading && (
            <div style={{ position: "absolute", inset: 0, display: "flex", alignItems: "center", justifyContent: "center", padding: 24 }}>
              <div style={{ maxWidth: 520, textAlign: "center" }}>
                <div style={{ color: "var(--error)", fontSize: 13, lineHeight: 1.5, marginBottom: 14 }}>{error}</div>
                <div style={{ display: "flex", gap: 8, justifyContent: "center", flexWrap: "wrap" }}>
                  <button type="button" onClick={() => setReloadKey((k) => k + 1)} style={{ height: 32, padding: "0 16px", borderRadius: 4, border: "none", background: "var(--accent)", color: "#fff", fontWeight: 600, fontSize: 12, cursor: "pointer" }}>
                    Tekrar dene
                  </button>
                  {!demo && (
                    <button type="button" onClick={() => void store.openFolderDialog()} style={{ height: 32, padding: "0 16px", borderRadius: 4, border: "1px solid var(--widget-border)", background: "var(--btn-secondary)", color: "var(--text)", fontSize: 12, cursor: "pointer" }}>
                      Mod klasörü aç
                    </button>
                  )}
                </div>
              </div>
            </div>
          )}

          {!loading && !error && flowData && model && model.stats.nodes === 0 && (
            <div style={{ position: "absolute", inset: 0, display: "flex", alignItems: "center", justifyContent: "center", padding: 24 }}>
              <div style={{ maxWidth: 420, textAlign: "center" }}>
                <div style={{ color: "var(--muted)", fontSize: 13, lineHeight: 1.55, marginBottom: demo ? 0 : 14 }}>
                  Bu akışta gösterilecek düğüm yok{demo ? "." : " — çözülen çıktıda menü bulunamadı. Önce çözme işlemini çalıştırıp sonra tekrar deneyin."}
                </div>
                {!demo && (
                  <div style={{ display: "flex", gap: 8, justifyContent: "center", flexWrap: "wrap" }}>
                    <button type="button" disabled={jobRunning} onClick={() => void store.runDecompile()} title={jobRunning ? "Bir iş zaten çalışıyor" : "uw decompile — <klasör>/uw altına UW metni üretir"} style={{ height: 32, padding: "0 16px", borderRadius: 4, border: "none", background: "var(--accent)", color: "#fff", fontWeight: 600, fontSize: 12, cursor: jobRunning ? "default" : "pointer", opacity: jobRunning ? 0.55 : 1 }}>
                      {jobRunning ? "Çalışıyor…" : "Decompile çalıştır"}
                    </button>
                    <button type="button" onClick={() => void store.openFolderDialog()} title="Derlenmiş bir mod / Native taban klasörü aç" style={{ height: 32, padding: "0 16px", borderRadius: 4, border: "1px solid var(--widget-border)", background: "var(--btn-secondary)", color: "var(--text)", fontSize: 12, cursor: "pointer" }}>
                      Mod / Native klasörü aç
                    </button>
                  </div>
                )}
              </div>
            </div>
          )}

          {selectedEntity && model && (
            <div
              style={{
                position: "absolute",
                top: 0,
                right: 0,
                bottom: 0,
                width: 296,
                zIndex: 5,
                background: "var(--surface)",
                borderLeft: "1px solid var(--border)",
                boxShadow: "-6px 0 18px var(--shadow)",
                overflowY: "auto",
                padding: 12,
              }}
            >
              <div style={{ display: "flex", alignItems: "flex-start", gap: 8, marginBottom: 2 }}>
                <span style={{ flex: 1 }} />
                <button type="button" title="Kapat" onClick={() => selectNode(null)} style={{ display: "flex", alignItems: "center", justifyContent: "center", width: 24, height: 24, borderRadius: 2, border: "none", background: "transparent", color: "var(--muted)", flexShrink: 0, cursor: "pointer" }}>
                  <X size={14} />
                </button>
              </div>
              {selectedEntity.type === "node" ? (
                <NodeDetail node={selectedEntity.node} model={model} onFocusNode={focusNodeById} onOpenBlock={openBlock} />
              ) : (
                <ClusterDetail
                  cluster={selectedEntity.cluster}
                  model={model}
                  expanded={expandedSet.has(selectedEntity.cluster.key)}
                  onToggleExpand={toggleExpand}
                  onFocusNode={focusNodeById}
                />
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

export default function FlowPanel(props: IDockviewPanelProps) {
  return (
    <ReactFlowProvider>
      <FlowInner {...props} />
    </ReactFlowProvider>
  );
}
