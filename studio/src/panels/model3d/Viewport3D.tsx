// One three.js viewport (Model3d). Owns a BrfSceneController for the
// lifetime of the mount; props sync imperatively so React re-renders do not
// rebuild geometry or the WebGL context.

import { useEffect, useRef, useState } from "react";
import { loadThree } from "../../lib/brfThree";
import {
  BrfSceneController,
  type SceneMeshInput,
  type SceneOptions,
  type SceneTextureStates,
} from "./scene3d";
import type {
  BrfBodyOut,
  BrfSkeletonOut,
  MeshGeometryData,
  SkeletonPose,
  SkinData,
} from "./viewerMath";

export interface ViewportMeshEntry {
  key: string;
  label: string;
  view: SceneMeshInput["view"];
  geometry: MeshGeometryData;
  skin: SkinData;
  textures: SceneTextureStates;
}

interface Props {
  entries: ViewportMeshEntry[];
  options: SceneOptions;
  skeleton: BrfSkeletonOut | null;
  pose: SkeletonPose | null;
  bodies: BrfBodyOut[] | null;
  /** Increment to re-frame the camera on every visible mesh. */
  focusSignal: number;
  /** Reports WebGL / three load errors (plain Turkish message) or null. */
  onError?: (message: string | null) => void;
  /**
   * Called once the mesh set has stopped changing for a moment, with a
   * function that renders a portrait snapshot (data URL) of the view.
   */
  onSettled?: (snapshot: () => string | null) => void;
}

export default function Viewport3D({
  entries,
  options,
  skeleton,
  pose,
  bodies,
  focusSignal,
  onError,
  onSettled,
}: Props) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const controllerRef = useRef<BrfSceneController | null>(null);
  const [ready, setReady] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const keysSignature = entries.map((e) => e.key).join("|");
  const previousKeysRef = useRef("");
  const onErrorRef = useRef(onError);
  onErrorRef.current = onError;
  const onSettledRef = useRef(onSettled);
  onSettledRef.current = onSettled;

  useEffect(() => {
    let cancelled = false;
    let controller: BrfSceneController | null = null;
    setLoading(true);
    setError(null);
    onErrorRef.current?.(null);
    loadThree()
      .then(({ THREE, OrbitControls }) => {
        if (cancelled) return;
        const container = containerRef.current;
        if (!container) return;
        controller = new BrfSceneController(THREE, OrbitControls, container);
        controllerRef.current = controller;
        setReady(true);
        setLoading(false);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        const msg = e instanceof Error ? e.message : String(e);
        setLoading(false);
        setError(msg);
        onErrorRef.current?.(`3B görünüm açılamadı: ${msg}`);
      });
    return () => {
      cancelled = true;
      controllerRef.current = null;
      controller?.dispose();
    };
  }, []);

  // Sync meshes + auto-frame when the visible mesh set changes.
  useEffect(() => {
    const ctrl = controllerRef.current;
    if (!ready || !ctrl) return;
    ctrl.setMeshes(entries.map((e) => ({ ...e })));
    if (previousKeysRef.current !== keysSignature) {
      previousKeysRef.current = keysSignature;
      if (entries.length > 0) ctrl.frameAll();
    }
    if (entries.length === 0 || !onSettledRef.current) return;
    const timer = window.setTimeout(() => {
      onSettledRef.current?.(() => controllerRef.current?.snapshot() ?? null);
    }, 1500);
    return () => window.clearTimeout(timer);
  }, [ready, entries, keysSignature]);

  useEffect(() => {
    const ctrl = controllerRef.current;
    if (!ready || !ctrl) return;
    ctrl.setOptions(options);
  }, [ready, options]);

  useEffect(() => {
    const ctrl = controllerRef.current;
    if (!ready || !ctrl) return;
    ctrl.setSkeleton(skeleton, pose);
  }, [ready, skeleton, pose]);

  useEffect(() => {
    const ctrl = controllerRef.current;
    if (!ready || !ctrl) return;
    ctrl.setBodies(bodies);
  }, [ready, bodies]);

  useEffect(() => {
    const ctrl = controllerRef.current;
    if (!ready || !ctrl || focusSignal <= 0) return;
    ctrl.frameAll();
  }, [ready, focusSignal]);

  return (
    <div
      style={{
        position: "relative",
        width: "100%",
        height: "100%",
        minHeight: 0,
        overflow: "hidden",
        background: "var(--bg)",
      }}
    >
      <div ref={containerRef} style={{ position: "absolute", inset: 0 }} />
      {loading && (
        <div
          style={{
            position: "absolute",
            top: 10,
            left: 10,
            fontSize: "var(--fs-md)",
            color: "var(--text)",
            background: "var(--surface)",
            border: "1px solid var(--border-strong)",
            borderRadius: 2,
            padding: "4px 10px",
            pointerEvents: "none",
          }}
        >
          3B görünüm hazırlanıyor…
        </div>
      )}
      {error && (
        <div
          role="alert"
          style={{
            position: "absolute",
            left: "50%",
            top: 14,
            transform: "translateX(-50%)",
            maxWidth: "86%",
            fontSize: "var(--fs-md)",
            lineHeight: 1.6,
            color: "var(--error)",
            background: "var(--surface)",
            border: "1px solid var(--error)",
            borderRadius: 2,
            padding: "6px 12px",
            overflowWrap: "anywhere",
          }}
        >
          {error}
        </div>
      )}
    </div>
  );
}
