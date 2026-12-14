'use strict';
// The core language's editor help, run with node (no VS Code needed): `node editors/vscode/test/core.test.js`.
// Uses the real `uw words --core` (the uw on PATH, or UW_BIN) so the editor is tested against the compiler.

const assert = require('assert');
const { execFileSync } = require('child_process');
const ext = require('../extension.js');

const bin = process.env.UW_BIN || 'uw';
const text = execFileSync(bin, ['words', '--core'], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, env: { ...process.env, UW_NO_SELF_UPDATE: '1' } });
const words = ext.parseCoreWords(text);
assert(words.length > 500, `the compiler gives its words (${words.length})`);
const bySubject = ext.indexBySubject(words);

const source = `
var shown: ui
var boxes: list[4] of ui
fn heal(a: agent) {
  let t = a.troop_id
  let b = ui.button("7")
  let s = player.stack_get_troop_id(0)
}
for x in agent where x.is_alive {
}
on mission.agent_hit(hit: agent) {
}
screen sheet {
  on event_state_change(o) {
  }
}
`;
const kinds = ext.documentKinds(source, bySubject);
assert.strictEqual(kinds.get('shown'), 'ui');
assert.strictEqual(kinds.get('a'), 'agent');
assert.strictEqual(kinds.get('x'), 'agent');
assert.strictEqual(kinds.get('hit'), 'agent');
assert.strictEqual(kinds.get('o'), 'ui');
assert.strictEqual(kinds.get('sheet'), 'presentation');
assert.strictEqual(kinds.get('t'), 'troop', 'agent.troop_id gives a troop');
assert.strictEqual(kinds.get('b'), 'ui', 'ui.button makes an overlay');
assert.strictEqual(kinds.get('s'), 'troop', 'stack_get_troop_id gives a troop');

const names = (chain) => ext.completionsAfter(chain, kinds, bySubject).map((w) => w.name);
assert(names('a').includes('hit_points'), 'agent words after a.');
assert(names('b').includes('text') && names('b').includes('position'), 'ui words after b.');
assert(names('t').includes('gold'), 'troop words after t.');
assert(names('player').includes('hit_points') && names('player').includes('gold'), 'the player is one object');
assert(names('ui').includes('button') && names('ui').includes('panel'), 'whole-game ui words and the std panel');
assert(names('a.troop_id').includes('gold'), 'a chain takes the kind of its last word');

const hp = words.find((w) => w.subject === 'agent' && w.name === 'hit_points' && w.uses.includes('value'));
const md = ext.coreMarkdown(hp);
assert(/can/i.test(md), 'the hover has the kit\'s Turkish note: ' + md);
const trapped = words.find((w) => w.native === 'agent_set_wielded_item');
assert(trapped && trapped.traps.length > 0, 'the kit trap about agent_set_wielded_item comes with the word');
assert(ext.coreMarkdown(trapped).includes('Kit tuzağı'), 'the hover shows the kit trap: ' + ext.coreMarkdown(trapped));
console.log('core editor help: ok (' + words.length + ' words)');
