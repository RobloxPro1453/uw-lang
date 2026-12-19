// Imperative three.js scene controller for the Model3d OpenBRF-parity
// viewer. Runtime three is injected (loaded lazily by `loadThree`), only
// types are imported statically. One controller = one viewport; compare mode
// mounts several controllers side by side.
//
// Features: combined multi-mesh scene, wireframe, normal-vector overlay,
// skeleton overlay (rest/animated), CPU skinning preview, collision-body
// X-ray lines, morph/extra-frame playback, material modes (diffuse/bump/
// specular/vertex color/skinning color), missing-texture checkerboard,
// material flag driven blending/cutout, focus framing and on-demand render.

import type * as THREE from "three";
import type { OrbitControls } from "three/addons/controls/OrbitControls.js";
import type { OrbitControlsCtor, ThreeModule } from "../../lib/brfThree";
import {
  buildBodyLines,
  buildCheckerPattern,
  buildNormalLines,
  decodeF32,
  decodeMaterialFlags,
  expandColors,
  skinPositions,
  type BrfBodyOut,
  type BrfMeshViewOut,
  type BrfSkeletonOut,
  type ColorOrder,
  type MeshGeometryData,
  type SkeletonPose,
  type SkinData,
} from "./viewerMath";

export type PaintMode =
  | "texture"
  | "solid"
  | "vertexColor"
  | "skinning"
  | "bump"
  | "specular";

export type TextureSlotStatus = "none" | "loading" | "ok" | "missing" | "error";

export interface TextureSlotState {
  state: TextureSlotStatus;
  url?: string;
}

export interface SceneTextureStates {
  diffuseA: TextureSlotState;
  bump: TextureSlotState;
  specular: TextureSlotState;
}

export interface SceneMeshInput {
  key: string;
  label: string;
  view: BrfMeshViewOut;
  geometry: MeshGeometryData;
  skin: SkinData;
  textures: SceneTextureStates;
}

export interface SceneOptions {
  wireframe: boolean;
  showNormals: boolean;
  showSkeleton: boolean;
  showBodies: boolean;
  showGrid: boolean;
  flipUvV: boolean;
  paintMode: PaintMode;
  colorOrder: ColorOrder;
  /** 0 = base frame, 1..N = extra vertex frame applied where present. */
  morphFrame: number;
}

export const DEFAULT_SCENE_OPTIONS: SceneOptions = {
  wireframe: false,
  showNormals: false,
  showSkeleton: false,
  showBodies: false,
  showGrid: true,
  flipUvV: false,
  paintMode: "texture",
  colorOrder: "rgba",
  morphFrame: 0,
};

interface EntryView {
  input: SceneMeshInput;
  mesh: THREE.Mesh;
  material: THREE.MeshStandardMaterial;
  geometry: THREE.BufferGeometry;
  /** Base arrays kept for morph/skinning recomputation. */
  basePositions: Float32Array;
  baseNormals: Float32Array;
  currentPositions: Float32Array;
  currentNormals: Float32Array;
  morphCache: Map<number, { positions: Float32Array; normals: Float32Array }>;
  normalsOverlay: THREE.LineSegments | null;
  normalsSignature: string;
  materialSignature: string;
}

function safeDisposeObject(obj: THREE.Object3D | null | undefined): void {
  if (!obj) return;
  obj.traverse((child) => {
    const withGeo = child as THREE.Mesh;
    if (withGeo.geometry) withGeo.geometry.dispose();
    const mat = (withGeo as THREE.Mesh).material as
      | THREE.Material
      | THREE.Material[]
      | undefined;
    if (Array.isArray(mat)) {
      for (const m of mat) m.dispose();
    } else if (mat) {
      mat.dispose();
    }
  });
  obj.parent?.remove(obj);
}

/** Dominant-bone palette for the "Rigging renkleri" paint mode. */
function skinningVertexColors(skin: SkinData): Float32Array {
  const vc = skin.vertexCount;
  const out = new Float32Array(vc * 4);
  for (let v = 0; v < vc; v++) {
    const bone = skin.boneIndices[v * 4];
    const w = skin.weights[v * 4];
    if (bone < 0 || !(Math.abs(w) > 0)) {
      out[v * 4] = 0.55;
      out[v * 4 + 1] = 0.55;
      out[v * 4 + 2] = 0.55;
    } else {
      const hue = (bone * 0.61803398875) % 1;
      const [r, g, b] = hslToRgb(hue, 0.72, 0.55);
      // Darken weakly weighted vertices slightly so weight strength reads.
      const k = Math.min(1, Math.max(0.35, Math.abs(w)));
      out[v * 4] = r * k;
      out[v * 4 + 1] = g * k;
      out[v * 4 + 2] = b * k;
    }
    out[v * 4 + 3] = 1;
  }
  return out;
}

function hslToRgb(h: number, s: number, l: number): [number, number, number] {
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const hp = h * 6;
  const x = c * (1 - Math.abs((hp % 2) - 1));
  let r = 0;
  let g = 0;
  let b = 0;
  if (hp < 1) [r, g, b] = [c, x, 0];
  else if (hp < 2) [r, g, b] = [x, c, 0];
  else if (hp < 3) [r, g, b] = [0, c, x];
  else if (hp < 4) [r, g, b] = [0, x, c];
  else if (hp < 5) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  const m = l - c / 2;
  return [r + m, g + m, b + m];
}

export class BrfSceneController {
  private readonly THREE: ThreeModule;
  private readonly container: HTMLElement;
  private readonly renderer: THREE.WebGLRenderer;
  private readonly scene: THREE.Scene;
  private readonly camera: THREE.PerspectiveCamera;
  private readonly controls: OrbitControls;
  private readonly group: THREE.Group;
  private readonly grid: THREE.GridHelper;
  private readonly resizeObs: ResizeObserver;
  private raf = 0;
  private dirty = true;
  private disposed = false;

  private entries = new Map<string, EntryView>();
  private options: SceneOptions = { ...DEFAULT_SCENE_OPTIONS };
  private skeleton: BrfSkeletonOut | null = null;
  private pose: SkeletonPose | null = null;
  private bodies: BrfBodyOut[] | null = null;
  private skeletonGroup: THREE.Group | null = null;
  private bodyObject: THREE.LineSegments | null = null;
  private bodySignature = "";

  private textureLoader: THREE.TextureLoader;
  private textureCache = new Map<string, THREE.Texture>();
  private checkerTexture: THREE.DataTexture;

  constructor(
    THREE: ThreeModule,
    OrbitControlsCtor: OrbitControlsCtor,
    container: HTMLElement,
  ) {
    this.THREE = THREE;
    this.container = container;
    const renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.domElement.style.display = "block";
    renderer.domElement.style.width = "100%";
    renderer.domElement.style.height = "100%";
    renderer.domElement.setAttribute("aria-label", "3B model görünümü");
    container.appendChild(renderer.domElement);
    this.renderer = renderer;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x23262d);
    this.scene = scene;

    const camera = new THREE.PerspectiveCamera(45, 1, 0.1, 10000);
    camera.position.set(3, 2.4, 4.2);
    this.camera = camera;

    const controls = new OrbitControlsCtor(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.dampingFactor = 0.08;
    this.controls = controls;

    scene.add(new THREE.HemisphereLight(0xffffff, 0x3a3f4a, 1.1));
    const sun = new THREE.DirectionalLight(0xffffff, 2.0);
    sun.position.set(5, 8, 3);
    scene.add(sun);

    // BRF Z-up -> three.js Y-up: -90 degree X rotation.
    const group = new THREE.Group();
    group.rotation.x = -Math.PI / 2;
    scene.add(group);
    this.group = group;

    const grid = new THREE.GridHelper(10, 10, 0x4a505c, 0x33383f);
    scene.add(grid);
    this.grid = grid;

    const pattern = buildCheckerPattern(128, 8);
    const checker = new THREE.DataTexture(
      pattern,
      128,
      128,
      THREE.RGBAFormat,
    );
    checker.wrapS = THREE.RepeatWrapping;
    checker.wrapT = THREE.RepeatWrapping;
    checker.magFilter = THREE.LinearFilter;
    checker.minFilter = THREE.LinearFilter;
    checker.colorSpace = THREE.SRGBColorSpace;
    checker.needsUpdate = true;
    this.checkerTexture = checker;
    this.textureLoader = new THREE.TextureLoader();

    this.applySize();
    this.resizeObs = new ResizeObserver(() => this.applySize());
    this.resizeObs.observe(container);

    const tick = () => {
      if (this.disposed) return;
      this.raf = requestAnimationFrame(tick);
      const moved = this.controls.update();
      if (moved || this.dirty) {
        this.renderer.render(this.scene, this.camera);
        this.dirty = false;
      }
    };
    tick();
  }

  private applySize(): void {
    const w = this.container.clientWidth || 640;
    const h = this.container.clientHeight || 480;
    this.renderer.setSize(w, h, false);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
    this.dirty = true;
  }

  // --- Mesh inputs ---------------------------------------------------------

  setMeshes(inputs: SceneMeshInput[]): void {
    const keep = new Set(inputs.map((i) => i.key));
    for (const [key, entry] of [...this.entries]) {
      if (!keep.has(key)) {
        this.removeEntry(entry);
        this.entries.delete(key);
      }
    }
    for (const input of inputs) {
      const existing = this.entries.get(input.key);
      if (existing) {
        existing.input = input;
      } else {
        this.entries.set(input.key, this.createEntry(input));
      }
    }
    this.applyAll();
  }

  private createEntry(input: SceneMeshInput): EntryView {
    const THREE = this.THREE;
    const geoData = input.geometry;
    const basePositions = new Float32Array(geoData.positions);
    const baseNormals = new Float32Array(geoData.normals);
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute(
      "position",
      new THREE.BufferAttribute(new Float32Array(basePositions), 3),
    );
    geometry.setAttribute(
      "normal",
      new THREE.BufferAttribute(new Float32Array(baseNormals), 3),
    );
    if (geoData.uvs) {
      geometry.setAttribute(
        "uv",
        new THREE.BufferAttribute(new Float32Array(geoData.uvs), 2),
      );
    }
    if (geoData.indices.length > 0) {
      geometry.setIndex(new THREE.BufferAttribute(geoData.indices, 1));
    }
    if (!geoData.hasNormals) {
      geometry.computeVertexNormals();
      const n = geometry.getAttribute("normal");
      if (n) baseNormals.set(n.array as Float32Array);
    }

    const material = new THREE.MeshStandardMaterial({
      color: 0xb8bcc2,
      roughness: 0.85,
      metalness: 0,
      side: THREE.DoubleSide,
      vertexColors: false,
    });

    const mesh = new THREE.Mesh(geometry, material);
    mesh.name = input.key;
    mesh.frustumCulled = false;
    this.group.add(mesh);

    return {
      input,
      mesh,
      material,
      geometry,
      basePositions,
      baseNormals,
      currentPositions: new Float32Array(basePositions),
      currentNormals: new Float32Array(baseNormals),
      morphCache: new Map(),
      normalsOverlay: null,
      normalsSignature: "",
      materialSignature: "",
    };
  }

  private removeEntry(entry: EntryView): void {
    if (entry.normalsOverlay) {
      safeDisposeObject(entry.normalsOverlay);
      entry.normalsOverlay = null;
    }
    this.group.remove(entry.mesh);
    entry.geometry.dispose();
    entry.material.dispose();
  }

  // --- Options / data sync -------------------------------------------------

  setOptions(opts: SceneOptions): void {
    this.options = { ...opts };
    this.applyAll();
  }

  setSkeleton(skeleton: BrfSkeletonOut | null, pose: SkeletonPose | null): void {
    this.skeleton = skeleton;
    this.pose = pose;
    this.applyAll();
  }

  setBodies(bodies: BrfBodyOut[] | null): void {
    this.bodies = bodies;
    this.applyAll();
  }

  private applyAll(): void {
    const opts = this.options;
    this.grid.visible = opts.showGrid;

    const showSkeleton = opts.showSkeleton && !!this.skeleton && !!this.pose;
    if (showSkeleton) this.refreshSkeletonOverlay();
    else if (this.skeletonGroup) {
      safeDisposeObject(this.skeletonGroup);
      this.skeletonGroup = null;
    }

    this.refreshBodiesOverlay();

    for (const entry of this.entries.values()) {
      this.applyDisplay(entry);
      this.applyMaterial(entry);
      this.refreshNormalsOverlay(entry);
    }
    this.dirty = true;
  }

  private applyDisplay(entry: EntryView): void {
    const opts = this.options;
    const view = entry.input.view;
    let displayPos = entry.basePositions;
    let displayNrm = entry.baseNormals;

    const frameCount = view.extraFrames.length;
    if (opts.morphFrame > 0 && opts.morphFrame <= frameCount) {
      let cached = entry.morphCache.get(opts.morphFrame);
      if (!cached) {
        const frame = view.extraFrames[opts.morphFrame - 1];
        const fpos = decodeF32(frame.positions);
        const fnrm = decodeF32(frame.normals);
        if (fpos.length > 0) {
          const positions = new Float32Array(displayPos.length);
          const normals = new Float32Array(displayNrm.length);
          const posIdx = entry.input.geometry.posIndices;
          const vc = entry.input.geometry.vertexCount;
          for (let v = 0; v < vc; v++) {
            const pi = posIdx ? posIdx[v] : v;
            if (pi >= 0 && pi * 3 + 2 < fpos.length) {
              positions[v * 3] = fpos[pi * 3];
              positions[v * 3 + 1] = fpos[pi * 3 + 1];
              positions[v * 3 + 2] = fpos[pi * 3 + 2];
            } else {
              positions[v * 3] = entry.basePositions[v * 3];
              positions[v * 3 + 1] = entry.basePositions[v * 3 + 1];
              positions[v * 3 + 2] = entry.basePositions[v * 3 + 2];
            }
            if (v * 3 + 2 < fnrm.length) {
              normals[v * 3] = fnrm[v * 3];
              normals[v * 3 + 1] = fnrm[v * 3 + 1];
              normals[v * 3 + 2] = fnrm[v * 3 + 2];
            } else {
              normals[v * 3] = entry.baseNormals[v * 3];
              normals[v * 3 + 1] = entry.baseNormals[v * 3 + 1];
              normals[v * 3 + 2] = entry.baseNormals[v * 3 + 2];
            }
          }
          cached = { positions, normals };
          entry.morphCache.set(opts.morphFrame, cached);
        }
      }
      if (cached) {
        displayPos = cached.positions;
        displayNrm = cached.normals;
      }
    }

    if (
      this.pose?.skin &&
      entry.input.view.skinGroups.length > 0 &&
      entry.input.skin.totalInfluences > 0 &&
      this.pose.boneCount > 0
    ) {
      const skinned = skinPositions(
        displayPos,
        entry.input.skin,
        this.pose.skin,
        this.pose.boneCount,
      );
      entry.currentPositions.set(skinned);
    } else {
      entry.currentPositions.set(displayPos);
    }
    entry.currentNormals.set(displayNrm);

    const posAttr = entry.geometry.getAttribute("position") as THREE.BufferAttribute;
    (posAttr.array as Float32Array).set(entry.currentPositions);
    posAttr.needsUpdate = true;
    const nrmAttr = entry.geometry.getAttribute("normal") as THREE.BufferAttribute;
    if (nrmAttr) {
      (nrmAttr.array as Float32Array).set(entry.currentNormals);
      nrmAttr.needsUpdate = true;
    }

    const uvAttr = entry.geometry.getAttribute("uv") as THREE.BufferAttribute | undefined;
    if (uvAttr && entry.input.geometry.uvs) {
      const uvs = new Float32Array(entry.input.geometry.uvs);
      if (opts.flipUvV) {
        for (let i = 1; i < uvs.length; i += 2) uvs[i] = 1 - uvs[i];
      }
      (uvAttr.array as Float32Array).set(uvs);
      uvAttr.needsUpdate = true;
    }
  }

  private textureForSlot(
    slot: TextureSlotState,
    srgb: boolean,
  ): THREE.Texture | null {
    if (slot.state === "ok" && slot.url) {
      const key = `${srgb ? "s" : "l"}:${slot.url}`;
      const cached = this.textureCache.get(key);
      if (cached) return cached;
      const tex = this.textureLoader.load(
        slot.url,
        () => {
          this.dirty = true;
        },
        undefined,
        () => {
          this.dirty = true;
        },
      );
      tex.flipY = true;
      tex.wrapS = this.THREE.RepeatWrapping;
      tex.wrapT = this.THREE.RepeatWrapping;
      tex.colorSpace = srgb ? this.THREE.SRGBColorSpace : this.THREE.NoColorSpace;
      tex.needsUpdate = true;
      // A failed load keeps the checker fallback drawn under it; mark by
      // caching only on load? The renderer simply shows nothing for a broken
      // image, so we also set a data error handler via the texture's image.
      this.textureCache.set(key, tex);
      return tex;
    }
    if (slot.state === "missing" || slot.state === "error") {
      return this.checkerTexture;
    }
    return null;
  }

  private applyMaterial(entry: EntryView): void {
    const THREE = this.THREE;
    const opts = this.options;
    const mat = entry.material;
    const view = entry.input.view;
    const materialFlags = decodeMaterialFlags(view.material?.flags ?? 0);
    const t = entry.input.textures;
    const signature = [
      opts.wireframe,
      opts.paintMode,
      opts.colorOrder,
      view.material?.flags ?? 0,
      t.diffuseA.state,
      t.diffuseA.url ?? "",
      t.bump.state,
      t.bump.url ?? "",
      t.specular.state,
      t.specular.url ?? "",
    ].join("|");
    // Re-applying every animation frame must not bump needsUpdate: that would
    // recompile the shader program per frame on large models.
    if (signature === entry.materialSignature) return;
    entry.materialSignature = signature;

    const wantsVertexColors =
      opts.paintMode === "vertexColor" || opts.paintMode === "skinning";
    mat.vertexColors = wantsVertexColors;

    if (wantsVertexColors) {
      let colors: Float32Array | null = null;
      if (opts.paintMode === "vertexColor") {
        if (entry.input.geometry.colorWords) {
          colors = expandColors(entry.input.geometry.colorWords, opts.colorOrder);
        } else {
          colors = new Float32Array(entry.input.geometry.vertexCount * 4).fill(1);
        }
      } else {
        colors = skinningVertexColors(entry.input.skin);
      }
      const attr = entry.geometry.getAttribute("color") as THREE.BufferAttribute | null;
      if (attr) {
        (attr.array as Float32Array).set(colors);
        attr.needsUpdate = true;
      } else {
        entry.geometry.setAttribute(
          "color",
          new THREE.BufferAttribute(colors, 4),
        );
      }
    }

    mat.wireframe = opts.wireframe;
    mat.map = null;
    mat.bumpMap = null;
    mat.roughnessMap = null;
    mat.metalnessMap = null;
    mat.color.setHex(0xb8bcc2);
    mat.bumpScale = 1;

    switch (opts.paintMode) {
      case "texture": {
        const diffuse = this.textureForSlot(entry.input.textures.diffuseA, true);
        if (diffuse) {
          mat.map = diffuse;
          mat.color.setHex(0xffffff);
        }
        if (entry.input.textures.bump.state === "ok") {
          const bump = this.textureForSlot(entry.input.textures.bump, false);
          if (bump) {
            mat.bumpMap = bump;
            mat.bumpScale = materialFlags.invertBumpmap ? -1 : 1;
          }
        }
        break;
      }
      case "bump": {
        const bump = this.textureForSlot(entry.input.textures.bump, false);
        mat.map = bump;
        mat.color.setHex(0xffffff);
        if (bump) {
          mat.bumpMap = bump;
          mat.bumpScale = materialFlags.invertBumpmap ? -1 : 1;
        }
        break;
      }
      case "specular": {
        const spec = this.textureForSlot(entry.input.textures.specular, true);
        mat.map = spec;
        mat.color.setHex(0xffffff);
        break;
      }
      case "vertexColor":
      case "skinning":
      case "solid":
      default:
        break;
    }

    // Material flags: blending / alpha test / depth from the BRF material.
    const transparentMode =
      materialFlags.transparency === 1 ||
      materialFlags.transparency === 2 ||
      materialFlags.transparency === 4 ||
      materialFlags.transparency === 3;
    mat.transparent = transparentMode || materialFlags.transparency === 7;
    mat.opacity = 1;
    mat.alphaTest =
      materialFlags.alphaTest === 1
        ? 0.1
        : materialFlags.alphaTest === 2
          ? 0.5
          : materialFlags.alphaTest === 3
            ? 0.75
            : 0;
    mat.blending =
      materialFlags.transparency === 2 || materialFlags.transparency === 4
        ? THREE.AdditiveBlending
        : materialFlags.transparency === 3
          ? THREE.MultiplyBlending
          : THREE.NormalBlending;
    mat.depthWrite = !materialFlags.noZWrite && !mat.transparent;
    mat.depthTest = !materialFlags.noDepthTest;
    mat.side = THREE.DoubleSide;
    mat.needsUpdate = true;
  }

  private refreshNormalsOverlay(entry: EntryView): void {
    const THREE = this.THREE;
    const opts = this.options;
    if (!opts.showNormals) {
      if (entry.normalsOverlay) entry.normalsOverlay.visible = false;
      return;
    }
    const count = Math.max(1, this.entries.size);
    const cap = Math.max(1000, Math.floor(24000 / count));
    const diag = this.diagonalOf(entry.basePositions);
    const scale = Math.max(1e-4, diag * 0.035);
    const lines = buildNormalLines(
      entry.currentPositions,
      entry.currentNormals,
      scale,
      cap,
    );
    const signature = `${opts.morphFrame}|${this.pose?.skin ? 1 : 0}|${count}|${lines.sampled}|${lines.total}`;
    if (entry.normalsOverlay && entry.normalsSignature === signature) {
      entry.normalsOverlay.visible = true;
      const attr = entry.normalsOverlay.geometry.getAttribute(
        "position",
      ) as THREE.BufferAttribute;
      (attr.array as Float32Array).set(lines.positions);
      attr.needsUpdate = true;
      entry.normalsOverlay.geometry.computeBoundingSphere();
      return;
    }
    if (entry.normalsOverlay) {
      safeDisposeObject(entry.normalsOverlay);
      entry.normalsOverlay = null;
    }
    if (lines.segmentCount === 0) return;
    const geo = new THREE.BufferGeometry();
    geo.setAttribute("position", new THREE.BufferAttribute(lines.positions, 3));
    const mat = new THREE.LineBasicMaterial({
      color: 0x7fd4ff,
      depthTest: false,
      transparent: true,
      opacity: 0.85,
    });
    const obj = new THREE.LineSegments(geo, mat);
    obj.renderOrder = 4;
    obj.frustumCulled = false;
    this.group.add(obj);
    entry.normalsOverlay = obj;
    entry.normalsSignature = signature;
  }

  private diagonalOf(positions: Float32Array): number {
    let minX = Infinity;
    let minY = Infinity;
    let minZ = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    let maxZ = -Infinity;
    for (let i = 0; i + 2 < positions.length; i += 3) {
      const x = positions[i];
      const y = positions[i + 1];
      const z = positions[i + 2];
      if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(z)) continue;
      if (x < minX) minX = x;
      if (y < minY) minY = y;
      if (z < minZ) minZ = z;
      if (x > maxX) maxX = x;
      if (y > maxY) maxY = y;
      if (z > maxZ) maxZ = z;
    }
    if (!Number.isFinite(minX)) return 1;
    const dx = maxX - minX;
    const dy = maxY - minY;
    const dz = maxZ - minZ;
    return Math.max(0.001, Math.hypot(dx, dy, dz));
  }

  private refreshSkeletonOverlay(): void {
    const THREE = this.THREE;
    const skeleton = this.skeleton;
    const pose = this.pose;
    if (!skeleton || !pose) return;
    if (this.skeletonGroup) {
      safeDisposeObject(this.skeletonGroup);
      this.skeletonGroup = null;
    }
    const group = new THREE.Group();
    const n = Math.min(skeleton.bones.length, pose.boneCount);
    const segs: number[] = [];
    for (let i = 0; i < n; i++) {
      const p = skeleton.bones[i].parent;
      if (p >= 0 && p < n && p !== i) {
        segs.push(
          pose.positions[p * 3],
          pose.positions[p * 3 + 1],
          pose.positions[p * 3 + 2],
          pose.positions[i * 3],
          pose.positions[i * 3 + 1],
          pose.positions[i * 3 + 2],
        );
      }
    }
    if (segs.length > 0) {
      const geo = new THREE.BufferGeometry();
      geo.setAttribute(
        "position",
        new THREE.BufferAttribute(Float32Array.from(segs), 3),
      );
      const mat = new THREE.LineBasicMaterial({
        color: 0xffb347,
        depthTest: false,
        transparent: true,
        opacity: 0.95,
      });
      const lines = new THREE.LineSegments(geo, mat);
      lines.renderOrder = 6;
      lines.frustumCulled = false;
      group.add(lines);
    }
    if (n > 0) {
      const pgeo = new THREE.BufferGeometry();
      pgeo.setAttribute(
        "position",
        new THREE.BufferAttribute(new Float32Array(pose.positions.slice(0, n * 3)), 3),
      );
      let radius = 1;
      for (const entry of this.entries.values()) {
        radius = Math.max(radius, this.diagonalOf(entry.basePositions) / 2);
      }
      const pmat = new THREE.PointsMaterial({
        color: 0x66e0ff,
        size: Math.max(0.01, radius * 0.045),
        sizeAttenuation: true,
        depthTest: false,
        transparent: true,
        opacity: 0.95,
      });
      const points = new THREE.Points(pgeo, pmat);
      points.renderOrder = 7;
      points.frustumCulled = false;
      group.add(points);
    }
    this.group.add(group);
    this.skeletonGroup = group;
  }

  private refreshBodiesOverlay(): void {
    const THREE = this.THREE;
    const opts = this.options;
    if (!opts.showBodies || !this.bodies) {
      if (this.bodyObject) this.bodyObject.visible = false;
      return;
    }
    const signature = `${this.bodies.length}:${this.bodies.reduce((a, b) => a + b.polygonCount + b.partCount, 0)}`;
    if (this.bodyObject && this.bodySignature === signature) {
      this.bodyObject.visible = true;
      return;
    }
    if (this.bodyObject) {
      safeDisposeObject(this.bodyObject);
      this.bodyObject = null;
    }
    const lines = buildBodyLines(this.bodies, 200000);
    if (lines.segmentCount === 0) return;
    const geo = new THREE.BufferGeometry();
    geo.setAttribute("position", new THREE.BufferAttribute(lines.positions, 3));
    const mat = new THREE.LineBasicMaterial({
      color: 0x66ff99,
      depthTest: false,
      transparent: true,
      opacity: 0.65,
    });
    const obj = new THREE.LineSegments(geo, mat);
    obj.renderOrder = 5;
    obj.frustumCulled = false;
    this.group.add(obj);
    this.bodyObject = obj;
    this.bodySignature = signature;
  }

  // --- Camera / framing ----------------------------------------------------

  /**
   * Render now and return a small square portrait (upper part of the view,
   * where a framed character's head and chest are) as a PNG data URL.
   * Read right after render, so preserveDrawingBuffer is not needed.
   */
  snapshot(size = 128): string | null {
    if (this.disposed) return null;
    this.renderer.render(this.scene, this.camera);
    const src = this.renderer.domElement;
    const w = src.width;
    const h = src.height;
    if (!w || !h) return null;
    const side = Math.min(w, h * 0.6);
    const out = document.createElement("canvas");
    out.width = size;
    out.height = size;
    const g = out.getContext("2d");
    if (!g) return null;
    g.drawImage(src, (w - side) / 2, h * 0.03, side, side, 0, 0, size, size);
    return out.toDataURL("image/png");
  }

  /** Frame every visible mesh (focus shortcut F). */
  frameAll(): void {
    const THREE = this.THREE;
    let minX = Infinity;
    let minY = Infinity;
    let minZ = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    let maxZ = -Infinity;
    for (const entry of this.entries.values()) {
      const p = entry.currentPositions;
      for (let i = 0; i + 2 < p.length; i += 3) {
        const x = p[i];
        const y = p[i + 1];
        const z = p[i + 2];
        if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(z)) continue;
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (z < minZ) minZ = z;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
        if (z > maxZ) maxZ = z;
      }
    }
    if (!Number.isFinite(minX)) return;
    const center = new THREE.Vector3(
      (minX + maxX) / 2,
      (minY + maxY) / 2,
      (minZ + maxZ) / 2,
    );
    const size = new THREE.Vector3(maxX - minX, maxY - minY, maxZ - minZ);
    const radius = Math.max(0.001, size.length() / 2);
    const centerUp = center
      .clone()
      .applyEuler(new THREE.Euler(-Math.PI / 2, 0, 0));
    const dirVec = new THREE.Vector3(1.3, 0.9, 1.7).normalize();
    const vHalf = THREE.MathUtils.degToRad(this.camera.fov) / 2;
    const hHalf = Math.atan(Math.tan(vHalf) * Math.max(0.05, this.camera.aspect));
    const fitDist = radius / Math.sin(Math.max(0.05, Math.min(vHalf, hHalf)));
    this.camera.position.copy(centerUp).addScaledVector(dirVec, fitDist);
    this.camera.near = Math.max(0.001, radius / 1000);
    this.camera.far = Math.max(1000, radius * 100);
    this.camera.updateProjectionMatrix();
    this.controls.target.copy(centerUp);
    this.controls.update();

    const sizeUpY = size.z; // BRF Z height becomes Y-up height.
    this.grid.position.set(
      centerUp.x,
      centerUp.y - sizeUpY / 2 - radius * 0.01,
      centerUp.z,
    );
    const s = Math.max(0.001, (radius * 2) / 10);
    this.grid.scale.set(s, 1, s);
    this.dirty = true;
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    cancelAnimationFrame(this.raf);
    this.resizeObs.disconnect();
    this.controls.dispose();
    for (const entry of this.entries.values()) this.removeEntry(entry);
    this.entries.clear();
    if (this.skeletonGroup) safeDisposeObject(this.skeletonGroup);
    if (this.bodyObject) safeDisposeObject(this.bodyObject);
    for (const tex of this.textureCache.values()) tex.dispose();
    this.textureCache.clear();
    this.checkerTexture.dispose();
    this.grid.material.dispose();
    this.grid.geometry.dispose();
    this.renderer.dispose();
    // Free the WebGL context now: views remount often (upgrade tree
    // portraits) and browsers cap live contexts at about 16.
    this.renderer.forceContextLoss();
    this.renderer.domElement.remove();
  }
}
