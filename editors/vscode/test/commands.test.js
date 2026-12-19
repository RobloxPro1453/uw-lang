'use strict';

// Command palette contract: `node editors/vscode/test/commands.test.js` (no VS Code needed).
// Checks the manifest entries, extension.js wiring, missing-`uw` path, status-bar updates,
// argument mapping and the output channel / warning behaviour of every palette command.

const assert = require('assert');
const { EventEmitter } = require('events');
const fs = require('fs');
const path = require('path');
const { PassThrough } = require('stream');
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
  { command: 'uw.checkProject', title: 'UW: Projeyi denetle' },
  { command: 'uw.fixImports', title: 'UW: İçe aktarmaları düzelt' },
  { command: 'uw.build', title: 'UW: Derle' },
  { command: 'uw.log', title: 'UW: Oyun günlüğü' },
  { command: 'uw.report', title: 'UW: Rapor' },
];

function fakeChild() {
  const child = new EventEmitter();
  child.stdout = new PassThrough();
  child.stderr = new PassThrough();
  child.kill = () => {};
  return child;
}

function makeEnv(folder) {
  const channel = {
    lines: [],
    append(text) {
      this.lines.push(text);
    },
    appendLine(text) {
      this.lines.push(String(text) + '\n');
    },
    show() {
      this.shown = true;
    },
    text() {
      return this.lines.join('');
    },
  };
  const registered = [];
  const warnings = [];
  const infos = [];
  const statusItems = [];
  const vscode = {
    window: {
      activeTextEditor: undefined,
      showWarningMessage(message) {
        warnings.push(message);
        return Promise.resolve();
      },
      showInformationMessage(message) {
        infos.push(message);
        return Promise.resolve();
      },
      createOutputChannel(name) {
        assert.strictEqual(name, 'UW');
        return channel;
      },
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
          dispose() {},
        };
        statusItems.push({ item, alignment, priority });
        return item;
      },
    },
    workspace: {
      workspaceFolders: folder ? [{ uri: { fsPath: folder } }] : undefined,
      getConfiguration: () => ({ get: (key, def) => (key === 'path' ? 'uw' : def) }),
    },
    commands: {
      registerCommand(id, handler) {
        registered.push({ id, handler });
        return { dispose() {} };
      },
    },
    StatusBarAlignment: { Left: 1, Right: 2 },
  };
  const context = { subscriptions: [] };
  const status = ext.createStatusBar(vscode, context);
  const notices = { missing: 0, missingTool() { this.missing += 1; } };
  return { vscode, channel, registered, warnings, infos, statusItems, context, status, notices };
}

function runtimeWithSpawn(exitCode, onSpawn) {
  const calls = [];
  const runtime = {
    commandExists: async (command) => command === 'uw' || command === 'uw.exe',
    fileExists: () => false,
    spawn(command, args, options) {
      calls.push({ command, args, options });
      if (onSpawn) onSpawn(command, args, options);
      const child = fakeChild();
      setImmediate(() => {
        child.stdout.write('satır 1\n');
        child.emit('close', exitCode);
      });
      return child;
    },
    capture: undefined,
  };
  return { runtime, calls };
}

(async () => {
  await check('komutlar package.json contributes.commands içinde sade Türkçe başlıklarla kayıtlı', () => {
    const commands = pkg.contributes && pkg.contributes.commands;
    assert.ok(Array.isArray(commands), 'contributes.commands missing');
    for (const want of EXPECTED) {
      const found = commands.find((entry) => entry.command === want.command);
      assert.ok(found, `missing command ${want.command}`);
      assert.strictEqual(found.title, want.title, `wrong title for ${want.command}`);
    }
    assert.deepStrictEqual(
      ext.COMMAND_SPECS.map((spec) => ({ command: spec.id, title: spec.title })),
      EXPECTED,
      'COMMAND_SPECS and package.json disagree',
    );
  });

  await check('extension.js bütün komutları tek kayıttan registerCommand ile bağlar', () => {
    assert.ok(source.includes('for (const spec of COMMAND_SPECS)'), 'COMMAND_SPECS loop missing');
    assert.ok(source.includes('vscode.commands.registerCommand(spec.id, handler)'), 'registerCommand wiring missing');
    assert.ok(source.includes("createOutputChannel('UW')"), "output channel 'UW' missing");
    assert.ok(
      source.includes('registerUwCommands(vscode, context, commandFor, notices, status)'),
      'commands are not wired into activate',
    );
  });

  await check('komut argümanları uw check --json / fix imports --write / build / log / report kullanır', () => {
    const argsOf = (id) => {
      const spec = ext.COMMAND_SPECS.find((entry) => entry.id === id);
      assert.ok(spec, `missing spec ${id}`);
      return spec.args;
    };
    assert.deepStrictEqual(argsOf('uw.fixImports'), ['fix', 'imports', '--write']);
    assert.deepStrictEqual(argsOf('uw.build'), ['build']);
    assert.deepStrictEqual(argsOf('uw.log'), ['log']);
    assert.deepStrictEqual(argsOf('uw.report'), ['report']);
    assert.ok(source.includes("withFolder(['check', '--json'])"), 'check args missing');
    assert.ok(source.includes('notices.missingTool()'), 'missing uw notice missing');
  });

  await check('uw yoksa bütün komutlar tek uyarı ister, çökmez ve durum çubuğu bunu gösterir', async () => {
    const env = makeEnv(undefined);
    const runtime = { commandExists: async () => false, fileExists: () => false, spawn: undefined, capture: undefined };
    ext.registerUwCommands(env.vscode, env.context, () => 'uw', env.notices, env.status, runtime);
    assert.deepStrictEqual(
      env.registered.map((entry) => entry.id),
      EXPECTED.map((entry) => entry.command),
    );
    for (const entry of env.registered) await entry.handler();
    assert.strictEqual(env.notices.missing, 5, 'every missing-uw command goes through the single notice guard');
    assert.strictEqual(env.status.state.missingTool, true);
    assert.strictEqual(env.status.text(), '$(warning) UW: uw bulunamadı');
    assert.ok(env.status.item.tooltip.includes('uw.path'), 'tooltip explains uw.path');
    assert.ok(env.context.subscriptions.length >= 6, 'channel, commands and status item should be disposed');
  });

  await check('durum çubuğu olmadan da komutlar çalışır (geriye uyumluluk)', async () => {
    const env = makeEnv(undefined);
    const runtime = { commandExists: async () => false, fileExists: () => false, spawn: undefined, capture: undefined };
    ext.registerUwCommands(env.vscode, env.context, () => 'uw', env.notices, undefined, runtime);
    await env.registered[0].handler();
    assert.strictEqual(env.notices.missing, 1);
  });

  await check('uw build: çıktıyı kanala akıtır, durum çubuğunu derleniyor -> derlendi yapar', async () => {
    const folder = path.join(__dirname, '..');
    const env = makeEnv(folder);
    let buildStateDuringSpawn;
    const { runtime, calls } = runtimeWithSpawn(0, () => {
      buildStateDuringSpawn = env.status.state.build;
    });
    ext.registerUwCommands(env.vscode, env.context, () => 'uw', env.notices, env.status, runtime);
    const build = env.registered.find((entry) => entry.id === 'uw.build');
    await build.handler();
    assert.strictEqual(buildStateDuringSpawn, 'running');
    assert.strictEqual(calls.length, 1);
    assert.strictEqual(calls[0].command, 'uw');
    assert.deepStrictEqual(calls[0].args, ['build', folder]);
    assert.strictEqual(calls[0].options.cwd, folder);
    assert.strictEqual(calls[0].options.env.UW_NO_SELF_UPDATE, '1');
    assert.ok(env.channel.text().includes(`> build: uw build ${folder}`), 'command line in channel');
    assert.ok(env.channel.text().includes('satır 1'), 'stdout streamed to channel');
    assert.ok(env.channel.text().includes('[build çıkış kodu 0]'), 'exit code in channel');
    assert.strictEqual(env.status.state.build, 'ok');
    assert.strictEqual(env.status.text(), '$(check) UW: derlendi');
    assert.deepStrictEqual(env.warnings, [], 'success must not warn');
  });

  await check('uw build başarısız: durum çubuğu hata gösterir ve uyarı verir', async () => {
    const folder = path.join(__dirname, '..');
    const env = makeEnv(folder);
    const { runtime } = runtimeWithSpawn(2);
    ext.registerUwCommands(env.vscode, env.context, () => 'uw', env.notices, env.status, runtime);
    await env.registered.find((entry) => entry.id === 'uw.build').handler();
    assert.strictEqual(env.status.state.build, 'failed');
    assert.strictEqual(env.status.text(), '$(error) UW: derleme başarısız');
    assert.ok(env.channel.text().includes('[build çıkış kodu 2]'));
    assert.strictEqual(env.warnings.length, 1);
    assert.ok(env.warnings[0].includes('başarısız'));
    assert.ok(env.warnings[0].includes('"UW"'));
  });

  await check('log, report ve fix imports gerçek CLI adlarıyla ve proje klasörüyle çalışır', async () => {
    const folder = path.join(__dirname, '..');
    for (const [id, args] of [
      ['uw.log', ['log', folder]],
      ['uw.report', ['report', folder]],
      ['uw.fixImports', ['fix', 'imports', '--write', folder]],
    ]) {
      const env = makeEnv(folder);
      const { runtime, calls } = runtimeWithSpawn(0);
      ext.registerUwCommands(env.vscode, env.context, () => 'uw', env.notices, env.status, runtime);
      await env.registered.find((entry) => entry.id === id).handler();
      assert.strictEqual(calls.length, 1, `${id} spawn count`);
      assert.strictEqual(calls[0].command, 'uw');
      assert.deepStrictEqual(calls[0].args, args, `${id} args`);
      assert.ok(env.channel.text().includes('[' + args[0] + (id === 'uw.fixImports' ? ' imports' : '') + ' çıkış kodu 0]'), `${id} exit line`);
      assert.deepStrictEqual(env.warnings, [], `${id} must not warn on exit 0`);
    }
  });

  await check('uw check: --json çalıştırır, tanıları okunur yazar, sayıları ve durum çubuğunu günceller', async () => {
    const folder = path.join(__dirname, '..');
    const env = makeEnv(folder);
    const mainFile = path.join(folder, 'main.uw');
    const ndjson = [
      JSON.stringify({
        file: mainFile,
        line: 2,
        column: 12,
        end_line: 2,
        end_column: 20,
        severity: 'error',
        code: 'E0302',
        message: 'boom',
        help: 'fix it',
      }),
      JSON.stringify({
        file: mainFile,
        line: 5,
        column: 1,
        end_line: 5,
        end_column: 2,
        severity: 'warning',
        code: 'W1',
        message: 'hmm',
        help: '',
      }),
      JSON.stringify({ summary: { errors: 1, warnings: 1 } }),
    ].join('\n') + '\n';
    const captures = [];
    const runtime = {
      commandExists: async () => true,
      fileExists: () => false,
      capture: async (command, args, options) => {
        captures.push({ command, args, options });
        return { code: 1, stdout: ndjson, stderr: '' };
      },
    };
    ext.registerUwCommands(env.vscode, env.context, () => 'uw', env.notices, env.status, runtime);
    const checkCommand = env.registered.find((entry) => entry.id === 'uw.checkProject');
    await checkCommand.handler();
    assert.strictEqual(captures.length, 1);
    assert.strictEqual(captures[0].command, 'uw');
    assert.deepStrictEqual(captures[0].args, ['check', '--json', folder]);
    assert.strictEqual(captures[0].options.cwd, folder);
    const text = env.channel.text();
    assert.ok(text.includes(`> check: uw check --json ${folder}`), 'command line');
    assert.ok(text.includes(`${mainFile}:2:12: error [E0302]: boom fix it`), 'formatted error line: ' + text);
    assert.ok(text.includes(`${mainFile}:5:1: warning [W1]: hmm`), 'formatted warning line');
    assert.ok(text.includes('özet: 1 hata, 1 uyarı'), 'summary line');
    assert.ok(text.includes('[check çıkış kodu 1]'), 'exit code line');
    assert.strictEqual(env.status.state.check, 'idle');
    assert.strictEqual(env.status.state.errors, 1);
    assert.strictEqual(env.status.state.warnings, 1);
    assert.strictEqual(env.status.text(), '$(error) UW: 1 hata, 1 uyarı');
    assert.strictEqual(env.warnings.length, 1);
    assert.ok(env.warnings[0].includes('2 sorun bulundu'), env.warnings[0]);
  });

  await check('uw check temiz: 0 hata/0 uyarı, uyarı yok', async () => {
    const folder = path.join(__dirname, '..');
    const env = makeEnv(folder);
    const runtime = {
      commandExists: async () => true,
      fileExists: () => false,
      capture: async () => ({ code: 0, stdout: JSON.stringify({ summary: { errors: 0, warnings: 0 } }) + '\n', stderr: '' }),
    };
    ext.registerUwCommands(env.vscode, env.context, () => 'uw', env.notices, env.status, runtime);
    await env.registered.find((entry) => entry.id === 'uw.checkProject').handler();
    assert.ok(env.channel.text().includes('özet: 0 hata, 0 uyarı'));
    assert.strictEqual(env.status.state.errors, 0);
    assert.strictEqual(env.status.state.warnings, 0);
    assert.strictEqual(env.status.text(), '$(check) UW: 0 hata');
    assert.deepStrictEqual(env.warnings, []);
  });

  await check('uw check zaman aşımı/çalıştırma hatası: kanala yazar ve uyarı verir', async () => {
    const folder = path.join(__dirname, '..');
    const env = makeEnv(folder);
    const runtime = {
      commandExists: async () => true,
      fileExists: () => false,
      capture: async () => {
        throw new Error('uw zaman aşımına uğradı (120 sn)');
      },
    };
    ext.registerUwCommands(env.vscode, env.context, () => 'uw', env.notices, env.status, runtime);
    await env.registered.find((entry) => entry.id === 'uw.checkProject').handler();
    assert.ok(env.channel.text().includes('uw check çalıştırılamadı: uw zaman aşımına uğradı (120 sn)'));
    assert.strictEqual(env.warnings.length, 1);
    assert.ok(env.warnings[0].includes('uw check çalıştırılamadı'));
    assert.strictEqual(env.status.state.check, 'idle');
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
      console.error('FAIL ' + result.name + ': ' + (result.error && result.error.stack ? result.error.stack.split('\n').slice(0, 3).join(' | ') : result.error));
    }
  }
  console.log(`${checks.length - failed}/${checks.length} kontrol geçti`);
  process.exit(failed === 0 ? 0 : 1);
})();
