#!/usr/bin/env node
// Regenerates vendor/languageclient.js: a self-contained esbuild bundle of
// vscode-languageclient (the `/node` entry) with pinned package versions.
// Usage (from anywhere; needs `npm` and network once to fetch the exact versions):
//   node editors/vscode/build-vendor.mjs [--out <file>]
// The output starts with the license/version header checked by test/vendor.test.js.
// Licenses of the bundled packages live in THIRD_PARTY_NOTICES.md.

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const CLIENT_VERSION = '9.0.1';
// esbuild itself is a build tool only; the rest are what the bundle contains.
// Exact versions make `npm install` and the esbuild output deterministic.
export const ESBUILD_VERSION = '0.28.2';
export const BUNDLED_PACKAGES = Object.freeze({
  'vscode-languageclient': '9.0.1',
  semver: '7.8.6',
  minimatch: '5.1.6',
  'brace-expansion': '2.0.2',
  'balanced-match': '1.0.0',
});

const HERE = path.dirname(fileURLToPath(import.meta.url));

export function vendorHeader(version = CLIENT_VERSION) {
  return `/* UW VS Code extension: bundled vscode-languageclient ${version} (/node entry), esbuild. Generated file; do not edit by hand. Licenses: THIRD_PARTY_NOTICES.md. */`;
}

function parseOut(argv) {
  let out = path.join(HERE, 'vendor', 'languageclient.js');
  for (let i = 0; i < argv.length; i += 1) {
    if (argv[i] === '--out') {
      const value = argv[i + 1];
      if (!value) throw new Error('--out needs a file path');
      out = path.resolve(value);
      i += 1;
    } else {
      throw new Error(`unknown argument: ${argv[i]} (usage: build-vendor.mjs [--out <file>])`);
    }
  }
  return out;
}

function runNpm(args, cwd) {
  const env = {
    ...process.env,
    npm_config_update_notifier: 'false',
    npm_config_fund: 'false',
    npm_config_audit: 'false',
  };
  // npm is npm.cmd on Windows; cmd.exe runs it without a shell:true args warning.
  const result =
    process.platform === 'win32'
      ? spawnSync(process.env.ComSpec || 'cmd.exe', ['/d', '/s', '/c', `npm ${args.join(' ')}`], {
          cwd,
          stdio: 'inherit',
          windowsHide: true,
          env,
        })
      : spawnSync('npm', args, { cwd, stdio: 'inherit', env });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`npm ${args.join(' ')} failed (exit ${result.status})`);
}

export async function buildVendor({ out = path.join(HERE, 'vendor', 'languageclient.js') } = {}) {
  const manifest = JSON.parse(fs.readFileSync(path.join(HERE, 'package.json'), 'utf8'));
  const declared = manifest.dependencies && manifest.dependencies['vscode-languageclient'];
  if (declared !== CLIENT_VERSION) {
    throw new Error(
      `package.json's vscode-languageclient dependency is ${JSON.stringify(declared)}, expected exact "${CLIENT_VERSION}" ` +
        '(pin it so the vendor header and the manifest cannot drift)',
    );
  }

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'uw-vendor-build-'));
  try {
    const dependencies = { ...BUNDLED_PACKAGES, esbuild: ESBUILD_VERSION };
    fs.writeFileSync(
      path.join(tmp, 'package.json'),
      JSON.stringify({ name: 'uw-vendor-build', private: true, dependencies }, null, 2) + '\n',
      'utf8',
    );
    // --ignore-scripts: no package postinstall runs; esbuild's binary comes from its
    // platform-specific optional dependency.
    runNpm(['install', '--ignore-scripts', '--no-audit', '--no-fund', '--package-lock=false'], tmp);

    const requireFromTmp = createRequire(path.join(tmp, 'package.json'));
    const esbuild = requireFromTmp('esbuild');
    const entry = requireFromTmp.resolve('vscode-languageclient/node');
    const result = await esbuild
      .build({
        entryPoints: [entry],
        absWorkingDir: tmp,
        bundle: true,
        platform: 'node',
        format: 'cjs',
        minify: true,
        external: ['vscode'],
        legalComments: 'none',
        write: false,
        logLevel: 'silent',
      })
      .finally(() => {
        // Close esbuild's helper process so Windows releases the temp folder.
        if (typeof esbuild.stop === 'function') esbuild.stop();
      });
    if (!result.outputFiles || result.outputFiles.length !== 1) {
      throw new Error(`esbuild produced ${result.outputFiles ? result.outputFiles.length : 0} output files, expected 1`);
    }
    let code = result.outputFiles[0].text;
    if (!code.endsWith('\n')) code += '\n';
    const text = `${vendorHeader(CLIENT_VERSION)}\n${code}`;
    fs.mkdirSync(path.dirname(out), { recursive: true });
    fs.writeFileSync(out, text, 'utf8');
    const hash = createHash('sha256').update(text, 'utf8').digest('hex');
    return { out, bytes: Buffer.byteLength(text, 'utf8'), sha256: hash };
  } finally {
    try {
      fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
    } catch (cleanupError) {
      // A leftover temp folder is harmless; do not hide a build result for it.
      console.error(`build-vendor: could not remove temp folder ${tmp}: ${cleanupError.message}`);
    }
  }
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  try {
    const out = parseOut(process.argv.slice(2));
    const info = await buildVendor({ out });
    console.log(`${info.out} (${info.bytes} bytes, sha256 ${info.sha256})`);
  } catch (error) {
    console.error(`build-vendor: ${(error && error.message) || error}`);
    process.exitCode = 1;
  }
}
