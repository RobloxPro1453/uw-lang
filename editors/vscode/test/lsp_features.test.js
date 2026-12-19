'use strict';

// LSP feature/theme contract: `node editors/vscode/test/lsp_features.test.js` (no VS Code needed).
// Ties the extension manifest to the real `uw lsp` legend (crates/uw_cli/src/lsp/semantic.rs),
// the generated TextMate grammar / uwTokens.json, the vendored vscode-languageclient bundle and
// the client options handed to LanguageClient.

const assert = require('assert');
const fs = require('fs');
const path = require('path');
const ext = require(path.join(__dirname, '..', 'extension.js'));

const ROOT = path.join(__dirname, '..');
const REPO = path.join(ROOT, '..', '..');
const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
const grammar = JSON.parse(fs.readFileSync(path.join(ROOT, 'syntaxes', 'uw.tmLanguage.json'), 'utf8'));
const source = fs.readFileSync(path.join(ROOT, 'extension.js'), 'utf8');
const vendor = fs.readFileSync(path.join(ROOT, 'vendor', 'languageclient.js'), 'utf8');

const checks = [];
async function check(name, fn) {
  try {
    await fn();
    checks.push({ name, ok: true });
  } catch (error) {
    checks.push({ name, ok: false, error });
  }
}

function rustArray(file, name) {
  const text = fs.readFileSync(path.join(REPO, 'crates', 'uw_cli', 'src', 'lsp', file), 'utf8');
  const match = new RegExp(`const ${name}: &\\[&str\\] = &\\[([\\s\\S]*?)\\];`).exec(text);
  assert.ok(match, `${name} not found in crates/uw_cli/src/lsp/${file}`);
  return [...match[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);
}

function collectScopeNames(value, out) {
  if (Array.isArray(value)) {
    for (const item of value) collectScopeNames(item, out);
  } else if (value && typeof value === 'object') {
    for (const [key, child] of Object.entries(value)) {
      if (key === 'name' && typeof child === 'string') out.add(child);
      else collectScopeNames(child, out);
    }
  }
  return out;
}

function collectRegexWords(value, out) {
  if (Array.isArray(value)) {
    for (const item of value) collectRegexWords(item, out);
  } else if (value && typeof value === 'object') {
    for (const [key, child] of Object.entries(value)) {
      if (matchesRegexKey(key) && typeof child === 'string') {
        for (const word of child.split(/[^A-Za-z0-9_]+/)) if (word !== '') out.add(word);
      } else {
        collectRegexWords(child, out);
      }
    }
  }
  return out;
}

function matchesRegexKey(key) {
  return key === 'match' || key === 'begin' || key === 'end';
}

(async () => {
  await check('sunucu yetenek listesi bütün LSP özelliklerini kapsar', () => {
    const required = [
      'textDocumentSync',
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
    ];
    for (const capability of required) {
      assert.ok(ext.LSP_SERVER_CAPABILITIES.includes(capability), `LSP_SERVER_CAPABILITIES lacks ${capability}`);
    }
    assert.strictEqual(new Set(ext.LSP_SERVER_CAPABILITIES).size, ext.LSP_SERVER_CAPABILITIES.length, 'no duplicates');
  });

  await check('vendor paketindeki vscode-languageclient bütün özellik sınıflarını taşır', () => {
    const featureClasses = [
      'DidOpenTextDocumentFeature',
      'DidChangeTextDocumentFeature',
      'DidSaveTextDocumentFeature',
      'PublishDiagnosticsNotification',
      'CompletionItemFeature',
      'HoverFeature',
      'SignatureHelpFeature',
      'DefinitionFeature',
      'ReferencesFeature',
      'RenameFeature',
      'CodeActionFeature',
      'DocumentSymbolFeature',
      'WorkspaceSymbolFeature',
      'SemanticTokensFeature',
    ];
    for (const name of featureClasses) {
      assert.ok(vendor.includes(name), `vendor/languageclient.js lacks ${name}`);
    }
  });

  await check('istemci seçenekleri: dosya/.uw seçici, uw tanı koleksiyonu, güvenilir markdown, çıktı kanalı', () => {
    const channel = { append() {}, appendLine() {}, show() {}, dispose() {} };
    const options = ext.languageClientOptions(channel);
    assert.deepStrictEqual(options.documentSelector, [{ scheme: 'file', language: 'uw' }]);
    assert.strictEqual(options.outputChannel, channel);
    assert.strictEqual(options.diagnosticCollectionName, 'uw');
    assert.deepStrictEqual(options.markdown, { isTrusted: true });
    assert.ok(source.includes('languageClientOptions(outputChannel)'), 'LanguageClient is not built with languageClientOptions');
    assert.ok(source.includes("args: ['lsp']"), 'uw lsp stdio args missing');
    assert.ok(source.includes('UW_NO_SELF_UPDATE'), 'child uw must not self-update');
  });

  await check('semanticTokenScopes: uw lsp legend\'indeki her token türü ve değiştiricisi eşlenir', () => {
    const tokenTypes = rustArray('semantic.rs', 'TOKEN_TYPES');
    const tokenModifiers = rustArray('semantic.rs', 'TOKEN_MODIFIERS');
    assert.ok(tokenTypes.includes('keyword') && tokenTypes.includes('function') && tokenTypes.includes('property'));
    assert.deepStrictEqual(tokenModifiers, ['declaration', 'readonly', 'defaultLibrary']);
    const contributions = pkg.contributes && pkg.contributes.semanticTokenScopes;
    assert.ok(Array.isArray(contributions), 'contributes.semanticTokenScopes missing');
    const uw = contributions.find((entry) => entry && entry.language === 'uw');
    assert.ok(uw && uw.scopes && typeof uw.scopes === 'object', 'no uw semanticTokenScopes entry');
    for (const type of tokenTypes) {
      const scopes = uw.scopes[type];
      assert.ok(Array.isArray(scopes) && scopes.length > 0 && scopes.every((s) => typeof s === 'string' && s !== ''), `missing scope mapping for token type ${type}`);
    }
    for (const modifier of tokenModifiers) {
      const mapped = Object.keys(uw.scopes).some((selector) => selector === `*.${modifier}` || selector.endsWith(`.${modifier}`));
      assert.ok(mapped, `no scope mapping uses token modifier ${modifier}`);
    }
    for (const [selector, scopes] of Object.entries(uw.scopes)) {
      const [base, ...mods] = selector.split('.');
      assert.ok(base === '*' || tokenTypes.includes(base), `unknown token type in selector ${selector}`);
      for (const mod of mods) assert.ok(tokenModifiers.includes(mod), `unknown token modifier in selector ${selector}`);
      assert.ok(Array.isArray(scopes) && scopes.length > 0, `empty scope list for ${selector}`);
      for (const scope of scopes) assert.strictEqual(typeof scope, 'string', `scope for ${selector} must be a string`);
    }
  });

  await check('semanticTokenScopes değerleri üretilen TextMate gramerinin kapsam adlarıyla tutarlı', () => {
    const grammarScopes = collectScopeNames(grammar, new Set());
    assert.ok(grammarScopes.size > 20, 'grammar scope names not found');
    const uw = pkg.contributes.semanticTokenScopes.find((entry) => entry.language === 'uw');
    for (const [selector, scopes] of Object.entries(uw.scopes)) {
      for (const scope of scopes) {
        assert.ok(grammarScopes.has(scope), `scope ${scope} (for ${selector}) is not produced by syntaxes/uw.tmLanguage.json`);
      }
    }
  });

  await check('gramer ve semanticTokenScopes üretilen uwTokens.json sözlüğüyle aynı kaynaktan gelir', () => {
    const tokensPath = path.join(REPO, 'studio', 'src', 'generated', 'uwTokens.json');
    assert.ok(fs.existsSync(tokensPath), 'studio/src/generated/uwTokens.json missing');
    const tokens = JSON.parse(fs.readFileSync(tokensPath, 'utf8'));
    assert.strictEqual(tokens.generator, 'tools/gen_editor_assets.py');
    assert.ok(Array.isArray(tokens.keywords) && tokens.keywords.length > 20, 'uwTokens.json has no keywords');
    assert.ok(Array.isArray(tokens.types) && tokens.types.length > 0, 'uwTokens.json has no types');
    const grammarWords = collectRegexWords(grammar, new Set());
    for (const keyword of tokens.keywords) {
      assert.ok(grammarWords.has(keyword), `keyword ${keyword} from uwTokens.json is missing from the generated grammar`);
    }
    for (const type of tokens.types) {
      assert.ok(grammarWords.has(type), `type ${type} from uwTokens.json is missing from the generated grammar`);
    }
    const declared = pkg.contributes && pkg.contributes.semanticTokenScopes && pkg.contributes.semanticTokenScopes.length === 1;
    assert.ok(declared, 'exactly one semanticTokenScopes contribution (uw) expected');
  });

  await check('ayar ve komut manifesti: uw.path varsayılanı, lsp.enabled, log/report komutları', () => {
    const properties = pkg.contributes.configuration.properties;
    assert.strictEqual(properties['uw.path'].default, 'uw');
    assert.ok(properties['uw.path'].description.includes('uw.path') || properties['uw.path'].description.includes('target/debug/uw'));
    assert.strictEqual(properties['uw.lsp.enabled'].default, true);
    const commands = pkg.contributes.commands.map((entry) => entry.command);
    for (const id of ['uw.checkProject', 'uw.fixImports', 'uw.build', 'uw.log', 'uw.report']) {
      assert.ok(commands.includes(id), `command ${id} missing from contributes.commands`);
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
