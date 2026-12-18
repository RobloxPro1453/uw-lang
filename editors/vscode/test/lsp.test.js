'use strict';

// L4: `node editors/vscode/test/lsp.test.js`. No framework: checks are collected here and any
// failure exits with code 1. Tests the pure helpers and manifest contract (no VS Code needed).

const assert = require('assert');
const fs = require('fs');
const path = require('path');

const ext = require(path.join(__dirname, '..', 'extension.js'));
const pkg = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.json'), 'utf8'));

const checks = [];
async function check(name, fn) {
  try {
    await fn();
    checks.push({ name, ok: true });
  } catch (error) {
    checks.push({ name, ok: false, error });
  }
}

(async () => {
  await check('uw yoksa mesaj Türkçe ve İngilizce kısa bir bildirimdir', () => {
    const message = ext.missingUwMessage('uw');
    assert.ok(message.includes("uw bulunamadı"), message);
    assert.ok(message.includes('uw not found'), message);
    assert.ok(message.includes('uw.path'), message);
  });

  await check('olmayan komut bulunamaz', async () => {
    assert.strictEqual(await ext.commandExists('uw-bu-komut-kesin-yok-12345'), false);
  });

  await check('var olan komut bulunur', async () => {
    assert.strictEqual(await ext.commandExists(process.execPath), true);
  });

  await check('manifest LSP istemcisini, ayarını ve aktivasyonunu bildirir', () => {
    assert.ok(pkg.dependencies && pkg.dependencies['vscode-languageclient'], 'dependency missing');
    assert.ok(pkg.contributes.configuration.properties['uw.path'], 'uw.path missing');
    assert.ok(pkg.contributes.configuration.properties['uw.lsp.enabled'], 'uw.lsp.enabled missing');
    assert.ok(pkg.activationEvents.includes('onLanguage:uw'), 'onLanguage:uw missing');
    const source = fs.readFileSync(path.join(__dirname, '..', 'extension.js'), 'utf8');
    assert.ok(source.includes("require('vscode-languageclient/node')"), 'client require missing');
    assert.ok(source.includes("args: ['lsp']"), 'uw lsp args missing');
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
})();
