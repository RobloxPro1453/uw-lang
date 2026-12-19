'use strict';

// End-to-end LSP test over real stdio: `node editors/vscode/test/lsp_e2e.test.js`.
// Spawns `uw lsp`, sends initialize -> initialized -> didOpen (broken .uw) -> waits for
// publishDiagnostics -> requests documentSymbol -> didClose -> shutdown -> exit.
// Uses UW_BIN or `uw` from PATH. If `uw` cannot be found the test prints `skipped` and exits 0.

const assert = require('assert');
const { spawn } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { pathToFileURL } = require('url');

const bin = process.env.UW_BIN || 'uw';
const TIMEOUT_MS = 20000;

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

  waitNotification(method, predicate, timeoutMs = TIMEOUT_MS, fromIndex = 0) {
    const existing = this.notifications.slice(fromIndex).find((message) => message.method === method && predicate(message));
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

(async () => {
  let client;
  let dir;
  const cleanup = () => {
    try {
      if (client && !client.exitInfo) client.child.kill();
    } catch (error) {
      /* zaten kapanmış */
    }
    try {
      if (dir) fs.rmSync(dir, { recursive: true, force: true });
    } catch (error) {
      /* geçici klasör temizlenemedi */
    }
  };
  try {
    dir = fs.mkdtempSync(path.join(os.tmpdir(), 'uw-vscode-lsp-e2e-'));
    const file = path.join(dir, 'broken.uw');
    const uri = pathToFileURL(file).href;
    const rootUri = pathToFileURL(dir).href;
    const text = 'fn broken() {\n    let x =\n}\n';
    fs.writeFileSync(file, text, 'utf8');

    client = new LspClient(bin, ['lsp']);
    const init = await client.request('initialize', {
      processId: process.pid,
      rootUri,
      capabilities: {},
      workspaceFolders: [{ uri: rootUri, name: 'uw-e2e' }],
    });
    assert.ok(init && init.serverInfo && init.serverInfo.name === 'uw-lsp', 'serverInfo.name uw-lsp');
    assert.strictEqual(init.capabilities && init.capabilities.documentSymbolProvider, true);
    client.notify('initialized', {});

    client.notify('textDocument/didOpen', {
      textDocument: { uri, languageId: 'uw', version: 1, text },
    });
    const published = await client.waitNotification(
      'textDocument/publishDiagnostics',
      (message) => message.params && message.params.uri === uri,
    );
    const diagnostics = published.params.diagnostics;
    assert.ok(Array.isArray(diagnostics) && diagnostics.length > 0, 'broken .uw must publish diagnostics');
    assert.ok(
      diagnostics.some(
        (diagnostic) =>
          typeof diagnostic.message === 'string' &&
          diagnostic.message.length > 0 &&
          diagnostic.range &&
          diagnostic.range.start,
      ),
      'diagnostic carries message and range',
    );

    const symbols = await client.request('textDocument/documentSymbol', { textDocument: { uri } });
    assert.ok(Array.isArray(symbols), 'documentSymbol result is an array');
    assert.ok(
      symbols.some((symbol) => symbol && symbol.name === 'broken'),
      'outline still finds `broken` in a file with a syntax error: ' + JSON.stringify(symbols),
    );

    const beforeClose = client.notifications.length;
    client.notify('textDocument/didClose', { textDocument: { uri } });
    const afterClose = await client.waitNotification(
      'textDocument/publishDiagnostics',
      (message) => message.params && message.params.uri === uri,
      TIMEOUT_MS,
      beforeClose,
    );
    // A close clears the open buffer's diagnostics; a workspace-wide server (L09) may instead
    // republish the closed file's diagnostics from disk, so either an empty list or a workspace
    // refresh is a valid reply to didClose.
    assert.ok(Array.isArray(afterClose.params.diagnostics), 'didClose publishes a diagnostics list');

    const shutdown = await client.request('shutdown', null);
    assert.strictEqual(shutdown, null, 'shutdown result is null');
    client.notify('exit');
    const exit = await client.waitExit();
    assert.ok(!exit.error, 'uw lsp closed without a spawn error');
    assert.strictEqual(
      exit.code,
      0,
      `uw lsp exit code after shutdown+exit (stderr: ${client.stderr.trim()})`,
    );

    cleanup();
    console.log(
      'ok   uw lsp uçtan uca: initialize -> didOpen (hatalı .uw) -> publishDiagnostics -> documentSymbol -> didClose/shutdown/exit',
    );
    console.log('1/1 kontrol geçti');
    process.exit(0);
  } catch (error) {
    const code = error && (error.code || (error.cause && error.cause.code));
    cleanup();
    if (code === 'ENOENT' || code === 'EACCES') {
      console.log(`skipped: uw bulunamadı ("${bin}") — LSP uçtan uca testi atlandı.`);
      process.exit(0);
    }
    console.error('FAIL ' + ((error && error.stack) || error));
    if (client && client.stderr.trim()) console.error('uw lsp stderr:\n' + client.stderr.trim());
    process.exit(1);
  }
})();
