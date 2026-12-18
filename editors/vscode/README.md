# UW for VS Code

**TR:** Mount & Blade: Warband modlama dili UW için eklenti. `.uw` dosyalarını renklendirir, `.uw` açılınca `uw lsp` dil sunucusunu başlatır (tanılar, tamamlama, hover, tanıma git, anahat, referanslar); `uw` bulunamazsa tek bir kısa bilgi mesajı verip temel özelliklerle çalışmaya devam eder.

**EN:** Editor support for the UW modding language (Mount & Blade: Warband). Highlighting, snippets, and the `uw lsp` language server (diagnostics, completion, hover, definition, outline, references). If `uw` is not found the extension shows one short notice and keeps basic features working.

## Features / Özellikler

- Highlighting: `override script./menu./dialog.` (with `-> number|text`, `when`), `on game.*`, `native()`, `class`, `import … as`, `every … when`, `while … max N`, `inline fn`, tuples, `{…}` interpolation inside text, numbers, colours, comments.
- Snippets: `override script`, `override menu`, `on game`, `fn`, `inline fn`, `class`, `import`, `every`, `every when`, `while`, `screen`, `for`.
- LSP client (`vscode-languageclient`) starts `uw lsp` over stdio using `uw.path`: diagnostics on open/change/save, completion, hover with the kit's notes and traps, go-to-definition, document outline, references.
- Fallback: the client module is bundled in `vendor/languageclient.js`; if it cannot be loaded, `uw` is missing, or `uw.lsp.enabled` is false, highlighting and snippets work and the older one-shot CLI completion/hover/check helpers are used.
- File icon, brackets, auto-closing pairs, indentation, `//` comments.

## Install / Kurulum

From the repository root, one command packs the extension (with the LSP client included) and installs it into VS Code. It needs neither `npm` nor internet:

```
uw install-editor          # or: cargo run -p uw_cli -- install-editor
```

`uw install-editor` reads `editors/vscode`, regenerates the grammar's `kinds` list from `kit-meta` in memory (the checkout is not rewritten), writes a deterministic `.vsix`, and runs `code --install-extension <file> --force`. Useful flags: `--no-install` only writes the `.vsix`, `--out <file.vsix>` chooses its path, `--source <folder>` (or `UW_EDITOR_DIR`) points at another copy of this folder, `--code <code.cmd>` picks the VS Code CLI. Reload VS Code after installing.

Release users can alternatively download `uw-lang-vscode.vsix` from [Releases](https://github.com/RobloxPro1453/uw-lang/releases/latest) and choose *Install from VSIX…* in VS Code.

### LSP client (bundled; no npm needed)

`extension.js` starts `uw lsp` with `vscode-languageclient`. If `require('vscode-languageclient/node')` is not available (the installed VSIX has no `node_modules/`), it loads the committed self-contained bundle `vendor/languageclient.js` (esbuild bundle of `vscode-languageclient` 9.0.1, the `/node` entry, ~351 KiB). `uw install-editor` always packs that bundle and skips `node_modules/` entirely, so packing and installing need no `npm install`, no build step and no network; the installed extension only needs the `uw` binary (`uw.path` or PATH). If the client really cannot be loaded (or `uw` is missing), highlighting, snippets and the built-in one-shot CLI helpers keep working.

`editors/vscode/pack.py` is the older Python packer still used by the GitHub release workflow (`release.yml`). Unlike `uw install-editor` it does not install anything and does not use the kit sources in memory: it rewrites `syntaxes/uw.tmLanguage.json` in place, then zips this folder as-is, including `node_modules/` if you happen to have run `npm install --omit=dev` (dot-folders, `test/`, `pack.py`, `.gitignore` and old `.vsix` files are skipped). It also packs `vendor/languageclient.js`, so its VSIX contains the LSP client without npm too. For local use, prefer `uw install-editor`.

## Settings / Ayarlar

| Setting | Default | Meaning |
|---|---|---|
| `uw.path` | `uw` | The `uw` command, used for `uw lsp` and the CLI helpers. Leave as `uw` when it is on `PATH` (`cargo install --path crates/uw_cli`); otherwise give the full path, e.g. `%USERPROFILE%\.cargo\bin\uw.exe`. |
| `uw.lsp.enabled` | `true` | Start `uw lsp` over stdio. Set `false` to use only the built-in one-shot CLI helpers. |

If `uw` cannot be found the extension shows one short Turkish/English notice and stays silent; highlighting, snippets (and the fallback CLI helpers) keep working. You can also set `uw.path` to the full binary path.

## Tests

```
cargo test -p uw_cli --test vscode_grammar
node editors/vscode/test/core.test.js
node editors/vscode/test/parse.test.js
node editors/vscode/test/words.test.js
node editors/vscode/test/hover.test.js
node editors/vscode/test/keywords.test.js
node editors/vscode/test/lsp.test.js
```

## Files

`package.json` (manifest, `vscode-languageclient` dependency), `extension.js` (LSP client plus CLI fallback diagnostics/completion/hover), `vendor/languageclient.js` (committed esbuild bundle of `vscode-languageclient`, shipped in the VSIX), `syntaxes/uw.tmLanguage.json` (grammar), `snippets/uw.json`, `language-configuration.json`, `icons/` (file and extension icons), `pack.py` (legacy release packer), `test/`.
