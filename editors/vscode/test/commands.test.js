'use strict';

// Command palette contract: `node editors/vscode/test/commands.test.js` (no VS Code needed).
// Checks the manifest entries, extension.js wiring, and the missing-`uw` notice path.

const assert = require('assert');
const fs = require('fs');
const path = require('path');
const ext = require(path.join(__dirname, '..', 'extension.js'));
const pkg = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.json'), 'utf8'));
const source = fs.readFileSync(path.join(__dirname, '..', 'extension.js'), 'utf8');

const checks = [];
async function check(name, fn) {
  try {
    await fn();
    checks.push({ name, ok: true });
  } catch (error) {
    checks.push({ name, ok: false, error });
  }
}

const EXPECTED = [
  { command: 'uw.checkProject', title: 'UW: Check project' },
  { command: 'uw.fixImports', title: 'UW: Fix imports' },
  { command: 'uw.build', title: 'UW: Build' },
];

(async () => {
  await check('komutlar package.json contributes.commands içinde kayıtlı', () => {
    const commands = pkg.contributes && pkg.contributes.commands;
    assert.ok(Array.isArray(commands), 'contributes.commands missing');
    for (const want of EXPECTED) {
      const found = commands.find((entry) => entry.command === want.command);
      assert.ok(found, `missing command ${want.command}`);
      assert.strictEqual(found.title, want.title, `wrong title for ${want.command}`);
    }
  });

  await check('extension.js komutları registerCommand ile bağlar', () => {
    for (const want of EXPECTED) {
      const pattern = new RegExp(`registerCommand\\(\\s*['"]${want.command.replace('.', '\\.')}['"]`);
      assert.ok(pattern.test(source), `${want.command} is not registered in extension.js`);
    }
    assert.ok(source.includes("createOutputChannel('UW')"), "output channel 'UW' missing");
    assert.ok(source.includes('registerUwCommands(vscode, context, commandFor, notices)'), 'commands are not wired into activate');
  });

  await check('komut argümanları uw check / fix imports --write / build kullanır', () => {
    assert.ok(source.includes("['check']"), 'check args missing');
    assert.ok(source.includes("['fix', 'imports', '--write']"), 'fix imports args missing');
    assert.ok(source.includes("['build']"), 'build args missing');
    assert.ok(source.includes('notices.missingTool()'), 'missing uw notice missing');
  });

  await check('uw yoksa komut tek bilgi mesajı ister ve çökmez', async () => {
    const registered = [];
    const channel = { lines: [], append() {}, appendLine(text) { this.lines.push(text); }, show() {} };
    const vscode = {
      window: {
        activeTextEditor: undefined,
        createOutputChannel(name) {
          assert.strictEqual(name, 'UW');
          return channel;
        },
      },
      workspace: { workspaceFolders: undefined, getConfiguration: () => ({ get: () => 'uw' }) },
      commands: {
        registerCommand(id, handler) {
          registered.push({ id, handler });
          return { dispose() {} };
        },
      },
    };
    let noticeCount = 0;
    let messageCount = 0;
    const notices = {
      missingTool() {
        noticeCount += 1;
        if (noticeCount === 1) messageCount += 1; // same once-per-activation guard as activate()
      },
    };
    const context = { subscriptions: [] };
    ext.registerUwCommands(vscode, context, () => 'uw-bu-komut-kesin-yok-12345', notices);
    assert.deepStrictEqual(registered.map((entry) => entry.id), [
      'uw.checkProject',
      'uw.fixImports',
      'uw.build',
    ]);
    for (const entry of registered) await entry.handler();
    assert.strictEqual(noticeCount, 3, 'every missing-uw command should go through the single notice guard');
    assert.strictEqual(messageCount, 1, 'missing uw must show one info message only');
    assert.ok(context.subscriptions.length >= 4, 'channel and commands should be disposed with the extension');
  });

  await check('proje klasörü etkin .uw dosyasından, yoksa çalışma klasöründen seçilir', () => {
    const root = path.join(__dirname, '..');
    const fakeVscode = {
      window: {
        activeTextEditor: { document: { languageId: 'uw', uri: { scheme: 'file', fsPath: path.join(root, 'main.uw') } } },
      },
      workspace: { workspaceFolders: [{ uri: { fsPath: path.join(root, 'test') } }] },
    };
    assert.strictEqual(ext.commandFolder(fakeVscode), root);
    const noEditor = {
      window: {},
      workspace: { workspaceFolders: [{ uri: { fsPath: root } }] },
    };
    assert.strictEqual(ext.commandFolder(noEditor), root);
    assert.strictEqual(ext.commandFolder({ window: {}, workspace: {} }), undefined);
  });

  let failed = 0;
  for (const result of checks) {
    if (result.ok) console.log('ok   ' + result.name);
    else {
      failed += 1;
      console.error('FAIL ' + result.name + ': ' + (result.error && result.error.message));
    }
  }
  console.log(`${checks.length - failed}/${checks.length} kontrol geçti`);
  process.exit(failed === 0 ? 0 : 1);
})();
