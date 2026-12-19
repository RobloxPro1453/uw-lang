// Pure transform helpers for the editable Scene Atelier (S19b).
// Convention (mirrors crates/uw_sco/src/edit.rs, pending CHECKUP #7):
// row-major 3x3 matrix, column vectors v' = R * v, Euler degrees as
// R = Rz(rz) * Ry(ry) * Rx(rx). The matrix itself is always edited by the
// backend; the UI only displays/derives Euler angles.

export type EulerTriplet = [number, number, number];

export function identityMatrix(): number[] {
  return [1, 0, 0, 0, 1, 0, 0, 0, 1];
}

/** Inverse of `eulerToMatrix`: returns degrees + gimbal-lock flag. */
export function matrixToEuler(matrix: readonly number[]): { euler: EulerTriplet; gimbal: boolean } {
  const r20 = Math.min(1, Math.max(-1, Number.isFinite(matrix[6]) ? matrix[6]! : 0));
  const sy = -r20;
  const gimbal = Math.abs(sy) > 0.99999;
  const ry = Math.asin(sy);
  let rx: number;
  let rz: number;
  if (gimbal) {
    rx = 0;
    rz = Math.atan2(-(matrix[1] ?? 0), matrix[4] ?? 0);
  } else {
    rx = Math.atan2(matrix[7] ?? 0, matrix[8] ?? 0);
    rz = Math.atan2(matrix[3] ?? 0, matrix[0] ?? 0);
  }
  const deg = (r: number) => (r * 180) / Math.PI;
  return { euler: [deg(rx), deg(ry), deg(rz)], gimbal };
}

export function matrixOrthogonality(matrix: readonly number[]): number {
  let worst = 0;
  for (let r = 0; r < 3; r += 1) {
    const a = matrix[r * 3] ?? 0;
    const b = matrix[r * 3 + 1] ?? 0;
    const c = matrix[r * 3 + 2] ?? 0;
    const norm = Math.sqrt(a * a + b * b + c * c);
    worst = Math.max(worst, Math.abs(norm - 1));
  }
  return worst;
}

/** Parses a numeric field; accepts comma decimals, rejects NaN/Infinity/empty. */
export function parseNumber(raw: string): number | null {
  const t = raw.trim().replace(",", ".");
  if (t === "" || t === "-" || t === "+") return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : null;
}

export function formatNum(n: number, digits = 3): string {
  if (!Number.isFinite(n)) return "NaN";
  return Number(n.toFixed(digits)).toString();
}

export function fmtCoord(n: number): string {
  return Number.isFinite(n) ? n.toFixed(3) : "NaN";
}

/** User-facing text for backend error strings ("CODE: message"). */
export function sceneErrorText(e: unknown): string {
  const raw = e instanceof Error ? e.message : String(e);
  // Drop the machine code prefix for the inline banner; the code stays in the
  // full string when needed for dialogs (SCENE_CONFLICT etc.).
  return raw;
}

export function errorCode(raw: string): string {
  const i = raw.indexOf(":");
  return i >= 0 ? raw.slice(0, i).trim() : raw.trim();
}

export function humanSceneError(raw: string): string {
  const rest = raw.includes(":") ? raw.slice(raw.indexOf(":") + 1).trim() : "";
  if (rest) return rest;
  return raw;
}

export function parseConflictInfo(raw: string): { diskSha?: string; diskSize?: number } {
  const sha = /diskSha=([0-9a-fA-F]+)/.exec(raw)?.[1];
  const size = /diskSize=(\d+)/.exec(raw)?.[1];
  return { diskSha: sha, diskSize: size ? Number(size) : undefined };
}

export type SceneTool =
  | "select"
  | "move-xy"
  | "move-z"
  | "rotate-x"
  | "rotate-y"
  | "rotate-z"
  | "scale"
  | "add";

export const TOOL_LABEL: Record<SceneTool, string> = {
  select: "Seç",
  "move-xy": "Taşı (X/Y) · G",
  "move-z": "Taşı (Z) · T",
  "rotate-x": "Döndür X · X",
  "rotate-y": "Döndür Y · Y",
  "rotate-z": "Döndür Z · Z",
  scale: "Ölçekle · B",
  add: "Ekle · Space",
};
