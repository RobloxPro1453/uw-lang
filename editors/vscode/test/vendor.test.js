'use strict';

// Vendor bundle contract: `node editors/vscode/test/vendor.test.js` (no framework, no network).
// The bundle header, package.json's pinned dependency, build-vendor.mjs and
// THIRD_PARTY_NOTICES.md must name the same vscode-languageclient version.

const assert = require('assert');
const fs = require('fs');
const path = require('path');
const { pathToFileURL } = require('url');

const ROOT = path.join(__dirname, '..');
const checks = [];
async function check(name, fn) {
  try {
    await fn();
    checks.push({ name, ok: true });
  } catch (error) {
    checks.push({ name, ok: false, error });
  }
}

const headerLine = /^\/\* UW VS Code extension: bundled vscode-languageclient (\d+\.\d+\.\d+) \(\/node entry\), esbuild\. Generated file; do not edit by hand\. Licenses: THIRD_PARTY_NOTICES\.md\. \*\//;

(async () => {
  const vendor = fs.readFileSync(path.join(ROOT, 'vendor', 'languageclient.js'), 'utf8');
  const firstLine = vendor.split(/\r?\n/, 1)[0];
  const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
  const notices = fs.readFileSync(path.join(ROOT, 'THIRD_PARTY_NOTICES.md'), 'utf8');
  const buildScript = await import(pathToFileURL(path.join(ROOT, 'build-vendor.mjs')).href);

  await check('vendor başlığı sürüm ve lisans dosyası işaretini taşır', () => {
    const match = headerLine.exec(firstLine);
    assert.ok(match, 'vendor header shape changed: ' + firstLine.slice(0, 200));
    assert.ok(firstLine.includes('THIRD_PARTY_NOTICES.md'), 'header must point at THIRD_PARTY_NOTICES.md');
  });

  await check('vendor başlığındaki sürüm package.json bağımlılık sürümüyle aynı', () => {
    const match = headerLine.exec(firstLine);
    assert.ok(match, 'vendor header missing version');
    const declared = pkg.dependencies && pkg.dependencies['vscode-languageclient'];
    assert.ok(declared, 'package.json has no vscode-languageclient dependency');
    assert.strictEqual(match[1], declared, `header ${match[1]} != package.json ${declared}`);
    assert.ok(/^\d+\.\d+\.\d+$/.test(declared), `dependency must be pinned to an exact version, got ${declared}`);
  });

  await check('build-vendor.mjs sabit sürümü ve aynı başlığı kullanır', () => {
    const match = headerLine.exec(firstLine);
    assert.ok(match, 'vendor header missing version');
    assert.strictEqual(buildScript.CLIENT_VERSION, match[1], 'build script version differs from bundle header');
    assert.strictEqual(buildScript.vendorHeader(), firstLine, 'build script header differs from vendor header');
    assert.ok(/^\d+\.\d+\.\d+$/.test(buildScript.ESBUILD_VERSION), 'esbuild must be pinned exactly');
    for (const [name, version] of Object.entries(buildScript.BUNDLED_PACKAGES)) {
      assert.ok(/^\d+\.\d+\.\d+$/.test(version), `${name} must be pinned exactly`);
    }
  });

  await check('THIRD_PARTY_NOTICES.md paketleri, sürümleri ve lisans metinlerini listeler', () => {
    const match = headerLine.exec(firstLine);
    assert.ok(match, 'vendor header missing version');
    assert.ok(notices.includes('vscode-languageclient') && notices.includes(match[1]), 'main package/version missing');
    for (const [name, version] of Object.entries(buildScript.BUNDLED_PACKAGES)) {
      assert.ok(notices.includes(name), `notice missing package ${name}`);
      assert.ok(notices.includes(version), `notice missing version ${version} for ${name}`);
    }
    for (const phrase of ['MIT License', 'Permission is hereby granted, free of charge', 'The ISC License', 'Permission to use, copy, modify']) {
      assert.ok(notices.includes(phrase), `notice missing license text phrase: ${phrase}`);
    }
  });

  await check('gövde gerçek LanguageClient paketidir (stub değil)', () => {
    assert.ok(vendor.length > 100000, `bundle too small: ${vendor.length}`);
    assert.ok(vendor.includes('LanguageClient'), 'LanguageClient missing from bundle');
    assert.ok(vendor.includes('createProtocolConnection'), 'language server protocol code missing from bundle');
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
