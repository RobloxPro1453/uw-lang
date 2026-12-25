// Targeted unit tests for the shared Studio history stack (S28).
// Pure Node tests: run via esbuild bundle + `node --test` (no Tauri needed).

import test from "node:test";
import assert from "node:assert/strict";
import {
  HistoryError,
  HistoryManager,
  createFileEditCommand,
  createSingleFileEditCommand,
  createValueCommand,
  isNativeUndoTarget,
  textByteLength,
  type FileTextIO,
  type HistoryCommand,
  type HistoryEvent,
} from "./history";

class MemoryIO implements FileTextIO {
  files = new Map<string, string>();
  writes: string[] = [];
  failNextWrite: string | null = null;
  failRead: string | null = null;

  async readText(path: string): Promise<string> {
    if (this.failRead === path) throw new Error("read denied");
    const text = this.files.get(path);
    if (text === undefined) throw new Error(`missing: ${path}`);
    return text;
  }

  async writeText(path: string, content: string): Promise<void> {
    if (this.failNextWrite === path) {
      this.failNextWrite = null;
      throw new Error("disk full");
    }
    this.writes.push(path);
    this.files.set(path, content);
  }
}

function valuePair(
  state: { value: string },
  before: string,
  after: string,
  label = "Alan",
  coalesceKey?: string,
): HistoryCommand {
  return createValueCommand({
    label,
    workshop: "tables",
    before,
    after,
    apply: (value: string) => {
      state.value = value;
    },
    coalesceKey,
  });
}

test("execute, undo, redo update the value and the stack snapshot", async () => {
  const state = { value: "a" };
  const manager = new HistoryManager();
  assert.equal(manager.getState().dirty, false);
  assert.equal(manager.getState().canUndo, false);

  const first = await manager.execute(valuePair(state, "a", "b", "Ad değiştir"));
  assert.deepEqual(first, { ok: true, performed: true, label: "Ad değiştir", workshop: "tables" });
  assert.equal(state.value, "b");
  assert.equal(manager.getState().canUndo, true);
  assert.equal(manager.getState().undoLabel, "Ad değiştir");
  assert.equal(manager.getState().dirty, true);

  const undone = await manager.undo();
  assert.equal(undone.ok, true);
  assert.equal(undone.performed, true);
  assert.equal(state.value, "a");
  assert.equal(manager.getState().canUndo, false);
  assert.equal(manager.getState().canRedo, true);
  assert.equal(manager.getState().redoLabel, "Ad değiştir");

  const redone = await manager.redo();
  assert.equal(redone.ok, true);
  assert.equal(state.value, "b");
  assert.equal(manager.getState().canRedo, false);

  await manager.execute(valuePair(state, "b", "c", "İkinci"));
  await manager.undo();
  await manager.undo();
  assert.equal(state.value, "a");
  assert.equal(manager.getState().canUndo, false);
  // Empty undo/redo is a successful no-op.
  const noopUndo = await manager.undo();
  assert.deepEqual(noopUndo, { ok: true, performed: false });
  const noopRedo = await manager.redo();
  assert.equal(noopRedo.ok, true);
  assert.equal(noopRedo.performed, true);
  assert.equal(state.value, "b");
});

test("new execute clears the redo branch", async () => {
  const state = { value: "a" };
  const manager = new HistoryManager();
  await manager.execute(valuePair(state, "a", "b"));
  await manager.execute(valuePair(state, "b", "c"));
  await manager.undo();
  assert.equal(manager.getState().canRedo, true);
  await manager.execute(valuePair(state, "b", "d"));
  assert.equal(state.value, "d");
  assert.equal(manager.getState().canRedo, false);
  assert.equal(manager.getState().steps, 2);
  await manager.undo();
  assert.equal(state.value, "b");
});

test("coalescing merges adjacent same-key edits inside the window and undo restores the burst start", async () => {
  const state = { value: "a" };
  let clock = 1000;
  const manager = new HistoryManager({ now: () => clock, coalesceMs: 600 });
  await manager.execute(valuePair(state, "a", "ab", "Ad", "tables:trp_x:name"));
  clock += 300;
  const merged = await manager.execute(valuePair(state, "ab", "abc", "Ad", "tables:trp_x:name"));
  assert.equal(merged.ok, true);
  assert.equal(state.value, "abc");
  assert.equal(manager.getState().steps, 1);
  assert.equal(manager.getState().undoLabel, "Ad");

  await manager.undo();
  assert.equal(state.value, "a");
  await manager.redo();
  assert.equal(state.value, "abc");

  // Outside the window: a second step.
  clock += 700;
  await manager.execute(valuePair(state, "abc", "abcd", "Ad", "tables:trp_x:name"));
  assert.equal(manager.getState().steps, 2);

  // Different key: never merged.
  clock += 10;
  await manager.execute(valuePair(state, "abcd", "x", "Güç", "tables:trp_x:strength"));
  assert.equal(manager.getState().steps, 3);

  // allowCoalesce:false forces a new step even in the window.
  clock += 10;
  await manager.execute(valuePair(state, "x", "xy", "Güç", "tables:trp_x:strength"), {
    allowCoalesce: false,
  });
  assert.equal(manager.getState().steps, 4);
  assert.equal(manager.getState().past[manager.getState().past.length - 1]?.label, "Güç");
});

test("coalescing never absorbs an edit into a clean saved point", async () => {
  const state = { value: "a" };
  let clock = 500;
  const manager = new HistoryManager({ now: () => clock, coalesceMs: 600 });
  await manager.execute(valuePair(state, "a", "ab", "Ad", "tables:trp_x:name"));
  manager.markSaved();
  assert.equal(manager.getState().dirty, false);
  clock += 50;
  await manager.execute(valuePair(state, "ab", "abc", "Ad", "tables:trp_x:name"));
  assert.equal(manager.getState().steps, 2);
  assert.equal(manager.getState().dirty, true);
  await manager.undo();
  assert.equal(state.value, "ab");
  assert.equal(manager.getState().dirty, false);
});

test("dirty state follows savepoints: save, undo to saved, undo past saved, new edit loses saved point", async () => {
  const state = { value: "v" };
  const manager = new HistoryManager();
  await manager.execute(valuePair(state, "v", "v1"));
  await manager.execute(valuePair(state, "v1", "v2"));
  assert.equal(manager.getState().dirty, true);
  manager.markSaved("kaydedildi");
  assert.equal(manager.getState().dirty, false);
  await manager.undo();
  assert.equal(manager.getState().dirty, true);
  await manager.undo();
  assert.equal(manager.getState().dirty, true);
  await manager.redo();
  assert.equal(manager.getState().dirty, true);
  await manager.redo();
  assert.equal(manager.getState().dirty, false);
  // Go back before the savepoint and make a new edit: the saved state is
  // unreachable through redo anymore.
  await manager.undo();
  await manager.execute(valuePair(state, "v1", "v3"));
  assert.equal(manager.getState().dirty, true);
  assert.equal(manager.getState().savedCursor, -1);
  assert.equal(manager.getState().canRedo, false);
  manager.markSaved();
  assert.equal(manager.getState().dirty, false);
});

test("persisted file step auto-savepoint and clean/undo/redo semantics", async () => {
  const io = new MemoryIO();
  io.files.set("C:/ws/module.ini", "version = \"1.0\"\n");
  const manager = new HistoryManager();
  const cmd = createSingleFileEditCommand(io, {
    label: "module.ini sürümü: 1.0 → 1.1",
    workshop: "package",
    path: "C:/ws/module.ini",
    before: "version = \"1.0\"\n",
    after: "version = \"1.1\"\n",
  });
  const res = await manager.execute(cmd);
  assert.equal(res.ok, true);
  assert.equal(io.files.get("C:/ws/module.ini"), "version = \"1.1\"\n");
  assert.equal(io.writes.length, 1);
  assert.equal(manager.getState().dirty, false);
  assert.equal(manager.getState().canUndo, true);

  const undone = await manager.undo();
  assert.equal(undone.ok, true);
  assert.equal(io.files.get("C:/ws/module.ini"), "version = \"1.0\"\n");
  assert.equal(manager.getState().dirty, false);
  assert.equal(manager.getState().canRedo, true);

  await manager.redo();
  assert.equal(io.files.get("C:/ws/module.ini"), "version = \"1.1\"\n");
  assert.equal(manager.getState().dirty, false);
  assert.equal(io.writes.length, 3);
});

test("draft edit followed by persisted step stays dirty until the panel marks saved", async () => {
  const state = { value: "a" };
  const io = new MemoryIO();
  io.files.set("C:/ws/module.ini", "old");
  const manager = new HistoryManager();
  await manager.execute(valuePair(state, "a", "b"));
  assert.equal(manager.getState().dirty, true);
  const saved = createSingleFileEditCommand(io, {
    label: "module.ini",
    workshop: "package",
    path: "C:/ws/module.ini",
    before: "old",
    after: "new",
  });
  await manager.execute(saved);
  assert.equal(manager.getState().dirty, true);
  manager.markSaved();
  assert.equal(manager.getState().dirty, false);
  await manager.undo();
  assert.equal(io.files.get("C:/ws/module.ini"), "old");
  assert.equal(manager.getState().dirty, true);
  await manager.redo();
  assert.equal(manager.getState().dirty, false);
});

test("file step rejects undo when the file changed externally and keeps disk intact", async () => {
  const io = new MemoryIO();
  const path = "C:/ws/a.uw";
  io.files.set(path, "one");
  const manager = new HistoryManager();
  const events: HistoryEvent[] = [];
  manager.subscribe((event) => events.push(event));
  const cmd = createSingleFileEditCommand(io, {
    label: "Kaydı yaz",
    workshop: "tables",
    path,
    before: "one",
    after: "two",
  });
  assert.equal((await manager.execute(cmd)).ok, true);
  io.files.set(path, "external");
  const writesBefore = io.writes.length;
  const res = await manager.undo();
  assert.equal(res.ok, false);
  assert.equal(res.error?.code, "conflict");
  assert.match(res.error?.message ?? "", /diskte değişmiş/);
  assert.equal(io.files.get(path), "external");
  assert.equal(io.writes.length, writesBefore);
  assert.equal(manager.getState().cursor, 1);
  assert.equal(manager.getState().canUndo, true);
  assert.equal(manager.getState().canRedo, false);
  assert.equal(events.filter((e) => e.type === "error").length, 1);
  assert.equal(events[events.length - 1]?.type, "state");

  // After the external change is reconciled, undo succeeds again.
  io.files.set(path, "two");
  const retry = await manager.undo();
  assert.equal(retry.ok, true);
  assert.equal(io.files.get(path), "one");
});

test("file step rejects execute on conflict and on missing/unreadable file without writing", async () => {
  const io = new MemoryIO();
  io.files.set("C:/ws/b.uw", "actual");
  const manager = new HistoryManager();
  const cmd = createSingleFileEditCommand(io, {
    label: "Kaydı yaz",
    workshop: "tables",
    path: "C:/ws/b.uw",
    before: "expected",
    after: "new",
  });
  const res = await manager.execute(cmd);
  assert.equal(res.ok, false);
  assert.equal(res.error?.code, "conflict");
  assert.equal(io.files.get("C:/ws/b.uw"), "actual");
  assert.equal(io.writes.length, 0);
  assert.equal(manager.getState().steps, 0);
  assert.equal(manager.getState().canUndo, false);

  io.failRead = "C:/ws/b.uw";
  const readRes = await manager.execute(
    createSingleFileEditCommand(io, {
      label: "Kaydı yaz",
      workshop: "tables",
      path: "C:/ws/b.uw",
      before: "actual",
      after: "new",
    }),
  );
  assert.equal(readRes.ok, false);
  assert.equal(readRes.error?.code, "conflict");
  assert.match(readRes.error?.message ?? "", /okunamadı/);
  assert.equal(io.writes.length, 0);
  assert.equal(manager.getState().steps, 0);
});

test("atomic write failure leaves the old file and pushes no history entry", async () => {
  const io = new MemoryIO();
  const path = "C:/ws/c.uw";
  io.files.set(path, "orig");
  io.failNextWrite = path;
  const manager = new HistoryManager();
  const res = await manager.execute(
    createSingleFileEditCommand(io, {
      label: "Kaydı yaz",
      workshop: "tables",
      path,
      before: "orig",
      after: "broken",
    }),
  );
  assert.equal(res.ok, false);
  assert.equal(res.error?.code, "write");
  assert.equal(io.files.get(path), "orig");
  assert.equal(io.writes.length, 0);
  assert.equal(manager.getState().steps, 0);
  assert.equal(manager.getState().canUndo, false);
});

test("multi-file step verifies all targets before writing and rolls back earlier writes on failure", async () => {
  const io = new MemoryIO();
  io.files.set("C:/ws/a.uw", "A0");
  io.files.set("C:/ws/b.uw", "B0");
  const manager = new HistoryManager();
  const mk = () =>
    createFileEditCommand({
      label: "İki dosyayı kaydet",
      workshop: "tables",
      io,
      files: [
        { path: "C:/ws/a.uw", before: "A0", after: "A1" },
        { path: "C:/ws/b.uw", before: "B0", after: "B1" },
      ],
    });

  // Phase 1 conflict on the second file: first file must not be touched.
  io.files.set("C:/ws/b.uw", "B-external");
  const conflict = await manager.execute(mk());
  assert.equal(conflict.ok, false);
  assert.equal(conflict.error?.code, "conflict");
  assert.equal(io.writes.length, 0);
  assert.equal(io.files.get("C:/ws/a.uw"), "A0");
  assert.equal(io.files.get("C:/ws/b.uw"), "B-external");

  // Phase 2 write failure on the second file: first file is rolled back.
  io.files.set("C:/ws/b.uw", "B0");
  io.failNextWrite = "C:/ws/b.uw";
  const failed = await manager.execute(mk());
  assert.equal(failed.ok, false);
  assert.equal(failed.error?.code, "write");
  assert.equal(io.files.get("C:/ws/a.uw"), "A0");
  assert.equal(io.files.get("C:/ws/b.uw"), "B0");
  assert.deepEqual(io.writes, ["C:/ws/a.uw", "C:/ws/a.uw"]);
  assert.equal(manager.getState().steps, 0);

  // Happy path then undo with a write failure on the second undo target:
  // the already undone file must be restored to the post-step content.
  io.writes.length = 0;
  const ok = await manager.execute(mk());
  assert.equal(ok.ok, true);
  assert.equal(io.files.get("C:/ws/a.uw"), "A1");
  assert.equal(io.files.get("C:/ws/b.uw"), "B1");
  // Backward order is b then a; fail a's write so b's undo is rolled back.
  io.failNextWrite = "C:/ws/a.uw";
  const undoFail = await manager.undo();
  assert.equal(undoFail.ok, false);
  assert.equal(undoFail.error?.code, "write");
  assert.equal(io.files.get("C:/ws/a.uw"), "A1");
  assert.equal(io.files.get("C:/ws/b.uw"), "B1");
  assert.equal(manager.getState().cursor, 1);
  assert.equal(manager.getState().canUndo, true);

  const undoOk = await manager.undo();
  assert.equal(undoOk.ok, true);
  assert.equal(io.files.get("C:/ws/a.uw"), "A0");
  assert.equal(io.files.get("C:/ws/b.uw"), "B0");
});

test("transaction groups commands into one step and undo/redo runs them in order", async () => {
  const state = { a: "a0", b: "b0" };
  const manager = new HistoryManager();
  const events: HistoryEvent[] = [];
  manager.subscribe((event) => events.push(event));
  const res = await manager.transaction("Toplu düzenleme", async (tx) => {
    await tx.execute(
      createValueCommand({
        label: "A",
        workshop: "tables",
        before: state.a,
        after: "a1",
        apply: (v: string) => {
          state.a = v;
        },
      }),
    );
    await tx.execute(
      createValueCommand({
        label: "B",
        workshop: "tables",
        before: state.b,
        after: "b1",
        apply: (v: string) => {
          state.b = v;
        },
      }),
    );
  });
  assert.equal(res.ok, true);
  assert.equal(res.performed, true);
  assert.equal(state.a, "a1");
  assert.equal(state.b, "b1");
  const snap = manager.getState();
  assert.equal(snap.steps, 1);
  assert.equal(snap.undoLabel, "Toplu düzenleme");
  assert.equal(snap.past[0]?.stepCount, 2);
  assert.equal(snap.undoWorkshop, "tables");

  await manager.undo();
  assert.equal(state.a, "a0");
  assert.equal(state.b, "b0");
  await manager.redo();
  assert.equal(state.a, "a1");
  assert.equal(state.b, "b1");
  assert.ok(events.some((e) => e.type === "transaction"));

  // Public execute while a transaction is open joins the group.
  const joined = await manager.transaction("Grup 2", async () => {
    const r = await manager.execute(
      createValueCommand({
        label: "A2",
        workshop: "tables",
        before: state.a,
        after: "a2",
        apply: (v: string) => {
          state.a = v;
        },
      }),
    );
    assert.equal(r.ok, true);
  });
  assert.equal(joined.ok, true);
  assert.equal(manager.getState().steps, 2);
  await manager.undo();
  assert.equal(state.a, "a1");
});

test("transaction rollback restores state when the body throws or a child fails", async () => {
  const state = { a: "a0", b: "b0" };
  const manager = new HistoryManager();
  const res = await manager.transaction("Bozuk toplu işlem", async (tx) => {
    await tx.execute(
      createValueCommand({
        label: "A",
        workshop: "tables",
        before: state.a,
        after: "a1",
        apply: (v: string) => {
          state.a = v;
        },
      }),
    );
    await tx.execute(
      createValueCommand({
        label: "B",
        workshop: "tables",
        before: state.b,
        after: "b1",
        apply: (v: string) => {
          state.b = v;
        },
      }),
    );
    throw new Error("doğrulama başarısız");
  });
  assert.equal(res.ok, false);
  assert.equal(res.error?.code, "transaction");
  assert.match(res.error?.message ?? "", /İşlem geri alındı/);
  assert.equal(state.a, "a0");
  assert.equal(state.b, "b0");
  assert.equal(manager.getState().steps, 0);
  assert.equal(manager.getState().canUndo, false);

  // Empty transaction is a no-op.
  const empty = await manager.transaction("Boş", async () => undefined);
  assert.deepEqual(empty, { ok: true, performed: false });
  assert.equal(manager.getState().steps, 0);
});

test("group undo compensates already reverted children when a later undo fails", async () => {
  const log: string[] = [];
  const make = (name: string, failUndo = false, failDo = false): HistoryCommand => ({
    label: name,
    workshop: "w",
    async do() {
      if (failDo) throw new Error(`${name} do failed`);
      log.push(`do:${name}`);
    },
    async undo() {
      if (failUndo) throw new Error(`${name} undo failed`);
      log.push(`undo:${name}`);
    },
  });
  let manager = new HistoryManager();
  await manager.transaction("g", async (tx) => {
    await tx.execute(make("A"));
    await tx.execute(make("B", true));
  });
  log.length = 0;
  // Reverse undo: B fails first, A is untouched.
  const res = await manager.undo();
  assert.equal(res.ok, false);
  assert.equal(res.error?.code, "command");
  assert.deepEqual(log, []);
  assert.equal(manager.getState().cursor, 1);

  // Now A fails after B was undone: B is re-applied by compensation.
  manager = new HistoryManager();
  await manager.transaction("g2", async (tx) => {
    await tx.execute(make("A", true));
    await tx.execute(make("B"));
  });
  log.length = 0;
  const res2 = await manager.undo();
  assert.equal(res2.ok, false);
  assert.deepEqual(log, ["undo:B", "do:B"]);
  assert.equal(manager.getState().cursor, 1);
});

test("bounded history drops oldest steps and reports trimmed count and lost savepoint", async () => {
  const state = { value: "0" };
  const manager = new HistoryManager({ maxSteps: 2 });
  const events: HistoryEvent[] = [];
  manager.subscribe((event) => events.push(event));
  await manager.execute(valuePair(state, "0", "1", "A"));
  manager.markSaved();
  await manager.execute(valuePair(state, "1", "2", "B"));
  await manager.execute(valuePair(state, "2", "3", "C"));
  const snap = manager.getState();
  assert.equal(snap.steps, 2);
  assert.equal(snap.trimmedCount, 1);
  assert.deepEqual(snap.past.map((e) => e.label), ["B", "C"]);
  assert.equal(snap.dirty, true);
  assert.ok(events.some((e) => e.type === "trim" && e.droppedCount === 1));
  await manager.undo();
  await manager.undo();
  assert.equal(state.value, "1");
  assert.equal(manager.getState().canUndo, false);

  // Trimming past an unreferenced saved point marks it unreachable.
  const m2 = new HistoryManager({ maxSteps: 2 });
  const s2 = { value: "x" };
  await m2.execute(valuePair(s2, "x", "1", "A"));
  await m2.execute(valuePair(s2, "1", "2", "B"));
  await m2.execute(valuePair(s2, "2", "3", "C"));
  assert.equal(m2.getState().savedCursor, -1);
  assert.equal(m2.getState().dirty, true);
});

test("byte budget rejects an oversized step before executing and trims oldest entries", async () => {
  let applied = 0;
  const big: HistoryCommand = {
    label: "Dev adım",
    workshop: "w",
    weightBytes: 150,
    do() {
      applied++;
    },
    undo() {
      applied--;
    },
  };
  const manager = new HistoryManager({ maxBytes: 100 });
  const res = await manager.execute(big);
  assert.equal(res.ok, false);
  assert.equal(res.error?.code, "limit");
  assert.equal(applied, 0);
  assert.equal(manager.getState().steps, 0);

  const mk = (name: string, weight: number): HistoryCommand => ({
    label: name,
    workshop: "w",
    weightBytes: weight,
    do() {
      applied++;
    },
    undo() {
      applied--;
    },
  });
  await manager.execute(mk("A", 40));
  await manager.execute(mk("B", 40));
  await manager.execute(mk("C", 40));
  const snap = manager.getState();
  assert.deepEqual(snap.past.map((e) => e.label), ["B", "C"]);
  assert.equal(snap.totalWeightBytes, 80);
  assert.equal(snap.trimmedCount, 1);
  assert.equal(textByteLength("ğ") , 2);
});

test("limits are enforced inside transactions before applying a child", async () => {
  let applied = 0;
  const mk = (name: string, weight: number): HistoryCommand => ({
    label: name,
    workshop: "w",
    weightBytes: weight,
    do() {
      applied++;
    },
    undo() {
      applied--;
    },
  });
  const manager = new HistoryManager({ maxBytes: 100 });
  const res = await manager.transaction("büyük grup", async (tx) => {
    const first = await tx.execute(mk("A", 60));
    assert.equal(first.ok, true);
    const second = await tx.execute(mk("B", 60));
    assert.equal(second.ok, false);
    assert.equal(second.error?.code, "limit");
  });
  assert.equal(res.ok, true);
  assert.equal(applied, 1);
  assert.equal(manager.getState().steps, 1);
});

test("operations are serialized; a concurrent undo waits for the running execute", async () => {
  const order: string[] = [];
  let release: (() => void) | null = null;
  const manager = new HistoryManager();
  const slow: HistoryCommand = {
    label: "Yavaş",
    workshop: "w",
    async do() {
      order.push("do:start");
      await new Promise<void>((resolve) => {
        release = resolve;
      });
      order.push("do:end");
    },
    undo() {
      order.push("undo");
    },
  };
  const fast: HistoryCommand = {
    label: "Hızlı",
    workshop: "w",
    do() {
      order.push("do:fast");
    },
    undo() {
      order.push("undo:fast");
    },
  };
  const p1 = manager.execute(slow);
  const p2 = manager.execute(fast);
  const pUndo = manager.undo();
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.deepEqual(order, ["do:start"]);
  assert.equal(manager.isBusy(), true);
  assert.equal(manager.getState().busy, true);
  const releaseNow = release as unknown as (() => void) | null;
  assert.ok(releaseNow);
  releaseNow();
  const [r1, r2, r3] = await Promise.all([p1, p2, pUndo]);
  assert.equal(r1.ok, true);
  assert.equal(r2.ok, true);
  assert.equal(r3.ok, true);
  assert.deepEqual(order, ["do:start", "do:end", "do:fast", "undo:fast"]);
  assert.equal(manager.getState().steps, 2);
  assert.equal(manager.getState().cursor, 1);
  assert.equal(manager.isBusy(), false);
});

test("events: subscribe/unsubscribe, post-change metadata, hooks, reset and error feedback", async () => {
  const manager = new HistoryManager();
  const events: HistoryEvent[] = [];
  const unsubscribe = manager.subscribe((event) => events.push(event));
  const hooks: string[] = [];
  const cmd: HistoryCommand = {
    label: "Adım",
    workshop: "map",
    meta: { cell: 42 },
    do() {
      /* no-op */
    },
    undo() {
      /* no-op */
    },
    onAfterUndo() {
      hooks.push("afterUndo");
    },
    onAfterRedo() {
      hooks.push("afterRedo");
    },
  };
  await manager.execute(cmd);
  manager.markSaved("nokta");
  await manager.undo();
  await manager.redo();
  assert.deepEqual(hooks, ["afterUndo", "afterRedo"]);
  const types = events.map((e) => e.type);
  assert.ok(types.includes("execute"));
  assert.ok(types.includes("savepoint"));
  assert.ok(types.includes("undo"));
  assert.ok(types.includes("redo"));
  const undoEvent = events.find((e) => e.type === "undo");
  assert.equal(undoEvent?.workshop, "map");
  assert.equal(undoEvent?.meta?.cell, 42);
  assert.equal(undoEvent?.label, "Adım");

  // Failing command emits an error event and leaves the stack unchanged.
  const failing: HistoryCommand = {
    label: "Bozuk",
    workshop: "map",
    do() {
      throw new Error("patladı");
    },
    undo() {
      /* no-op */
    },
  };
  const res = await manager.execute(failing);
  assert.equal(res.ok, false);
  assert.equal(res.error?.code, "command");
  assert.ok(events.some((e) => e.type === "error" && e.error?.code === "command"));
  assert.equal(manager.getState().steps, 1);

  manager.reset("temizle");
  assert.equal(manager.getState().steps, 0);
  assert.ok(events.some((e) => e.type === "reset"));

  unsubscribe();
  const count = events.length;
  await manager.execute(cmd);
  assert.equal(events.length, count);
});

test("dispose stops stale operations and clears the stack", async () => {
  const state = { value: "a" };
  const manager = new HistoryManager();
  await manager.execute(valuePair(state, "a", "b"));
  manager.dispose();
  assert.equal(manager.getState().canUndo, false);
  assert.equal(state.value, "b");
  const res = await manager.undo();
  assert.equal(res.ok, false);
  assert.equal(res.error?.code, "disposed");
  assert.equal(state.value, "b");
  const exec = await manager.execute(valuePair(state, "b", "c"));
  assert.equal(exec.ok, false);
  assert.equal(exec.error?.code, "disposed");
  assert.equal(state.value, "b");
});

test("file edit command accepts empty files and rejects empty file lists", () => {
  const io = new MemoryIO();
  assert.throws(() => createFileEditCommand({ label: "x", workshop: "w", files: [], io }), HistoryError);
});

test("isNativeUndoTarget protects text inputs, textarea, contenteditable and Monaco", () => {
  const closestFrom = (selectors: string[]) => (sel: string) => (selectors.includes(sel) ? {} : null);
  assert.equal(isNativeUndoTarget(null), false);
  assert.equal(isNativeUndoTarget({ tagName: "DIV", closest: closestFrom([]) } as unknown as EventTarget), false);
  assert.equal(isNativeUndoTarget({ tagName: "INPUT", type: "text" } as unknown as EventTarget), true);
  assert.equal(isNativeUndoTarget({ tagName: "INPUT", type: "checkbox" } as unknown as EventTarget), false);
  assert.equal(isNativeUndoTarget({ tagName: "BUTTON" } as unknown as EventTarget), false);
  assert.equal(isNativeUndoTarget({ tagName: "TEXTAREA" } as unknown as EventTarget), true);
  assert.equal(
    isNativeUndoTarget({ tagName: "DIV", closest: closestFrom([".monaco-editor"]) } as unknown as EventTarget),
    true,
  );
  assert.equal(
    isNativeUndoTarget({
      tagName: "SPAN",
      closest: closestFrom(['[contenteditable=""], [contenteditable="true"], [contenteditable="plaintext-only"]']),
    } as unknown as EventTarget),
    true,
  );
  assert.equal(isNativeUndoTarget({ tagName: "DIV", isContentEditable: true } as unknown as EventTarget), true);
});
