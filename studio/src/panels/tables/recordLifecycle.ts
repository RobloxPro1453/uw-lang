// Pure S09 record-lifecycle model: which record actions are allowed, explicit
// Turkish reasons for the disabled states, and the validated backend ops.
// Only project `new` records may be deleted; Native records are never
// deleted. A project `override` declaration may be reverted to Native.

import type { TableRecord } from "../../api";
import type { WorkshopChange } from "./workshopApi";

export interface LifecycleEntry {
  key: string;
  record: TableRecord;
  isNative: boolean;
  draft: unknown | null;
}

export interface LifecycleEligibility {
  ok: boolean;
  reason: string;
}

export interface LifecycleContext {
  coreProject: boolean;
  atlasFound: boolean;
}

const NO_ATLAS = "Atlas yok: kayıt katmanı doğrulaması yapılmadan yazılmaz (uw setup / UW_ATLAS).";
const READ_ONLY = "Decompile çıktısı salt okunur; disk yazımı kapalı.";
const NO_CORE = "Salt okur klasör: düzenlemek için main.uw olan bir UW projesi açın.";

export function canDeleteNewRecord(
  entry: LifecycleEntry | null,
  ctx: LifecycleContext,
): LifecycleEligibility {
  if (!entry) return { ok: false, reason: "Seçili kayıt yok." };
  if (entry.draft) return { ok: false, reason: "Kaydedilmemiş taslak için Del / Taslağı İptal Et kullanın." };
  if (entry.isNative) {
    return { ok: false, reason: "Native kayıt silinmez; düzenlemek için override taslağı seçin." };
  }
  if (entry.record.mode === "decompile") return { ok: false, reason: READ_ONLY };
  if (entry.record.mode === "override") {
    return { ok: false, reason: "Native ezme (override) silinmez; yalnız geri alınabilir." };
  }
  if (entry.record.mode !== "new") {
    return { ok: false, reason: "Yalnız proje new kaydı silinebilir." };
  }
  if (!ctx.coreProject) return { ok: false, reason: NO_CORE };
  if (!ctx.atlasFound) return { ok: false, reason: NO_ATLAS };
  return {
    ok: true,
    reason: "Proje new kaydını kaynaktan kaldırır (dosya silinmez); yedek alınır, Ctrl+Z ile geri gelir.",
  };
}

export function canRevertOverride(
  entry: LifecycleEntry | null,
  ctx: LifecycleContext,
): LifecycleEligibility {
  if (!entry) return { ok: false, reason: "Seçili kayıt yok." };
  if (entry.draft) return { ok: false, reason: "Taslak için Taslağı İptal Et kullanın." };
  if (entry.isNative) return { ok: false, reason: "Bu kayıt Native; geri alınacak override yok." };
  if (entry.record.mode === "decompile") return { ok: false, reason: READ_ONLY };
  if (entry.record.mode !== "override") {
    return { ok: false, reason: "Yalnız Native override kaydı geri alınabilir." };
  }
  if (!ctx.coreProject) return { ok: false, reason: NO_CORE };
  if (!ctx.atlasFound) return { ok: false, reason: NO_ATLAS };
  return {
    ok: true,
    reason: "Override bildirimini kaynaktan kaldırır; Native tanım yeniden geçerli olur. Yedek alınır, Ctrl+Z ile geri gelir.",
  };
}

export function buildDeleteNewOp(record: TableRecord, expectedHash: string): WorkshopChange {
  return {
    op: "delete",
    file: record.file,
    expectedHash,
    mode: "new",
    kind: record.kind,
    id: record.id,
  };
}

export function buildRevertOverrideOp(record: TableRecord, expectedHash: string): WorkshopChange {
  return {
    op: "revert_override",
    file: record.file,
    expectedHash,
    mode: "override",
    kind: record.kind,
    id: record.id,
  };
}

/** Confirmation text shown before deleting a `new` record. */
export function deleteConfirmMessage(record: TableRecord): string {
  return (
    `"${record.id}" (${record.kind}) yeni kaydı kaynaktan kaldırılacak.\n` +
    `Dosya: ${record.file}\n` +
    "Dosyanın kendisi silinmez; önce .uw-studio/backups/kayit/ altına yedek alınır ve Ctrl+Z ile geri getirilebilir.\n" +
    "Kayıtlı bir new kaydı silmek eski kayıtların yerleşimini etkileyebilir; derleme kayıt etkisi raporunu kontrol edin.\n" +
    "Devam edilsin mi?"
  );
}

/** Confirmation text shown before reverting an `override` to Native. */
export function revertConfirmMessage(record: TableRecord): string {
  return (
    `"${record.id}" (${record.kind}) Native ezmesi (override) geri alınacak; alttaki Native tanım yeniden geçerli olacak.\n` +
    `Dosya: ${record.file}\n` +
    "Önce .uw-studio/backups/kayit/ altına yedek alınır ve Ctrl+Z ile geri getirilebilir.\n" +
    "native.lock parmak izi bu değişiklikten sonra derlemede yeniden hesaplanır.\n" +
    "Devam edilsin mi?"
  );
}
