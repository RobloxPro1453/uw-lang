// Interactive Three.js WebGL 3D Calradia Terrain Viewport (Map Editor 2.0 Phase 2).
// Renders the real Warband `map.txt` 3D mesh with cartographic biome colors,
// OrbitControls, live elevation exaggeration, wireframe toggle, 3D settlement
// markers, and draped spatial zones / patrol routes.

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

export interface Map3DProjectPin {
  id: string;
  label: string;
  x: number;
  y: number;
  kind: string;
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
  onSelectNativeParty?: (id: string) => void;
  onSelectProjectParty?: (id: string) => void;
}

function sampleElevation(mesh: MapTerrainMeshResult, wx: number, wy: number): number {
  const g = mesh.gridSize;
  if (g <= 1 || mesh.heightGrid.length < g * g) return 0;
  const worldW = Math.max(1e-3, mesh.maxX - mesh.minX);
  const worldH = Math.max(1e-3, mesh.maxY - mesh.minY);
  const fx = ((wx - mesh.minX) / worldW) * (g - 1);
  const fy = ((wy - mesh.minY) / worldH) * (g - 1);
  const x0 = Math.max(0, Math.min(g - 1, Math.floor(fx)));
  const y0 = Math.max(0, Math.min(g - 1, Math.floor(fy)));
  const x1 = Math.min(g - 1, x0 + 1);
  const y1 = Math.min(g - 1, y0 + 1);
  const tx = Math.max(0, Math.min(1, fx - x0));
  const ty = Math.max(0, Math.min(1, fy - y0));
  const z00 = mesh.heightGrid[y0 * g + x0] ?? 0;
  const z10 = mesh.heightGrid[y0 * g + x1] ?? 0;
  const z01 = mesh.heightGrid[y1 * g + x0] ?? 0;
  const z11 = mesh.heightGrid[y1 * g + x1] ?? 0;
  const zx0 = z00 + (z10 - z00) * tx;
  const zx1 = z01 + (z11 - z01) * tx;
  return zx0 + (zx1 - zx0) * ty;
}

export default function MapTerrain3D({
  workspace,
  dark,
  nativeParties,
  projectPins,
  zones,
  showBase,
  showZones,
  hudStyle,
  onSelectNativeParty,
  onSelectProjectParty,
}: Props) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const [mesh, setMesh] = useState<MapTerrainMeshResult | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [elevScale, setElevScale] = useState(1.8);
  const [wireframe, setWireframe] = useState(false);
  const [hoverInfo, setHoverInfo] = useState<{ label?: string; x: number; y: number; z: number } | null>(null);

  const terrainMeshRef = useRef<THREE.Mesh | null>(null);
  const terrainMatRef = useRef<THREE.MeshBasicMaterial | null>(null);
  const overlaysGroupRef = useRef<THREE.Group | null>(null);
  const pickablePinsRef = useRef<THREE.Object3D[]>([]);
  const resetCamRef = useRef<(() => void) | null>(null);
  const threeRef = useRef<typeof THREE | null>(null);
  const onSelectNativeRef = useRef(onSelectNativeParty);
  onSelectNativeRef.current = onSelectNativeParty;
  const onSelectProjectRef = useRef(onSelectProjectParty);
  onSelectProjectRef.current = onSelectProjectParty;
  const elevScaleRef = useRef(elevScale);
  elevScaleRef.current = elevScale;

  // Load 3D terrain mesh from Rust backend whenever workspace or dark theme changes.
  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    api
      .readMapTerrainMesh(workspace, dark)
      .then((res) => {
        if (cancelled) return;
        setMesh(res);
        setLoading(false);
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

  // Initialize Three.js WebGL scene + terrain mesh once mesh data arrives.
  useEffect(() => {
    const host = hostRef.current;
    if (!host || !mesh) return;
    let disposed = false;
    let animId = 0;
    let ro: ResizeObserver | null = null;
    let renderer: THREE.WebGLRenderer | null = null;
    let controls: { update: () => void; dispose: () => void; target: THREE.Vector3 } | null = null;
    let terrainGeo: THREE.BufferGeometry | null = null;
    let terrainMat: THREE.MeshBasicMaterial | null = null;
    let detachDomEvents: (() => void) | null = null;

    void loadThree()
      .then(({ THREE: T, OrbitControls }) => {
        if (disposed || !hostRef.current) return;
        threeRef.current = T;

        const w = Math.max(host.clientWidth, 1);
        const h = Math.max(host.clientHeight, 1);

        const scene = new T.Scene();
        scene.background = new T.Color(dark ? 0x0d1520 : 0x9ab6d0);

        const cx = (mesh.minX + mesh.maxX) / 2;
        const cy = (mesh.minY + mesh.maxY) / 2;
        const span = Math.max(mesh.maxX - mesh.minX, mesh.maxY - mesh.minY, 80);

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

        // Decode base64 little-endian [worldX, worldY, worldZ] -> Three.js [worldX, worldZ, -worldY].
        const posBytes = b64Bytes(mesh.positions);
        const colBytes = b64Bytes(mesh.colors);
        const view = new DataView(posBytes.buffer, posBytes.byteOffset, posBytes.byteLength);
        const vertCount = Math.floor(posBytes.byteLength / 12);
        const positions = new Float32Array(vertCount * 3);
        for (let i = 0; i < vertCount; i++) {
          const wx = view.getFloat32(i * 12, true);
          const wy = view.getFloat32(i * 12 + 4, true);
          const wz = view.getFloat32(i * 12 + 8, true);
          positions[i * 3] = wx;
          positions[i * 3 + 1] = wz;
          positions[i * 3 + 2] = -wy;
        }

        terrainGeo = new T.BufferGeometry();
        terrainGeo.setAttribute("position", new T.BufferAttribute(positions, 3));
        terrainGeo.setAttribute("color", new T.BufferAttribute(colBytes, 3, true));
        terrainGeo.computeBoundingSphere();

        terrainMat = new T.MeshBasicMaterial({
          vertexColors: true,
          side: T.DoubleSide,
          wireframe,
        });
        terrainMatRef.current = terrainMat;

        const tMesh = new T.Mesh(terrainGeo, terrainMat);
        tMesh.scale.set(1, elevScale, 1);
        terrainMeshRef.current = tMesh;
        scene.add(tMesh);

        const overlayGroup = new T.Group();
        overlaysGroupRef.current = overlayGroup;
        scene.add(overlayGroup);

        // Raycaster for 3D settlement pin picking + live terrain (X, Y, Z) coordinate HUD.
        const raycaster = new T.Raycaster();
        const ndc = new T.Vector2();
        let downX = 0;
        let downY = 0;
        const domEl = renderer.domElement;

        const updateNdc = (ev: PointerEvent): boolean => {
          const rect = domEl.getBoundingClientRect();
          if (rect.width <= 0 || rect.height <= 0) return false;
          ndc.x = ((ev.clientX - rect.left) / rect.width) * 2 - 1;
          ndc.y = -((ev.clientY - rect.top) / rect.height) * 2 + 1;
          return true;
        };

        const onPointerDown = (ev: PointerEvent) => {
          downX = ev.clientX;
          downY = ev.clientY;
        };

        const onPointerMove = (ev: PointerEvent) => {
          if (ev.buttons !== 0 || !updateNdc(ev)) return;
          raycaster.setFromCamera(ndc, camera);
          const pinHits = raycaster.intersectObjects(pickablePinsRef.current, false);
          if (pinHits.length > 0) {
            const hit = pinHits[0]!;
            const ud = hit.object.userData as {
              pinLabel?: string;
              worldX?: number;
              worldY?: number;
              worldZ?: number;
            };
            domEl.style.cursor = "pointer";
            setHoverInfo({
              label: ud.pinLabel,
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
              setHoverInfo({
                x: p.x,
                y: -p.z,
                z: p.y / Math.max(0.1, elevScaleRef.current),
              });
              return;
            }
          }
          setHoverInfo(null);
        };

        const onPointerUp = (ev: PointerEvent) => {
          if (ev.button !== 0) return;
          if (Math.hypot(ev.clientX - downX, ev.clientY - downY) > 5) return;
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
        };

        domEl.addEventListener("pointerdown", onPointerDown);
        domEl.addEventListener("pointermove", onPointerMove);
        domEl.addEventListener("pointerup", onPointerUp);
        domEl.addEventListener("pointerleave", onPointerLeave);
        detachDomEvents = () => {
          domEl.removeEventListener("pointerdown", onPointerDown);
          domEl.removeEventListener("pointermove", onPointerMove);
          domEl.removeEventListener("pointerup", onPointerUp);
          domEl.removeEventListener("pointerleave", onPointerLeave);
        };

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
      overlaysGroupRef.current = null;
      resetCamRef.current = null;
    };
    // Elevation/wireframe & overlays update incrementally in dedicated effects below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mesh, dark]);

  // Live update elevation exaggeration & wireframe without rebuilding geometry.
  useEffect(() => {
    if (terrainMeshRef.current) {
      terrainMeshRef.current.scale.set(1, elevScale, 1);
    }
    if (terrainMatRef.current) {
      terrainMatRef.current.wireframe = wireframe;
    }
  }, [elevScale, wireframe]);

  // Rebuild 3D pins (settlements + project parties) and draped 3D spatial zones/routes.
  useEffect(() => {
    const T = threeRef.current;
    const group = overlaysGroupRef.current;
    if (!T || !group || !mesh) return;

    group.traverse((obj) => {
      const m = obj as THREE.Mesh;
      m.geometry?.dispose?.();
      if (Array.isArray(m.material)) m.material.forEach((mat) => mat.dispose());
      else m.material?.dispose?.();
    });
    group.clear();
    const pickable: THREE.Object3D[] = [];

    const elevAt = (wx: number, wy: number) => Math.max(0, sampleElevation(mesh, wx, wy)) * elevScale;

    // 1. Native settlement markers (towns & castles)
    if (showBase && nativeParties.length > 0) {
      const townGeo = new T.ConeGeometry(1.1, 3.0, 6);
      const townMat = new T.MeshBasicMaterial({ color: 0xeab308 });
      const castleGeo = new T.BoxGeometry(1.2, 2.0, 1.2);
      const castleMat = new T.MeshBasicMaterial({ color: 0x94a3b8 });
      const villageGeo = new T.SphereGeometry(0.45, 6, 6);
      const villageMat = new T.MeshBasicMaterial({ color: 0x64748b });

      for (const p of nativeParties) {
        const rawZ = Math.max(0, sampleElevation(mesh, p.x, p.y));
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

    // 2. Project parties (accent glowing towers)
    if (projectPins.length > 0) {
      const projGeo = new T.CylinderGeometry(0.4, 1.1, 4.4, 8);
      const projMat = new T.MeshBasicMaterial({ color: 0x38bdf8 });
      for (const p of projectPins) {
        const rawZ = Math.max(0, sampleElevation(mesh, p.x, p.y));
        const y = rawZ * elevScale;
        const pin = new T.Mesh(projGeo, projMat);
        pin.position.set(p.x, y + 2.3, -p.y);
        pin.userData = {
          pinSource: "project",
          pinId: p.id,
          pinLabel: p.label || p.id,
          worldX: p.x,
          worldY: p.y,
          worldZ: rawZ,
        };
        group.add(pin);
        pickable.push(pin);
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
  }, [mesh, elevScale, nativeParties, projectPins, zones, showBase, showZones]);

  return (
    <div style={{ position: "absolute", inset: 0, overflow: "hidden" }}>
      <div
        ref={hostRef}
        onDoubleClick={() => resetCamRef.current?.()}
        style={{ width: "100%", height: "100%", cursor: "grab" }}
      />

      {loading && (
        <div
          style={{
            ...hudStyle,
            position: "absolute",
            top: "50%",
            left: "50%",
            transform: "translate(-50%, -50%)",
            padding: "8px 14px",
            fontSize: 12,
            color: "var(--text)",
          }}
        >
          3B Kalradya arazi ağı yükleniyor…
        </div>
      )}

      {error && !loading && (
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
          fontSize: 11.5,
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
          onClick={() => setWireframe((v) => !v)}
          style={{ height: 22, fontSize: 11 }}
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
          <span className="mono" style={{ fontSize: 11, color: "var(--text-strong)" }}>
            {hoverInfo.label ? `${hoverInfo.label} · ` : ""}
            ({hoverInfo.x.toFixed(1)}, {hoverInfo.y.toFixed(1)}, z={hoverInfo.z.toFixed(1)})
          </span>
        ) : mesh ? (
          <span className="mono" style={{ fontSize: 10.5, color: "var(--faint)" }}>
            {mesh.faceCount.toLocaleString("tr-TR")} üçgen · Sol: Döndür / İğne Seç · Sağ: Kaydır · Tekerlek: Yakınlaştır
          </span>
        ) : null}
      </div>
    </div>
  );
}
