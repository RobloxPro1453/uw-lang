'use strict';

// End-to-end proof that every `uw lsp` capability the VS Code client relies on answers over real
// stdio: `node editors/vscode/test/lsp_all_features_e2e.test.js`.
// Spawns `uw lsp` (UW_BIN or `uw` from PATH), opens a small core project and exercises
// diagnostics, documentSymbol, hover, completion, signatureHelp, semanticTokens/full, definition,
// references, rename, codeAction and workspace/symbol against one source buffer.
// If `uw` cannot be found the test prints `skipped` and exits 0.

const assert = require('assert');
const { spawn } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { pathToFileURL } = require('url');

const bin = process.env.UW_BIN || 'uw';
const TIMEOUT_MS = 30000;
const pkg = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.json'), 'utf8'));

function frame(message) {
  const body = Buffer.from(JSON.stringify(message), 'utf8');
  return Buffer.concat([Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, 'ascii'), body]);
}

class LspClient {
  constructor(command, args) {
    this.child = spawn(command, args, {
      stdio: ['pipe', 'pipe', 'pipe'],
      windowsHide: true,
      env: Object.assign({}, process.env, { UW_NO_SELF_UPDATE: '1' }),
    });
    this.buffer = Buffer.alloc(0);
    this.nextId = 1;
    this.pending = new Map();
    this.notifications = [];
    this.waiters = new Set();
    this.stderr = '';
    this.spawnError = null;
    this.exitInfo = null;
    this.exited = new Promise((resolve) => {
      this.resolveExited = resolve;
    });

    this.child.stdout.on('data', (chunk) => this.onData(chunk));
    this.child.stderr.setEncoding('utf8');
    this.child.stderr.on('data', (chunk) => {
      this.stderr += chunk;
    });
    this.child.stdin.on('error', () => {});
    this.child.on('error', (error) => {
      if (!this.spawnError) this.spawnError = error;
      this.rejectAll(error);
      this.resolveExited({ error });
    });
    this.child.on('close', (code, signal) => {
      this.exitInfo = { code, signal };
      this.rejectAll(new Error(`uw lsp exited (code ${code}, signal ${signal})`));
      this.resolveExited({ code, signal });
    });
  }

  rejectAll(error) {
    for (const entry of this.pending.values()) {
      clearTimeout(entry.timer);
      entry.reject(error);
    }
    this.pending.clear();
    for (const waiter of Array.from(this.waiters)) {
      this.waiters.delete(waiter);
      clearTimeout(waiter.timer);
      waiter.reject(error);
    }
  }

  send(message) {
    this.child.stdin.write(frame(message));
  }

  notify(method, params) {
    const message = { jsonrpc: '2.0', method };
    if (params !== undefined) message.params = params;
    this.send(message);
  }

  request(method, params, timeoutMs = TIMEOUT_MS) {
    if (this.spawnError) return Promise.reject(this.spawnError);
    if (this.exitInfo) return Promise.reject(new Error('uw lsp is not running'));
    const id = this.nextId;
    this.nextId += 1;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`timeout waiting for response to ${method}`));
      }, timeoutMs);
      this.pending.set(id, { resolve, reject, timer });
      const message = { jsonrpc: '2.0', id, method };
      if (params !== undefined) message.params = params;
      try {
        this.send(message);
      } catch (error) {
        clearTimeout(timer);
        this.pending.delete(id);
        reject(error);
      }
    });
  }

  waitNotification(method, predicate, timeoutMs = TIMEOUT_MS) {
    const existing = this.notifications.find((message) => message.method === method && predicate(message));
    if (existing) return Promise.resolve(existing);
    if (this.spawnError) return Promise.reject(this.spawnError);
    if (this.exitInfo) return Promise.reject(new Error(`uw lsp exited before ${method}`));
    return new Promise((resolve, reject) => {
      const waiter = { method, predicate, resolve, reject };
      waiter.timer = setTimeout(() => {
        this.waiters.delete(waiter);
        reject(new Error(`timeout waiting for notification ${method}`));
      }, timeoutMs);
      this.waiters.add(waiter);
    });
  }

  waitExit(timeoutMs = 5000) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('uw lsp did not exit after `exit`')), timeoutMs);
      this.exited.then((info) => {
        clearTimeout(timer);
        resolve(info);
      });
    });
  }

  onData(chunk) {
    this.buffer = Buffer.concat([this.buffer, chunk]);
    for (;;) {
      const headerEnd = this.buffer.indexOf('\r\n\r\n');
      if (headerEnd < 0) return;
      const header = this.buffer.slice(0, headerEnd).toString('ascii');
      const match = /content-length:\s*(\d+)/i.exec(header);
      const bodyStart = headerEnd + 4;
      if (!match) {
        this.buffer = this.buffer.slice(bodyStart);
        continue;
      }
      const length = Number(match[1]);
      if (this.buffer.length < bodyStart + length) return;
      const body = this.buffer.slice(bodyStart, bodyStart + length).toString('utf8');
      this.buffer = this.buffer.slice(bodyStart + length);
      let message;
      try {
        message = JSON.parse(body);
      } catch (error) {
        continue;
      }
      this.dispatch(message);
    }
  }

  dispatch(message) {
    if (!message || typeof message !== 'object') return;
    if (Object.prototype.hasOwnProperty.call(message, 'id') && typeof message.method !== 'string') {
      const entry = this.pending.get(message.id);
      if (!entry) return;
      this.pending.delete(message.id);
      clearTimeout(entry.timer);
      if (message.error) {
        entry.reject(new Error(`LSP error ${message.error.code}: ${message.error.message}`));
      } else {
        entry.resolve(message.result);
      }
      return;
    }
    if (typeof message.method === 'string') {
      this.notifications.push(message);
      for (const waiter of Array.from(this.waiters)) {
        if (waiter.method === message.method && waiter.predicate(message)) {
          this.waiters.delete(waiter);
          clearTimeout(waiter.timer);
          waiter.resolve(message);
        }
      }
    }
  }
}

const checks = [];
async function check(name, fn) {
  try {
    await fn();
    checks.push({ name, ok: true });
    console.log('ok   ' + name);
  } catch (error) {
    checks.push({ name, ok: false, error });
    console.error('FAIL ' + name + ': ' + (error && error.stack ? error.stack.split('\n').slice(0, 3).join(' | ') : error));
  }
}

(async () => {
  let client;
  let dir;
  const cleanup = () => {
    try {
      if (client && !client.exitInfo) client.child.kill();
    } catch (error) {
      /* already gone */
    }
    try {
      if (dir) fs.rmSync(dir, { recursive: true, force: true });
    } catch (error) {
      /* temp folder could not be removed */
    }
  };
  try {
    dir = fs.mkdtempSync(path.join(os.tmpdir(), 'uw-vscode-lsp-all-'));
    fs.mkdirSync(path.join(dir, 'features'));
    const mainText = [
      'import features.trading as tr',
      'import std.math as m',
      'const LIMIT = 5',
      'fn start_trade(name: text, count: number) -> number {',
      '  let a = m.clamp(LIMIT, 1, 3)',
      '  return tr.buy_goods(a)',
      '}',
      '',
    ].join('\n');
    const tradingText = [
      'var profit = 0',
      '/// Buys goods from a trader.',
      'fn buy_goods(q: number) -> number {',
      '  profit += q',
      '  return profit',
      '}',
      'fn caller() -> number {',
      '  return buy_goods(1)',
      '}',
      '',
    ].join('\n');
    const mainPath = path.join(dir, 'main.uw');
    const helperPath = path.join(dir, 'features', 'trading.uw');
    const extraPath = path.join(dir, 'features', 'extra.uw');
    fs.writeFileSync(mainPath, mainText, 'utf8');
    fs.writeFileSync(helperPath, tradingText, 'utf8');
    fs.writeFileSync(extraPath, 'var extra = 1\n', 'utf8');
    const mainUri = pathToFileURL(mainPath).href;
    const helperUri = pathToFileURL(helperPath).href;
    const rootUri = pathToFileURL(dir).href;

    client = new LspClient(bin, ['lsp']);
    let init;
    await check('initialize: bütün yetenekler ve semantic legend bildirilir', async () => {
      init = await client.request('initialize', {
        processId: process.pid,
        rootUri,
        capabilities: {},
        workspaceFolders: [{ uri: rootUri, name: 'uw-all-features' }],
      });
      assert.ok(init && init.serverInfo && init.serverInfo.name === 'uw-lsp', 'serverInfo.name uw-lsp');
      const caps = init.capabilities || {};
      assert.strictEqual(caps.textDocumentSync, 1, 'full document sync');
      for (const capability of [
        'hoverProvider',
        'completionProvider',
        'signatureHelpProvider',
        'semanticTokensProvider',
        'definitionProvider',
        'documentSymbolProvider',
        'referencesProvider',
        'codeActionProvider',
        'workspaceSymbolProvider',
        'renameProvider',
      ]) {
        assert.ok(caps[capability] !== undefined && caps[capability] !== false && caps[capability] !== null, `${capability} advertised`);
      }
      assert.ok(caps.completionProvider.triggerCharacters.includes('.'), 'completion trigger "."');
      for (const trigger of ['(', ',']) assert.ok(caps.signatureHelpProvider.triggerCharacters.includes(trigger), `signature trigger ${trigger}`);
      assert.strictEqual(caps.semanticTokensProvider.full, true);
      const legend = caps.semanticTokensProvider.legend;
      assert.ok(Array.isArray(legend.tokenTypes) && legend.tokenTypes.length > 0, 'legend tokenTypes');
      assert.ok(Array.isArray(legend.tokenModifiers), 'legend tokenModifiers');
      const scopes = pkg.contributes.semanticTokenScopes.find((entry) => entry.language === 'uw').scopes;
      for (const tokenType of legend.tokenTypes) {
        assert.ok(Array.isArray(scopes[tokenType]) && scopes[tokenType].length > 0, `manifest maps legend token type ${tokenType}`);
      }
      for (const modifier of legend.tokenModifiers) {
        assert.ok(
          Object.keys(scopes).some((selector) => selector === `*.${modifier}` || selector.endsWith(`.${modifier}`)),
          `manifest maps legend token modifier ${modifier}`,
        );
      }
    });
    if (checks.some((entry) => !entry.ok)) throw new Error('initialize failed');

    client.notify('initialized', {});
    client.notify('textDocument/didOpen', {
      textDocument: { uri: mainUri, languageId: 'uw', version: 1, text: mainText },
    });

    await check('publishDiagnostics: açılan temiz proje için tanı listesi boş gelir', async () => {
      const published = await client.waitNotification(
        'textDocument/publishDiagnostics',
        (message) => message.params && message.params.uri === mainUri,
      );
      assert.ok(Array.isArray(published.params.diagnostics), 'diagnostics array');
      assert.strictEqual(published.params.diagnostics.length, 0, 'clean project has no diagnostics: ' + JSON.stringify(published.params.diagnostics));
    });

    await check('documentSymbol: start_trade ve LIMIT anahatta görünür', async () => {
      const symbols = await client.request('textDocument/documentSymbol', { textDocument: { uri: mainUri } });
      assert.ok(Array.isArray(symbols), 'documentSymbol array');
      assert.ok(symbols.some((symbol) => symbol && symbol.name === 'start_trade'), 'start_trade symbol: ' + JSON.stringify(symbols));
      assert.ok(symbols.some((symbol) => symbol && symbol.name === 'LIMIT'), 'LIMIT symbol');
    });

    await check('hover: m.clamp için standart kütüphane belgesi döner', async () => {
      const hover = await client.request('textDocument/hover', {
        textDocument: { uri: mainUri },
        position: { line: 4, character: 13 },
      });
      assert.ok(hover && hover.contents, 'hover result: ' + JSON.stringify(hover));
      const value = typeof hover.contents === 'string' ? hover.contents : hover.contents.value;
      assert.ok(typeof value === 'string' && value.includes('math.clamp'), 'hover mentions math.clamp: ' + value);
    });

    await check('completion: boş önekte proje sembolleri ve anahtar kelimeler önerilir', async () => {
      const completion = await client.request('textDocument/completion', {
        textDocument: { uri: mainUri },
        position: { line: 5, character: 9 },
        context: { triggerKind: 1 },
      });
      const items = Array.isArray(completion) ? completion : completion && completion.items;
      assert.ok(Array.isArray(items) && items.length > 0, 'completion items: ' + JSON.stringify(completion).slice(0, 300));
      assert.ok(items.some((item) => item.label === 'start_trade'), 'workspace symbol start_trade offered');
      assert.ok(items.some((item) => item.label === 'fn' || item.label === 'return'), 'keyword offered');
    });

    await check('signatureHelp: m.clamp(LIMIT, | için ikinci parametre etkin', async () => {
      const sig = await client.request('textDocument/signatureHelp', {
        textDocument: { uri: mainUri },
        position: { line: 4, character: 25 },
      });
      assert.ok(sig && Array.isArray(sig.signatures) && sig.signatures.length > 0, 'signatures: ' + JSON.stringify(sig));
      assert.ok(sig.signatures[0].label.includes('math.clamp'), 'signature label: ' + sig.signatures[0].label);
      assert.strictEqual(sig.activeParameter, 1);
    });

    await check('semanticTokens/full: delta kodlu token verisi legend ile sınıflandırılır', async () => {
      const tokens = await client.request('textDocument/semanticTokens/full', { textDocument: { uri: mainUri } });
      assert.ok(tokens && Array.isArray(tokens.data), 'semantic tokens data');
      assert.ok(tokens.data.length > 0, 'token stream is not empty');
      assert.strictEqual(tokens.data.length % 5, 0, 'LSP semantic token stream is 5 integers per token');
      const types = init.capabilities.semanticTokensProvider.legend.tokenTypes;
      const seen = new Set();
      for (let i = 0; i < tokens.data.length; i += 5) {
        assert.ok(tokens.data[i + 3] >= 0 && tokens.data[i + 3] < types.length, 'token type index in legend');
        seen.add(types[tokens.data[i + 3]]);
      }
      assert.ok(seen.has('keyword') && seen.has('function'), 'keyword and function tokens present: ' + [...seen].join(', '));
    });

    await check('definition: tr.buy_goods başka dosyadaki tanıma gider', async () => {
      const result = await client.request('textDocument/definition', {
        textDocument: { uri: mainUri },
        position: { line: 5, character: 14 },
      });
      const locations = Array.isArray(result) ? result : result ? [result] : [];
      assert.ok(locations.length > 0, 'definition location: ' + JSON.stringify(result));
      const target = locations[0];
      assert.strictEqual(target.uri, helperUri, 'definition target file');
      assert.deepStrictEqual(target.range.start, { line: 2, character: 3 }, 'definition starts at buy_goods');
    });

    await check('references: buy_goods tanımı, aynı dosya ve main.uw çağrıları bulunur', async () => {
      const refs = await client.request('textDocument/references', {
        textDocument: { uri: mainUri },
        position: { line: 5, character: 14 },
        context: { includeDeclaration: true },
      });
      assert.ok(Array.isArray(refs), 'references array');
      assert.ok(refs.some((ref) => ref.uri === helperUri && ref.range.start.line === 2), 'declaration reference');
      assert.ok(refs.some((ref) => ref.uri === helperUri && ref.range.start.line === 7), 'same-file call reference');
      assert.ok(refs.some((ref) => ref.uri === mainUri && ref.range.start.line === 5), 'cross-file call reference');
    });

    await check('rename: buy_goods iki dosyada sell_goods olarak düzenlenir', async () => {
      const edit = await client.request('textDocument/rename', {
        textDocument: { uri: mainUri },
        position: { line: 5, character: 14 },
        newName: 'sell_goods',
      });
      assert.ok(edit && edit.changes, 'workspace edit: ' + JSON.stringify(edit));
      const mainEdits = edit.changes[mainUri];
      const helperEdits = edit.changes[helperUri];
      assert.ok(Array.isArray(mainEdits) && mainEdits.length === 1, 'one main edit');
      assert.ok(Array.isArray(helperEdits) && helperEdits.length === 2, 'declaration + same-file call edits');
      for (const item of [...mainEdits, ...helperEdits]) assert.strictEqual(item.newText, 'sell_goods');
    });

    await check('codeAction: eksik import için uw fix imports kaynak eylemi önerilir', async () => {
      const actions = await client.request('textDocument/codeAction', {
        textDocument: { uri: mainUri },
        range: { start: { line: 0, character: 0 }, end: { line: 0, character: 0 } },
        context: { diagnostics: [] },
      });
      assert.ok(Array.isArray(actions), 'code actions array');
      const fix = actions.find((action) => action && typeof action.title === 'string' && action.title.includes('Add missing imports'));
      assert.ok(fix, 'missing-import action offered: ' + JSON.stringify(actions));
      assert.strictEqual(fix.kind, 'source.fixAll');
      const edits = fix.edit && fix.edit.changes && fix.edit.changes[mainUri];
      assert.ok(Array.isArray(edits) && edits.some((item) => String(item.newText).includes('import extra')), 'adds import extra');
    });

    await check('workspace/symbol: buy_goods çalışma alanından bulunur', async () => {
      const symbols = await client.request('workspace/symbol', { query: 'buy_goods' });
      assert.ok(Array.isArray(symbols), 'workspace symbols array');
      const hit = symbols.find((symbol) => symbol && symbol.name === 'buy_goods');
      assert.ok(hit, 'buy_goods symbol: ' + JSON.stringify(symbols));
      assert.strictEqual(hit.location.uri, helperUri);
    });

    await check('didClose + shutdown + exit: sunucu 0 koduyla kapanır', async () => {
      client.notify('textDocument/didClose', { textDocument: { uri: mainUri } });
      const shutdown = await client.request('shutdown', null);
      assert.strictEqual(shutdown, null, 'shutdown result is null');
      client.notify('exit');
      const exit = await client.waitExit();
      assert.ok(!exit.error, 'uw lsp closed without a spawn error');
      assert.strictEqual(exit.code, 0, `exit code (stderr: ${client.stderr.trim()})`);
    });
  } catch (error) {
    const code = error && (error.code || (error.cause && error.cause.code));
    cleanup();
    if (code === 'ENOENT' || code === 'EACCES') {
      console.log(`skipped: uw bulunamadı ("${bin}") — LSP özellik testi atlandı.`);
      process.exit(0);
    }
    console.error('FAIL ' + ((error && error.stack) || error));
    if (client && client.stderr.trim()) console.error('uw lsp stderr:\n' + client.stderr.trim());
    process.exit(1);
  }
  cleanup();
  const failed = checks.filter((entry) => !entry.ok).length;
  console.log(`${checks.length - failed}/${checks.length} kontrol geçti`);
  process.exit(failed === 0 ? 0 : 1);
})();
