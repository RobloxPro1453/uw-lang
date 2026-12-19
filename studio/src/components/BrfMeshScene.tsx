// BrfMeshScene — reusable multi-mesh BRF viewport (shared by Character
// Studio equipment preview; the Model3d panel keeps its own single-mesh
// scene). Scene setup, disposal, and texture attach follow the Model3d
// panel's proven patterns; geometry building comes from `lib/brfThree`.
//
// Static composition only: every mesh renders in the game's own coordinate
// space (no skinning/posing — the BRF parser does not expand bones, and
// face morphs need parser work). `onError` reports the first load failure
// (or null when everything loaded).

import { useEffect, useRef, useState } from "react";
import type * as THREE from "three";
import type { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { api } from "../api";
import { buildMesh, loadThree, type ThreeModule } from "../lib/brfThree";

export interface BrfSceneMesh {
  key: string;
  path: string;
  meshName: string;
}

interface Props {
  meshes: BrfSceneMesh[];
  height?: number | string;
  onError?: (message: string | null) => void;
}

export default function BrfMeshScene({ meshes, height, onError }: Props) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const threeRef = useRef<ThreeModule | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const groupRef = useRef<THREE.Group | null>(null);
  const gridRef = useRef<THREE.GridHelper | null>(null);
  const addedRef = useRef<THREE.Mesh[]>([]);
  const [sceneReady, setSceneReady] = useState(false);
  const [loading, setLoading] = useState(false);
  const meshesKey = meshes.map((m) => `${m.path}::${m.meshName}`).join("\n");

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    let cancelled = false;
    let cleanupScene: (() => void) | null = null;
    setLoading(true);

    loadThree()
      .then(({ THREE, OrbitControls }) => {
        if (cancelled) return;
        if (!containerRef.current) {
          setLoading(false);
          return;
        }
        const renderer = new THREE.WebGLRenderer({ antialias: true });
        renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
        renderer.outputColorSpace = THREE.SRGBColorSpace;
        renderer.domElement.style.display = "block";
        renderer.domElement.style.width = "100%";
        renderer.domElement.style.height = "100%";
        container.appendChild(renderer.domElement);

        const scene = new THREE.Scene();
        scene.background = new THREE.Color(0x23262d);

        const camera = new THREE.PerspectiveCamera(45, 1, 0.1, 10000);
        camera.position.set(3, 2.4, 4.2);

        const controls = new OrbitControls(camera, renderer.domElement);
        controls.enableDamping = true;
        controls.dampingFactor = 0.08;

        scene.add(new THREE.HemisphereLight(0xffffff, 0x3a3f4a, 1.1));
        const sun = new THREE.DirectionalLight(0xffffff, 2.0);
        sun.position.set(5, 8, 3);
        scene.add(sun);

        // BRF Z-up -> three.js Y-up: -90° X rotation.
        const group = new THREE.Group();
        group.rotation.x = -Math.PI / 2;
        scene.add(group);

        const grid = new THREE.GridHelper(10, 10, 0x4a505c, 0x33383f);
        scene.add(grid);

        threeRef.current = THREE;
        rendererRef.current = renderer;
        sceneRef.current = scene;
        cameraRef.current = camera;
        controlsRef.current = controls;
        groupRef.current = group;
        gridRef.current = grid;

        const applySize = () => {
          const w = container.clientWidth || 640;
          const h = container.clientHeight || 480;
          renderer.setSize(w, h, false);
          camera.aspect = w / h;
          camera.updateProjectionMatrix();
        };
        applySize();
        const resizeObs = new ResizeObserver(applySize);
        resizeObs.observe(container);

        let raf = 0;
        const loop = () => {
          raf = requestAnimationFrame(loop);
          controls.update();
          renderer.render(scene, camera);
        };
        loop();

        cleanupScene = () => {
          cancelAnimationFrame(raf);
          resizeObs.disconnect();
          controls.dispose();
          scene.traverse((obj) => {
            const mesh = obj as THREE.Mesh;
            if (mesh.geometry) mesh.geometry.dispose();
            const mat = (mesh as THREE.Mesh).material as
              | THREE.Material
              | THREE.Material[]
              | undefined;
            if (Array.isArray(mat)) {
              for (const m of mat) m.dispose();
            } else if (mat) {
              (mat as THREE.MeshStandardMaterial).map?.dispose();
              mat.dispose();
            }
          });
          (grid.material as THREE.Material).dispose();
          renderer.dispose();
          renderer.domElement.remove();
          if (rendererRef.current === renderer) rendererRef.current = null;
          if (sceneRef.current === scene) sceneRef.current = null;
          if (cameraRef.current === camera) cameraRef.current = null;
          if (controlsRef.current === controls) controlsRef.current = null;
          if (groupRef.current === group) groupRef.current = null;
          if (gridRef.current === grid) gridRef.current = null;
          if (threeRef.current === THREE) threeRef.current = null;
          addedRef.current = [];
        };

        setSceneReady(true);
        setLoading(false);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        threeRef.current = null;
        setSceneReady(false);
        setLoading(false);
        onError?.(`Sahne başlatılamadı: ${e instanceof Error ? e.message : String(e)}`);
      });

    return () => {
      cancelled = true;
      cleanupScene?.();
    };
    // Scene is built once per mount; mesh changes flow through the meshes
    // effect below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const group = groupRef.current;
    const threeNs = threeRef.current;
    if (!group || !threeNs || !sceneReady) return;
    let cancelled = false;

    const clearAdded = () => {
      for (const mesh of addedRef.current) {
        group.remove(mesh);
        mesh.geometry.dispose();
        const mat = mesh.material as THREE.MeshStandardMaterial;
        mat.map?.dispose();
        mat.dispose();
      }
      addedRef.current = [];
    };
    clearAdded();

    if (meshes.length === 0) {
      setLoading(false);
      onError?.(null);
      return;
    }
    setLoading(true);
    void (async () => {
      const added: THREE.Mesh[] = [];
      let firstError: string | null = null;
      for (const item of meshes) {
        if (cancelled) break;
        try {
          const detail = await api.parseBrfMesh(item.path, item.meshName);
          if (cancelled) break;
          const mesh = buildMesh(threeNs, detail);
          mesh.name = item.key;
          group.add(mesh);
          added.push(mesh);
          // Register immediately: a load cancelled mid-flight must still be
          // removable by cleanup (the post-loop assignment missed those).
          addedRef.current = [...addedRef.current, mesh];
          if (detail.texturePath) {
            const texturePath = detail.texturePath;
            void api
              .convertImageToPngDataUrl(texturePath)
              .then((dataUrl) => {
                if (cancelled) return;
                new threeNs.TextureLoader().load(
                  dataUrl,
                  (tex) => {
                    if (cancelled) {
                      tex.dispose();
                      return;
                    }
                    tex.flipY = true;
                    tex.wrapS = threeNs.RepeatWrapping;
                    tex.wrapT = threeNs.RepeatWrapping;
                    tex.colorSpace = threeNs.SRGBColorSpace;
                    tex.needsUpdate = true;
                    const mat = mesh.material as THREE.MeshStandardMaterial;
                    mat.color.setHex(0xffffff);
                    mat.map = tex;
                    mat.needsUpdate = true;
                  },
                  undefined,
                  () => {
                    /* düz renk kalır; sahne hatası sayılmaz */
                  },
                );
              })
              .catch(() => {
                /* doku dönüşümü başarısızsa düz renk kalır */
              });
          }
        } catch (e: unknown) {
          if (!firstError) {
            firstError = `${item.meshName}: ${e instanceof Error ? e.message : String(e)}`;
          }
        }
      }
      if (cancelled) return;
      setLoading(false);
      onError?.(firstError);
      if (added.length > 0) {
        const camera = cameraRef.current;
        const controls = controlsRef.current;
        if (camera && controls) {
          group.updateMatrixWorld(true);
          const box = new threeNs.Box3();
          for (const mesh of added) box.expandByObject(mesh);
          if (!box.isEmpty()) {
            const center = box.getCenter(new threeNs.Vector3());
            const size = box.getSize(new threeNs.Vector3());
            const radius = Math.max(0.001, size.length() / 2);
            camera.position.set(
              center.x + radius * 1.3,
              center.y + radius * 0.9,
              center.z + radius * 1.7,
            );
            camera.near = Math.max(0.001, radius / 1000);
            camera.far = Math.max(1000, radius * 100);
            camera.updateProjectionMatrix();
            controls.target.copy(center);
            controls.update();
            const grid = gridRef.current;
            if (grid) {
              grid.position.set(center.x, box.min.y, center.z);
              const s = Math.max(0.001, (radius * 2) / 10);
              grid.scale.set(s, 1, s);
            }
          }
        }
      }
    })();

    return () => {
      cancelled = true;
      clearAdded();
    };
    // meshesKey encodes the mesh list; `meshes` contents are read inside.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [meshesKey, sceneReady]);

  return (
    <div
      ref={containerRef}
      style={{
        position: "relative",
        height: height ?? "100%",
        minHeight: 0,
        background: "var(--bg)",
        overflow: "hidden",
      }}
    >
      {loading ? (
        <div
          style={{
            position: "absolute",
            inset: 0,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            color: "var(--muted)",
            fontSize: "var(--fs-md)",
            pointerEvents: "none",
          }}
        >
          Yükleniyor…
        </div>
      ) : null}
    </div>
  );
}
