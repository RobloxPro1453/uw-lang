'use strict';

// Status bar contract: `node editors/vscode/test/status.test.js` (no VS Code needed).
// Covers the plain Turkish status text/tooltip, the item controller, and diagnostic counting
// from both the LSP push diagnostics and the fallback CLI collection.

const assert = require('assert');
const path = require('path');
const ext = require(path.join(__dirname, '..', 'extension.js'));

const checks = [];
async function check(name, fn) {
  try {
    await fn();
    checks.push({ name, ok: true });
  } catch (error) {
    checks.push({ name, ok: false, error });
  }
}

function fakeVscode() {
  const items = [];
  const subscriptions = [];
  const vscode = {
    window: {
      createStatusBarItem(alignment, priority) {
        const item = {
          text: '',
          tooltip: '',
          command: '',
          name: '',
          shown: 0,
          show() {
            this.shown += 1;
          },
          dispose() {
            this.disposed = true;
          },
        };
        items.push({ item, alignment, priority });
        return item;
      },
    },
    StatusBarAlignment: { Left: 1, Right: 2 },
  };
  return {
    vscode,
    context: { subscriptions },
    items,
    subscriptions,
  };
}

(async () => {
  await check('başlangıç metni UW, ipucu dil sunucusu/derleme/tıklama satırlarını taşır', () => {
    const view = ext.renderStatus({});
    assert.strictEqual(view.text, 'UW');
    assert.ok(view.tooltip.includes('UW language server: off'), view.tooltip);
    assert.ok(view.tooltip.includes('Build: ready'), view.tooltip);
    assert.ok(view.tooltip.includes('Click to check the project'), view.tooltip);
  });

  await check('uw not found: durum çubuğu uyarı simgesi ve çözüm ipucu gösterir', () => {
    const view = ext.renderStatus({ missingTool: true, command: 'uw' });
    assert.strictEqual(view.text, '$(warning) UW: uw not found');
    assert.ok(view.tooltip.includes('target/debug/uw'), view.tooltip);
    assert.ok(view.tooltip.includes('uw.path'), view.tooltip);
    assert.ok(view.tooltip.includes('UW language server: uw not found'), view.tooltip);
  });

  await check('derleme durumu: building… / built / build failed', () => {
    assert.strictEqual(ext.renderStatus({ build: 'running' }).text, '$(sync~spin) UW: building…');
    assert.strictEqual(ext.renderStatus({ build: 'ok' }).text, '$(check) UW: built');
    assert.strictEqual(ext.renderStatus({ build: 'failed' }).text, '$(error) UW: build failed');
    assert.ok(ext.renderStatus({ build: 'ok' }).tooltip.includes('Build: built'));
    assert.ok(ext.renderStatus({ build: 'running' }).tooltip.includes('Build: building…'));
    assert.ok(ext.renderStatus({ build: 'failed' }).tooltip.includes('Build: failed'));
  });

  await check('hata sayısı ve uyarılar derleme durumuyla birlikte gösterilir', () => {
    assert.strictEqual(ext.renderStatus({ errors: 0 }).text, '$(check) UW: 0 errors');
    assert.strictEqual(ext.renderStatus({ errors: 3 }).text, '$(error) UW: 3 errors');
    assert.strictEqual(ext.renderStatus({ errors: 2, warnings: 1 }).text, '$(error) UW: 2 errors, 1 warnings');
    assert.strictEqual(
      ext.renderStatus({ build: 'ok', errors: 2, warnings: 1 }).text,
      '$(check) UW: built · 2 errors, 1 warnings',
    );
    assert.strictEqual(
      ext.renderStatus({ build: 'failed', errors: 1, warnings: 0 }).text,
      '$(error) UW: build failed · 1 errors',
    );
    assert.strictEqual(ext.renderStatus({ errors: 0, warnings: 2 }).text, '$(check) UW: 0 errors, 2 warnings');
    assert.ok(ext.renderStatus({ errors: 1, warnings: 0 }).tooltip.includes('Problems: 1 errors, 0 warnings'));
  });

  await check('denetim sürerken dönüş simgesi görünür', () => {
    assert.strictEqual(ext.renderStatus({ check: 'running' }).text, '$(sync~spin) UW: checking…');
    assert.ok(ext.renderStatus({ check: 'running' }).tooltip.includes('Check: running…'));
  });

  await check('createStatusBar: solda 100 öncelikli öğe, tıklayınca UW: Check the project, dispose edilir', () => {
    const env = fakeVscode();
    const status = ext.createStatusBar(env.vscode, env.context);
    assert.strictEqual(env.items.length, 1);
    const { item, alignment, priority } = env.items[0];
    assert.strictEqual(alignment, 1, 'StatusBarAlignment.Left');
    assert.strictEqual(priority, 100);
    assert.strictEqual(item.name, 'UW');
    assert.strictEqual(item.command, 'uw.checkProject');
    assert.strictEqual(item.text, 'UW');
    assert.ok(item.tooltip.includes('Build: ready'));
    assert.strictEqual(item.shown, 1, 'status item shown once');
    assert.ok(env.context.subscriptions.includes(item), 'status item disposed with the extension');
    assert.strictEqual(typeof item.dispose, 'function');

    status.setBuild('running');
    assert.strictEqual(item.text, '$(sync~spin) UW: building…');
    status.setBuild('ok');
    status.setCounts(2, 1);
    assert.strictEqual(item.text, '$(check) UW: built · 2 errors, 1 warnings');
    status.setBuild('failed');
    assert.strictEqual(item.text, '$(error) UW: build failed · 2 errors, 1 warnings');
    status.setCheck('running');
    status.setCheck('idle');
    status.setLsp('running');
    assert.ok(item.tooltip.includes('UW language server: running'));
    status.setCommand('C:/tools/uw.exe');
    assert.ok(item.tooltip.includes('Command: C:/tools/uw.exe'));
    status.setMissingTool(true, 'uw');
    assert.strictEqual(item.text, '$(warning) UW: uw not found');
    assert.strictEqual(status.state.lsp, 'missing');
    status.setMissingTool(false, 'uw');
    assert.strictEqual(status.state.lsp, 'off');
    assert.strictEqual(status.state.missingTool, false);
    status.setMissingTool(false);
    assert.strictEqual(status.state.command, 'uw', 'empty command keeps the last one');
    status.update({ build: 'ok', errors: 0, warnings: 0 });
    assert.strictEqual(item.text, '$(check) UW: built · 0 errors');
  });

  await check('createStatusBar: VS Code API yoksa sessizce çalışır', () => {
    const status = ext.createStatusBar({ window: {} }, { subscriptions: [] });
    assert.strictEqual(status.item, null);
    status.setBuild('ok');
    status.setCounts(1, 0);
    assert.strictEqual(status.text(), '$(check) UW: built · 1 errors');
    assert.strictEqual(status.state.errors, 1);
  });

  await check('countVscodeDiagnostics: yalnız uw kaynaklı hata/uyarıları sayar', () => {
    const uri = { scheme: 'file', fsPath: 'C:/proj/main.uw' };
    const vscode = {
      DiagnosticSeverity: { Error: 0, Warning: 1, Information: 2, Hint: 3 },
      languages: {
        getDiagnostics: () => [
          [
            uri,
            [
              { source: 'uw', severity: 0 },
              { source: 'uw', severity: 1 },
              { source: 'uw-lsp', severity: 0 },
              { source: 'other', severity: 0 },
              { source: 'uw', severity: 2 },
              { source: 'uw', severity: 3 },
            ],
          ],
          [
            { scheme: 'file', fsPath: 'C:/proj/other.uw' },
            [{ source: 'uw', severity: 1 }, { severity: 0 }],
          ],
        ],
      },
    };
    assert.deepStrictEqual(ext.countVscodeDiagnostics(vscode), { errors: 3, warnings: 2 });
    assert.strictEqual(ext.countVscodeDiagnostics({ languages: {} }), null);
  });

  await check('watchDiagnosticCounts: tanı değişikliğinde durum çubuğu sayıları güncellenir', () => {
    const env = fakeVscode();
    let listener;
    let disposed = false;
    const diagnostics = [[{ scheme: 'file', fsPath: 'C:/proj/main.uw' }, [{ source: 'uw', severity: 0 }]]];
    env.vscode.DiagnosticSeverity = { Error: 0, Warning: 1 };
    env.vscode.languages = {
      getDiagnostics: () => diagnostics,
      onDidChangeDiagnostics(callback) {
        listener = callback;
        return { dispose() { disposed = true; } };
      },
    };
    const status = ext.createStatusBar(env.vscode, env.context);
    ext.watchDiagnosticCounts(env.vscode, status, env.context);
    assert.strictEqual(typeof listener, 'function');
    assert.ok(env.context.subscriptions.some((entry) => typeof entry.dispose === 'function' && entry !== status.item));
    listener();
    assert.strictEqual(status.state.errors, 1);
    assert.strictEqual(status.state.warnings, 0);
    diagnostics.push([{ scheme: 'file', fsPath: 'C:/proj/b.uw' }, [{ source: 'uw', severity: 1 }]]);
    listener();
    assert.strictEqual(status.state.errors, 1);
    assert.strictEqual(status.state.warnings, 1);
    diagnostics.length = 0;
    listener();
    assert.strictEqual(status.state.errors, 0);
    assert.strictEqual(status.state.warnings, 0);
    status.item.dispose();
    assert.strictEqual(env.context.subscriptions.length >= 2, true);
    // dispose callback is wired into context.subscriptions
    for (const entry of env.context.subscriptions) if (typeof entry.dispose === 'function' && entry !== status.item) entry.dispose();
    assert.strictEqual(disposed, true);
  });

  await check('watchDiagnosticCounts: API yoksa çökmez', () => {
    ext.watchDiagnosticCounts({ languages: {} }, null, { subscriptions: [] });
    ext.watchDiagnosticCounts({}, ext.createStatusBar({ window: {} }, { subscriptions: [] }), { subscriptions: [] });
  });

  let failed = 0;
  for (const result of checks) {
    if (result.ok) console.log('ok   ' + result.name);
    else {
      failed += 1;
      console.error('FAIL ' + result.name + ': ' + (result.error && result.error.stack ? result.error.stack.split('\n').slice(0, 3).join(' | ') : result.error));
    }
  }
  console.log(`${checks.length - failed}/${checks.length} kontrol geçti`);
  process.exit(failed === 0 ? 0 : 1);
})();
