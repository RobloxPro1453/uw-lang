'use strict';

// `uw.path` contract: `node editors/vscode/test/uwpath.test.js` (no VS Code needed).
// Covers %VAR%/~ expansion, `uw.path` defaults, workspace build-output candidates and the
// configured -> PATH -> workspace -> missing resolution order, plus the missing-uw warning.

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

function makeVscode(folders, configured = 'uw') {
  return {
    workspace: {
      workspaceFolders: folders ? folders.map((fsPath) => ({ uri: { fsPath } })) : undefined,
      getConfiguration: () => ({ get: (key, def) => (key === 'path' ? configured : def) }),
    },
  };
}

(async () => {
  await check('missingUwMessage Türkçe/İngilizce uyarı, PATH, çalışma alanı ve uw.path ipucu verir', () => {
    const message = ext.missingUwMessage('uw');
    for (const needle of ['uw bulunamadı', 'uw not found', 'uw.path', 'target/debug/uw', '"uw"']) {
      assert.ok(message.includes(needle), `missing ${needle}: ${message}`);
    }
  });

  await check('expandConfiguredPath: boş değer uw olur, %VAR% ve ~ genişletilir', () => {
    assert.strictEqual(ext.expandConfiguredPath('', {}, '/home/dev'), 'uw');
    assert.strictEqual(ext.expandConfiguredPath('   ', {}, '/home/dev'), 'uw');
    assert.strictEqual(ext.expandConfiguredPath(null, {}, '/home/dev'), 'uw');
    assert.strictEqual(ext.expandConfiguredPath('  uw  ', {}, '/home/dev'), 'uw');
    assert.strictEqual(
      ext.expandConfiguredPath('%UW_HOME%\\bin\\uw.exe', { UW_HOME: 'C:\\Tools' }, 'C:\\Users\\dev'),
      'C:\\Tools\\bin\\uw.exe',
    );
    assert.strictEqual(
      ext.expandConfiguredPath('%uw_home%\\uw.exe', { UW_HOME: 'C:\\Tools' }, 'C:\\Users\\dev'),
      'C:\\Tools\\uw.exe',
      'environment names match case-insensitively',
    );
    assert.strictEqual(
      ext.expandConfiguredPath('%MISSING_VAR%\\uw.exe', {}, 'C:\\Users\\dev'),
      '%MISSING_VAR%\\uw.exe',
      'unknown variables stay untouched (spawn will report the real error)',
    );
    assert.strictEqual(ext.expandConfiguredPath('~/bin/uw', {}, '/home/dev'), path.join('/home/dev', 'bin', 'uw'));
    assert.strictEqual(ext.expandConfiguredPath('~\\bin\\uw.exe', {}, 'C:\\Users\\dev'), path.join('C:\\Users\\dev', 'bin', 'uw.exe'));
    assert.strictEqual(ext.expandConfiguredPath('~', {}, '/home/dev'), '/home/dev');
    assert.strictEqual(ext.expandConfiguredPath('C:\\Tools\\uw.exe', {}, '/home/dev'), 'C:\\Tools\\uw.exe');
  });

  await check('configuredUwPath: kırpılır, boş/bozuk değerde varsayılan uw döner', () => {
    assert.strictEqual(ext.configuredUwPath(makeVscode([], '  C:/Tools/uw.exe  ')), 'C:/Tools/uw.exe');
    assert.strictEqual(ext.configuredUwPath(makeVscode([], '   ')), 'uw');
    assert.strictEqual(ext.configuredUwPath(makeVscode([], 42)), 'uw');
    assert.strictEqual(ext.configuredUwPath({ workspace: { getConfiguration: () => { throw new Error('no config'); } } }), 'uw');
  });

  await check('workspaceRootPaths: klasörler + eski rootPath, çift kayıt yok', () => {
    const vscode = {
      workspace: {
        workspaceFolders: [{ uri: { fsPath: 'C:/ws/a' } }, { uri: { fsPath: 'C:/ws/b' } }],
        rootPath: 'C:/ws/a',
      },
    };
    assert.deepStrictEqual(ext.workspaceRootPaths(vscode), ['C:/ws/a', 'C:/ws/b']);
    assert.deepStrictEqual(ext.workspaceRootPaths({ workspace: {} }), []);
  });

  await check('workspaceUwCandidates: target/debug önce, Windows .exe, sonra release/kök/bin', () => {
    const root = 'C:/ws';
    const win = ext.workspaceUwCandidates(makeVscode([root]), 'win32');
    assert.strictEqual(win[0], path.join(root, 'target', 'debug', 'uw.exe'));
    assert.strictEqual(win[1], path.join(root, 'target', 'debug', 'uw'));
    assert.ok(win.includes(path.join(root, 'target', 'release', 'uw.exe')));
    assert.ok(win.includes(path.join(root, 'uw.exe')));
    assert.ok(win.includes(path.join(root, 'bin', 'uw.exe')));
    const linux = ext.workspaceUwCandidates(makeVscode([root]), 'linux');
    assert.strictEqual(linux[0], path.join(root, 'target', 'debug', 'uw'));
    assert.ok(linux.every((candidate) => !candidate.endsWith('.exe')), 'no .exe on Linux: ' + linux.join(', '));
    assert.deepStrictEqual(ext.workspaceUwCandidates(makeVscode(undefined), 'win32'), []);
  });

  await check('resolveUwCommand: uw.path varsayılanı PATH\'te bulunursa path döner', async () => {
    const seen = [];
    const result = await ext.resolveUwCommand(makeVscode(['C:/ws']), {
      platform: 'win32',
      commandExists: async (command) => {
        seen.push(command);
        return command === 'uw';
      },
      fileExists: () => false,
    });
    assert.deepStrictEqual(result, { command: 'uw', source: 'path' });
    assert.deepStrictEqual(seen, ['uw']);
  });

  await check('resolveUwCommand: PATH\'te yoksa çalışma alanındaki target/debug/uw.exe bulunur', async () => {
    const root = 'C:/ws';
    const expected = path.join(root, 'target', 'debug', 'uw.exe');
    const checkedFiles = [];
    const result = await ext.resolveUwCommand(makeVscode([root]), {
      platform: 'win32',
      commandExists: async (command) => command === expected,
      fileExists: (file) => {
        checkedFiles.push(file);
        return file === expected;
      },
    });
    assert.deepStrictEqual(result, { command: expected, source: 'workspace' });
    assert.strictEqual(checkedFiles[0], expected, 'target/debug is preferred and checked first');
    assert.ok(!checkedFiles.includes(path.join(root, 'target', 'release', 'uw.exe')), 'first match wins');
  });

  await check('resolveUwCommand: dosya yoksa aday kabul edilmez; hiçbiri yoksa missing', async () => {
    const root = 'C:/ws';
    const result = await ext.resolveUwCommand(makeVscode([root]), {
      platform: 'win32',
      commandExists: async (command) => command !== 'uw',
      fileExists: () => false,
    });
    assert.deepStrictEqual(result, { command: 'uw', source: 'missing' });
    const noFolder = await ext.resolveUwCommand(makeVscode(undefined), {
      platform: 'win32',
      commandExists: async () => false,
      fileExists: () => true,
    });
    assert.deepStrictEqual(noFolder, { command: 'uw', source: 'missing' });
  });

  await check('resolveUwCommand: açık uw.path yolu kullanılır, yoksa çalışma alanına düşülmez', async () => {
    const explicit = 'C:\\Tools\\uw.exe';
    const found = await ext.resolveUwCommand(makeVscode(['C:/ws'], explicit), {
      platform: 'win32',
      commandExists: async (command) => command === explicit,
      fileExists: () => false,
    });
    assert.deepStrictEqual(found, { command: explicit, source: 'configured' });

    let checkedWorkspace = false;
    const missing = await ext.resolveUwCommand(makeVscode(['C:/ws'], explicit), {
      platform: 'win32',
      commandExists: async () => false,
      fileExists: (file) => {
        if (file !== explicit) checkedWorkspace = true;
        return file !== explicit;
      },
    });
    assert.deepStrictEqual(missing, { command: explicit, source: 'missing' });
    assert.strictEqual(checkedWorkspace, false, 'an explicit missing uw.path never falls back to the workspace');
  });

  await check('resolveUwCommand: göreli uw.path çalışma alanı köküne göre çözülür', async () => {
    const root = 'C:/ws';
    const expected = path.resolve(root, 'tools/uw.exe');
    const result = await ext.resolveUwCommand(makeVscode([root], 'tools/uw.exe'), {
      platform: 'win32',
      commandExists: async (command) => command === expected,
      fileExists: () => false,
    });
    assert.deepStrictEqual(result, { command: expected, source: 'configured' });
  });

  await check('resolveUwCommand: özel takma adlı PATH komutu configured olarak döner', async () => {
    const result = await ext.resolveUwCommand(makeVscode(['C:/ws'], 'uw-dev'), {
      platform: 'win32',
      commandExists: async (command) => command === 'uw-dev',
      fileExists: () => false,
    });
    assert.deepStrictEqual(result, { command: 'uw-dev', source: 'configured' });
  });

  await check('resolveUwCommand: %VAR% içeren uw.path genişletilip denenir', async () => {
    const key = 'UW_Y03_PATH_TEST';
    const previous = process.env[key];
    process.env[key] = 'C:\\Tools';
    try {
      const expected = 'C:\\Tools\\uw.exe';
      const result = await ext.resolveUwCommand(makeVscode(['C:/ws'], `%${key}%\\uw.exe`), {
        platform: 'win32',
        commandExists: async (command) => command === expected,
        fileExists: () => false,
      });
      assert.deepStrictEqual(result, { command: expected, source: 'configured' });
    } finally {
      if (previous === undefined) delete process.env[key];
      else process.env[key] = previous;
    }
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
