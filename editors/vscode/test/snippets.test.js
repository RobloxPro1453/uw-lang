'use strict';

// Snippet contract: `node editors/vscode/test/snippets.test.js` (no VS Code, no framework).
// Every snippet body must be real UW. Placeholders are expanded to their defaults, written into a
// temporary `main.uw`, and checked with `uw check` (UW_BIN or `uw` from PATH). Statement snippets
// that are not top-level items are also tried inside `fn snippet_context() { … }`.
// If `uw` cannot be found the compile checks print `skipped` and do not fail.

const assert = require('assert');
const { spawnSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const bin = process.env.UW_BIN || 'uw';
const snippets = JSON.parse(
  fs.readFileSync(path.join(__dirname, '..', 'snippets', 'uw.json'), 'utf8'),
);

const checks = [];
function check(name, fn) {
  try {
    fn();
    checks.push({ name, ok: true });
  } catch (error) {
    checks.push({ name, ok: false, error });
  }
}

function expandSnippet(body) {
  const text = body
    .join('\n')
    .replace(/\$\{\d+\|([^,|}]*)(?:,[^|}]*)*\|\}/g, '$1')
    .replace(/\$\{\d+:([^}]*)\}/g, '$1')
    .replace(/\$\{\d+\}/g, '');
  return text.replace(/\$0/g, '') + '\n';
}

function env() {
  return Object.assign({}, process.env, { UW_NO_SELF_UPDATE: '1' });
}

function runCheck(dir) {
  return spawnSync(bin, ['check', dir], {
    encoding: 'utf8',
    env: env(),
    windowsHide: true,
    timeout: 30000,
  });
}

function outputOf(result) {
  return [result.stdout, result.stderr, result.error && result.error.message]
    .filter((part) => typeof part === 'string' && part.trim() !== '')
    .join('\n')
    .trim();
}

const entries = Object.entries(snippets);
const byPrefix = new Map(entries.map(([name, snippet]) => [snippet.prefix, { name, snippet }]));

check('snippet dosyası geçerli ve her girdide prefix, açıklama, gövde var', () => {
  assert.ok(entries.length >= 20, `only ${entries.length} snippets`);
  const seen = new Set();
  for (const [name, snippet] of entries) {
    assert.strictEqual(typeof snippet.prefix, 'string', `${name}: prefix`);
    assert.ok(snippet.prefix.length > 0, `${name}: empty prefix`);
    assert.ok(!seen.has(snippet.prefix), `${name}: duplicate prefix ${snippet.prefix}`);
    seen.add(snippet.prefix);
    assert.strictEqual(typeof snippet.description, 'string', `${name}: description`);
    assert.ok(snippet.description.length > 0, `${name}: empty description`);
    assert.ok(Array.isArray(snippet.body) && snippet.body.length > 0, `${name}: body`);
    for (const line of snippet.body) assert.strictEqual(typeof line, 'string', `${name}: body line`);
  }
});

check('yeni snippet adları ve gerçek UW biçimleri mevcut', () => {
  for (const prefix of ['import', 'import as', 'on max', 'wait when', 'flow start', 'flow after', 'let']) {
    assert.ok(byPrefix.has(prefix), `snippet missing: ${prefix}`);
  }
  const importBody = byPrefix.get('import').snippet.body.join('\n');
  assert.ok(/^import \S+$/.test(importBody), `import body: ${importBody}`);
  assert.ok(!importBody.includes('/'), 'dotted import path expected, not a slash path');
  const importAsBody = byPrefix.get('import as').snippet.body.join('\n');
  assert.ok(/^import \S+ as \S+$/.test(importAsBody), `import as body: ${importAsBody}`);
  assert.ok(importAsBody.includes(' as '), 'import as must use `as`');
  assert.ok(byPrefix.get('on max').snippet.body.join('\n').includes(' max '), 'on max must use `max`');
  const waitBody = byPrefix.get('wait when').snippet.body.join('\n');
  assert.ok(waitBody.includes('wait ') && waitBody.includes(' when '), 'wait when must use `wait … when`');
  const flowStart = byPrefix.get('flow start').snippet.body.join('\n');
  assert.ok(flowStart.includes(': flow') && flowStart.includes('start ') && flowStart.includes('.cancel()'));
  const flowAfter = byPrefix.get('flow after').snippet.body.join('\n');
  assert.ok(flowAfter.includes(': flow') && flowAfter.includes('after ') && flowAfter.includes('{'));
  assert.ok(byPrefix.get('let').snippet.body.join('\n').startsWith('let '));
});

check('her snippet default değerleriyle açılır (artık placeholder kalmaz)', () => {
  for (const [name, snippet] of entries) {
    const expanded = expandSnippet(snippet.body);
    assert.ok(!/\$\{\d+[:|}]|\$0/.test(expanded), `${name}: unexpanded placeholder in:\n${expanded}`);
  }
});

const probe = spawnSync(bin, ['--version'], { encoding: 'utf8', env: env(), windowsHide: true, timeout: 10000 });
const missing = Boolean(probe.error && (probe.error.code === 'ENOENT' || probe.error.code === 'EACCES'));

let base;
if (missing) {
  console.log(`skipped: uw bulunamadı ("${bin}") — snippet derleme kontrolleri atlandı (yalnız yapı kontrolleri).`);
} else {
  base = fs.mkdtempSync(path.join(os.tmpdir(), 'uw-vscode-snippets-'));
  try {
    for (const [name, snippet] of entries) {
      check(`uw check: ${name}`, () => {
        const expanded = expandSnippet(snippet.body);
        const dir = path.join(base, String(entries.findIndex(([key]) => key === name)));
        fs.mkdirSync(path.join(dir, 'features'), { recursive: true });
        // `import features.file` target so the import snippet resolves to a real file.
        fs.writeFileSync(path.join(dir, 'features', 'file.uw'), 'fn file_ok() {}\n');
        const main = path.join(dir, 'main.uw');
        fs.writeFileSync(main, expanded);
        const direct = runCheck(dir);
        if (direct.status === 0) return;
        // The repository's test atlas (CI has no kit) leaves Native's menu contents out, so a menu cannot be
        // overridden against it. With the kit's own atlas this snippet is compiled like the others.
        if (process.env.UW_TEST_ATLAS_WITHOUT_CONTENTS && /the atlas has no record of menu/.test(outputOf(direct))) {
          console.log(`skipped: uw check: ${name} (the test atlas has no menu contents)`);
          return;
        }
        const wrapped =
          'fn snippet_context() {\n' +
          expanded
            .replace(/\n$/, '')
            .split('\n')
            .map((line) => (line === '' ? '' : '    ' + line))
            .join('\n') +
          '\n}\n';
        fs.writeFileSync(main, wrapped);
        const retry = runCheck(dir);
        if (retry.status === 0) return;
        throw new Error(
          `${name} (prefix ${snippet.prefix}) failed uw check\n` +
            `--- expanded ---\n${expanded}` +
            `--- direct ---\n${outputOf(direct)}\n` +
            `--- wrapped in fn ---\n${outputOf(retry)}`,
        );
      });
    }
  } finally {
    fs.rmSync(base, { recursive: true, force: true });
  }
}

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
