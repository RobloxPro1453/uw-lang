'use strict';

// Grammar contract: `node editors/vscode/test/grammar.test.js` (no VS Code, no framework).
// Checks the TextMate grammar scopes the newer forms that `crates/uw_core/src/parse.rs` reads:
// `import … as x`, `on x(..) max N`, `wait olay(..) when` and `let`. Runs a tiny left-to-right
// match scanner over single-line samples using the grammar's own top-level pattern order.

const assert = require('assert');
const fs = require('fs');
const path = require('path');

const grammar = JSON.parse(
  fs.readFileSync(path.join(__dirname, '..', 'syntaxes', 'uw.tmLanguage.json'), 'utf8'),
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

function collectRules(node, out) {
  if (!node || typeof node !== 'object') return;
  if (Array.isArray(node.patterns)) {
    for (const child of node.patterns) collectRules(child, out);
  }
  if (typeof node.match === 'string') out.push(node);
}

function rulesInOrder() {
  const out = [];
  for (const top of grammar.patterns || []) {
    if (!top.include) continue;
    const key = top.include.replace(/^#/, '');
    collectRules(grammar.repository && grammar.repository[key], out);
  }
  return out;
}

const compiled = rulesInOrder().map((rule) => ({
  rule,
  re: new RegExp(rule.match, 'dy'),
}));

/// Per-character scope of one line, following the grammar's top-level include order.
function scopeArray(line) {
  const scopes = new Array(line.length).fill(null);
  let pos = 0;
  while (pos < line.length) {
    let hit;
    for (const entry of compiled) {
      entry.re.lastIndex = pos;
      const match = entry.re.exec(line);
      if (match) {
        hit = { entry, match };
        break;
      }
    }
    if (!hit) {
      pos += 1;
      continue;
    }
    const { entry, match } = hit;
    const start = pos;
    const end = pos + match[0].length;
    if (end <= start) {
      pos += 1;
      continue;
    }
    const rule = entry.rule;
    if (rule.name) for (let i = start; i < end; i += 1) scopes[i] = rule.name;
    for (const [key, cap] of Object.entries(rule.captures || {})) {
      const index = Number(key);
      if (!cap || !cap.name || !match.indices || !match.indices[index]) continue;
      const [from, to] = match.indices[index];
      if (from < 0) continue;
      for (let i = from; i < to; i += 1) scopes[i] = cap.name;
    }
    pos = end;
  }
  return scopes;
}

/// Scope at the start of the `occurrence`-th whole-token match of `token`.
function scopeOf(line, token, occurrence = 0) {
  const escaped = token.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const re = new RegExp(`(?<![A-Za-z0-9_])${escaped}(?![A-Za-z0-9_])`, 'g');
  let match;
  let seen = 0;
  while ((match = re.exec(line)) !== null) {
    if (seen === occurrence) return scopeArray(line)[match.index];
    seen += 1;
  }
  throw new Error(`token ${JSON.stringify(token)} (#${occurrence + 1}) not found in: ${line}`);
}

check('gramer JSON ve kapsam adı geçerli', () => {
  assert.strictEqual(grammar.scopeName, 'source.uw');
  assert.ok(Array.isArray(grammar.patterns) && grammar.patterns.length > 0, 'patterns missing');
  assert.ok(compiled.length > 20, 'grammar has too few match rules');
});

check('import … as x: import, yol, as ve takma ad ayrı renklenir', () => {
  const line = 'import features.trading as trade';
  assert.strictEqual(scopeOf(line, 'import'), 'keyword.control.import.uw');
  assert.strictEqual(scopeOf(line, 'features.trading'), 'entity.name.namespace.uw');
  assert.strictEqual(scopeOf(line, 'as'), 'keyword.control.uw');
  assert.strictEqual(scopeOf(line, 'trade'), 'entity.name.namespace.uw');
});

check('import x: yalnız yol da ad alanı olarak renklenir', () => {
  const line = 'import features.trading';
  assert.strictEqual(scopeOf(line, 'import'), 'keyword.control.import.uw');
  assert.strictEqual(scopeOf(line, 'features.trading'), 'entity.name.namespace.uw');
});

check('on x(..) max N: olay adı ve max sınırı renklenir', () => {
  const line = 'on done(q) max 2 {';
  assert.strictEqual(scopeOf(line, 'on'), 'keyword.control.uw');
  assert.strictEqual(scopeOf(line, 'done'), 'entity.name.function.event.uw');
  assert.strictEqual(scopeOf(line, 'max'), 'keyword.control.uw');
  assert.strictEqual(scopeOf(line, '2'), 'constant.numeric.integer.uw');
});

check('on mission.x(..) max N: noktalı olay adı ve tür/üye ayrımı korunur', () => {
  const line = 'on mission.agent_hit(a: agent) max 2 {';
  assert.strictEqual(scopeOf(line, 'on'), 'keyword.control.uw');
  assert.strictEqual(scopeOf(line, 'mission'), 'support.type.uw');
  assert.strictEqual(scopeOf(line, 'agent_hit'), 'entity.name.function.event.uw');
  assert.strictEqual(scopeOf(line, 'max'), 'keyword.control.uw');
  assert.strictEqual(scopeOf(line, '2'), 'constant.numeric.integer.uw');
  assert.strictEqual(scopeOf(line, 'agent'), 'support.type.uw');
});

check('wait olay(..) when: wait ve olay adı, when koşulu renklenir', () => {
  const line = 'wait done(q) when q == 3';
  assert.strictEqual(scopeOf(line, 'wait'), 'keyword.control.uw');
  assert.strictEqual(scopeOf(line, 'done'), 'entity.name.function.event.uw');
  assert.strictEqual(scopeOf(line, 'when'), 'keyword.control.uw');
  assert.strictEqual(scopeOf(line, '3'), 'constant.numeric.integer.uw');
});

check('wait süre / wait until biçimleri bozulmaz', () => {
  const time = 'wait 1 hour';
  assert.strictEqual(scopeOf(time, 'wait'), 'keyword.control.uw');
  assert.strictEqual(scopeOf(time, '1'), 'constant.numeric.integer.uw');
  assert.strictEqual(scopeOf(time, 'hour'), 'keyword.other.unit.uw');
  const until = 'wait until ready == true';
  assert.strictEqual(scopeOf(until, 'wait'), 'keyword.control.uw');
  assert.strictEqual(scopeOf(until, 'until'), 'keyword.control.uw');
  assert.strictEqual(scopeOf(until, 'true'), 'constant.language.uw');
});

check('let: yerel/top-level ad ve türlü liste biçimi renklenir', () => {
  const line = 'let x = 5';
  assert.strictEqual(scopeOf(line, 'let'), 'storage.type.uw');
  assert.strictEqual(scopeOf(line, 'x'), 'variable.other.declaration.uw');
  assert.strictEqual(scopeOf(line, '5'), 'constant.numeric.integer.uw');
  const tuple = 'let (a, b) = pair()';
  assert.strictEqual(scopeOf(tuple, 'let'), 'keyword.control.uw');
  assert.strictEqual(scopeOf(tuple, 'pair'), 'entity.name.function.uw');
  const list = 'let l: list[8] of number';
  assert.strictEqual(scopeOf(list, 'let'), 'storage.type.uw');
  assert.strictEqual(scopeOf(list, 'l'), 'variable.other.declaration.uw');
  assert.strictEqual(scopeOf(list, 'list'), 'support.type.uw');
});

check('flow emekli bir item kelimesi değil, tür olarak renklenir', () => {
  const line = 'var job: flow';
  assert.strictEqual(scopeOf(line, 'var'), 'storage.type.uw');
  assert.strictEqual(scopeOf(line, 'job'), 'variable.other.declaration.uw');
  assert.strictEqual(scopeOf(line, 'flow'), 'support.type.uw');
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
