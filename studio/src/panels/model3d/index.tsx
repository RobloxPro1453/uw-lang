// Model3d — BRF görüntüleyici (Faz 1 ön yüz).
// Sol: summary'den mesh listesi · Orta: three.js kanvası (OrbitControls)
// Sağ: malzeme / doku / uyarı kartı (standart dışı bayrak uyarısı dahil).
// Backend: api.parseBrfSummary / api.parseBrfMesh (studio/src/api.ts).

import React, { useEffect, useMemo, useRef, useState } from "react";
import type { IDockviewPanelProps } from "dockview-react";
// three yalnızca TİP olarak statik: `import type` derlemede silinir, runtime
// kodu ana pakete girmez. Gerçek modüller sahne etkisinde dinamik import() ile
// yüklenir (bkz. loadThree) — BRF paneli açılmadan three chunk'ı indirilmez.
import type * as THREE from "three";
import type { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { AlertTriangle, Box, ExternalLink, FolderOpen, Info } from "lucide-react";
import { api, dialogs, inTauri, opener, type BrfSummary, type BrfMeshDetail, type BrfMaterial, type BrfMeshSummary, type FileEntry } from "../../api";
import { PHOTO_PANEL_HIDDEN, useStudio } from "../../store";

// --- Backend sözleşmesi: tipler api.ts'ten (parseBrfSummary/parseBrfMesh DTO'ları) ---

// Backend sarmalayıcıları (api.ts): özet + seçili mesh detayı.
const fetchBrfSummary = (path: string): Promise<BrfSummary> => api.parseBrfSummary(path);
const fetchBrfMesh = (path: string, name: string): Promise<BrfMeshDetail> => api.parseBrfMesh(path, name);

// --- three.js lazy yükleme (ana paketten ayrı chunk) ---

type ThreeModule = typeof import("three");
type OrbitControlsCtor = typeof import("three/addons/controls/OrbitControls.js")["OrbitControls"];

// Modül düzeyinde tek uçuş: panel yeniden açılsa / dosya değişse bile chunk
// bir kez istenir, sonuç paylaşılır. Başarısızlıkta önbellek temizlenir ki
// kullanıcı paneli kapatıp açınca yeniden denenebilsin.
let threeLoadPromise: Promise<{ THREE: ThreeModule; OrbitControls: OrbitControlsCtor }> | null =
  null;

function loadThree(): Promise<{ THREE: ThreeModule; OrbitControls: OrbitControlsCtor }> {
  if (!threeLoadPromise) {
    threeLoadPromise = Promise.all([
      import("three"),
      import("three/addons/controls/OrbitControls.js"),
    ])
      .then(([threeMod, controlsMod]) => ({
        THREE: threeMod,
        OrbitControls: controlsMod.OrbitControls,
      }))
      .catch((e: unknown) => {
        threeLoadPromise = null;
        throw e;
      });
  }
  return threeLoadPromise;
}

// --- Küçük yardımcılar ---

const btnPrimary: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  padding: "6px 14px",
  fontSize: 12.5,
  fontWeight: 600,
  color: "#fff",
  background: "var(--accent)",
  border: "1px solid var(--accent)",
  borderRadius: 4,
  cursor: "pointer",
  whiteSpace: "nowrap",
};

const btnSecondary: React.CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  padding: "6px 12px",
  fontSize: 12.5,
  fontWeight: 500,
  color: "var(--text)",
  background: "var(--btn-secondary)",
  border: "1px solid var(--widget-border)",
  borderRadius: 4,
  cursor: "pointer",
  whiteSpace: "nowrap",
};

function splitPath(path: string): { name: string; dir: string; ext: string } {
  const parts = path.split(/[\\/]/).filter((p) => p.length > 0);
  const name = parts[parts.length - 1] ?? path;
  const sep = path.includes("\\") ? "\\" : "/";
  const dir = parts.length > 1 ? parts.slice(0, -1).join(sep) : "";
  const dot = name.lastIndexOf(".");
  const ext = dot >= 0 ? name.slice(dot + 1).toLowerCase() : "";
  return { name, dir, ext };
}

const IMAGE_EXTS = new Set(["dds", "png", "jpg", "jpeg", "tga", "bmp", "webp", "gif"]);

const fmt = (n: number): string => (Number.isFinite(n) ? n.toFixed(2) : "—");

/** Doku/iskelet girdisi sözleşmede `string[]`; nesne gelirse `name`'i al. */
function entryName(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "name" in e) return String((e as { name: unknown }).name);
  return String(e);
}

// --- base64 LE çözümleme (atob → DataView) ---

function b64Bytes(b64: string): Uint8Array {
  const bin = atob(b64.trim());
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}

function decodeF32(b64: string | null | undefined): Float32Array {
  if (!b64) return new Float32Array(0);
  const bytes = b64Bytes(b64);
  const count = Math.floor(bytes.byteLength / 4);
  const view = new DataView(bytes.buffer, bytes.byteOffset, count * 4);
  const out = new Float32Array(count);
  for (let i = 0; i < count; i++) out[i] = view.getFloat32(i * 4, true);
  return out;
}

function decodeU32(b64: string | null | undefined): Uint32Array {
  if (!b64) return new Uint32Array(0);
  const bytes = b64Bytes(b64);
  const count = Math.floor(bytes.byteLength / 4);
  const view = new DataView(bytes.buffer, bytes.byteOffset, count * 4);
  const out = new Uint32Array(count);
  for (let i = 0; i < count; i++) out[i] = view.getUint32(i * 4, true);
  return out;
}

/** BRF ayrıntısını three.js mesh'ine çevirir (doku daha sonra yapışır). Runtime three, lazy yüklenen modülden parametre gelir; tipler statik `import type`'tan. */
function buildMesh(THREE: ThreeModule, detail: BrfMeshDetail): THREE.Mesh {
  const positions = decodeF32(detail.positions);
  if (positions.length === 0 || positions.length % 3 !== 0) {
    throw new Error("Mesh konum verisi boş/bozuk (positions).");
  }
  const vertexCount = positions.length / 3;
  const geo = new THREE.BufferGeometry();
  geo.setAttribute("position", new THREE.BufferAttribute(positions, 3));

  const normals = decodeF32(detail.normals);
  const hasNormals = normals.length === positions.length;
  if (hasNormals) geo.setAttribute("normal", new THREE.BufferAttribute(normals, 3));

  // UV ÇEVİRME VARSAYIMI: three.js UV kökeni sol-alt, RGL/BRF ham `v`'yi
  // sol-üst kökenle saklar. Backend ham `v` gönderdiği sürece burada
  // (1 - v) çevrilir; bütünleştiren çevirmeyi Rust'a taşırsa burası silinir.
  // TEK ÇEVİRME ÇİFTİ: buradaki (1 - v) + doku yüklenirken açıkça kurulan
  // tex.flipY = true (aşağıda, TextureLoader callback'inde). İkisi birlikte
  // tek bir dikey çevirme yapar; flipY varsayılanına güvenilmez, açıkça yazılır.
  // (Ekran görüntüsüyle doğrulanana dek çevirme yalnızca front-end'de kalır.)
  const rawUvs = decodeF32(detail.uvs);
  if (rawUvs.length >= vertexCount * 2) {
    const uvs = rawUvs.slice(0, vertexCount * 2);
    for (let i = 1; i < uvs.length; i += 2) uvs[i] = 1 - uvs[i];
    geo.setAttribute("uv", new THREE.BufferAttribute(uvs, 2));
  }

  // Renkler: backend vertex başına bir u32 gönderir (dosya bayt sırası
  // R,G,B,A — bkz. api.ts BrfMeshDetail). U32 olarak çözülüp RGBA f32'ye
  // açılır; f32 sanarak okumak renkleri sessizce düşürürdü.
  const colorWords = decodeU32(detail.colors);
  let colorItemSize = 0;
  if (colorWords.length === vertexCount) {
    const rgba = new Float32Array(vertexCount * 4);
    for (let i = 0; i < vertexCount; i++) {
      const c = colorWords[i];
      rgba[i * 4] = (c & 0xff) / 255;
      rgba[i * 4 + 1] = ((c >> 8) & 0xff) / 255;
      rgba[i * 4 + 2] = ((c >> 16) & 0xff) / 255;
      rgba[i * 4 + 3] = ((c >> 24) & 0xff) / 255;
    }
    geo.setAttribute("color", new THREE.BufferAttribute(rgba, 4));
    colorItemSize = 4;
  }

  // Tangentlar: backend üçlü gönderir (vertex başına xyz f32); dörtlü
  // (xyz+handedness) gelirse ilk üç bileşen kullanılır.
  const tangents = decodeF32(detail.tangents);
  if (tangents.length === vertexCount * 3) {
    geo.setAttribute("tangent", new THREE.BufferAttribute(tangents, 3));
  } else if (tangents.length === vertexCount * 4) {
    const xyz = new Float32Array(vertexCount * 3);
    for (let i = 0; i < vertexCount; i++) {
      xyz[i * 3] = tangents[i * 4];
      xyz[i * 3 + 1] = tangents[i * 4 + 1];
      xyz[i * 3 + 2] = tangents[i * 4 + 2];
    }
    geo.setAttribute("tangent", new THREE.BufferAttribute(xyz, 3));
  }

  const indices = decodeU32(detail.indices);
  if (indices.length > 0) geo.setIndex(new THREE.BufferAttribute(indices, 1));
  if (!hasNormals) geo.computeVertexNormals();

  const material = new THREE.MeshStandardMaterial({
    color: 0xb8bcc2,
    roughness: 0.85,
    metalness: 0,
    side: THREE.DoubleSide,
    vertexColors: colorItemSize > 0,
  });
  const mesh = new THREE.Mesh(geo, material);
  mesh.name = detail.name;
  return mesh;
}

// --- Kart satırları ---

function Row(props: { label: string; value: string }) {
  return (
    <div style={{ display: "flex", gap: 8, fontSize: 11.5, lineHeight: 1.55, padding: "1px 0" }}>
      <span style={{ color: "var(--muted)", flexShrink: 0, minWidth: 84 }}>{props.label}</span>
      <span
        className="mono"
        style={{
          color: "var(--text)",
          flex: 1,
          minWidth: 0,
          whiteSpace: "nowrap",
          overflow: "hidden",
          textOverflow: "ellipsis",
        }}
        title={props.value}
      >
        {props.value}
      </span>
    </div>
  );
}

function SectionTitle(props: { children: React.ReactNode }) {
  return (
    <div
      style={{
        fontSize: 11,
        fontWeight: 600,
        textTransform: "uppercase",
        letterSpacing: 0.6,
        color: "var(--muted)",
        margin: "14px 0 6px",
      }}
    >
      {props.children}
    </div>
  );
}

/** Doku sorunu rozeti: kanvas köşesinde ve Doku kartında aynı görsel dil.
 *  Kenarlıksız soluk metin yerine bakıp anlamayı sağlayan uyarı kutusu. */
function TextureIssueBadge(props: { text: string }) {
  return (
    <div
      role="alert"
      style={{
        display: "flex",
        gap: 8,
        alignItems: "flex-start",
        color: "var(--text)",
        fontSize: 12,
        lineHeight: 1.55,
      }}
    >
      <AlertTriangle
        size={14}
        style={{ color: "var(--warning)", flexShrink: 0, marginTop: 1 }}
      />
      <span style={{ overflowWrap: "anywhere" }}>{props.text}</span>
    </div>
  );
}

// --- Panel ---

export default function Model3dPanel(props: IDockviewPanelProps) {
  const store = useStudio();
  const paramPath =
    typeof props.params?.path === "string" ? (props.params.path as string) : undefined;

  const [path, setPath] = useState<string | undefined>(paramPath);

  // Koşulsuz yaz: params başka dosyaya/boşa güncellenirse eski yol takılı kalmasın.
  useEffect(() => {
    setPath(paramPath);
  }, [paramPath]);

  const info = path ? splitPath(path) : null;
  const isBrf = info?.ext === "brf";
  const isImage = !!info && IMAGE_EXTS.has(info.ext);
  const scenePath = isBrf && inTauri && path ? path : undefined;

  const [summary, setSummary] = useState<BrfSummary | null>(null);
  const [summaryError, setSummaryError] = useState<string | null>(null);
  const [summaryLoading, setSummaryLoading] = useState(false);
  const [selectedName, setSelectedName] = useState<string | null>(null);
  const [detail, setDetail] = useState<BrfMeshDetail | null>(null);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [textureWarning, setTextureWarning] = useState<string | null>(null);
  // three chunk'ı yüklenirken UI durumu + sahne kuruldu bayrağı (mesh etkisi
  // grupRef'i ancak sahne kurulunca görür; bu bayrak onu yeniden tetikler).
  const [threeLoading, setThreeLoading] = useState(false);
  const [threeError, setThreeError] = useState<string | null>(null);
  const [sceneReady, setSceneReady] = useState(false);

  // Yeni dosya: önceki özetin mesh seçimi/ayrıntısı yeni yola ait değildir.
  useEffect(() => {
    setSummary(null);
    setSummaryError(null);
    setSelectedName(null);
    setDetail(null);
    setDetailError(null);
    setTextureWarning(null);
  }, [scenePath]);

  // Çalışma alanındaki (mod klasörü) BRF'leri otomatik listele (sahip isteği,
  // 2026-12-13): mod klasörü açılınca BRF'ler panelde hazır dursun, her seferinde
  // dosya seçiciyle tek tek uğraşılmasın. Liste, Varlıklar paneliyle aynı
  // `api.listFiles` taramasından gelir; tıklama `setPath` ile aynı yola düşer.
  const [brfFiles, setBrfFiles] = useState<FileEntry[]>([]);
  const [brfFilesError, setBrfFilesError] = useState<string | null>(null);
  const workspace = store.workspace;
  useEffect(() => {
    if (!workspace || !inTauri) {
      setBrfFiles([]);
      setBrfFilesError(null);
      return;
    }
    let cancelled = false;
    api
      .listFiles(workspace)
      .then((list) => {
        if (cancelled) return;
        setBrfFilesError(null);
        setBrfFiles(
          list.entries.filter(
            (e) => e.kind === "file" && e.ext.replace(/^\./, "").toLowerCase() === "brf",
          ),
        );
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setBrfFiles([]);
        setBrfFilesError(String(e));
      });
    return () => {
      cancelled = true;
    };
  }, [workspace]);

  // Özet (mesh listesi + malzeme/doku/iskelet + uyarılar).
  useEffect(() => {
    if (!scenePath) return;
    let cancelled = false;
    setSummaryLoading(true);
    fetchBrfSummary(scenePath)
      .then((s) => {
        if (cancelled) return;
        setSummary(s);
        setSummaryError(null);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setSummary(null);
        setSummaryError(String(e));
      })
      .finally(() => {
        if (!cancelled) setSummaryLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [scenePath]);

  const selectedMesh = useMemo<BrfMeshSummary | null>(() => {
    if (!summary || summary.meshes.length === 0) return null;
    return summary.meshes.find((m) => m.name === selectedName) ?? summary.meshes[0];
  }, [summary, selectedName]);

  // Seçili mesh ayrıntısı (geometri + doku bağı).
  useEffect(() => {
    if (!scenePath || !selectedMesh) return;
    let cancelled = false;
    setDetailLoading(true);
    setDetailError(null);
    fetchBrfMesh(scenePath, selectedMesh.name)
      .then((d) => {
        if (cancelled) return;
        setDetail(d);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setDetail(null);
        setDetailError(String(e));
      })
      .finally(() => {
        if (!cancelled) setDetailLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [scenePath, selectedMesh]);

  const selectedMaterial = useMemo<BrfMaterial | null>(() => {
    if (!summary) return null;
    const matName = detail?.materialName ?? selectedMesh?.materialName;
    if (!matName) return null;
    return summary.materials.find((m) => m.name === matName) ?? null;
  }, [summary, detail, selectedMesh]);

  // Doku kaynağı: seçili mesh'in ayrıntısı geldiyse o baskındır (detail
  // arrival overrides); gelmeden önce summary'nin aynı mesh için taşıdığı
  // textureName/texturePath (W9-23) kullanılır — rozet ayrıntı yüklenirken
  // de görünür. Ayrıntısı başka meshe ait eski `detail`, seçili mesh'in
  // yerine geçmez.
  const detailForSelected =
    detail && selectedMesh && detail.name === selectedMesh.name ? detail : null;
  const effectiveTextureName = detailForSelected
    ? detailForSelected.textureName
    : (selectedMesh?.textureName ?? null);
  const effectiveTexturePath = detailForSelected
    ? detailForSelected.texturePath
    : (selectedMesh?.texturePath ?? null);

  // Doku bulunamadı (türetilmiş durum; ayrıca useState tutulmaz, effective
  // kaynaktaki textureName/texturePath değişince kendiliğinden güncellenir):
  // backend textureName verip texturePath'i null bıraktıysa beklenen doku
  // çözülememiştir — düz renk sessizce kalmasın. textureName yoksa beklenen
  // doku da yoktur, rozet yok.
  // Etiket önce textureName; boşsa malzeme adına düşülür (sözleşme gereği
  // textureName doluyken ilk dal alınır, yedek ileriye dönük güvencedir).
  const textureMissingText = useMemo<string | null>(() => {
    if (effectiveTexturePath) return null;
    const textureName = effectiveTextureName?.trim();
    if (!textureName) return null;
    const label =
      textureName ||
      detailForSelected?.materialName?.trim() ||
      selectedMaterial?.name?.trim() ||
      selectedMesh?.materialName?.trim();
    return label ? `doku bulunamadı: ${label}` : "doku bulunamadı";
  }, [detailForSelected, effectiveTextureName, effectiveTexturePath, selectedMaterial, selectedMesh]);

  // Tek gösterim metni: bulunamadı (texturePath yokken yükleme hiç denenmez)
  // ile yükleme/dönüştürme hatası (textureWarning) pratikte çakışmaz; çakışsa
  // bulunamadı baskındır çünkü kök neden odur.
  const textureIssueText = textureMissingText ?? textureWarning;

  const allWarnings = useMemo<string[]>(() => {
    const list: string[] = [
      ...(summary?.warnings ?? []),
      ...(detail?.warnings ?? []),
    ];
    // Standart dışı bayrak ayrıca kartta öne çıkarılır (backend uyarısı yoksa bile):
    // format bitleri (0x10000/0x20000) temizlendikten sonra taban 0 veya 1 olmalı.
    const flagOf = detail?.flags ?? selectedMesh?.flags;
    const flagBase = flagOf === undefined ? undefined : flagOf & ~0x30000;
    if (flagBase !== undefined && flagBase !== 0 && flagBase !== 1) {
      list.push(
        `Seçili mesh bayrağı standart dışı (taban ${flagBase}) — bu panel salt görüntüler (BRF yazma yok); bayrağı düzeltirken BRF bayrak kuralını denetleyin.`,
      );
    }
    if (textureWarning) list.push(textureWarning);
    // Backend "texture '<ad>' not found ..." uyarısını DTO'da zaten veriyorsa
    // (yukarıda listede) Türkçe karşılığını tekrar listeye ekleme; rozet yine
    // de gösterilir. DTO'da yoksa (eski backend vb.) liste de boş kalmasın.
    if (textureMissingText) {
      const backendHasMissing =
        effectiveTextureName != null &&
        list.some(
          (w) =>
            w.toLowerCase().includes("not found") &&
            w.includes(effectiveTextureName as string),
        );
      if (!backendHasMissing) list.push(textureMissingText);
    }
    return [...new Set(list)];
  }, [summary, detail, selectedMaterial, selectedMesh, textureWarning, textureMissingText, effectiveTextureName]);

  const flagWarnings = allWarnings.filter((w) => w.includes("not the standard"));

  // --- three.js: sahne kurulumu (yol başına bir renderer) ---

  const containerRef = useRef<HTMLDivElement | null>(null);
  const threeRef = useRef<ThreeModule | null>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const groupRef = useRef<THREE.Group | null>(null);
  const gridRef = useRef<THREE.GridHelper | null>(null);
  const meshRef = useRef<THREE.Mesh | null>(null);

  useEffect(() => {
    if (!scenePath || !containerRef.current) return;
    const container = containerRef.current;

    // Cleanup yarışı: yükleme bitmeden panel kapanır / dosya değişirse
    // `cancelled` true olur; geç gelen çözüm renderer KURMAZ (kurulmuş bir
    // şey yoksa cleanupScene de null kalır, dispose edilecek şey çıkmaz).
    let cancelled = false;
    let cleanupScene: (() => void) | null = null;
    setThreeLoading(true);
    setThreeError(null);
    setSceneReady(false);

    loadThree()
      .then(({ THREE, OrbitControls }) => {
        if (cancelled) return;
        if (!containerRef.current) {
          setThreeLoading(false);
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

        const hemi = new THREE.HemisphereLight(0xffffff, 0x3a3f4a, 1.1);
        scene.add(hemi);
        const sun = new THREE.DirectionalLight(0xffffff, 2.0);
        sun.position.set(5, 8, 3);
        scene.add(sun);

        // BRF Z-up → three.js Y-up: -90° X döndürmesi (+Z yukarıya taşınır).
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
          meshRef.current = null;
        };

        setSceneReady(true);
        setThreeLoading(false);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        threeRef.current = null;
        setThreeLoading(false);
        setThreeError(String(e));
      });

    return () => {
      cancelled = true;
      cleanupScene?.();
    };
  }, [scenePath]);

  const frameCamera = (mesh: THREE.Mesh) => {
    const threeNs = threeRef.current;
    const camera = cameraRef.current;
    const controls = controlsRef.current;
    if (!threeNs || !camera || !controls) return;
    mesh.geometry.computeBoundingBox();
    const box = mesh.geometry.boundingBox;
    if (!box || box.isEmpty()) return;
    const center = box.getCenter(new threeNs.Vector3());
    const size = box.getSize(new threeNs.Vector3());
    const radius = Math.max(0.001, size.length() / 2);
    // Merkez Z-up uzayından Y-up sahne uzayına taşınır.
    const centerUp = center
      .clone()
      .applyEuler(new threeNs.Euler(-Math.PI / 2, 0, 0));
    camera.position.set(
      centerUp.x + radius * 1.3,
      centerUp.y + radius * 0.9,
      centerUp.z + radius * 1.7,
    );
    camera.near = Math.max(0.001, radius / 1000);
    camera.far = Math.max(1000, radius * 100);
    camera.updateProjectionMatrix();
    controls.target.copy(centerUp);
    controls.update();

    // Zemin ızgarası: Y-up bbox tabanına oturtulur, ölçek yarıçapa uyarlanır.
    const grid = gridRef.current;
    if (grid) {
      const sizeUpY = size.z; // Z-up yükseklik, Y-up'ta Y boyutudur.
      grid.position.set(centerUp.x, centerUp.y - sizeUpY / 2 - radius * 0.01, centerUp.z);
      const s = Math.max(0.001, (radius * 2) / 10);
      grid.scale.set(s, 1, s);
    }
  };

  // --- three.js: seçili mesh geometrisi + doku (ilk kareyi bekletmez) ---

  useEffect(() => {
    const group = groupRef.current;
    const threeNs = threeRef.current;
    if (!group || !threeNs || !detail) return;
    let cancelled = false;
    setTextureWarning(null);

    let mesh: THREE.Mesh;
    try {
      mesh = buildMesh(threeNs, detail);
    } catch (e) {
      setDetailError(String(e));
      return;
    }
    group.add(mesh);
    meshRef.current = mesh;
    frameCamera(mesh);

    // Doku: dönüşümü ilk kareyi bekletmeden arka planda yapıştır.
    // Başarısızsa düz renk kalır + kanvas/Doku kartında doku rozeti gösterilir
    // (texturePath yoksa yükleme denenmez; rozet türetilmiş durumdan gelir).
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
              // flipY AÇIKÇA true: buildMesh'teki (1 - v) decode'u ile TEK
              // çevirme çiftini kurar (varsayılan true'ya güvenilmez).
              // GPU'ya ilk yüklemeden önce, map atanmadan önce kurulur.
              tex.flipY = true;
              tex.colorSpace = threeNs.SRGBColorSpace;
              const mat = mesh.material as THREE.MeshStandardMaterial;
              mat.map = tex;
              mat.needsUpdate = true;
            },
            undefined,
            () => {
              if (!cancelled) {
                setTextureWarning(
                  `doku yüklenemedi: ${detail.textureName || texturePath} — düz renkle gösteriliyor.`,
                );
              }
            },
          );
        })
        .catch(() => {
          if (!cancelled) {
            setTextureWarning(
              `doku dönüştürülemedi: ${detail.textureName || texturePath} — düz renkle gösteriliyor.`,
            );
          }
        });
    }

    return () => {
      cancelled = true;
      group.remove(mesh);
      mesh.geometry.dispose();
      const mat = mesh.material as THREE.MeshStandardMaterial;
      mat.map?.dispose();
      mat.dispose();
      if (meshRef.current === mesh) meshRef.current = null;
    };
    // frameCamera ref'ler üzerinden çalışır; scenePath sahneyi yeniler.
    // sceneReady: lazy three yüklenip sahne kurulunca bu etki yeniden koşar
    // (ilk koşuda grup henüz yoktu, erken dönülmüştü).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [detail, scenePath, sceneReady]);

  // --- Dosya seç / dışarıda aç (korunan davranış) ---

  const pick = async () => {
    try {
      // Dilim 1: yalnızca BRF.
      const picked = await dialogs.pickFile("BRF modeli seç", [
        { name: "BRF Modelleri", extensions: ["brf"] },
      ]);
      if (picked) setPath(picked);
    } catch (e) {
      store.pushConsole(`Dosya seçilemedi: ${String(e)}`);
    }
  };

  const openExternal = async () => {
    if (!path) return;
    if (!inTauri) {
      store.pushConsole(
        "Tarayıcı modunda dosya açılamaz — masaüstü uygulamasında deneyin.",
      );
      return;
    }
    try {
      await opener.open(path);
    } catch (e) {
      store.pushConsole(
        splitPath(path).ext === "brf"
          ? `BRF açılamadı — OpenBRF dosya ilişkilendirmesi yoksa Blender ile açın: ${String(e)}`
          : `Dış editör açılamadı: ${String(e)}`,
      );
    }
  };

  const header = (
    <div
      style={{
        display: "flex",
        alignItems: "center",
        gap: 10,
        padding: "8px 12px",
        borderBottom: "1px solid var(--border)",
        background: "var(--surface)",
        flexShrink: 0,
      }}
    >
      <Box size={18} style={{ color: "var(--faint)", flexShrink: 0 }} />
      <div style={{ flex: 1, minWidth: 0 }}>
        <div
          style={{
            fontSize: 13,
            fontWeight: 600,
            color: "var(--text-strong)",
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
          }}
          title={path}
        >
          {info ? info.name : "3B Model Görüntüleyici"}
        </div>
        {info?.dir && (
          <div
            className="mono"
            style={{
              fontSize: 11,
              color: "var(--muted)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
          >
            {info.dir}
          </div>
        )}
      </div>
      <button
        type="button"
        className="uw-model3d-btn-secondary"
        aria-label={path ? "Değiştir" : "Dosya seç"}
        title={path ? "Değiştir" : "Dosya seç"}
        style={{ ...btnSecondary, width: 26, height: 26, padding: 0, justifyContent: "center", border: "none", background: "transparent" }}
        onClick={() => void pick()}
      >
        <FolderOpen size={15} />
      </button>
      <button
        type="button"
        className="uw-model3d-btn-primary"
        aria-label="Dışarıda aç"
        title="Dışarıda aç"
        style={{ ...btnPrimary, width: 26, height: 26, padding: 0, justifyContent: "center", border: "none", background: "transparent", color: path ? "var(--accent)" : "var(--faint)", opacity: path ? 1 : 0.55 }}
        disabled={!path}
        onClick={() => void openExternal()}
      >
        <ExternalLink size={15} />
      </button>
    </div>
  );

  const placeholder = (body: React.ReactNode) => (
    <div
      style={{
        flex: 1,
        overflow: "auto",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 20,
      }}
    >
      <div
        style={{
          maxWidth: 520,
          width: "100%",
          padding: "26px 24px 22px",
          textAlign: "center",
        }}
      >
        <Box size={48} strokeWidth={1.1} style={{ color: "var(--faint)" }} />
        {body}
      </div>
    </div>
  );

  // Çalışma alanının BRF listesi: boş karşılama ekranında da sol sütunda da
  // aynı blok (aktif dosya vurgulu; tıklama dosyayı açar).
  const brfFileList = workspace && inTauri && (brfFiles.length > 0 || brfFilesError) && (
    <div style={{ textAlign: "left" }}>
      <div
        style={{
          fontSize: 11,
          fontWeight: 600,
          textTransform: "uppercase",
          letterSpacing: 0.6,
          color: "var(--muted)",
          padding: "0 4px 6px",
        }}
      >
        BRF dosyaları ({brfFiles.length}) — {workspace}
      </div>
      {brfFilesError ? (
        <div style={{ fontSize: 12, lineHeight: 1.6, color: "var(--error)", padding: "0 4px" }}>
          Liste okunamadı: {brfFilesError}
        </div>
      ) : (
        <div
          style={{
            display: "flex",
            flexDirection: "column",
            gap: 2,
            maxHeight: 220,
            overflow: "auto",
          }}
        >
          {brfFiles.map((e) => {
            const active = !!path && e.path === path;
            return (
              <button
                key={e.path}
                type="button"
                onClick={() => setPath(e.path)}
                title={e.path}
                style={{
                  textAlign: "left",
                  padding: "4px 8px",
                  borderRadius: 3,
                  border: "1px solid transparent",
                  background: active ? "var(--list-selected)" : "transparent",
                  color: "var(--text)",
                  cursor: "pointer",
                  minWidth: 0,
                }}
              >
                <span
                  className="mono"
                  style={{
                    display: "block",
                    fontSize: 12,
                    fontWeight: active ? 600 : 400,
                    color: active ? "var(--text-strong)" : "var(--text)",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                >
                  {e.rel || e.name}
                </span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );

  let body: React.ReactNode;

  if (!path) {
    body = placeholder(
      <>
        <p style={{ fontSize: 13, lineHeight: 1.65, color: "var(--muted)", margin: "12px 0 0" }}>
          BRF dosyası seçin — mesh listesi, 3B önizleme ve malzeme/doku kartı burada açılır.
        </p>
        <div style={{ marginTop: 16, display: "flex", justifyContent: "center" }}>
          <button
            type="button"
            className="uw-model3d-btn-secondary"
            style={btnSecondary}
            onClick={() => void pick()}
          >
            <FolderOpen size={14} />
            Dosya seç
          </button>
        </div>
        {brfFileList && <div style={{ marginTop: 18 }}>{brfFileList}</div>}
      </>,
    );
  } else if (!isBrf) {
    body = placeholder(
      <>
        <p style={{ fontSize: 13, lineHeight: 1.65, color: "var(--muted)", margin: "12px 0 0" }}>
          Bu görüntüleyici bu dilimde yalnızca <span className="mono">.brf</span> dosyalarını
          açar ({info?.ext || "uzantısız"} seçildi).
        </p>
        {!PHOTO_PANEL_HIDDEN && isImage && (
          <div style={{ marginTop: 14, display: "flex", justifyContent: "center" }}>
            <button
              type="button"
              className="uw-model3d-btn-secondary"
              style={btnSecondary}
              onClick={() => store.openPhoto(path)}
            >
              <Box size={14} />
              Fotoğraf tezgâhında aç
            </button>
          </div>
        )}
        <p style={{ fontSize: 12, lineHeight: 1.65, color: "var(--faint)", margin: "14px 0 0" }}>
          OpenBRF yüklüyse dosya ilişkilendirmesiyle açılır; yoksa Blender'a sürükleyin (OBJ
          aktarımı OpenBRF'den) — ya da üstten bir BRF seçin.
        </p>
      </>,
    );
  } else if (!inTauri) {
    body = placeholder(
      <p style={{ fontSize: 13, lineHeight: 1.65, color: "var(--muted)", margin: "12px 0 0" }}>
        Tarayıcı modunda BRF çözümlenemez — masaüstü uygulamasında deneyin. (Dosya seçimi ve
        dışarıda açma da masaüstünde çalışır.)
      </p>,
    );
  } else {
    body = (
      <div style={{ flex: 1, display: "flex", minHeight: 0 }}>
        {/* Sol: mesh listesi */}
        <aside
          style={{
            width: 232,
            flexShrink: 0,
            borderRight: "1px solid var(--border)",
            overflow: "auto",
            padding: "8px 6px",
          }}
        >
          {brfFileList && (
            <div style={{ marginBottom: 10, paddingBottom: 10, borderBottom: "1px solid var(--border)" }}>
              {brfFileList}
            </div>
          )}
          <div
            style={{
              fontSize: 11,
              fontWeight: 600,
              textTransform: "uppercase",
              letterSpacing: 0.6,
              color: "var(--muted)",
              padding: "0 4px 8px",
            }}
          >
            Meshler{summary ? ` (${summary.meshes.length})` : ""}
          </div>
          {summaryLoading && (
            <div style={{ fontSize: 12, color: "var(--muted)", padding: "4px 8px" }}>
              Özet yükleniyor…
            </div>
          )}
          {summaryError && (
            <div
              style={{
                fontSize: 12,
                lineHeight: 1.6,
                color: "var(--error)",
                padding: "4px 8px",
                overflowWrap: "anywhere",
              }}
            >
              Özet okunamadı: {summaryError}
            </div>
          )}
          {summary && summary.meshes.length === 0 && !summaryError && (
            <div style={{ fontSize: 12, color: "var(--muted)", padding: "4px 8px" }}>
              Bu dosyada mesh yok.
            </div>
          )}
          <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
            {(summary?.meshes ?? []).map((m) => {
              const active = selectedMesh?.name === m.name;
              const flagBase = m.flags & ~0x30000;
              const flagBad = flagBase !== 0 && flagBase !== 1;
              // Summary'den doku ipucu (W9-23): ayrıntı gelmeden de mesh
              // listesinde görünür; beklenen doku adı var, çözülen yol yok.
              const textureMissing = !!m.textureName?.trim() && !m.texturePath;
              return (
                <button
                  key={m.name}
                  type="button"
                  onClick={() => setSelectedName(m.name)}
                  title={m.name}
                  style={{
                    textAlign: "left",
                    padding: "4px 8px",
                    borderRadius: 3,
                    border: "1px solid transparent",
                    background: active ? "var(--list-selected)" : "transparent",
                    color: "var(--text)",
                    cursor: "pointer",
                    minWidth: 0,
                  }}
                >
                  <span
                    style={{
                      display: "block",
                      fontSize: 12.5,
                      fontWeight: active ? 600 : 400,
                      color: active ? "var(--text-strong)" : "var(--text)",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {m.name}
                    {m.boneGroups > 0 && (
                      <span style={{ marginLeft: 6, fontSize: 10.5, color: "var(--faint)" }}>
                        iskelet
                      </span>
                    )}
                    {textureMissing && (
                      <span
                        title={`doku bulunamadı: ${m.textureName}`}
                        style={{
                          display: "inline-block",
                          width: 6,
                          height: 6,
                          marginLeft: 6,
                          borderRadius: "50%",
                          background: "var(--warning)",
                          verticalAlign: "middle",
                        }}
                      />
                    )}
                  </span>
                  <span
                    className="mono"
                    style={{
                      display: "block",
                      fontSize: 10.5,
                      color: flagBad ? "var(--warning)" : "var(--faint)",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                  >
                    {m.vertexCount} v · {m.triangleCount} t · f={m.flags}
                  </span>
                </button>
              );
            })}
          </div>
        </aside>

        {/* Orta: kanvas */}
        <main
          style={{
            flex: 1,
            minWidth: 0,
            position: "relative",
            background: "var(--bg)",
          }}
        >
          <div ref={containerRef} style={{ position: "absolute", inset: 0 }} />
          {(detailLoading || summaryLoading || threeLoading) && (
            <div
              style={{
                position: "absolute",
                top: 10,
                left: 10,
                fontSize: 12,
                color: "var(--text)",
                background: "var(--surface)",
                border: "1px solid var(--border)",
                borderRadius: 4,
                padding: "4px 10px",
                pointerEvents: "none",
              }}
            >
              {threeLoading && !detailLoading && !summaryLoading
                ? "3B görünüm hazırlanıyor…"
                : "Yükleniyor…"}
            </div>
          )}
          {threeError && (
            <div
              style={{
                position: "absolute",
                left: "50%",
                top: 14,
                transform: "translateX(-50%)",
                maxWidth: "80%",
                fontSize: 12,
                lineHeight: 1.6,
                color: "var(--error)",
                background: "var(--surface)",
                border: "1px solid var(--error)",
                borderRadius: 4,
                padding: "6px 12px",
                overflowWrap: "anywhere",
              }}
            >
              3B görünüm açılamadı: {threeError}
            </div>
          )}
          {detailError && (
            <div
              style={{
                position: "absolute",
                left: "50%",
                top: 14,
                transform: "translateX(-50%)",
                maxWidth: "80%",
                fontSize: 12,
                lineHeight: 1.6,
                color: "var(--error)",
                background: "var(--surface)",
                border: "1px solid var(--error)",
                borderRadius: 4,
                padding: "6px 12px",
                overflowWrap: "anywhere",
              }}
            >
              Mesh çizilemedi: {detailError}
            </div>
          )}
          {/* Doku sorunu: düz renkle kalan modelin üstünde köşe rozeti —
              sağ kart kaydırılmış olsa bile neden dokusuz olduğu görünür.
              pointerEvents kapalı: altındaki OrbitControls sürüklemesi sürer. */}
          {textureIssueText && (
            <div
              style={{
                position: "absolute",
                top: 10,
                right: 10,
                maxWidth: "52%",
                pointerEvents: "none",
              }}
            >
              <TextureIssueBadge text={textureIssueText} />
            </div>
          )}
        </main>

        {/* Sağ: malzeme / doku / uyarılar */}
        <aside
          style={{
            width: 276,
            flexShrink: 0,
            borderLeft: "1px solid var(--border)",
            overflow: "auto",
            padding: "10px 12px",
          }}
        >
          {flagWarnings.length > 0 && (
            <div
              style={{
                display: "flex",
                gap: 8,
                alignItems: "flex-start",
                marginBottom: 4,
                color: "var(--text)",
                fontSize: 12,
                lineHeight: 1.55,
              }}
            >
              <AlertTriangle
                size={14}
                style={{ color: "var(--warning)", flexShrink: 0, marginTop: 1 }}
              />
              <span>
                {flagWarnings.map((w) => (
                  <span key={w} style={{ display: "block" }}>
                    {w}
                  </span>
                ))}
              </span>
            </div>
          )}

          {selectedMesh ? (
            <>
              <SectionTitle>Seçili mesh</SectionTitle>
              <Row label="Ad" value={selectedMesh.name} />
              <Row label="Malzeme" value={selectedMesh.materialName || "—"} />
              <Row
                label="Bayrak"
                value={`${selectedMesh.flags} (0x${selectedMesh.flags.toString(16)})`}
              />
              <Row label="Köşe" value={String(selectedMesh.vertexCount)} />
              <Row label="Üçgen" value={String(selectedMesh.triangleCount)} />
              <Row label="İskelet" value={selectedMesh.boneGroups > 0 ? "var" : "yok"} />
              <Row
                label="Min"
                value={selectedMesh.bbox?.min?.map(fmt).join(", ") ?? "—"}
              />
              <Row
                label="Max"
                value={selectedMesh.bbox?.max?.map(fmt).join(", ") ?? "—"}
              />
            </>
          ) : (
            <div style={{ fontSize: 12, color: "var(--muted)" }}>
              {summaryLoading ? "Özet yükleniyor…" : "Mesh seçilmedi."}
            </div>
          )}

          <SectionTitle>Malzeme</SectionTitle>
          {selectedMaterial ? (
            <>
              <Row label="Ad" value={selectedMaterial.name} />
              <Row label="Gölgelendirici" value={selectedMaterial.shaderName || "—"} />
              <Row
                label="Bayrak"
                value={`${selectedMaterial.flags} (0x${selectedMaterial.flags.toString(16)})`}
              />
              <Row label="Diffuse A" value={selectedMaterial.diffuseA ?? "—"} />
              <Row label="Diffuse B" value={selectedMaterial.diffuseB ?? "—"} />
              <Row label="Bump" value={selectedMaterial.bump ?? "—"} />
              <Row label="Specular" value={selectedMaterial.specular ?? "—"} />
              <Row label="Environ" value={selectedMaterial.environ ?? "—"} />
            </>
          ) : (
            <div style={{ fontSize: 12, color: "var(--muted)" }}>Malzeme bulunamadı.</div>
          )}

          <SectionTitle>Doku</SectionTitle>
          {/* Ayrıntı gelmeden summary değerleri, gelince ayrıntınınkiler (effective). */}
          <Row label="Ad" value={effectiveTextureName ?? "—"} />
          <Row label="Yol" value={effectiveTexturePath ?? "—"} />
          {textureIssueText && (
            <div style={{ marginTop: 8 }}>
              <TextureIssueBadge text={textureIssueText} />
            </div>
          )}

          <SectionTitle>Uyarılar</SectionTitle>
          {allWarnings.length > 0 ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              {allWarnings.map((w) => (
                <div
                  key={w}
                  style={{
                    display: "flex",
                    gap: 8,
                    alignItems: "flex-start",
                    fontSize: 12,
                    lineHeight: 1.6,
                    color:
                      w.includes("not the standard") ||
                      w.startsWith("doku ") ||
                      /texture .*not found/i.test(w)
                        ? "var(--warning)"
                        : "var(--muted)",
                  }}
                >
                  <Info size={14} style={{ flexShrink: 0, marginTop: 1 }} />
                  <span style={{ overflowWrap: "anywhere" }}>{w}</span>
                </div>
              ))}
            </div>
          ) : (
            <div style={{ fontSize: 12, color: "var(--muted)" }}>Uyarı yok.</div>
          )}

          {summary && (
            <>
              <SectionTitle>Dosya özeti</SectionTitle>
              <Row label="Mesh" value={String(summary.meshes.length)} />
              <Row label="Malzeme" value={String(summary.materials.length)} />
              <Row label="Doku" value={String(summary.textures.length)} />
              <Row label="İskelet" value={String(summary.skeletons.length)} />
              {summary.textures.length > 0 && (
                <div
                  className="mono"
                  title={summary.textures.map(entryName).join(", ")}
                  style={{
                    fontSize: 11,
                    color: "var(--faint)",
                    marginTop: 4,
                    whiteSpace: "nowrap",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                  }}
                >
                  {summary.textures.map(entryName).join(", ")}
                </div>
              )}
              {summary.skeletons.length > 0 && (
                <div
                  className="mono"
                  title={summary.skeletons.map(entryName).join(", ")}
                  style={{
                    fontSize: 11,
                    color: "var(--faint)",
                    marginTop: 2,
                    whiteSpace: "nowrap",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                  }}
                >
                  {summary.skeletons.map(entryName).join(", ")}
                </div>
              )}
            </>
          )}
        </aside>
      </div>
    );
  }

  return (
    <div
      style={{
        height: "100%",
        display: "flex",
        flexDirection: "column",
        background: "var(--bg)",
        color: "var(--text)",
      }}
    >
      <style>{`
        .uw-model3d-btn-primary:hover { background: var(--accent-hover); }
        .uw-model3d-btn-secondary:hover { background: var(--btn-secondary-hover); }
        .uw-model3d-btn-primary:disabled { opacity: 0.45; cursor: default; }
        .uw-model3d-btn-primary:disabled:hover { background: var(--accent); }
      `}</style>
      {header}
      {body}
    </div>
  );
}
