// Interactive Three.js WebGL 3D Calradia Terrain Viewport (Map Editor 2.0 / S16).
// Renders the real Warband `map.txt` 3D mesh — either the live editing session
// (`liveTerrain` from the lossless document) or the read-only API fallback —
// with cartographic biome colors, OrbitControls, live elevation exaggeration,
// wireframe toggle, 3D settlement markers, terrain-draped project party
// dragging in Select mode, draped spatial zones/routes and brush interaction
// for the terrain tools (height/smooth/paint/fill).

import { useEffect, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { RotateCcw } from "lucide-react";
import type * as THREE from "three";
import {
  api,
  type MapTerrainMeshResult,
  type MapZone,
  type NativeParty,
} from "../../api";
import { b64Bytes, loadThree } from "../../lib/brfThree";
import type { IconGlyph } from "./partyIcons";
import {
  buildThreeTerrain,
  refreshThreeTerrain,
  type LiveThreeTerrain,
  type TerrainModel,
} from "./mapDocModel";

export interface Map3DProjectPin {
  id: string;
  label: string;
  x: number;
  y: number;
  kind: string;
  direction?: number;
  icon?: string;
  iconLabel?: string;
  color?: string;
  glyph?: IconGlyph;
  dirty?: boolean;
  selected?: boolean;
  editable?: boolean;
}

export interface TerrainPointerOpts {
  shift: boolean;
  alt: boolean;
}

interface Props {
  workspace: string | null;
  dark: boolean;
  nativeParties: NativeParty[];
  projectPins: Map3DProjectPin[];
  zones: MapZone[];
  showBase: boolean;
  showZones: boolean;
  hudStyle: CSSProperties;
  /** Live terrain document model + tick (preferred over the disk mesh). */
  liveTerrain?: { model: TerrainModel; tick: number } | null;
  /** Shared wireframe flag (2D + 3D use the same toggle, W). */
  wireframe?: boolean;
  onWireframeChange?: (v: boolean) => void;
  /** Active Map Atelier tool (`select`, `height`, `smooth`, `paint`, `fill`, ...). */
  tool?: string;
  brushRadius?: number;
  onBrushDown?: (x: number, y: number, opts: TerrainPointerOpts) => void;
  onBrushMove?: (x: number, y: number, opts: TerrainPointerOpts) => void;
  onBrushUp?: () => void;
  onHoverGround?: (x: number, y: number, z: number) => void;
  onSelectNativeParty?: (id: string) => void;
  onSelectProjectParty?: (id: string) => void;
  /** Live drag in Select mode: terrain-ground (x, y) under the pointer. */
  onMoveProjectParty?: (id: string, x: number, y: number) => void;
  /** Pointer released after a 3D drag (single undo step commit). */
  onMoveEnd?: (id: string) => void;
  /** Last terrain ground point under the pointer (for the `G` shortcut). */
  onGroundHover?: (x: number, y: number) => void;
}

function sampleGrid(
  grid: ArrayLike<number>,
  gridSize: number,
  minX: number,
  maxX: number,
  minY: number,
  maxY: number,
  wx: number,
  wy: number,
): number {
  const g = gridSize;
  if (g <= 1 || grid.length < g * g) return 0;
  const worldW = Math.max(1e-3, maxX - minX);
  const worldH = Math.max(1e-3, maxY - minY);
  const fx = ((wx - minX) / worldW) * (g - 1);
  const fy = ((wy - minY) / worldH) * (g - 1);
  const x0 = Math.max(0, Math.min(g - 1, Math.floor(fx)));
  const y0 = Math.max(0, Math.min(g - 1, Math.floor(fy)));
  const x1 = Math.min(g - 1, x0 + 1);
  const y1 = Math.min(g - 1, y0 + 1);
  const tx = Math.max(0, Math.min(1, fx - x0));
  const ty = Math.max(0, Math.min(1, fy - y0));
  const z00 = grid[y0 * g + x0] ?? 0;
  const z10 = grid[y0 * g + x1] ?? 0;
  const z01 = grid[y1 * g + x0] ?? 0;
  const z11 = grid[y1 * g + x1] ?? 0;
  const zx0 = z00 + (z10 - z00) * tx;
  const zx1 = z01 + (z11 - z01) * tx;
  return zx0 + (zx1 - zx0) * ty;
}

function sampleElevation(mesh: MapTerrainMeshResult, wx: number, wy: number): number {
  return sampleGrid(mesh.heightGrid, mesh.gridSize, mesh.minX, mesh.maxX, mesh.minY, mesh.maxY, wx, wy);
}

function sampleLive(live: LiveThreeTerrain, wx: number, wy: number): number {
  return sampleGrid(live.heightGrid, live.gridSize, live.minX, live.maxX, live.minY, live.maxY, wx, wy);
}

const TERRAIN_TOOLS = new Set(["height", "smooth", "paint", "fill"]);

export default function MapTerrain3D({
  workspace,
  dark,
  nativeParties,
  projectPins,
  zones,
  showBase,
  showZones,
  hudStyle,
  liveTerrain,
  wireframe: wireframeProp,
  onWireframeChange,
  tool,
  brushRadius,
  onBrushDown,
  onBrushMove,
  onBrushUp,
  onHoverGround,
  onSelectNativeParty,
  onSelectProjectParty,
  onMoveProjectParty,
  onMoveEnd,
  onGroundHover,
}: Props) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const [mesh, setMesh] = useState<MapTerrainMeshResult | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [elevScale, setElevScale] = useState(1.8);
  const [wireframeLocal, setWireframeLocal] = useState(false);
  const wireframe = wireframeProp ?? wireframeLocal;
  const [hoverInfo, setHoverInfo] = useState<{ label?: string; iconLabel?: string; x: number; y: number; z: number } | null>(null);
  const [dragging, setDragging] = useState<string | null>(null);
  const [overlayTick, setOverlayTick] = useState(0);

  const liveModel = liveTerrain?.model ?? null;
  const liveTick = liveTerrain?.tick ?? 0;
  const hasLiveRef = useRef(false);
  hasLiveRef.current = Boolean(liveModel);
  // Include the mesh shape in the scene key so a whole-document replacement
  // (S17 procedural apply / its undo-redo) rebuilds the geometry when the
  // vertex or face count changes, while same-shape edits refresh in place.
  const sceneKey = liveModel
    ? `live-${liveModel.docId}-${liveModel.vertexCount}-${liveModel.faceCount}`
    : mesh
      ? `api-${mesh.sourcePath}`
      : "none";

  const terrainMeshRef = useRef<THREE.Mesh | null>(null);
  const terrainMatRef = useRef<THREE.MeshBasicMaterial | null>(null);
  const terrainGeoRef = useRef<THREE.BufferGeometry | null>(null);
  const overlaysGroupRef = useRef<THREE.Group | null>(null);
  const pickablePinsRef = useRef<THREE.Object3D[]>([]);
  const resetCamRef = useRef<(() => void) | null>(null);
  const threeRef = useRef<typeof THREE | null>(null);
  const liveDataRef = useRef<LiveThreeTerrain | null>(null);
  const brushRingRef = useRef<THREE.Mesh | null>(null);
  const onSelectNativeRef = useRef(onSelectNativeParty);
  onSelectNativeRef.current = onSelectNativeParty;
  const onSelectProjectRef = useRef(onSelectProjectParty);
  onSelectProjectRef.current = onSelectProjectParty;
  const onMoveRef = useRef(onMoveProjectParty);
  onMoveRef.current = onMoveProjectParty;
  const onMoveEndRef = useRef(onMoveEnd);
  onMoveEndRef.current = onMoveEnd;
  const onGroundHoverRef = useRef(onGroundHover);
  onGroundHoverRef.current = onGroundHover;
  const onBrushDownRef = useRef(onBrushDown);
  onBrushDownRef.current = onBrushDown;
  const onBrushMoveRef = useRef(onBrushMove);
  onBrushMoveRef.current = onBrushMove;
  const onBrushUpRef = useRef(onBrushUp);
  onBrushUpRef.current = onBrushUp;
  const onHoverGroundRef = useRef(onHoverGround);
  onHoverGroundRef.current = onHoverGround;
  const elevScaleRef = useRef(elevScale);
  elevScaleRef.current = elevScale;
  const wireframeRef = useRef(wireframe);
  wireframeRef.current = wireframe;
  const toolRef = useRef(tool ?? "select");
  toolRef.current = tool ?? "select";
  const brushRadiusRef = useRef(brushRadius ?? 24);
  brushRadiusRef.current = brushRadius ?? 24;

  // Load 3D terrain mesh from Rust backend (fallback when no live session).
  useEffect(() => {
    // Preview mode (procedural generator wizard) passes `workspace = null` and
    // drives the mesh purely from `liveTerrain`; never query the project map.
    if (!workspace) {
      setLoading(false);
      setError(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);
    setMesh(null);
    api
      .readMapTerrainMesh(workspace, dark)
      .then((res) => {
        if (cancelled) return;
        setLoading(false);
        // The live editing session is the source of truth when open; do not
        // rebuild the scene just because the read-only fallback mesh arrived.
        if (hasLiveRef.current) return;
        setMesh(res);
        if (!res) setError("Warband map.txt bulunamadı (3B arazi yüklenemedi).");
      })
      .catch((e) => {
        if (cancelled) return;
        setMesh(null);
        setLoading(false);
        setError(String(e));
      });
    return () => {
      cancelled = true;
    };
  }, [workspace, dark]);

  // Initialize Three.js WebGL scene + terrain mesh once data arrives.
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    if (!liveModel && !mesh) return;
    let disposed = false;
    let animId = 0;
    let ro: ResizeObserver | null = null;
    let renderer: THREE.WebGLRenderer | null = null;
    let controls: { update: () => void; dispose: () => void; target: THREE.Vector3; enabled: boolean } | null = null;
    let terrainGeo: THREE.BufferGeometry | null = null;
    let terrainMat: THREE.MeshBasicMaterial | null = null;
    let detachDomEvents: (() => void) | null = null;

    void loadThree()
      .then(({ THREE: T, OrbitControls }) => {
        if (disposed || !hostRef.current) return;
        threeRef.current = T;

        const w = Math.max(host.clientWidth, 1);
        const h = Math.max(host.clientHeight, 1);

        let positions: Float32Array;
        let colors: Float32Array;
        let minX: number;
        let maxX: number;
        let minY: number;
        let maxY: number;
        let faceCount: number;

        if (liveModel) {
          const live = buildThreeTerrain(liveModel, dark);
          liveDataRef.current = live;
          positions = live.positions;
          colors = live.colors;
          minX = live.minX;
          maxX = live.maxX;
          minY = live.minY;
          maxY = live.maxY;
          faceCount = live.faceCount;
        } else if (mesh) {
          liveDataRef.current = null;
          // Decode base64 little-endian [worldX, worldY, worldZ] -> Three.js [worldX, worldZ, -worldY].
          const posBytes = b64Bytes(mesh.positions);
          const colBytes = b64Bytes(mesh.colors);
          const view = new DataView(posBytes.buffer, posBytes.byteOffset, posBytes.byteLength);
          const vertCount = Math.floor(posBytes.byteLength / 12);
          positions = new Float32Array(vertCount * 3);
          for (let i = 0; i < vertCount; i++) {
            const wx = view.getFloat32(i * 12, true);
            const wy = view.getFloat32(i * 12 + 4, true);
            const wz = view.getFloat32(i * 12 + 8, true);
            positions[i * 3] = wx;
            positions[i * 3 + 1] = wz;
            positions[i * 3 + 2] = -wy;
          }
          colors = new Float32Array(colBytes.buffer, colBytes.byteOffset, Math.floor(colBytes.byteLength / 3)).slice();
          minX = mesh.minX;
          maxX = mesh.maxX;
          minY = mesh.minY;
          maxY = mesh.maxY;
          faceCount = mesh.faceCount;
        } else {
          return;
        }

        const scene = new T.Scene();
        scene.background = new T.Color(dark ? 0x0d1520 : 0x9ab6d0);

        const cx = (minX + maxX) / 2;
        const cy = (minY + maxY) / 2;
        const span = Math.max(maxX - minX, maxY - minY, 80);

        const camera = new T.PerspectiveCamera(44, w / h, 0.5, span * 12);
        const resetCamera = () => {
          camera.position.set(cx, span * 0.58, -cy + span * 0.62);
          if (controls) {
            controls.target.set(cx, 0, -cy);
            controls.update();
          } else {
            camera.lookAt(cx, 0, -cy);
          }
        };

        renderer = new T.WebGLRenderer({ antialias: true, powerPreference: "high-performance" });
        renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
        renderer.setSize(w, h);
        host.innerHTML = "";
        host.appendChild(renderer.domElement);

        const orbit = new OrbitControls(camera, renderer.domElement);
        orbit.enableDamping = true;
        orbit.dampingFactor = 0.08;
        orbit.maxPolarAngle = Math.PI * 0.485;
        orbit.minDistance = 12;
        orbit.maxDistance = span * 2.5;
        controls = orbit;
        resetCamRef.current = resetCamera;
        resetCamera();

        terrainGeo = new T.BufferGeometry();
        terrainGeo.setAttribute("position", new T.BufferAttribute(positions, 3));
        terrainGeo.setAttribute("color", new T.BufferAttribute(colors, 3, true));
        terrainGeo.computeBoundingSphere();
        terrainGeoRef.current = terrainGeo;

        terrainMat = new T.MeshBasicMaterial({
          vertexColors: true,
          side: T.DoubleSide,
          wireframe: wireframeRef.current,
        });
        terrainMatRef.current = terrainMat;

        const tMesh = new T.Mesh(terrainGeo, terrainMat);
        tMesh.scale.set(1, elevScaleRef.current, 1);
        terrainMeshRef.current = tMesh;
        scene.add(tMesh);

        // Brush ring helper on terrain (visible only for terrain tools).
        const ring = new T.Mesh(
          new T.RingGeometry(0.94, 1.0, 48),
          new T.MeshBasicMaterial({ color: 0xffffff, side: T.DoubleSide, transparent: true, opacity: 0.9 }),
        );
        ring.rotation.x = -Math.PI / 2;
        ring.visible = false;
        brushRingRef.current = ring;
        scene.add(ring);

        const overlayGroup = new T.Group();
        overlaysGroupRef.current = overlayGroup;
        scene.add(overlayGroup);
        setOverlayTick((t) => t + 1);

        const sampleZ = (wx: number, wy: number): number => {
          const live = liveDataRef.current;
          if (live) return sampleLive(live, wx, wy);
          return mesh ? sampleElevation(mesh, wx, wy) : 0;
        };

        // Raycaster for 3D pin picking, pin dragging, terrain hover and brush tools.
        const raycaster = new T.Raycaster();
        const ndc = new T.Vector2();
        let downX = 0;
        let downY = 0;
        let dragPinId: string | null = null;
        let dragMoved = false;
        let brushDown = false;
        let lastBrush = 0;
        const domEl = renderer.domElement;

        const updateNdc = (ev: PointerEvent): boolean => {
          const rect = domEl.getBoundingClientRect();
          if (rect.width <= 0 || rect.height <= 0) return false;
          ndc.x = ((ev.clientX - rect.left) / rect.width) * 2 - 1;
          ndc.y = -((ev.clientY - rect.top) / rect.height) * 2 + 1;
          return true;
        };

        const terrainHit = (ev: PointerEvent): { x: number; y: number; z: number } | null => {
          if (!updateNdc(ev)) return null;
          raycaster.setFromCamera(ndc, camera);
          if (!terrainMeshRef.current) return null;
          const tHits = raycaster.intersectObject(terrainMeshRef.current, false);
          if (tHits.length === 0) return null;
          const p = tHits[0]!.point;
          return { x: p.x, y: -p.z, z: p.y / Math.max(0.1, elevScaleRef.current) };
        };

        const placeRing = (hit: { x: number; y: number; z: number } | null) => {
          const r = brushRingRef.current;
          if (!r) return;
          if (!hit || !TERRAIN_TOOLS.has(toolRef.current)) {
            r.visible = false;
            return;
          }
          const radius = Math.max(0.5, brushRadiusRef.current);
          r.visible = true;
          r.scale.set(radius, radius, radius);
          r.position.set(hit.x, Math.max(0, hit.z) * elevScaleRef.current + 0.35, -hit.y);
        };

        const pickProjectPin = (ev: PointerEvent) => {
          if (toolRef.current !== "select") return null;
          if (!updateNdc(ev)) return null;
          raycaster.setFromCamera(ndc, camera);
          const hits = raycaster.intersectObjects(pickablePinsRef.current, false);
          if (hits.length === 0) return null;
          const ud = hits[0]!.object.userData as {
            pinSource?: "native" | "project";
            pinId?: string;
            pinEditable?: boolean;
          };
          if (ud.pinSource === "project" && ud.pinId && ud.pinEditable) {
            return { id: ud.pinId, hit: hits[0]! };
          }
          return null;
        };

        const onPointerDownCapture = (ev: PointerEvent) => {
          if (ev.button !== 0) return;
          if (TERRAIN_TOOLS.has(toolRef.current)) {
            const hit = terrainHit(ev);
            if (!hit) return;
            brushDown = true;
            downX = ev.clientX;
            downY = ev.clientY;
            orbit.enabled = false;
            domEl.style.cursor = "crosshair";
            try {
              domEl.setPointerCapture(ev.pointerId);
            } catch {
              /* ignore */
            }
            ev.stopPropagation();
            ev.preventDefault();
            placeRing(hit);
            setHoverInfo({ x: hit.x, y: hit.y, z: hit.z });
            onBrushDownRef.current?.(hit.x, hit.y, { shift: ev.shiftKey, alt: ev.altKey });
            return;
          }
          const pin = pickProjectPin(ev);
          if (!pin) return;
          // Capture phase: stops OrbitControls from starting a camera rotate.
          dragPinId = pin.id;
          dragMoved = false;
          downX = ev.clientX;
          downY = ev.clientY;
          orbit.enabled = false;
          domEl.style.cursor = "grabbing";
          try {
            domEl.setPointerCapture(ev.pointerId);
          } catch {
            /* ignore */
          }
          ev.stopPropagation();
          ev.preventDefault();
          setDragging(pin.id);
        };

        const onPointerDown = (ev: PointerEvent) => {
          downX = ev.clientX;
          downY = ev.clientY;
        };

        const onPointerMove = (ev: PointerEvent) => {
          if (brushDown) {
            const hit = terrainHit(ev);
            if (hit) {
              placeRing(hit);
              setHoverInfo({ x: hit.x, y: hit.y, z: hit.z });
              onHoverGroundRef.current?.(hit.x, hit.y, hit.z);
              const now = performance.now();
              if (now - lastBrush >= 16 || lastBrush === 0) {
                lastBrush = now;
                onBrushMoveRef.current?.(hit.x, hit.y, { shift: ev.shiftKey, alt: ev.altKey });
              }
            }
            return;
          }
          if (dragPinId) {
            if (!updateNdc(ev)) return;
            raycaster.setFromCamera(ndc, camera);
            if (terrainMeshRef.current) {
              const tHits = raycaster.intersectObject(terrainMeshRef.current, false);
              if (tHits.length > 0) {
                const p = tHits[0]!.point;
                const wx = p.x;
                const wy = -p.z;
                dragMoved = true;
                onMoveRef.current?.(dragPinId, wx, wy);
                const pin = projectPins.find((pp) => pp.id === dragPinId);
                setHoverInfo({
                  label: pin?.label ?? dragPinId,
                  iconLabel: pin?.iconLabel,
                  x: wx,
                  y: wy,
                  z: p.y / Math.max(0.1, elevScaleRef.current),
                });
              }
            }
            return;
          }
          if (ev.buttons !== 0 || !updateNdc(ev)) return;
          raycaster.setFromCamera(ndc, camera);
          if (TERRAIN_TOOLS.has(toolRef.current)) {
            const hit = terrainHit(ev);
            placeRing(hit);
            if (hit) {
              setHoverInfo({ x: hit.x, y: hit.y, z: hit.z });
              onHoverGroundRef.current?.(hit.x, hit.y, hit.z);
            } else {
              setHoverInfo(null);
            }
            return;
          }
          const pinHits = raycaster.intersectObjects(pickablePinsRef.current, false);
          if (pinHits.length > 0) {
            const hit = pinHits[0]!;
            const ud = hit.object.userData as {
              pinLabel?: string;
              iconLabel?: string;
              pinEditable?: boolean;
              worldX?: number;
              worldY?: number;
              worldZ?: number;
            };
            domEl.style.cursor = ud.pinEditable ? "grab" : "pointer";
            setHoverInfo({
              label: ud.pinLabel,
              iconLabel: ud.iconLabel,
              x: ud.worldX ?? hit.point.x,
              y: ud.worldY ?? -hit.point.z,
              z: ud.worldZ ?? hit.point.y / Math.max(0.1, elevScaleRef.current),
            });
            return;
          }
          domEl.style.cursor = "grab";
          if (terrainMeshRef.current) {
            const tHits = raycaster.intersectObject(terrainMeshRef.current, false);
            if (tHits.length > 0) {
              const p = tHits[0]!.point;
              const gx = p.x;
              const gy = -p.z;
              onGroundHoverRef.current?.(gx, gy);
              setHoverInfo({
                x: gx,
                y: gy,
                z: p.y / Math.max(0.1, elevScaleRef.current),
              });
              return;
            }
          }
          setHoverInfo(null);
        };

        const onPointerUp = (ev: PointerEvent) => {
          if (ev.button !== 0) return;
          if (brushDown) {
            brushDown = false;
            orbit.enabled = true;
            domEl.style.cursor = "grab";
            try {
              domEl.releasePointerCapture(ev.pointerId);
            } catch {
              /* ignore */
            }
            onBrushUpRef.current?.();
            return;
          }
          if (dragPinId) {
            const id = dragPinId;
            const moved = dragMoved;
            dragPinId = null;
            dragMoved = false;
            orbit.enabled = true;
            domEl.style.cursor = "grab";
            try {
              domEl.releasePointerCapture(ev.pointerId);
            } catch {
              /* ignore */
            }
            setDragging(null);
            if (moved) {
              onMoveEndRef.current?.(id);
            } else {
              onSelectProjectRef.current?.(id);
            }
            return;
          }
          if (Math.hypot(ev.clientX - downX, ev.clientY - downY) > 5) return;
          if (toolRef.current !== "select") return;
          if (!updateNdc(ev)) return;
          raycaster.setFromCamera(ndc, camera);
          const pinHits = raycaster.intersectObjects(pickablePinsRef.current, false);
          if (pinHits.length > 0) {
            const ud = pinHits[0]!.object.userData as {
              pinSource?: "native" | "project";
              pinId?: string;
            };
            if (ud.pinSource === "project" && ud.pinId) {
              onSelectProjectRef.current?.(ud.pinId);
            } else if (ud.pinSource === "native" && ud.pinId) {
              onSelectNativeRef.current?.(ud.pinId);
            }
          }
        };

        const onPointerLeave = () => {
          setHoverInfo(null);
          if (brushRingRef.current) brushRingRef.current.visible = false;
        };

        const onPointerCancel = (ev: PointerEvent) => {
          if (brushDown) {
            brushDown = false;
            orbit.enabled = true;
            domEl.style.cursor = "grab";
            try {
              domEl.releasePointerCapture(ev.pointerId);
            } catch {
              /* ignore */
            }
            onBrushUpRef.current?.();
            return;
          }
          if (dragPinId) {
            dragPinId = null;
            dragMoved = false;
            orbit.enabled = true;
            domEl.style.cursor = "grab";
            try {
              domEl.releasePointerCapture(ev.pointerId);
            } catch {
              /* ignore */
            }
            setDragging(null);
          }
        };

        domEl.addEventListener("pointerdown", onPointerDownCapture, true);
        domEl.addEventListener("pointerdown", onPointerDown);
        domEl.addEventListener("pointermove", onPointerMove);
        domEl.addEventListener("pointerup", onPointerUp);
        domEl.addEventListener("pointercancel", onPointerCancel);
        domEl.addEventListener("pointerleave", onPointerLeave);
        detachDomEvents = () => {
          domEl.removeEventListener("pointerdown", onPointerDownCapture, true);
          domEl.removeEventListener("pointerdown", onPointerDown);
          domEl.removeEventListener("pointermove", onPointerMove);
          domEl.removeEventListener("pointerup", onPointerUp);
          domEl.removeEventListener("pointercancel", onPointerCancel);
          domEl.removeEventListener("pointerleave", onPointerLeave);
        };
        // `sampleZ` and `faceCount` keep the live grid helper referenced for future overlays.
        void sampleZ;
        void faceCount;

        const onResize = () => {
          if (!renderer || !hostRef.current) return;
          const nw = Math.max(hostRef.current.clientWidth, 1);
          const nh = Math.max(hostRef.current.clientHeight, 1);
          camera.aspect = nw / nh;
          camera.updateProjectionMatrix();
          renderer.setSize(nw, nh);
        };
        ro = new ResizeObserver(onResize);
        ro.observe(host);

        const tick = () => {
          if (disposed) return;
          animId = requestAnimationFrame(tick);
          orbit.update();
          renderer?.render(scene, camera);
        };
        tick();
      })
      .catch((e) => {
        if (!disposed) setError(`3B sahne başlatılamadı: ${String(e)}`);
      });

    return () => {
      disposed = true;
      cancelAnimationFrame(animId);
      detachDomEvents?.();
      ro?.disconnect();
      controls?.dispose();
      terrainGeo?.dispose();
      terrainMat?.dispose();
      if (overlaysGroupRef.current) {
        overlaysGroupRef.current.traverse((obj) => {
          const m = obj as THREE.Mesh;
          m.geometry?.dispose?.();
          if (Array.isArray(m.material)) m.material.forEach((mat) => mat.dispose());
          else m.material?.dispose?.();
        });
        overlaysGroupRef.current.clear();
      }
      renderer?.dispose();
      if (host) host.innerHTML = "";
      terrainMeshRef.current = null;
      terrainMatRef.current = null;
      terrainGeoRef.current = null;
      overlaysGroupRef.current = null;
      brushRingRef.current = null;
      liveDataRef.current = null;
      resetCamRef.current = null;
      setDragging(null);
    };
    // Elevation/wireframe & overlays update incrementally in dedicated effects below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sceneKey, dark]);

  // Live update elevation exaggeration & wireframe without rebuilding geometry.
  useEffect(() => {
    if (terrainMeshRef.current) {
      terrainMeshRef.current.scale.set(1, elevScale, 1);
    }
    if (terrainMatRef.current) {
      terrainMatRef.current.wireframe = wireframe;
    }
  }, [elevScale, wireframe]);

  // Live terrain buffer updates on every brush step / paint / undo (same model object, new tick).
  useEffect(() => {
    const live = liveDataRef.current;
    if (!live || !liveModel) return;
    refreshThreeTerrain(live, liveModel, dark);
    const geo = terrainGeoRef.current;
    if (geo) {
      const pos = geo.getAttribute("position") as THREE.BufferAttribute;
      (pos.array as Float32Array).set(live.positions);
      pos.needsUpdate = true;
      const col = geo.getAttribute("color") as THREE.BufferAttribute;
      (col.array as Float32Array).set(live.colors);
      col.needsUpdate = true;
      geo.computeBoundingSphere();
    }
    setOverlayTick((t) => t + 1);
  }, [liveTick, liveModel, dark]);

  // Rebuild 3D pins (settlements + project parties) and draped 3D spatial zones/routes.
  useEffect(() => {
    const T = threeRef.current;
    const group = overlaysGroupRef.current;
    const live = liveDataRef.current;
    if (!T || !group || (!mesh && !live)) return;

    group.traverse((obj) => {
      const m = obj as THREE.Mesh;
      m.geometry?.dispose?.();
      if (Array.isArray(m.material)) m.material.forEach((mat) => mat.dispose());
      else m.material?.dispose?.();
    });
    group.clear();
    const pickable: THREE.Object3D[] = [];

    const sample = (wx: number, wy: number): number =>
      live ? sampleLive(live, wx, wy) : mesh ? sampleElevation(mesh, wx, wy) : 0;
    const elevAt = (wx: number, wy: number) => Math.max(0, sample(wx, wy)) * elevScale;
    const rawZAt = (wx: number, wy: number) => Math.max(0, sample(wx, wy));

    // 1. Native settlement markers (towns & castles)
    if (showBase && nativeParties.length > 0) {
      const townGeo = new T.ConeGeometry(1.1, 3.0, 6);
      const townMat = new T.MeshBasicMaterial({ color: 0xeab308 });
      const castleGeo = new T.BoxGeometry(1.2, 2.0, 1.2);
      const castleMat = new T.MeshBasicMaterial({ color: 0x94a3b8 });
      const villageGeo = new T.SphereGeometry(0.45, 6, 6);
      const villageMat = new T.MeshBasicMaterial({ color: 0x64748b });

      for (const p of nativeParties) {
        const rawZ = rawZAt(p.x, p.y);
        const y = rawZ * elevScale;
        let pin: THREE.Mesh | null = null;
        if (p.kind === "town") {
          pin = new T.Mesh(townGeo, townMat);
          pin.position.set(p.x, y + 1.6, -p.y);
        } else if (p.kind === "castle") {
          pin = new T.Mesh(castleGeo, castleMat);
          pin.position.set(p.x, y + 1.1, -p.y);
        } else if (!p.system) {
          pin = new T.Mesh(villageGeo, villageMat);
          pin.position.set(p.x, y + 0.5, -p.y);
        }
        if (pin) {
          pin.userData = {
            pinSource: "native",
            pinId: p.id,
            pinLabel: p.name || p.id,
            worldX: p.x,
            worldY: p.y,
            worldZ: rawZ,
          };
          group.add(pin);
          pickable.push(pin);
        }
      }
    }

    // 2. Project parties (icon-family glyph, colour, direction arrow, dirty dot)
    if (projectPins.length > 0) {
      const glyphGeo = (glyph: IconGlyph | undefined, selected: boolean) => {
        switch (glyph) {
          case "square":
            return new T.BoxGeometry(1.5, 2.2, 1.5);
          case "triangle":
            return new T.ConeGeometry(1.15, 2.7, 5);
          case "tent":
            return new T.ConeGeometry(1.25, 2.1, 4);
          case "star":
            return new T.OctahedronGeometry(1.25, 0);
          case "dot":
          default:
            return new T.OctahedronGeometry(selected ? 1.1 : 1.0, 0);
        }
      };
      for (const p of projectPins) {
        const rawZ = rawZAt(p.x, p.y);
        const y = rawZ * elevScale;
        const selected = Boolean(p.selected);
        const geo = glyphGeo(p.glyph, selected);
        const mat = new T.MeshBasicMaterial({ color: new T.Color(p.color || "#38bdf8") });
        const pin = new T.Mesh(geo, mat);
        const baseY = selected ? 2.89 : 2.2;
        pin.position.set(p.x, y + baseY, -p.y);
        if (selected) pin.scale.setScalar(1.3);
        pin.userData = {
          pinSource: "project",
          pinId: p.id,
          pinLabel: p.label || p.id,
          iconLabel: p.iconLabel,
          pinEditable: Boolean(p.editable),
          worldX: p.x,
          worldY: p.y,
          worldZ: rawZ,
        };
        group.add(pin);
        pickable.push(pin);

        if (p.dirty) {
          const dot = new T.Mesh(
            new T.SphereGeometry(0.35, 6, 6),
            new T.MeshBasicMaterial({ color: 0xf59e0b }),
          );
          dot.position.set(0.95, 1.3, 0);
          dot.userData = pin.userData;
          pin.add(dot);
        }

        // Direction arrow: 0° = north (+worldY -> -Z in Three.js), clockwise positive.
        const dirDeg = p.direction ?? 0;
        const rad = (dirDeg * Math.PI) / 180;
        const dirVec = new T.Vector3(Math.sin(rad), 0, -Math.cos(rad)).normalize();
        const len = selected ? 4.6 : 2.4;
        const arrow = new T.Mesh(
          new T.ConeGeometry(selected ? 0.38 : 0.26, selected ? 1.25 : 0.9, 6),
          new T.MeshBasicMaterial({ color: selected ? 0xffffff : new T.Color(p.color || "#38bdf8") }),
        );
        arrow.position.set(p.x + dirVec.x * len, y + baseY + 0.1, -p.y + dirVec.z * len);
        arrow.quaternion.setFromUnitVectors(new T.Vector3(0, 1, 0), dirVec);
        group.add(arrow);

        if (selected) {
          const ring = new T.Mesh(
            new T.TorusGeometry(2.1, 0.16, 6, 28),
            new T.MeshBasicMaterial({ color: 0xffffff }),
          );
          ring.rotation.x = Math.PI / 2;
          ring.position.set(p.x, y + 0.25, -p.y);
          group.add(ring);
        }
      }
    }
    pickablePinsRef.current = pickable;

    // 3. Spatial zones & patrol routes draped cleanly over the 3D heightfield
    if (showZones && zones.length > 0) {
      for (const z of zones) {
        const color = new T.Color(z.color || "#ef4444");
        const lineMat = new T.LineBasicMaterial({ color });
        if (z.kind === "circle" && z.points.length >= 1) {
          const [cx, cy] = z.points[0]!;
          const segs = 40;
          const pts: THREE.Vector3[] = [];
          for (let i = 0; i <= segs; i++) {
            const ang = (i / segs) * Math.PI * 2;
            const px = cx + Math.cos(ang) * z.radius;
            const py = cy + Math.sin(ang) * z.radius;
            pts.push(new T.Vector3(px, elevAt(px, py) + 1.2, -py));
          }
          const geo = new T.BufferGeometry().setFromPoints(pts);
          group.add(new T.Line(geo, lineMat));
        } else if (z.points.length >= 2) {
          const pts: THREE.Vector3[] = z.points.map(
            ([px, py]) => new T.Vector3(px, elevAt(px, py) + 1.2, -py),
          );
          if (z.kind === "polygon" || (z.kind === "route" && z.looping)) {
            pts.push(pts[0]!.clone());
          }
          const geo = new T.BufferGeometry().setFromPoints(pts);
          group.add(new T.Line(geo, lineMat));

          const postGeo = new T.SphereGeometry(0.6, 8, 8);
          const postMat = new T.MeshBasicMaterial({ color });
          for (const [px, py] of z.points) {
            const post = new T.Mesh(postGeo, postMat);
            post.position.set(px, elevAt(px, py) + 1.2, -py);
            group.add(post);
          }
        }
      }
    }
    // `projectPins` is part of the dependency list below; keep TS from pruning the param.
  }, [mesh, elevScale, nativeParties, projectPins, zones, showBase, showZones, overlayTick, liveModel]);

  const loadingNow = loading && !liveModel && !mesh;

  return (
    <div style={{ position: "absolute", inset: 0, overflow: "hidden" }}>
      <div
        ref={hostRef}
        onDoubleClick={() => resetCamRef.current?.()}
        style={{ width: "100%", height: "100%", cursor: dragging ? "grabbing" : tool && TERRAIN_TOOLS.has(tool) ? "crosshair" : "grab" }}
      />

      {loadingNow && (
        <div
          style={{
            ...hudStyle,
            position: "absolute",
            top: "50%",
            left: "50%",
            transform: "translate(-50%, -50%)",
            padding: "8px 14px",
            fontSize: "var(--fs-md)",
            color: "var(--text)",
          }}
        >
          3B Kalradya arazi ağı yükleniyor…
        </div>
      )}

      {error && !loading && !liveModel && (
        <div
          className="uw-banner uw-banner-error"
          style={{
            position: "absolute",
            top: "50%",
            left: "50%",
            transform: "translate(-50%, -50%)",
            maxWidth: 420,
          }}
        >
          {error}
        </div>
      )}

      {/* Bottom-left 3D terrain controls */}
      <div
        style={{
          ...hudStyle,
          position: "absolute",
          bottom: 10,
          left: 10,
          display: "flex",
          alignItems: "center",
          gap: 10,
          padding: "5px 10px",
          fontSize: "var(--fs-sm)",
          color: "var(--muted)",
        }}
      >
        <label style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
          Yükseklik
          <input
            type="range"
            min={0.5}
            max={4.0}
            step={0.1}
            value={elevScale}
            onChange={(e) => setElevScale(Number.parseFloat(e.target.value))}
            style={{ width: 84 }}
          />
          <span className="mono" style={{ minWidth: 28, color: "var(--text)" }}>
            {elevScale.toFixed(1)}×
          </span>
        </label>
        <button
          type="button"
          className={`uw-pill ${wireframe ? "active" : ""}`}
          aria-pressed={wireframe}
          onClick={() => {
            const next = !wireframe;
            if (onWireframeChange) onWireframeChange(next);
            else setWireframeLocal(next);
          }}
          title="Tel kafes (W) — 2B ve 3B ortak"
          style={{ height: 22, fontSize: "var(--fs-sm)" }}
        >
          Tel Kafes
        </button>
        <button
          type="button"
          className="uw-btn uw-btn-sm"
          onClick={() => resetCamRef.current?.()}
          title="Kamerayı sıfırla (veya çift tık)"
        >
          <RotateCcw size={11} /> Sıfırla
        </button>
        {hoverInfo ? (
          <span className="mono" style={{ fontSize: "var(--fs-sm)", color: "var(--text-strong)" }}>
            {hoverInfo.label ? `${hoverInfo.label}${hoverInfo.iconLabel ? ` · ${hoverInfo.iconLabel}` : ""} · ` : ""}
            {dragging ? "taşınıyor " : ""}
            ({hoverInfo.x.toFixed(1)}, {hoverInfo.y.toFixed(1)}, z={hoverInfo.z.toFixed(1)})
          </span>
        ) : liveDataRef.current ? (
          <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
            {liveDataRef.current.faceCount.toLocaleString("tr-TR")} üçgen · Düzenlenebilir oturum · Sol: Döndür / Araç · Sağ: Kaydır · Tekerlek: Yakınlaştır
          </span>
        ) : mesh ? (
          <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--faint)" }}>
            {mesh.faceCount.toLocaleString("tr-TR")} üçgen · Sol: Döndür / Seç · Seçili iğneyi sürükle: Taşı · Sağ: Kaydır · Tekerlek: Yakınlaştır
          </span>
        ) : null}
      </div>
    </div>
  );
}
