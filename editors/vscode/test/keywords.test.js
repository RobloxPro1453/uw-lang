'use strict';

// İki anahtar kelime listesi senkronu: Studio Monarch listesi
// (studio/src/monacoSetup.ts KEYWORDS) ile VS Code çekirdek listesi
// (editors/vscode/extension.js CORE_KEYWORDS) kasıtlı olarak aynı kapsamda
// değildir (biri sözdizimi boyama, öbürü tamamlama) — ama dilin ÇEKİRDEK
// kelimeleri ikisinde de bulunmak zorundadır. Biri çekirdek kelimeyi yalnız
// kendi listesine eklerse bu test düşer: kelime öbür tarafa da bilinçli
// olarak ya eklenir ya da kapsam farkı burada gerekçeyle belgelenir.
// Çalıştırma: `node editors/vscode/test/keywords.test.js` (çerçeve yok).

const assert = require('assert');
const fs = require('fs');
const path = require('path');

const checks = [];
function check(name, fn) {
  try {
    fn();
    checks.push({ name, ok: true });
  } catch (error) {
    checks.push({ name, ok: false, error });
  }
}

function readRepo(rel) {
  return fs.readFileSync(path.join(__dirname, '..', '..', '..', rel), 'utf8');
}

function quotedWords(source, startMarker) {
  const start = source.indexOf(startMarker);
  assert.notStrictEqual(start, -1, `bulunamadı: ${startMarker}`);
  const open = source.indexOf('[', start);
  const close = source.indexOf(']', open);
  assert.notStrictEqual(close, -1, `kapanış yok: ${startMarker}`);
  const body = source.slice(open, close);
  return [...body.matchAll(/["']([A-Za-z_][A-Za-z0-9_]*)["']/g)].map((m) => m[1]);
}

const studioKeywords = new Set(quotedWords(readRepo('studio/src/monacoSetup.ts'), 'const KEYWORDS'));
const controlKeywords = new Set(quotedWords(readRepo('studio/src/monacoSetup.ts'), 'const CONTROL_KEYWORDS'));
const vscodeKeywords = new Set(quotedWords(readRepo('editors/vscode/extension.js'), 'const CORE_KEYWORDS'));

// Dilin çekirdeği: iki yüzeyde de boyanmalı/tamamlanmalı. Kapsam farkına
// bilinçli bırakılanlar (yalnız bir listede):
// - Studio'ya özgü boyama kelimeleri: struct, try, catch, switch, case,
//   match, from, null (Monarch sözdizimi; çekirdek tamamlamada yok).
// - VS Code'a özgü bağlam kelimeleri: per, list, migrate, to ve çekirdek
//   sözlüğün geri kalanı (tamamlama yüzeyi; Monarch boyamasında yok).
const SHARED_CORE = [
  'fn', 'if', 'else', 'for', 'while', 'return', 'break', 'continue',
  'var', 'let', 'const', 'class', 'event', 'on', 'when', 'import',
  'as', 'new', 'true', 'false',
];

check('Studio Monarch listesi okunabiliyor', () => {
  assert.ok(studioKeywords.size > 20, `sadece ${studioKeywords.size} kelime bulundu`);
  assert.ok(controlKeywords.size > 5, 'CONTROL_KEYWORDS bulunamadı');
});

check('VS Code çekirdek listesi okunabiliyor', () => {
  assert.ok(vscodeKeywords.size > 30, `sadece ${vscodeKeywords.size} kelime bulundu`);
});

check('çekirdek kelimelerin hepsi Studio listesinde var', () => {
  for (const word of SHARED_CORE) {
    assert.ok(studioKeywords.has(word), `Studio listesinde eksik çekirdek kelime: ${word}`);
  }
});

check('çekirdek kelimelerin hepsi VS Code listesinde var', () => {
  for (const word of SHARED_CORE) {
    assert.ok(vscodeKeywords.has(word), `VS Code listesinde eksik çekirdek kelime: ${word}`);
  }
});

check('CONTROL_KEYWORDS, KEYWORDS içinde tutulur', () => {
  for (const word of controlKeywords) {
    assert.ok(studioKeywords.has(word), `kontrol kelimesi ana listede yok: ${word}`);
  }
});

let failed = 0;
for (const result of checks) {
  if (result.ok) {
    console.log('ok   ' + result.name);
  } else {
    failed += 1;
    console.error('FAIL ' + result.name + ': ' + (result.error && result.error.message));
  }
}
console.log(`${checks.length - failed}/${checks.length} kontrol geçti`);
process.exit(failed === 0 ? 0 : 1);
