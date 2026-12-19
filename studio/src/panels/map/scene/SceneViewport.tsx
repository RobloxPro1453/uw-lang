// Pure read-only Scene viewport (three.js, no Tauri/file access here).
// Renders terrain grids (elevation f32 or flat reference), texture/color
// tint (hypothetical, labelled in the UI), AI mesh overlay, water plane,
// object markers and resolved BRF base-frame meshes. Input follows the
// "Edit Mode uyumlu" defaults: left-drag orbit, middle-drag pan, wheel zoom,
// WASD + C/E movement, F focus, R reset. Selection is screen-space picking
// (works for instanced markers and tens of thousands of objects).

import {
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
} from "react";
import type * as THREE from "three";
import type { OrbitControls } from "three/addons/controls/OrbitControls.js";
import type { SceneOpenResult, ScenePreviewResult } from "../../../api";
import {
  b64Bytes,
  buildMesh,
  decodeF32,
  decodeU32,
  loadThree,
  type ThreeModule,
} from "../../../lib/brfThree";
import type { SceneMeshResolver } from "./sceneMeshResolver";
import type { SceneTool } from "./transform";
import type { TerrainBrushMode } from "./terrainBrush";

export type WeatherPreset = "clear" | "cloudy" | "rain" | "snow" | "fog" | "storm";

export interface SceneWeather {
  preset: WeatherPreset;
  /** Precipitation density 0..1. */
  density: number;
  /** Fog amount 0..1. */
  fog: number;
  /** Light strength 0..1. */
  light: number;
  /** Cloud cover 0..1. */
  clouds: number;
  /** Wind direction in degrees (0..360). */
  windDir: number;
  /** Day time 0..1 (sun height/azimuth). */
  timeOfDay: number;
}

/** Terrain brush pointer configuration (S19c). Only active when the parent
 * has verified capabilities + an editable layer; otherwise right-drag falls
 * back to object picking. */
export interface ViewportBrushConfig {
  layerSpec: number;
  mode: TerrainBrushMode;
  radius: number;
  hardness: number;
}

export type ViewPreset = "persp" | "+x" | "-x" | "+y" | "-y" | "+z" | "-z";

export interface SceneViewportHandle {
  focusObject(index: number | null): void;
  setView(preset: ViewPreset): void;
  frameAll(): void;
}

export interface MeshLoadReport {
  /** Unique mesh names requested for this scene. */
  total: number;
  resolved: number;
  failed: number;
  /** Objects drawn as markers (no mesh, unresolved, or beyond limits). */
  markerObjects: number;
}

interface Props {
  open: SceneOpenResult;
  preview: ScenePreviewResult;
  selectedIndex: number | null;
  onSelect: (index: number | null, additive?: boolean) => void;
  /** S19b: all selected uids (primary included) for tool drags. */
  selectedIds?: number[];
  tool?: SceneTool;
  /** S19b: live drag preview (cumulative SCO delta from drag start). */
  onTransformPreview?: (ids: number[], delta: [number, number, number]) => void;
  /** S19b: drag released; commit one semantic op with the final delta. */
  onTransformCommit?: (ids: number[], delta: [number, number, number]) => void;
  onRotateCommit?: (ids: number[], axis: "x" | "y" | "z", degrees: number) => void;
  onScaleCommit?: (ids: number[], factor: number) => void;
  showAi: boolean;
  showGrid: boolean;
  showWater: boolean;
  weather: SceneWeather;
  /** Show only this terrain layer spec (undefined/null = all enabled layers). */
  terrainLayerFilter?: number | null;
  /** S19c terrain brush (null = no active brush). */
  brush?: ViewportBrushConfig | null;
  onBrushStart?: (mode: TerrainBrushMode) => void;
  onBrushMove?: (samples: Array<[number, number]>) => void;
  onBrushCommit?: (samples: Array<[number, number]>, mode: TerrainBrushMode) => void;
  onBrushCancel?: () => void;
  hideOverlay?: boolean;
  /** Interior `mesh_name` from the scene record (drawn at identity when resolved). */
  interiorMeshName?: string | null;
  /** Water plane height in SCO units, if the scene record has a usable value. */
  waterLevelZ?: number | null;
  resolver?: SceneMeshResolver | null;
  onMeshReport?: (report: MeshLoadReport) => void;
  /** S19d: selected AI vertex indices (highlighted orange in AI overlay). */
  aiSelected?: number[];
}

/** S19d BRF texture expansion: attaches the decoded texture to a built mesh.
 * Failure keeps the plain vertex-colour material (placeholder behaviour). */
async function attachBrfTexture(
  THREE: ThreeModule,
  built: THREE.Mesh,
  texturePath: string | null | undefined,
  res: SceneMeshResolver,
): Promise<void> {
  if (!texturePath || !res.texture) return;
  try {
    const dataUrl = await res.texture(texturePath);
    if (!dataUrl) return;
    const loader = new THREE.TextureLoader();
    const tex = await loader.loadAsync(dataUrl);
    tex.flipY = true;
    const colorSpace = (THREE as unknown as { SRGBColorSpace?: unknown }).SRGBColorSpace;
    if (colorSpace !== undefined) {
      (tex as unknown as { colorSpace?: unknown }).colorSpace = colorSpace;
    }
    const material = built.material as THREE.MeshStandardMaterial | undefined;
    if (material && "map" in material) {
      material.map = tex;
      material.needsUpdate = true;
    }
  } catch {
    /* texture failure keeps the untextured material */
  }
}

const MAX_TERRAIN_PREVIEW_CELLS = 1_500_000;

const TEXTURE_PALETTE: Record<number, [number, number, number]> = {
  0: [0.48, 0.5, 0.53], // gray_stone
  1: [0.54, 0.45, 0.34], // brown_stone
  2: [0.37, 0.56, 0.29], // turf
  3: [0.66, 0.6, 0.36], // steppe
  4: [0.9, 0.93, 0.95], // snow
  5: [0.48, 0.36, 0.26], // earth
  6: [0.82, 0.69, 0.43], // desert
  7: [0.25, 0.42, 0.24], // forest
  8: [0.57, 0.57, 0.57], // pebbles
  9: [0.6, 0.54, 0.45], // village
  10: [0.72, 0.63, 0.48], // path
};

function matrixFromSco(
  THREE: ThreeModule,
  pos: readonly number[],
  matrix: readonly number[],
  scale: readonly number[],
): THREE.Matrix4 {
  const m = new THREE.Matrix4();
  const r = (i: number) => (Number.isFinite(matrix[i]) ? matrix[i]! : i % 4 === 0 ? 1 : 0);
  const s = (i: number) => (Number.isFinite(scale[i]) ? scale[i]! : 1);
  const p = (i: number) => (Number.isFinite(pos[i]) ? pos[i]! : 0);
  m.set(
    r(0) * s(0), r(1) * s(1), r(2) * s(2), p(0),
    r(3) * s(0), r(4) * s(1), r(5) * s(2), p(1),
    r(6) * s(0), r(7) * s(1), r(8) * s(2), p(2),
    0, 0, 0, 1,
  );
  return m;
}

function disposeGroup(group: THREE.Object3D | null): void {
  if (!group) return;
  group.traverse((obj) => {
    const anyObj = obj as unknown as {
      geometry?: { dispose?: () => void };
      material?: { dispose?: () => void } | Array<{ dispose?: () => void }>;
    };
    anyObj.geometry?.dispose?.();
    const mat = anyObj.material;
    if (Array.isArray(mat)) {
      for (const m of mat) m.dispose?.();
    } else {
      mat?.dispose?.();
    }
  });
  while (group.children.length > 0) group.remove(group.children[0]);
}

function buildGrid(
  THREE: ThreeModule,
  minX: number,
  maxX: number,
  minY: number,
  maxY: number,
): THREE.Group {
  const group = new THREE.Group();
  group.name = "scene_grid";
  const span = Math.max(maxX - minX, maxY - minY, 1);
  const step = span > 400 ? 20 : span > 120 ? 5 : 1;
  const x0 = Math.floor(minX / step) * step;
  const x1 = Math.ceil(maxX / step) * step;
  const y0 = Math.floor(minY / step) * step;
  const y1 = Math.ceil(maxY / step) * step;
  const positions: number[] = [];
  for (let x = x0; x <= x1 + 1e-6; x += step) {
    positions.push(x, y0, 0, x, y1, 0);
  }
  for (let y = y0; y <= y1 + 1e-6; y += step) {
    positions.push(x0, y, 0, x1, y, 0);
  }
  const geom = new THREE.BufferGeometry();
  geom.setAttribute("position", new THREE.BufferAttribute(new Float32Array(positions), 3));
  const mat = new THREE.LineBasicMaterial({ color: 0x55606d, transparent: true, opacity: 0.45 });
  group.add(new THREE.LineSegments(geom, mat));

  // Origin axes (SCO: X red, Y green, Z blue).
  const axisLen = Math.max(step * 2, span * 0.06);
  const axes = new THREE.BufferGeometry();
  axes.setAttribute(
    "position",
    new THREE.BufferAttribute(
      new Float32Array([
        0, 0, 0.02, axisLen, 0, 0.02,
        0, 0, 0.02, 0, axisLen, 0.02,
        0, 0, 0.02, 0, 0, axisLen,
      ]),
      3,
    ),
  );
  axes.setAttribute(
    "color",
    new THREE.BufferAttribute(
      new Float32Array([
        1, 0.32, 0.32, 1, 0.32, 0.32,
        0.35, 0.9, 0.4, 0.35, 0.9, 0.4,
        0.35, 0.55, 1, 0.35, 0.55, 1,
      ]),
      3,
    ),
  );
  const axisMat = new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: 0.85 });
  group.add(new THREE.LineSegments(axes, axisMat));
  return group;
}

function clamp01(v: number): number {
  const n = Number.isFinite(v) ? v : 0;
  return Math.min(1, Math.max(0, n));
}

function mixHex(a: number, b: number, t: number): number {
  const k = clamp01(t);
  const ar = (a >> 16) & 0xff;
  const ag = (a >> 8) & 0xff;
  const ab = a & 0xff;
  const br = (b >> 16) & 0xff;
  const bg = (b >> 8) & 0xff;
  const bb = b & 0xff;
  const r = Math.round(ar + (br - ar) * k);
  const g = Math.round(ag + (bg - ag) * k);
  const bl = Math.round(ab + (bb - ab) * k);
  return (r << 16) | (g << 8) | bl;
}

function weatherLook(w: SceneWeather): {
  bg: number;
  fog: number;
  sun: number;
  hemi: number;
  ambient: number;
  sunColor: number;
  sunPos: [number, number, number];
} {
  const base = {
    clear: { bg: 0x34414f, fog: 0.0, sun: 2.1, hemi: 1.1, sunColor: 0xfff1dc },
    cloudy: { bg: 0x4a515c, fog: 0.008, sun: 1.3, hemi: 1.15, sunColor: 0xe0e7ee },
    rain: { bg: 0x303844, fog: 0.016, sun: 0.8, hemi: 0.95, sunColor: 0xc9d4e0 },
    snow: { bg: 0x7f8b99, fog: 0.02, sun: 1.1, hemi: 1.2, sunColor: 0xeef4ff },
    fog: { bg: 0x6a7078, fog: 0.032, sun: 0.9, hemi: 1.05, sunColor: 0xe3e6ea },
    storm: { bg: 0x1e232b, fog: 0.024, sun: 0.55, hemi: 0.8, sunColor: 0xb9c4d4 },
  }[w.preset];
  const time = clamp01(w.timeOfDay);
  const density = clamp01(w.density);
  const fogAmt = clamp01(w.fog);
  const clouds = clamp01(w.clouds);
  const lightAmt = 0.35 + 0.9 * clamp01(w.light);
  const day = 0.35 + 0.65 * Math.sin(Math.PI * time);
  const bg = mixHex(base.bg, 0x171b21, clouds * 0.35 + density * 0.12);
  const elevation = Math.max(0.12, Math.sin(Math.PI * Math.min(1, Math.max(0.04, time))) * 1.15);
  const azimuth = ((Number.isFinite(w.windDir) ? w.windDir : 0) + (time - 0.5) * 160) * (Math.PI / 180);
  return {
    bg,
    fog: base.fog + density * 0.025 + fogAmt * 0.045,
    sun: base.sun * day * lightAmt * (1 - 0.4 * clouds),
    hemi: base.hemi * (0.55 + 0.45 * day) * lightAmt,
    ambient: (0.14 + 0.24 * time) * lightAmt,
    sunColor: base.sunColor,
    sunPos: [
      Math.cos(azimuth) * Math.cos(elevation) * 120,
      Math.sin(elevation) * 120,
      Math.sin(azimuth) * Math.cos(elevation) * 120,
    ],
  };
}

const SceneViewport = forwardRef<SceneViewportHandle, Props>(function SceneViewport(
  {
    open,
    preview,
    selectedIndex,
    onSelect,
    selectedIds,
    tool,
    onTransformPreview,
    onTransformCommit,
    onRotateCommit,
    onScaleCommit,
    showAi,
    showGrid,
    showWater,
    weather,
    terrainLayerFilter,
    brush,
    onBrushStart,
    onBrushMove,
    onBrushCommit,
    onBrushCancel,
    hideOverlay,
    interiorMeshName,
    waterLevelZ,
    resolver,
    onMeshReport,
    aiSelected,
  },
  ref,
) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const threeRef = useRef<ThreeModule | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const contentRef = useRef<THREE.Group | null>(null);
  const highlightRef = useRef<THREE.Group | null>(null);
  const aiGroupRef = useRef<THREE.Group | null>(null);
  const gridGroupRef = useRef<THREE.Group | null>(null);
  const waterGroupRef = useRef<THREE.Group | null>(null);
  const terrainBuiltRef = useRef(false);
  const terrainMeshRef = useRef<THREE.Mesh | null>(null);
  const scoRootRef = useRef<THREE.Group | null>(null);
  const brushHelperRef = useRef<{
    group: THREE.Group;
    outer: THREE.LineLoop;
    inner: THREE.LineLoop;
  } | null>(null);
  const weatherFxRef = useRef<THREE.Group | null>(null);
  const weatherAnimRef = useRef<{
    positions: Float32Array;
    points: THREE.Points;
    kind: "rain" | "snow";
    fall: number;
    driftX: number;
    driftZ: number;
    minY: number;
    height: number;
    minX: number;
    spanX: number;
    minZ: number;
    spanZ: number;
    geometry: THREE.BufferGeometry;
  } | null>(null);
  const lightsRef = useRef<{
    hemi: THREE.HemisphereLight;
    sun: THREE.DirectionalLight;
    ambient: THREE.AmbientLight;
  } | null>(null);
  const contentGenRef = useRef(0);
  const fittedDocRef = useRef<string | null>(null);
  const previewRef = useRef(preview);
  previewRef.current = preview;
  const onSelectRef = useRef(onSelect);
  onSelectRef.current = onSelect;
  const selectedIdsRef = useRef<number[]>(selectedIds ?? []);
  selectedIdsRef.current = selectedIds ?? [];
  const toolRef = useRef<SceneTool>(tool ?? "select");
  toolRef.current = tool ?? "select";
  const onTransformPreviewRef = useRef(onTransformPreview);
  onTransformPreviewRef.current = onTransformPreview;
  const onTransformCommitRef = useRef(onTransformCommit);
  onTransformCommitRef.current = onTransformCommit;
  const onRotateCommitRef = useRef(onRotateCommit);
  onRotateCommitRef.current = onRotateCommit;
  const onScaleCommitRef = useRef(onScaleCommit);
  onScaleCommitRef.current = onScaleCommit;
  const resolverRef = useRef(resolver);
  resolverRef.current = resolver;
  const onMeshReportRef = useRef(onMeshReport);
  onMeshReportRef.current = onMeshReport;
  const brushRef = useRef<ViewportBrushConfig | null>(brush ?? null);
  brushRef.current = brush ?? null;
  const onBrushStartRef = useRef(onBrushStart);
  onBrushStartRef.current = onBrushStart;
  const onBrushMoveRef = useRef(onBrushMove);
  onBrushMoveRef.current = onBrushMove;
  const onBrushCommitRef = useRef(onBrushCommit);
  onBrushCommitRef.current = onBrushCommit;
  const onBrushCancelRef = useRef(onBrushCancel);
  onBrushCancelRef.current = onBrushCancel;
  const cancelBrushRef = useRef<(() => boolean) | null>(null);
  const showAiRef = useRef(showAi);
  showAiRef.current = showAi;
  const showGridRef = useRef(showGrid);
  showGridRef.current = showGrid;
  const showWaterRef = useRef(showWater);
  showWaterRef.current = showWater;

  const [ready, setReady] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [meshInfo, setMeshInfo] = useState<MeshLoadReport | null>(null);

  const frameAll = useCallback(() => {
    const THREE = threeRef.current;
    const camera = cameraRef.current;
    const controls = controlsRef.current;
    const p = previewRef.current;
    if (!THREE || !camera || !controls) return;
    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;
    let minZ = Infinity;
    let maxZ = -Infinity;
    const include = (x: number, y: number, z: number) => {
      if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(z)) return;
      minX = Math.min(minX, x);
      maxX = Math.max(maxX, x);
      minY = Math.min(minY, y);
      maxY = Math.max(maxY, y);
      minZ = Math.min(minZ, z);
      maxZ = Math.max(maxZ, z);
    };
    if (p.terrain && p.terrain.width > 1 && p.terrain.height > 1) {
      include(0, 0, 0);
      include(p.terrain.width - 1, p.terrain.height - 1, 0);
    }
    if (p.bounds) {
      const { min, max } = p.bounds;
      include(min[0], min[1], min[2]);
      include(max[0], max[1], max[2]);
    }
    for (const o of p.objects) include(o.pos[0], o.pos[1], o.pos[2]);
    if (!Number.isFinite(minX)) {
      minX = -20;
      maxX = 20;
      minY = -20;
      maxY = 20;
      minZ = 0;
      maxZ = 2;
    }
    const cx = (minX + maxX) / 2;
    const cy = (minY + maxY) / 2;
    const cz = (minZ + maxZ) / 2;
    const span = Math.max(maxX - minX, maxY - minY, 12);
    const radius = span * 0.55;
    const target = new THREE.Vector3(cx, cz, -cy);
    const theta = 0.78;
    const phi = 1.02;
    const dist = radius * 2.1;
    controls.target.copy(target);
    camera.position.set(
      target.x + dist * Math.sin(phi) * Math.sin(theta),
      target.y + dist * Math.cos(phi),
      target.z + dist * Math.sin(phi) * Math.cos(theta),
    );
    camera.near = Math.max(0.05, radius / 500);
    camera.far = Math.max(2000, radius * 200);
    camera.updateProjectionMatrix();
    controls.update();
  }, []);

  const focusObject = useCallback((index: number | null) => {
    const THREE = threeRef.current;
    const camera = cameraRef.current;
    const controls = controlsRef.current;
    if (!THREE || !camera || !controls) return;
    if (index === null) {
      frameAll();
      return;
    }
    const obj = previewRef.current.objects.find((o) => o.index === index);
    if (!obj) return;
    const [x, y, z] = obj.pos;
    if (![x, y, z].every(Number.isFinite)) return;
    const world = new THREE.Vector3(x, z, -y);
    const offset = camera.position.clone().sub(controls.target);
    const len = offset.length();
    const maxLen = Math.max(8, len * 0.9);
    if (len > maxLen) offset.setLength(maxLen);
    if (len < 1.5) offset.setLength(1.5);
    controls.target.copy(world);
    camera.position.copy(world).add(offset);
    controls.update();
  }, [frameAll]);

  const setView = useCallback((preset: ViewPreset) => {
    const THREE = threeRef.current;
    const camera = cameraRef.current;
    const controls = controlsRef.current;
    if (!THREE || !camera || !controls) return;
    const dist = Math.max(2, camera.position.distanceTo(controls.target));
    const target = controls.target;
    const dirs: Record<ViewPreset, [number, number, number]> = {
      persp: [Math.sin(1.02) * Math.sin(0.78), Math.cos(1.02), Math.sin(1.02) * Math.cos(0.78)],
      "+x": [1, 0.12, 0.001],
      "-x": [-1, 0.12, 0.001],
      "+y": [0.001, 0.12, -1],
      "-y": [0.001, 0.12, 1],
      "+z": [0.001, 1, 0.001],
      "-z": [0.001, -1, 0.001],
    };
    const d = dirs[preset];
    const v = new THREE.Vector3(d[0], d[1], d[2]).normalize().multiplyScalar(dist);
    camera.position.copy(target).add(v);
    camera.up.set(0, 1, 0);
    controls.update();
  }, []);

  useImperativeHandle(ref, () => ({ focusObject, setView, frameAll }), [focusObject, setView, frameAll]);

  // Mount: renderer, scene, camera, lights, OrbitControls, render loop.
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    let cancelled = false;
    let cleanup: (() => void) | null = null;
    setError(null);
    loadThree()
      .then(({ THREE, OrbitControls }) => {
        if (cancelled || !hostRef.current) return;
        let renderer: THREE.WebGLRenderer;
        try {
          renderer = new THREE.WebGLRenderer({ antialias: true });
        } catch (e: unknown) {
          setError(
            `WebGL başlatılamadı (${e instanceof Error ? e.message : String(e)}). Oyunda Edit Mode'u kullanın.`,
          );
          return;
        }
        renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
        renderer.outputColorSpace = THREE.SRGBColorSpace;
        renderer.domElement.style.display = "block";
        renderer.domElement.style.width = "100%";
        renderer.domElement.style.height = "100%";
        renderer.domElement.style.outline = "none";
        host.appendChild(renderer.domElement);

        const scene = new THREE.Scene();
        scene.background = new THREE.Color(0x23262d);

        const camera = new THREE.PerspectiveCamera(50, 1, 0.05, 5000);
        camera.position.set(12, 10, 14);

        const hemi = new THREE.HemisphereLight(0xffffff, 0x3a3f4a, 1.1);
        const sun = new THREE.DirectionalLight(0xffffff, 2.0);
        sun.position.set(60, 120, 45);
        const ambient = new THREE.AmbientLight(0xffffff, 0.25);
        scene.add(hemi, sun, ambient);

        // SCO Z-up -> three.js Y-up (same convention as BrfMeshScene).
        const scoRoot = new THREE.Group();
        scoRoot.rotation.x = -Math.PI / 2;
        scene.add(scoRoot);
        const content = new THREE.Group();
        content.name = "scene_content";
        scoRoot.add(content);
        const highlight = new THREE.Group();
        highlight.name = "scene_highlight";
        scoRoot.add(highlight);
        scoRootRef.current = scoRoot;

        // Brush cursor rings (outer = radius, inner = radius * hardness), in SCO
        // local space (Z up) so they stick to the sampled terrain height.
        const ringPts: THREE.Vector3[] = [];
        for (let i = 0; i < 64; i += 1) {
          const a = (i / 64) * Math.PI * 2;
          ringPts.push(new THREE.Vector3(Math.cos(a), Math.sin(a), 0));
        }
        const ringGeom = new THREE.BufferGeometry().setFromPoints(ringPts);
        const outerRing = new THREE.LineLoop(
          ringGeom,
          new THREE.LineBasicMaterial({
            color: 0x4fc3f7,
            transparent: true,
            opacity: 0.95,
            depthTest: false,
          }),
        );
        const innerRing = new THREE.LineLoop(
          ringGeom.clone(),
          new THREE.LineBasicMaterial({
            color: 0xffd54f,
            transparent: true,
            opacity: 0.9,
            depthTest: false,
          }),
        );
        outerRing.renderOrder = 1000;
        innerRing.renderOrder = 1001;
        const brushHelper = new THREE.Group();
        brushHelper.name = "brush_ring";
        brushHelper.visible = false;
        brushHelper.add(outerRing, innerRing);
        scoRoot.add(brushHelper);
        brushHelperRef.current = { group: brushHelper, outer: outerRing, inner: innerRing };

        // Weather particle layer (visual only; never written to the SCO).
        const weatherFx = new THREE.Group();
        weatherFx.name = "weather_fx";
        scene.add(weatherFx);
        weatherFxRef.current = weatherFx;

        const controls = new OrbitControls(camera, renderer.domElement);
        controls.enableDamping = true;
        controls.dampingFactor = 0.08;
        controls.screenSpacePanning = true;
        // Edit Mode compatible mouse defaults: left drag orbit, middle drag pan.
        controls.mouseButtons = {
          LEFT: THREE.MOUSE.ROTATE,
          MIDDLE: THREE.MOUSE.PAN,
          RIGHT: null,
        };

        threeRef.current = THREE;
        rendererRef.current = renderer;
        sceneRef.current = scene;
        cameraRef.current = camera;
        controlsRef.current = controls;
        contentRef.current = content;
        highlightRef.current = highlight;
        lightsRef.current = { hemi, sun, ambient };

        const applySize = () => {
          const w = host.clientWidth || 640;
          const h = host.clientHeight || 420;
          renderer.setSize(w, h, false);
          camera.aspect = w / Math.max(1, h);
          camera.updateProjectionMatrix();
        };
        applySize();
        const resizeObs = new ResizeObserver(applySize);
        resizeObs.observe(host);

        let raf = 0;
        let lastFrame = performance.now();
        const loop = () => {
          raf = requestAnimationFrame(loop);
          const now = performance.now();
          const dt = Math.min(0.05, Math.max(0, (now - lastFrame) / 1000));
          lastFrame = now;
          const anim = weatherAnimRef.current;
          if (anim && dt > 0) {
            const { positions, minY, height, minX, spanX, minZ, spanZ } = anim;
            for (let i = 0; i < anim.points.geometry.getAttribute("position").count; i += 1) {
              const iy = i * 3 + 1;
              positions[iy] = positions[iy]! - anim.fall * dt;
              positions[i * 3] = positions[i * 3]! + anim.driftX * dt;
              positions[i * 3 + 2] = positions[i * 3 + 2]! + anim.driftZ * dt;
              if (positions[iy]! < minY) {
                positions[iy] = minY + height;
                positions[i * 3] = minX + ((positions[i * 3]! - minX + spanX) % Math.max(1, spanX) + Math.max(1, spanX)) % Math.max(1, spanX);
                positions[i * 3 + 2] = minZ + ((positions[i * 3 + 2]! - minZ + spanZ) % Math.max(1, spanZ) + Math.max(1, spanZ)) % Math.max(1, spanZ);
              }
            }
            anim.geometry.getAttribute("position").needsUpdate = true;
          }
          controls.update();
          renderer.render(scene, camera);
        };
        loop();

        // Click / right-click picking in screen space (Ctrl adds to selection).
        let down: { x: number; y: number; button: number } | null = null;
        type ToolDrag = {
          tool: SceneTool;
          ids: number[];
          startX: number;
          startY: number;
          plane?: THREE.Plane;
          startHit?: THREE.Vector3;
          lastDelta: [number, number, number];
          moved: boolean;
        };
        let toolDrag: ToolDrag | null = null;
        type BrushDrag = {
          samples: Array<[number, number]>;
          last: [number, number];
          mode: TerrainBrushMode;
          lastPreview: number;
        };
        let brushDrag: BrushDrag | null = null;
        const raycaster = new THREE.Raycaster();
        const pointerNdc = new THREE.Vector2();
        const hitAt = (clientX: number, clientY: number, plane: THREE.Plane): THREE.Vector3 | null => {
          const rect = renderer.domElement.getBoundingClientRect();
          if (rect.width <= 0 || rect.height <= 0) return null;
          pointerNdc.set(
            ((clientX - rect.left) / rect.width) * 2 - 1,
            -((clientY - rect.top) / rect.height) * 2 + 1,
          );
          raycaster.setFromCamera(pointerNdc, camera);
          const out = new THREE.Vector3();
          return raycaster.ray.intersectPlane(plane, out) ? out : null;
        };
        const pointerToTerrain = (clientX: number, clientY: number): THREE.Vector3 | null => {
          const rect = renderer.domElement.getBoundingClientRect();
          if (rect.width <= 0 || rect.height <= 0) return null;
          pointerNdc.set(
            ((clientX - rect.left) / rect.width) * 2 - 1,
            -((clientY - rect.top) / rect.height) * 2 + 1,
          );
          raycaster.setFromCamera(pointerNdc, camera);
          const root = scoRootRef.current;
          const mesh = terrainMeshRef.current;
          if (mesh) {
            const hits = raycaster.intersectObject(mesh, false);
            const first = hits[0];
            if (first) {
              return root ? root.worldToLocal(first.point.clone()) : first.point.clone();
            }
          }
          const plane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
          const hit = new THREE.Vector3();
          if (!raycaster.ray.intersectPlane(plane, hit)) return null;
          return root ? root.worldToLocal(hit.clone()) : hit;
        };
        const updateBrushRing = (
          point: THREE.Vector3 | null,
          cfg: ViewportBrushConfig | null,
        ) => {
          const helper = brushHelperRef.current;
          if (!helper) return;
          if (!point || !cfg) {
            helper.group.visible = false;
            return;
          }
          helper.group.visible = true;
          helper.group.position.set(point.x, point.y, point.z + 0.06);
          const r = Math.max(0.05, cfg.radius);
          helper.outer.scale.set(r, r, 1);
          const inner = Math.max(0.03, r * Math.min(1, Math.max(0, cfg.hardness)));
          helper.inner.scale.set(inner, inner, 1);
        };
        const pick = (clientX: number, clientY: number, additive: boolean) => {
          const p = previewRef.current;
          const cam = cameraRef.current;
          const rect = renderer.domElement.getBoundingClientRect();
          if (!cam || rect.width <= 0 || rect.height <= 0) return;
          const mx = clientX - rect.left;
          const my = clientY - rect.top;
          const v = new THREE.Vector3();
          let best: number | null = null;
          let bestDist = Infinity;
          let bestDepth = Infinity;
          for (const o of p.objects) {
            const [x, y, z] = o.pos;
            if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(z)) continue;
            v.set(x, z, -y).project(cam);
            if (v.z < -1 || v.z > 1) continue;
            const sx = (v.x * 0.5 + 0.5) * rect.width;
            const sy = (-v.y * 0.5 + 0.5) * rect.height;
            const d = Math.hypot(sx - mx, sy - my);
            if (d > 22) continue;
            if (
              best === null ||
              d < bestDist - 1.5 ||
              (Math.abs(d - bestDist) <= 1.5 && v.z < bestDepth)
            ) {
              best = o.index;
              bestDist = Math.min(bestDist, d);
              bestDepth = v.z;
            }
          }
          onSelectRef.current(best, additive);
        };
        const onPointerDown = (e: PointerEvent) => {
          hostRef.current?.focus({ preventScroll: true });
          const cfgNow = brushRef.current;
          // Alt+middle cancels an active brush stroke (Alt+orta iptal).
          if (e.button === 1 && e.altKey && brushDrag) {
            brushDrag = null;
            controls.enabled = true;
            try {
              dom.releasePointerCapture(e.pointerId);
            } catch {
              /* ignore */
            }
            onBrushCancelRef.current?.();
            updateBrushRing(null, cfgNow);
            down = null;
            e.preventDefault();
            return;
          }
          // Right-drag paints/edits terrain while a brush is active.
          if (e.button === 2 && cfgNow) {
            const pt = pointerToTerrain(e.clientX, e.clientY);
            if (pt) {
              const activeMode: TerrainBrushMode =
                e.altKey && cfgNow.mode === "paint" ? "erase" : cfgNow.mode;
              const sample: [number, number] = [pt.x, pt.y];
              brushDrag = {
                samples: [sample],
                last: sample,
                mode: activeMode,
                lastPreview: performance.now(),
              };
              down = null;
              controls.enabled = false;
              try {
                dom.setPointerCapture(e.pointerId);
              } catch {
                /* ignore capture failure */
              }
              onBrushStartRef.current?.(activeMode);
              onBrushMoveRef.current?.([sample]);
              updateBrushRing(pt, cfgNow);
              e.preventDefault();
              return;
            }
          }
          down = { x: e.clientX, y: e.clientY, button: e.button };
          const activeTool = toolRef.current;
          const ids = selectedIdsRef.current;
          if (
            e.button === 0 &&
            activeTool !== "select" &&
            activeTool !== "add" &&
            ids.length > 0 &&
            !e.ctrlKey &&
            !e.metaKey
          ) {
            const previewNow = previewRef.current;
            const pts = previewNow.objects.filter(
              (o) =>
                ids.includes(o.index) &&
                Number.isFinite(o.pos[0]) &&
                Number.isFinite(o.pos[1]) &&
                Number.isFinite(o.pos[2]),
            );
            if (pts.length === 0) return;
            const cx = pts.reduce((s, o) => s + o.pos[0], 0) / pts.length;
            const cy = pts.reduce((s, o) => s + o.pos[1], 0) / pts.length;
            const cz = pts.reduce((s, o) => s + o.pos[2], 0) / pts.length;
            const pivot = new THREE.Vector3(cx, cz, -cy); // SCO -> three (Y up)
            let plane: THREE.Plane | undefined;
            let startHit: THREE.Vector3 | undefined;
            if (activeTool === "move-xy") {
              plane = new THREE.Plane(new THREE.Vector3(0, 1, 0), -pivot.y);
            } else if (activeTool === "move-z") {
              const n = camera.getWorldDirection(new THREE.Vector3());
              plane = new THREE.Plane(n.clone(), -n.dot(pivot));
            }
            if (plane) {
              const h = hitAt(e.clientX, e.clientY, plane);
              if (!h) return;
              startHit = h;
            }
            toolDrag = {
              tool: activeTool,
              ids: [...ids],
              startX: e.clientX,
              startY: e.clientY,
              plane,
              startHit,
              lastDelta: [0, 0, 0],
              moved: false,
            };
            controls.enabled = false;
            try {
              dom.setPointerCapture(e.pointerId);
            } catch {
              /* ignore capture failure */
            }
            e.preventDefault();
          }
        };
        const onPointerMove = (e: PointerEvent) => {
          if (brushDrag) {
            const cfgNow = brushRef.current;
            if (!cfgNow) return;
            const pt = pointerToTerrain(e.clientX, e.clientY);
            if (!pt) return;
            updateBrushRing(pt, cfgNow);
            const d = brushDrag;
            const dist = Math.hypot(pt.x - d.last[0], pt.y - d.last[1]);
            const minStep = Math.max(0.05, Math.min(0.5, cfgNow.radius * 0.15));
            if (dist >= minStep) {
              d.samples.push([pt.x, pt.y]);
              d.last = [pt.x, pt.y];
              const now = performance.now();
              if (now - d.lastPreview > 55) {
                d.lastPreview = now;
                onBrushMoveRef.current?.(d.samples.map((s) => [s[0], s[1]] as [number, number]));
              }
            }
            e.preventDefault();
            return;
          }
          if (!toolDrag) {
            // Hover ring follows the terrain surface when a brush is active.
            const cfgNow = brushRef.current;
            if (cfgNow) {
              const pt = pointerToTerrain(e.clientX, e.clientY);
              updateBrushRing(pt, cfgNow);
            }
            return;
          }
          const d = toolDrag;
          if ((d.tool === "move-xy" || d.tool === "move-z") && d.plane && d.startHit) {
            const hit = hitAt(e.clientX, e.clientY, d.plane);
            if (!hit) return;
            const diff = hit.clone().sub(d.startHit);
            // three (x, Y=up, z) -> SCO (x, y=-z, z=Y)
            const delta: [number, number, number] =
              d.tool === "move-xy" ? [diff.x, -diff.z, 0] : [0, 0, diff.y];
            if (Math.hypot(delta[0], delta[1], delta[2]) < 1e-5) {
              d.lastDelta = [0, 0, 0];
            } else {
              d.lastDelta = delta;
              d.moved = true;
            }
            onTransformPreviewRef.current?.(d.ids, d.lastDelta);
          } else if (d.tool === "scale") {
            if (Math.abs(e.clientY - d.startY) > 2) d.moved = true;
          } else if (d.tool.startsWith("rotate-")) {
            if (Math.abs(e.clientX - d.startX) > 2) d.moved = true;
          }
        };
        const onPointerUp = (e: PointerEvent) => {
          if (brushDrag) {
            const d = brushDrag;
            brushDrag = null;
            controls.enabled = true;
            try {
              dom.releasePointerCapture(e.pointerId);
            } catch {
              /* ignore */
            }
            down = null;
            const samples = d.samples.map((s) => [s[0], s[1]] as [number, number]);
            onBrushCommitRef.current?.(samples, d.mode);
            const cfgNow = brushRef.current;
            if (cfgNow) {
              const pt = pointerToTerrain(e.clientX, e.clientY);
              updateBrushRing(pt, cfgNow);
            }
            return;
          }
          if (toolDrag) {
            const d = toolDrag;
            toolDrag = null;
            controls.enabled = true;
            try {
              dom.releasePointerCapture(e.pointerId);
            } catch {
              /* ignore */
            }
            if (d.moved) {
              if (d.tool === "move-xy" || d.tool === "move-z") {
                onTransformCommitRef.current?.(d.ids, d.lastDelta);
              } else if (d.tool === "scale") {
                const factor = Math.max(0.05, Math.min(20, 1 + (d.startY - e.clientY) * 0.005));
                onScaleCommitRef.current?.(d.ids, factor);
              } else if (d.tool.startsWith("rotate-")) {
                const axis = d.tool.slice("rotate-".length) as "x" | "y" | "z";
                const deg = (e.clientX - d.startX) * 0.5;
                if (Math.abs(deg) > 0.25) onRotateCommitRef.current?.(d.ids, axis, deg);
              }
            }
            down = null;
            return;
          }
          if (!down) return;
          const moved = Math.hypot(e.clientX - down.x, e.clientY - down.y);
          const button = down.button;
          down = null;
          if (moved > 4) return;
          if (button === 0 || button === 2) pick(e.clientX, e.clientY, e.ctrlKey || e.metaKey);
        };
        const onPointerLeave = () => {
          if (!brushDrag) updateBrushRing(null, brushRef.current);
        };
        const onPointerCancel = () => {
          if (brushDrag) {
            brushDrag = null;
            controls.enabled = true;
            onBrushCancelRef.current?.();
            updateBrushRing(null, brushRef.current);
          }
        };
        cancelBrushRef.current = () => {
          if (!brushDrag) return false;
          brushDrag = null;
          controls.enabled = true;
          onBrushCancelRef.current?.();
          updateBrushRing(null, brushRef.current);
          return true;
        };
        const onContext = (e: Event) => e.preventDefault();
        const dom = renderer.domElement;
        dom.addEventListener("pointerdown", onPointerDown);
        dom.addEventListener("pointermove", onPointerMove);
        dom.addEventListener("pointerup", onPointerUp);
        dom.addEventListener("pointerleave", onPointerLeave);
        dom.addEventListener("pointercancel", onPointerCancel);
        dom.addEventListener("contextmenu", onContext);

        cleanup = () => {
          cancelAnimationFrame(raf);
          resizeObs.disconnect();
          dom.removeEventListener("pointerdown", onPointerDown);
          dom.removeEventListener("pointermove", onPointerMove);
          dom.removeEventListener("pointerup", onPointerUp);
          dom.removeEventListener("pointerleave", onPointerLeave);
          dom.removeEventListener("pointercancel", onPointerCancel);
          dom.removeEventListener("contextmenu", onContext);
          controls.dispose();
          contentGenRef.current += 1;
          disposeGroup(contentRef.current);
          disposeGroup(highlightRef.current);
          disposeGroup(aiGroupRef.current);
          disposeGroup(gridGroupRef.current);
          disposeGroup(waterGroupRef.current);
          disposeGroup(brushHelperRef.current?.group ?? null);
          disposeGroup(weatherFxRef.current);
          if (weatherFxRef.current) scene.remove(weatherFxRef.current);
          weatherAnimRef.current = null;
          renderer.dispose();
          dom.remove();
          threeRef.current = null;
          rendererRef.current = null;
          sceneRef.current = null;
          cameraRef.current = null;
          controlsRef.current = null;
          contentRef.current = null;
          highlightRef.current = null;
          aiGroupRef.current = null;
          gridGroupRef.current = null;
          waterGroupRef.current = null;
          brushHelperRef.current = null;
          weatherFxRef.current = null;
          cancelBrushRef.current = null;
          scoRootRef.current = null;
          terrainMeshRef.current = null;
          lightsRef.current = null;
          terrainBuiltRef.current = false;
        };
        setReady((v) => v + 1);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setError(
          `Sahne görüntüleyici başlatılamadı: ${e instanceof Error ? e.message : String(e)}`,
        );
      });
    return () => {
      cancelled = true;
      cleanup?.();
    };
  }, []);

  // Content rebuild: terrain, AI overlay, water, grid, markers, BRF meshes.
  useEffect(() => {
    const THREE = threeRef.current;
    const content = contentRef.current;
    if (!THREE || !content || !ready) return;
    const gen = ++contentGenRef.current;
    disposeGroup(content);
    disposeGroup(aiGroupRef.current);
    disposeGroup(gridGroupRef.current);
    disposeGroup(waterGroupRef.current);
    aiGroupRef.current = null;
    gridGroupRef.current = null;
    waterGroupRef.current = null;
    terrainMeshRef.current = null;
    terrainBuiltRef.current = false;
    setNotice(null);
    setMeshInfo(null);

    // ---- Terrain ----
    const t = preview.terrain;
    let dimsMinX = -20;
    let dimsMaxX = 20;
    let dimsMinY = -20;
    let dimsMaxY = 20;
    if (t && t.width > 1 && t.height > 1) {
      dimsMinX = 0;
      dimsMaxX = t.width - 1;
      dimsMinY = 0;
      dimsMaxY = t.height - 1;
    }
    if (preview.bounds) {
      dimsMinX = Math.min(dimsMinX, preview.bounds.min[0] - 2);
      dimsMaxX = Math.max(dimsMaxX, preview.bounds.max[0] + 2);
      dimsMinY = Math.min(dimsMinY, preview.bounds.min[1] - 2);
      dimsMaxY = Math.max(dimsMaxY, preview.bounds.max[1] + 2);
    }

    if (t && t.width > 1 && t.height > 1) {
      const w = t.width;
      const h = t.height;
      const total = w * h;
      const enabledLayers = t.layers.filter((l) => l.enabled !== 0 && l.cellsB64);
      const displayLayers =
        terrainLayerFilter === null || terrainLayerFilter === undefined
          ? enabledLayers
          : enabledLayers.filter((l) => l.specNo === terrainLayerFilter);
      const elevLayer = enabledLayers.find((l) => l.kind === "f32");
      if (elevLayer && total <= MAX_TERRAIN_PREVIEW_CELLS) {
        const elev = decodeF32(elevLayer.cellsB64);
        if (elev.length >= total) {
          const texLayers: Array<{ spec: number; cells: Uint8Array }> = [];
          for (const l of displayLayers) {
            if (l.kind !== "u8") continue;
            const bytes = b64Bytes(l.cellsB64!);
            if (bytes.length >= total) texLayers.push({ spec: l.specNo, cells: bytes });
          }
          const colorLayer = displayLayers.find((l) => l.kind === "u32");
          const colors32 = colorLayer ? decodeU32(colorLayer.cellsB64) : null;
          const positions = new Float32Array(total * 3);
          const colors = new Float32Array(total * 3);
          const base = [0.23, 0.25, 0.28] as const;
          for (let row = 0; row < h; row += 1) {
            for (let col = 0; col < w; col += 1) {
              const idx = row * w + col;
              const z = elev[idx];
              positions[idx * 3] = col;
              positions[idx * 3 + 1] = row;
              positions[idx * 3 + 2] = Number.isFinite(z) ? z : 0;
              let sum = 0;
              let wr = 0;
              let wg = 0;
              let wb = 0;
              for (const layer of texLayers) {
                const weight = layer.cells[idx]! / 255;
                if (weight <= 0) continue;
                const pal = TEXTURE_PALETTE[layer.spec] ?? [0.5, 0.5, 0.5];
                sum += weight;
                wr += weight * pal[0];
                wg += weight * pal[1];
                wb += weight * pal[2];
              }
              let r = base[0];
              let g = base[1];
              let b = base[2];
              if (sum > 1e-4) {
                const inv = 1 / sum;
                const a = Math.min(1, sum);
                r = r * (1 - a) + wr * inv * a;
                g = g * (1 - a) + wg * inv * a;
                b = b * (1 - a) + wb * inv * a;
              }
              if (colors32 && idx < colors32.length) {
                const c = colors32[idx]!;
                const rgb = c & 0xffffff;
                // 0x00RRGGBB is a hypothesis (S18); white leaves the texture tint unchanged.
                if (c !== 0 && rgb !== 0xffffff) {
                  r *= ((c >> 16) & 0xff) / 255;
                  g *= ((c >> 8) & 0xff) / 255;
                  b *= (c & 0xff) / 255;
                }
              }
              colors[idx * 3] = Math.min(1, Math.max(0, r));
              colors[idx * 3 + 1] = Math.min(1, Math.max(0, g));
              colors[idx * 3 + 2] = Math.min(1, Math.max(0, b));
            }
          }
          const indices = new Uint32Array((w - 1) * (h - 1) * 6);
          let ii = 0;
          for (let row = 0; row < h - 1; row += 1) {
            for (let col = 0; col < w - 1; col += 1) {
              const a = row * w + col;
              const b = a + 1;
              const c = a + w;
              const d = c + 1;
              indices[ii++] = a;
              indices[ii++] = b;
              indices[ii++] = c;
              indices[ii++] = b;
              indices[ii++] = d;
              indices[ii++] = c;
            }
          }
          const geom = new THREE.BufferGeometry();
          geom.setAttribute("position", new THREE.BufferAttribute(positions, 3));
          geom.setAttribute("color", new THREE.BufferAttribute(colors, 3));
          geom.setIndex(new THREE.BufferAttribute(indices, 1));
          geom.computeVertexNormals();
          const mat = new THREE.MeshStandardMaterial({
            vertexColors: true,
            roughness: 0.95,
            metalness: 0,
            side: THREE.DoubleSide,
          });
          const mesh = new THREE.Mesh(geom, mat);
          mesh.name = "scene_terrain";
          content.add(mesh);
          terrainMeshRef.current = mesh;
          terrainBuiltRef.current = true;
          if (colorLayer) {
            setNotice("Renk katmanı varsayımsal 0x00RRGGBB yorumuyla tintlendi; doku karışımı taklittir.");
          }
        } else {
          setNotice("Zemin yükseklik ızgarası eksik/kesik; düz referans gösteriliyor.");
        }
      } else if (elevLayer && total > MAX_TERRAIN_PREVIEW_CELLS) {
        setNotice("Zemin ızgarası çok büyük; önizleme düz referansta sınırlandı.");
      } else if (!elevLayer) {
        setNotice("Bu sahnede yükseklik katmanı yok; düz z=0 referansı gösteriliyor.");
      } else if (preview.previewLimited) {
        setNotice(preview.limitReason ?? "Zemin önizleme bütçesi aşıldı; düz referans gösteriliyor.");
      }
    }

    // ---- Grid ----
    const grid = buildGrid(THREE, dimsMinX, dimsMaxX, dimsMinY, dimsMaxY);
    content.add(grid);
    gridGroupRef.current = grid;
    grid.visible = showGridRef.current && !terrainBuiltRef.current;

    // ---- Water ----
    const water = new THREE.Group();
    if (waterLevelZ !== null && waterLevelZ !== undefined && Number.isFinite(waterLevelZ)) {
      const wSize = Math.max(dimsMaxX - dimsMinX, 4);
      const hSize = Math.max(dimsMaxY - dimsMinY, 4);
      const geom = new THREE.PlaneGeometry(wSize, hSize);
      const mat = new THREE.MeshStandardMaterial({
        color: 0x2f7fb8,
        transparent: true,
        opacity: 0.32,
        roughness: 0.25,
        metalness: 0.1,
        side: THREE.DoubleSide,
        depthWrite: false,
      });
      const plane = new THREE.Mesh(geom, mat);
      plane.position.set((dimsMinX + dimsMaxX) / 2, (dimsMinY + dimsMaxY) / 2, waterLevelZ);
      water.add(plane);
    }
    content.add(water);
    waterGroupRef.current = water;
    water.visible = showWaterRef.current;

    // ---- AI mesh overlay ----
    const aiGroup = new THREE.Group();
    if (preview.ai && preview.ai.verticesB64) {
      const flat = decodeF32(preview.ai.verticesB64);
      const count = Math.floor(flat.length / 3);
      const linePositions: number[] = [];
      for (const [a, b] of preview.ai.edges) {
        if (a >= count || b >= count) continue;
        linePositions.push(
          flat[a * 3]!, flat[a * 3 + 1]!, flat[a * 3 + 2]!,
          flat[b * 3]!, flat[b * 3 + 1]!, flat[b * 3 + 2]!,
        );
      }
      if (linePositions.length > 0) {
        const lg = new THREE.BufferGeometry();
        lg.setAttribute("position", new THREE.BufferAttribute(new Float32Array(linePositions), 3));
        aiGroup.add(
          new THREE.LineSegments(
            lg,
            new THREE.LineBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.8 }),
          ),
        );
      }
      const facePositions: number[] = [];
      for (const face of preview.ai.faces) {
        if (face.length < 3) continue;
        for (let i = 1; i < face.length - 1; i += 1) {
          for (const idx of [face[0]!, face[i]!, face[i + 1]!]) {
            if (idx >= count) continue;
            facePositions.push(flat[idx * 3]!, flat[idx * 3 + 1]!, flat[idx * 3 + 2]!);
          }
        }
      }
      if (facePositions.length > 0) {
        const fg = new THREE.BufferGeometry();
        fg.setAttribute("position", new THREE.BufferAttribute(new Float32Array(facePositions), 3));
        fg.computeVertexNormals();
        aiGroup.add(
          new THREE.Mesh(
            fg,
            new THREE.MeshBasicMaterial({
              color: 0x4caf50,
              transparent: true,
              opacity: 0.22,
              side: THREE.DoubleSide,
              depthWrite: false,
            }),
          ),
        );
      }
      if (count > 0) {
        const pg = new THREE.BufferGeometry();
        pg.setAttribute("position", new THREE.BufferAttribute(flat.slice(0, count * 3), 3));
        const span = Math.max(dimsMaxX - dimsMinX, dimsMaxY - dimsMinY, 10);
        aiGroup.add(
          new THREE.Points(
            pg,
            new THREE.PointsMaterial({
              color: 0x42a5f5,
              size: Math.min(0.5, Math.max(0.06, span * 0.006)),
              sizeAttenuation: true,
            }),
          ),
        );
      }
      if (aiSelected && aiSelected.length > 0) {
        const selPositions: number[] = [];
        for (const idx of aiSelected) {
          if (idx >= 0 && idx < count) {
            selPositions.push(flat[idx * 3]!, flat[idx * 3 + 1]!, flat[idx * 3 + 2]!);
          }
        }
        if (selPositions.length > 0) {
          const sg = new THREE.BufferGeometry();
          sg.setAttribute("position", new THREE.BufferAttribute(new Float32Array(selPositions), 3));
          const span = Math.max(dimsMaxX - dimsMinX, dimsMaxY - dimsMinY, 10);
          aiGroup.add(
            new THREE.Points(
              sg,
              new THREE.PointsMaterial({
                color: 0xffb300,
                size: Math.min(0.8, Math.max(0.12, span * 0.011)),
                sizeAttenuation: true,
              }),
            ),
          );
        }
      }
    }
    content.add(aiGroup);
    aiGroupRef.current = aiGroup;
    aiGroup.visible = showAiRef.current;

    // ---- Objects: markers (instanced) + resolved BRF base-frame meshes ----
    const addMarkerBucket = (typeRaw: number, list: ScenePreviewResult["objects"]) => {
      if (list.length === 0) return;
      let geom: THREE.BufferGeometry;
      let color = 0x9aa4b2;
      switch (typeRaw) {
        case 0:
          geom = new THREE.BoxGeometry(0.9, 0.9, 0.9);
          color = 0xc98a4b;
          break;
        case 1:
          geom = new THREE.OctahedronGeometry(0.55, 0);
          color = 0x4fc3f7;
          break;
        case 2:
          geom = new THREE.BoxGeometry(0.45, 0.45, 0.45);
          color = 0xba68c8;
          break;
        case 3:
          geom = new THREE.SphereGeometry(0.4, 8, 6);
          color = 0x9e9e9e;
          break;
        case 4:
          geom = new THREE.ConeGeometry(0.35, 1.15, 6);
          color = 0x66bb6a;
          break;
        case 5:
          geom = new THREE.TorusGeometry(0.45, 0.08, 6, 16);
          color = 0xffd54f;
          break;
        default:
          geom = new THREE.SphereGeometry(0.5, 8, 6);
          color = 0xd17a7a;
      }
      const mat = new THREE.MeshStandardMaterial({
        color,
        roughness: 0.82,
        metalness: 0,
        side: THREE.DoubleSide,
      });
      const inst = new THREE.InstancedMesh(geom, mat, list.length);
      for (let i = 0; i < list.length; i += 1) {
        const o = list[i]!;
        inst.setMatrixAt(i, matrixFromSco(THREE, o.pos, o.matrix, o.scale));
      }
      inst.instanceMatrix.needsUpdate = true;
      inst.computeBoundingSphere?.();
      inst.frustumCulled = false;
      content.add(inst);
    };

    const fallbackByType = new Map<number, ScenePreviewResult["objects"]>();
    const meshBuckets = new Map<string, ScenePreviewResult["objects"]>();
    const res = resolverRef.current;
    for (const o of preview.objects) {
      let meshName: string | null = null;
      if (res && (o.typeRaw === 0 || o.typeRaw === 2)) {
        meshName = res.meshNameFor(o.typeRaw, o.id, o.tag);
      }
      if (meshName) {
        const bucket = meshBuckets.get(meshName);
        if (bucket) bucket.push(o);
        else meshBuckets.set(meshName, [o]);
      } else {
        const bucket = fallbackByType.get(o.typeRaw);
        if (bucket) bucket.push(o);
        else fallbackByType.set(o.typeRaw, [o]);
      }
    }
    let markerObjects = 0;
    for (const [typeRaw, list] of fallbackByType) {
      markerObjects += list.length;
      addMarkerBucket(typeRaw, list);
    }

    // Camera initial fit once per opened document (resolver arrival must not refit).
    if (fittedDocRef.current !== open.docId) {
      fittedDocRef.current = open.docId;
      frameAll();
    }

    if (res && meshBuckets.size > 0) {
      const queue = Array.from(meshBuckets.entries());
      const totalMeshes = queue.length;
      let resolvedCount = 0;
      let failedCount = 0;
      let finished = 0;
      const finishOne = () => {
        finished += 1;
        if (gen !== contentGenRef.current) return;
        const report: MeshLoadReport = {
          total: totalMeshes,
          resolved: resolvedCount,
          failed: failedCount,
          markerObjects,
        };
        setMeshInfo(report);
        onMeshReportRef.current?.(report);
      };
      const workers = Array.from({ length: Math.min(4, queue.length) }, async () => {
        for (;;) {
          if (gen !== contentGenRef.current) return;
          const item = queue.shift();
          if (!item) break;
          const [meshName, list] = item;
          const detail = await res.resolve(meshName);
          if (gen !== contentGenRef.current) return;
          if (!detail) {
            failedCount += 1;
            markerObjects += list.length;
            addMarkerBucket(list[0]!.typeRaw, list);
            finishOne();
            continue;
          }
          try {
            const built = buildMesh(THREE, detail);
            await attachBrfTexture(THREE, built, detail.texturePath ?? null, res);
            if (gen !== contentGenRef.current) return;
            const inst = new THREE.InstancedMesh(built.geometry, built.material, list.length);
            for (let i = 0; i < list.length; i += 1) {
              const o = list[i]!;
              inst.setMatrixAt(i, matrixFromSco(THREE, o.pos, o.matrix, o.scale));
            }
            inst.instanceMatrix.needsUpdate = true;
            inst.computeBoundingSphere?.();
            inst.frustumCulled = false;
            inst.name = `brf:${meshName}`;
            content.add(inst);
            resolvedCount += 1;
          } catch {
            failedCount += 1;
            markerObjects += list.length;
            addMarkerBucket(list[0]!.typeRaw, list);
          }
          finishOne();
        }
      });
      void Promise.all(workers);
    } else if (res) {
      const report: MeshLoadReport = {
        total: 0,
        resolved: 0,
        failed: 0,
        markerObjects,
      };
      setMeshInfo(report);
      onMeshReportRef.current?.(report);
    }

    // Interior room mesh (scene record `mesh_name`) at identity, when resolved.
    if (res && interiorMeshName) {
      void res.resolve(interiorMeshName).then(async (detail) => {
        if (!detail || gen !== contentGenRef.current) return;
        try {
          const built = buildMesh(THREE, detail);
          await attachBrfTexture(THREE, built, detail.texturePath ?? null, res);
          if (gen !== contentGenRef.current) return;
          built.name = `interior:${interiorMeshName}`;
          content.add(built);
        } catch {
          /* mesh failure keeps the fallback grid/markers */
        }
      });
    }
  }, [
    ready,
    open.docId,
    preview,
    resolver,
    waterLevelZ,
    interiorMeshName,
    terrainLayerFilter,
    frameAll,
    aiSelected,
  ]);

  // Helpers visibility without rebuilding geometry.
  useEffect(() => {
    if (aiGroupRef.current) aiGroupRef.current.visible = showAi;
    if (gridGroupRef.current) {
      gridGroupRef.current.visible = showGrid && !terrainBuiltRef.current;
    }
    if (waterGroupRef.current) waterGroupRef.current.visible = showWater;
  }, [showAi, showGrid, showWater, preview, ready]);

  // Hide the brush ring when the brush becomes inactive (mode/layer change).
  useEffect(() => {
    if (!brush && brushHelperRef.current) brushHelperRef.current.group.visible = false;
  }, [brush]);

  // Selection highlight.
  useEffect(() => {
    const THREE = threeRef.current;
    const group = highlightRef.current;
    if (!THREE || !group || !ready) return;
    disposeGroup(group);
    if (selectedIndex === null) return;
    const o = preview.objects.find((x) => x.index === selectedIndex);
    if (!o) return;
    const box = new THREE.BoxGeometry(1, 1, 1);
    const edges = new THREE.EdgesGeometry(box);
    box.dispose();
    const line = new THREE.LineSegments(
      edges,
      new THREE.LineBasicMaterial({
        color: 0xffa726,
        depthTest: false,
        transparent: true,
        opacity: 0.95,
      }),
    );
    line.renderOrder = 999;
    const scale = 1.6;
    line.matrixAutoUpdate = false;
    line.matrix.copy(matrixFromSco(THREE, o.pos, o.matrix, [scale, scale, scale]));
    group.add(line);
  }, [selectedIndex, preview, ready]);

  // Weather / light / sky preview (visual only; never writes to the SCO,
  // never touches history or the dirty flag). Presets, precipitation/fog/light
  // sliders, cloud cover, wind direction and day time drive the look plus
  // approximate rain/snow particles; the game's shader/day cycle is not cloned.
  useEffect(() => {
    const THREE = threeRef.current;
    const scene = sceneRef.current;
    const lights = lightsRef.current;
    if (!THREE || !scene || !lights || !ready) return;
    const look = weatherLook(weather);
    const bg = new THREE.Color(look.bg);
    scene.background = bg;
    if (look.fog > 0.0005) {
      scene.fog = new THREE.FogExp2(bg.getHex(), look.fog);
    } else {
      scene.fog = null;
    }
    lights.sun.intensity = look.sun;
    lights.sun.color.setHex(look.sunColor);
    lights.sun.position.set(look.sunPos[0], look.sunPos[1], look.sunPos[2]);
    lights.hemi.intensity = look.hemi;
    lights.ambient.intensity = look.ambient;

    const fx = weatherFxRef.current;
    if (!fx) return;
    disposeGroup(fx);
    weatherAnimRef.current = null;
    const isRain = weather.preset === "rain" || weather.preset === "storm";
    const isSnow = weather.preset === "snow";
    const density = clamp01(weather.density);
    if (!(isRain || isSnow) || density <= 0.02) return;
    const count = Math.min(1600, Math.floor(density * (isRain ? 1400 : 800)));
    if (count <= 0) return;
    const p = previewRef.current;
    const terrainW = p.terrain && p.terrain.width > 1 ? p.terrain.width - 1 : 60;
    const terrainH = p.terrain && p.terrain.height > 1 ? p.terrain.height - 1 : 60;
    const spanX = Math.max(12, terrainW * 1.4);
    const spanZ = Math.max(12, terrainH * 1.4);
    const centerX = terrainW / 2;
    const centerZ = -terrainH / 2;
    const minX = centerX - spanX / 2;
    const minZ = centerZ - spanZ / 2;
    const height = Math.max(18, Math.min(48, Math.max(terrainW, terrainH) * 0.25));
    const positions = new Float32Array(count * 3);
    let seed = 0x1234abcd;
    const rand = () => {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
      return seed / 4294967296;
    };
    for (let i = 0; i < count; i += 1) {
      positions[i * 3] = minX + rand() * spanX;
      positions[i * 3 + 1] = rand() * height;
      positions[i * 3 + 2] = minZ + rand() * spanZ;
    }
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    const material = new THREE.PointsMaterial({
      color: isSnow ? 0xffffff : 0x9fc7ff,
      size: isSnow ? 0.22 : 0.12,
      transparent: true,
      opacity: Math.min(0.85, 0.35 + density * 0.5),
      depthWrite: false,
    });
    const points = new THREE.Points(geometry, material);
    points.name = isSnow ? "weather_snow" : "weather_rain";
    points.frustumCulled = false;
    fx.add(points);
    const wind = ((Number.isFinite(weather.windDir) ? weather.windDir : 0) * Math.PI) / 180;
    const windSpeed = isSnow ? 1.2 : 5.5;
    weatherAnimRef.current = {
      positions,
      points,
      kind: isSnow ? "snow" : "rain",
      fall: isSnow ? 3.2 : 24,
      driftX: Math.cos(wind) * windSpeed,
      driftZ: Math.sin(wind) * windSpeed,
      minY: 0,
      height,
      minX,
      spanX,
      minZ,
      spanZ,
      geometry,
    };
  }, [weather, ready]);

  const onKeyDown = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    const target = e.target as HTMLElement | null;
    if (
      target &&
      (target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.tagName === "SELECT" ||
        target.isContentEditable)
    ) {
      return;
    }
    const THREE = threeRef.current;
    const camera = cameraRef.current;
    const controls = controlsRef.current;
    if (!THREE || !camera || !controls) return;
    const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (e.key === "Escape" && cancelBrushRef.current?.()) {
      e.preventDefault();
      return;
    }
    if (key === "f") {
      e.preventDefault();
      focusObject(selectedIndex);
      return;
    }
    if (key === "r") {
      e.preventDefault();
      frameAll();
      return;
    }
    const dir = new THREE.Vector3();
    if (key === "w") dir.set(0, 0, -1);
    else if (key === "s") dir.set(0, 0, 1);
    else if (key === "a") dir.set(-1, 0, 0);
    else if (key === "d") dir.set(1, 0, 0);
    else if (key === "e") dir.set(0, 1, 0);
    else if (key === "c") dir.set(0, -1, 0);
    else return;
    e.preventDefault();
    const step =
      Math.max(0.2, controls.target.distanceTo(camera.position) * 0.12) * (e.ctrlKey ? 2.5 : 1);
    dir.multiplyScalar(step);
    camera.position.add(dir);
    controls.target.add(dir);
    controls.update();
  };

  return (
    <div
      ref={hostRef}
      tabIndex={0}
      onKeyDown={onKeyDown}
      style={{
        position: "relative",
        width: "100%",
        height: "100%",
        minHeight: 0,
        overflow: "hidden",
        background: "#1b1e24",
        outline: "none",
      }}
    >
      {!hideOverlay && (
        <>
          <div
            style={{
              position: "absolute",
              left: 8,
              top: 8,
              zIndex: 2,
              pointerEvents: "none",
              fontSize: "var(--fs-sm)",
              lineHeight: 1.45,
              color: "var(--text, #d7dce3)",
              background: "rgba(18,21,26,0.72)",
              border: "1px solid var(--border, #343a44)",
              borderRadius: 5,
              padding: "5px 8px",
              maxWidth: "62%",
            }}
          >
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
              <span>Sol tık: seç</span>
              <span>Sol sürükle: döndür</span>
              <span>Orta sürükle: kaydır</span>
              <span>Teker: yakınlaştır</span>
              <span>WASD/C/E: gez</span>
              <span>F: odak</span>
              <span>R: sığdır</span>
            </div>
            {notice && (
              <div style={{ marginTop: 3, color: "var(--warning, #f0c36d)" }}>{notice}</div>
            )}
            {meshInfo && meshInfo.total > 0 && (
              <div style={{ marginTop: 3, color: "var(--muted, #9aa4b2)" }}>
                BRF mesh: {meshInfo.resolved}/{meshInfo.total} yüklendi
                {meshInfo.failed > 0 ? ` · ${meshInfo.failed} işaretçiye düştü` : ""}
              </div>
            )}
          </div>

          <div
            style={{
              position: "absolute",
              right: 8,
              top: 8,
              zIndex: 3,
              display: "flex",
              gap: 3,
              flexWrap: "wrap",
              justifyContent: "flex-end",
              maxWidth: "35%",
            }}
          >
            {(
              [
                ["persp", "Persp"],
                ["+x", "+X"],
                ["-x", "-X"],
                ["+y", "+Y"],
                ["-y", "-Y"],
                ["+z", "+Z"],
                ["-z", "-Z"],
              ] as Array<[ViewPreset, string]>
            ).map(([preset, label]) => (
              <button
                key={preset}
                type="button"
                className="uw-btn uw-btn-sm"
                style={{ padding: "2px 6px", fontSize: "var(--fs-sm)" }}
                onClick={() => setView(preset)}
              >
                {label}
              </button>
            ))}
            <button
              type="button"
              className="uw-btn uw-btn-sm"
              style={{ padding: "2px 6px", fontSize: "var(--fs-sm)" }}
              onClick={() => frameAll()}
            >
              Sığdır
            </button>
          </div>

          <div
            style={{
              position: "absolute",
              right: 8,
              bottom: 8,
              zIndex: 2,
              pointerEvents: "none",
              fontSize: "var(--fs-xs)",
              color: "var(--muted, #9aa4b2)",
              background: "rgba(18,21,26,0.72)",
              border: "1px solid var(--border, #343a44)",
              borderRadius: 4,
              padding: "3px 6px",
            }}
          >
            Önizleme yaklaşıktır — nihai kontrol oyunda (Edit Mode / CHECKUP)
          </div>
        </>
      )}
      {error && (
        <div
          style={{
            position: "absolute",
            inset: 0,
            zIndex: 5,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            padding: 24,
            background: "rgba(18,21,26,0.88)",
            color: "var(--text, #d7dce3)",
            textAlign: "center",
            fontSize: "var(--fs-md)",
          }}
        >
          {error}
        </div>
      )}
    </div>
  );
});

export default SceneViewport;
