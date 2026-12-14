// Shared BRF/three helpers (extracted from the Model3d panel so the
// Character Studio can reuse the exact same geometry pipeline).
//
// three is imported *by type only* statically — the runtime modules load
// lazily through `loadThree()` (dynamic import), so panels that never show
// a model never download the three chunk. The load is a module-level
// single-flight promise shared by every consumer; a failure clears the
// cache so closing/reopening a panel can retry.

import type * as THREE from "three";
import type { BrfMeshDetail } from "../api";

export type ThreeModule = typeof import("three");
export type OrbitControlsCtor = typeof import("three/addons/controls/OrbitControls.js")["OrbitControls"];

let threeLoadPromise: Promise<{ THREE: ThreeModule; OrbitControls: OrbitControlsCtor }> | null =
  null;

export function loadThree(): Promise<{ THREE: ThreeModule; OrbitControls: OrbitControlsCtor }> {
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

// --- base64 LE decoding (atob -> DataView) ---

export function b64Bytes(b64: string): Uint8Array {
  const bin = atob(b64.trim());
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}

export function decodeF32(b64: string | null | undefined): Float32Array {
  if (!b64) return new Float32Array(0);
  const bytes = b64Bytes(b64);
  const count = Math.floor(bytes.byteLength / 4);
  const view = new DataView(bytes.buffer, bytes.byteOffset, count * 4);
  const out = new Float32Array(count);
  for (let i = 0; i < count; i++) out[i] = view.getFloat32(i * 4, true);
  return out;
}

export function decodeU32(b64: string | null | undefined): Uint32Array {
  if (!b64) return new Uint32Array(0);
  const bytes = b64Bytes(b64);
  const count = Math.floor(bytes.byteLength / 4);
  const view = new DataView(bytes.buffer, bytes.byteOffset, count * 4);
  const out = new Uint32Array(count);
  for (let i = 0; i < count; i++) out[i] = view.getUint32(i * 4, true);
  return out;
}

/** BRF ayrıntısını three.js mesh'ine çevirir (doku daha sonra yapışır). Runtime three, lazy yüklenen modülden parametre gelir; tipler statik `import type`'tan. */
export function buildMesh(THREE: ThreeModule, detail: BrfMeshDetail): THREE.Mesh {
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
