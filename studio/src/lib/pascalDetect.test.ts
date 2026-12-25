import test from "node:test";
import assert from "node:assert/strict";
import {
  PASCAL_CONTROL_WORDS,
  PASCAL_DECLARATION_WORDS,
  PASCAL_UI_WORDS,
  detectScreenNames,
  filterExplorerMine,
} from "./pascalDetect";

test("detectScreenNames finds screens and huds while ignoring comments", () => {
  const src = `
// screen CommentedOut
/*
hud BlockCommented
*/
screen CalradiaLedger
begin
  panel at 100, 100
end;

hud TryBreathBar over LeadCharge
begin
  bar width 200 height 18
end;

screen CalradiaLedger // duplicate name ignored
`;
  assert.deepEqual(detectScreenNames(src), ["CalradiaLedger", "TryBreathBar"]);
});

test("Pascal v4 keyword tables include core Pascal & UI words", () => {
  assert.ok(PASCAL_CONTROL_WORDS.includes("begin"));
  assert.ok(PASCAL_CONTROL_WORDS.includes("end"));
  assert.ok(PASCAL_DECLARATION_WORDS.includes("procedure"));
  assert.ok(PASCAL_DECLARATION_WORDS.includes("extend"));
  assert.ok(PASCAL_UI_WORDS.includes("panel"));
  assert.ok(PASCAL_UI_WORDS.includes("bar"));
});

test("filterExplorerMine keeps changed files and their parent directories only", () => {
  const entries = [
    { rel: "main.uw", kind: "file" as const },
    { rel: "pieces/", kind: "dir" as const },
    { rel: "pieces/ledger/", kind: "dir" as const },
    { rel: "pieces/ledger/ledger.uw", kind: "file" as const },
    { rel: "native/", kind: "dir" as const },
    { rel: "native/troops/", kind: "dir" as const },
    { rel: "native/troops/swadian_knight.uw", kind: "file" as const },
  ];
  const out = filterExplorerMine(entries, ["main.uw", "pieces/ledger/ledger.uw"]);
  assert.deepEqual(
    out.map((e) => e.rel),
    ["main.uw", "pieces/", "pieces/ledger/", "pieces/ledger/ledger.uw"],
  );
});
