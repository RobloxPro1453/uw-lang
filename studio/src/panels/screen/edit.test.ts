import test from "node:test";
import assert from "node:assert/strict";
import { HistoryManager } from "../../history.ts";
import { CALIBRATION } from "./calibration.ts";
import {
  createScreenMoveCommand,
  formatCoord,
  moveSourceCoordinates,
  roundCoord,
  sourceCoordinatesAtVisible,
  sourceVisibleCorner,
  type ScreenApplyResult,
  type ScreenMoveWriter,
  type ScreenPositionRequest,
} from "./edit.ts";
import type { EditablePosition } from "./model.ts";

function close(actual: number, expected: number, eps = 1e-9): void {
  assert.ok(Math.abs(actual - expected) <= eps, `expected ${expected}, got ${actual}`);
}

function fakeSha(text: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16).padStart(8, "0") + h.toString(16).padStart(8, "0");
}

class FakeWriter implements ScreenMoveWriter {
  text: string;
  sha: string;
  requests: ScreenPositionRequest[] = [];
  backups: Array<{ before: string; after: string; request: ScreenPositionRequest }> = [];
  throwMessage: string | null = null;
  failWith: Error | null = null;

  constructor(text = "letter.position = (0.2, 0.5)\n") {
    this.text = text;
    this.sha = fakeSha(text);
  }

  externalEdit(next: string): void {
    this.text = next;
    this.sha = fakeSha(next);
  }

  async applyPosition(root: string, request: ScreenPositionRequest): Promise<ScreenApplyResult> {
    void root;
    this.requests.push(request);
    if (this.throwMessage !== null) throw new Error(this.throwMessage);
    if (this.failWith !== null) throw this.failWith;
    if (request.expectedSha256 !== this.sha) {
      throw new Error("CONFLICT: file changed on disk since it was loaded");
    }
    const before = this.text;
    const previousSha = this.sha;
    this.text = `letter.position = (${request.newX}, ${request.newY})\n`;
    this.sha = fakeSha(this.text);
    this.backups.push({ before, after: this.text, request });
    return {
      file: request.file,
      path: `/proj/${request.file}`,
      sha256: this.sha,
      previousSha256: previousSha,
      bytesBefore: before.length,
      bytesAfter: this.text.length,
      backup: {
        id: `bak-${this.backups.length}`,
        originalRel: request.file,
        kind: "uw",
        createdAt: "20261219-120000",
        sha256: previousSha,
        bytes: before.length,
        reason: "move",
      },
      line: request.line,
      target: request.target,
      sourceKind: request.sourceKind,
      oldX: request.oldX,
      oldY: request.oldY,
      newX: request.newX,
      newY: request.newY,
      statement: this.text.trim(),
    };
  }
}

function editOf(partial: Partial<EditablePosition> = {}): EditablePosition {
  return {
    file: "main.uw",
    line: 10,
    target: "letter",
    sourceKind: "position",
    oldX: 0.2,
    oldY: 0.5,
    statement: "letter.position = (0.20, 0.50)",
    ...partial,
  };
}

test("roundCoord and formatCoord match the backend 4-decimal formatting", () => {
  assert.equal(roundCoord(0.25004), 0.25);
  assert.equal(roundCoord(0.25006), 0.2501);
  assert.equal(roundCoord(-0), 0);
  assert.equal(formatCoord(0.25), "0.25");
  assert.equal(formatCoord(0.5), "0.5");
  assert.equal(formatCoord(Number.NaN), "?");
});

test("drag deltas convert to source literals with dx preserved and screen clamping", () => {
  const sliderEdit = editOf({ oldX: 0.3, oldY: 0.4, overlayKind: "slider" });
  const start = sourceVisibleCorner(CALIBRATION, sliderEdit, "slider");
  close(start.left, 0.175);
  close(start.bottom, 0.4);

  const moved = moveSourceCoordinates(CALIBRATION, sliderEdit, "slider", 0.05, 0.02);
  close(moved.x, 0.35);
  close(moved.y, 0.42);
  // Visible left after the move = 0.35 - dx(0.125) = 0.225.
  close(moved.x - 0.125, 0.225);

  const rightTop = moveSourceCoordinates(CALIBRATION, sliderEdit, "slider", 5, 5);
  close(rightTop.x, 0.125 + 1); // visible left clamped to screen_w (1.0)
  close(rightTop.y, 0.75);
  const leftBottom = moveSourceCoordinates(CALIBRATION, sliderEdit, "slider", -5, -5);
  close(leftBottom.x, 0.125); // visible left clamped to 0
  close(leftBottom.y, 0);

  // `ui.*_at` call sources are already the visible corner: no dx compensation in the literal.
  const callEdit = editOf({ target: "ui.text_at", sourceKind: "call", oldX: 0.36, oldY: 0.33, overlayKind: "text" });
  close(sourceVisibleCorner(CALIBRATION, callEdit, "text").left, 0.36);
  const callMoved = moveSourceCoordinates(CALIBRATION, callEdit, "text", 0.04, 0.03);
  close(callMoved.x, 0.4);
  close(callMoved.y, 0.36);
  const callClamped = moveSourceCoordinates(CALIBRATION, callEdit, "text", -5, 5);
  close(callClamped.x, 0);
  close(callClamped.y, 0.75);

  // Direct text_box literal stays a written coordinate (old literal + delta).
  const boxEdit = editOf({ oldX: 0.5, oldY: 0.4, overlayKind: "text_box" });
  const boxMoved = moveSourceCoordinates(CALIBRATION, boxEdit, "text_box", 0.02, -0.01);
  close(boxMoved.x, 0.52);
  close(boxMoved.y, 0.39);

  // Absolute visible corner input.
  const absolute = sourceCoordinatesAtVisible(CALIBRATION, callEdit, "text", 0.5, 0.25);
  close(absolute.x, 0.5);
  close(absolute.y, 0.25);
  const absoluteDirect = sourceCoordinatesAtVisible(CALIBRATION, boxEdit, "text_box", 0.2, 0.1);
  close(absoluteDirect.x, 0.2 + 0.144);
  close(absoluteDirect.y, 0.1);
});

test("move command executes, undoes and redoes through the shared HistoryManager", async () => {
  const writer = new FakeWriter();
  const manager = new HistoryManager({ workspaceKey: "/proj" });
  const applied: Array<{ newX: number; newY: number; sha: string }> = [];
  const command = createScreenMoveCommand({
    writer,
    root: "/proj",
    file: "main.uw",
    screen: "uw_main_hud",
    edit: editOf(),
    shaBefore: writer.sha,
    newX: 0.25,
    newY: 0.52,
    onApplied: (result) => {
      applied.push({ newX: result.newX, newY: result.newY, sha: result.sha256 });
    },
  });
  assert.equal(command.workshop, "screen");
  assert.equal(command.persists, true);
  assert.match(command.label ?? "", /Ekran: letter/);
  assert.deepEqual(command.meta?.paths, ["/proj/main.uw"]);

  const exec = await manager.execute(command);
  assert.equal(exec.ok, true);
  assert.equal(writer.requests.length, 1);
  const first = writer.requests[0]!;
  assert.deepEqual(first, {
    file: "main.uw",
    expectedSha256: fakeSha("letter.position = (0.2, 0.5)\n"),
    screen: "uw_main_hud",
    line: 10,
    target: "letter",
    sourceKind: "position",
    oldX: 0.2,
    oldY: 0.5,
    newX: 0.25,
    newY: 0.52,
  });
  assert.equal(writer.text, "letter.position = (0.25, 0.52)\n");
  assert.equal(writer.backups.length, 1);
  assert.equal(writer.backups[0]!.before, "letter.position = (0.2, 0.5)\n");
  assert.equal(manager.getState().canUndo, true);
  assert.equal(manager.getState().canRedo, false);
  assert.equal(applied.length, 1);

  const undo = await manager.undo();
  assert.equal(undo.ok, true);
  assert.equal(writer.requests.length, 2);
  const second = writer.requests[1]!;
  assert.equal(second.expectedSha256, fakeSha("letter.position = (0.25, 0.52)\n"));
  assert.equal(second.oldX, 0.25);
  assert.equal(second.oldY, 0.52);
  assert.equal(second.newX, 0.2);
  assert.equal(second.newY, 0.5);
  assert.equal(writer.text, "letter.position = (0.2, 0.5)\n");
  assert.equal(writer.backups.length, 2);
  assert.equal(manager.getState().canUndo, false);
  assert.equal(manager.getState().canRedo, true);
  assert.equal(applied.length, 2);

  const redo = await manager.redo();
  assert.equal(redo.ok, true);
  assert.equal(writer.requests.length, 3);
  const third = writer.requests[2]!;
  assert.equal(third.expectedSha256, fakeSha("letter.position = (0.2, 0.5)\n"));
  assert.equal(third.oldX, 0.2);
  assert.equal(third.newX, 0.25);
  assert.equal(writer.text, "letter.position = (0.25, 0.52)\n");
  assert.equal(applied.length, 3);
  manager.dispose();
});

test("external edit between steps is reported as a conflict and never overwritten", async () => {
  const writer = new FakeWriter();
  const manager = new HistoryManager({ workspaceKey: "/proj" });
  const command = createScreenMoveCommand({
    writer,
    root: "/proj",
    file: "main.uw",
    edit: editOf(),
    shaBefore: writer.sha,
    newX: 0.3,
    newY: 0.5,
  });
  const exec = await manager.execute(command);
  assert.equal(exec.ok, true);

  // Someone edits the file outside Studio.
  writer.externalEdit("letter.position = (0.9, 0.1) // external\n");
  const externalText = writer.text;
  const undo = await manager.undo();
  assert.equal(undo.ok, false);
  assert.equal(undo.error?.code, "conflict");
  assert.match(undo.error?.message ?? "", /diskte değişmiş/);
  assert.match(undo.error?.message ?? "", /Yenile/);
  assert.equal(writer.text, externalText, "external content must survive a failed undo");
  assert.equal(writer.requests.length, 2, "undo attempted exactly one checked write");
  const state = manager.getState();
  assert.equal(state.canUndo, true, "failed undo stays on the stack");
  assert.equal(state.canRedo, false);
  manager.dispose();
});

test("backend conflict and generic failures map to HistoryError codes", async () => {
  const writer = new FakeWriter();
  writer.throwMessage = "CONFLICT: main.uw changed on disk since the screen was loaded";
  const manager = new HistoryManager({ workspaceKey: "/proj" });
  const conflictCmd = createScreenMoveCommand({
    writer,
    root: "/proj",
    file: "main.uw",
    edit: editOf(),
    shaBefore: writer.sha,
    newX: 0.3,
    newY: 0.5,
  });
  const conflictResult = await manager.execute(conflictCmd);
  assert.equal(conflictResult.ok, false);
  assert.equal(conflictResult.error?.code, "conflict");
  assert.match(conflictResult.error?.message ?? "", /diskte değişmiş/);
  assert.equal(writer.text, "letter.position = (0.2, 0.5)\n");
  assert.equal(manager.getState().canUndo, false);

  writer.throwMessage = "backup folder is not writable";
  const errorCmd = createScreenMoveCommand({
    writer,
    root: "/proj",
    file: "main.uw",
    edit: editOf(),
    shaBefore: writer.sha,
    newX: 0.3,
    newY: 0.5,
  });
  const errorResult = await manager.execute(errorCmd);
  assert.equal(errorResult.ok, false);
  assert.equal(errorResult.error?.code, "write");
  assert.match(errorResult.error?.message ?? "", /Taşıma uygulanamadı: backup folder is not writable/);
  assert.equal(manager.getState().canUndo, false);
  manager.dispose();
});
