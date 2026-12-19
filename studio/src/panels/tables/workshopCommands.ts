// Persistent save step for the S06 Record Workshop on the shared S28 history
// stack: `do` applies the validation/backup/atomic-write batch; `undo`
// restores every changed file's exact previous content through the same
// validated, hash-checked backend path; `redo` reapplies the original batch.

import type { HistoryCommand } from "../../history";
import type { WorkshopApplyResult, WorkshopChange } from "./workshopApi";

export interface FileUndoPlan {
  file: string;
  afterHash: string | null;
  beforeContent: string | null;
}

export type WorkshopApplyFn = (
  root: string,
  ops: WorkshopChange[],
  reason: string,
) => Promise<WorkshopApplyResult>;

export class SaveRecordsWorkshopCommand implements HistoryCommand {
  readonly label: string;
  readonly workshop = "kayit";
  readonly persists = true;
  readonly ops: WorkshopChange[];
  readonly reason: string;
  readonly meta: Readonly<Record<string, unknown>>;
  weightBytes: number;
  private readonly root: string;
  private readonly onAfter: () => Promise<void> | void;
  private readonly onWarnings: (warnings: string[]) => void;
  private lastPlan: FileUndoPlan[] = [];
  private lastResult: WorkshopApplyResult | null = null;
  private readonly apply: WorkshopApplyFn;

  constructor(options: {
    label: string;
    root: string;
    ops: WorkshopChange[];
    reason: string;
    meta?: Readonly<Record<string, unknown>>;
    onAfter: () => Promise<void> | void;
    onWarnings?: (warnings: string[]) => void;
    /** Backend bridge (RecordWorkshop passes `tableApplyChanges`; tests inject a fake). */
    apply: WorkshopApplyFn;
  }) {
    this.label = options.label;
    this.root = options.root;
    this.ops = options.ops;
    this.reason = options.reason;
    this.meta = options.meta ?? {};
    this.onAfter = options.onAfter;
    this.onWarnings = options.onWarnings ?? (() => {});
    this.apply = options.apply;
    this.weightBytes = JSON.stringify(options.ops).length;
  }

  getLastResult(): WorkshopApplyResult | null {
    return this.lastResult;
  }

  async do(): Promise<void> {
    const result = await this.apply(this.root, this.ops, this.reason);
    this.lastResult = result;
    this.lastPlan = result.files
      .filter((f) => f.changed)
      .map((f) => ({
        file: f.file,
        afterHash: f.afterHash,
        beforeContent: f.beforeContent,
      }));
    let bytes = JSON.stringify(this.ops).length;
    for (const f of result.files) {
      bytes += f.beforeContent?.length ?? 0;
    }
    this.weightBytes = bytes;
    if (result.warnings.length > 0) this.onWarnings(result.warnings);
    await this.onAfter();
  }

  async undo(): Promise<void> {
    if (this.lastPlan.length === 0) {
      // Nothing was recorded (no-op save): nothing to restore.
      await this.onAfter();
      return;
    }
    const restoreOps: WorkshopChange[] = this.lastPlan.map((plan) => ({
      op: "restore",
      file: plan.file,
      expectedHash: plan.afterHash ?? "absent",
      content: plan.beforeContent,
    }));
    const result = await this.apply(this.root, restoreOps, "Kaydı geri al");
    if (result.warnings.length > 0) this.onWarnings(result.warnings);
    await this.onAfter();
  }
}
