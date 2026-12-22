'use strict';

// Snippet contract: `node editors/vscode/test/snippets.test.js` (no VS Code, no framework).
// The bodies themselves are built by `crates/uw_cli/tests/pieces.rs`, inside a project of the game's own text.

const assert = require('assert');
const fs = require('fs');
const path = require('path');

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

const entries = Object.entries(snippets);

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

check('her snippet default değerleriyle açılır (artık placeholder kalmaz)', () => {
  for (const [name, snippet] of entries) {
    const expanded = expandSnippet(snippet.body);
    assert.ok(!/\$\{\d+[:|}]|\$0/.test(expanded), `${name}: unexpanded placeholder in:\n${expanded}`);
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
