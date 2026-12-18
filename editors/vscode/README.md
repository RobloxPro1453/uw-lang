# UW for VS Code

**TR:** Mount & Blade: Warband modlama dili UW için eklenti. `.uw` dosyalarını renklendirir, `.uw` açılınca `uw lsp` dil sunucusunu başlatır (tanılar, tamamlama, hover, tanıma git, anahat, referanslar); `uw` bulunamazsa tek bir kısa bilgi mesajı verip temel özelliklerle çalışmaya devam eder.

**EN:** Editor support for the UW modding language (Mount & Blade: Warband). Highlighting, snippets, and the `uw lsp` language server (diagnostics, completion, hover, definition, outline, references). If `uw` is not found the extension shows one short notice and keeps basic features working.

## Changes / Değişiklikler

### 0.3.1 — LSP client / LSP istemcisi

- Added the bundled `uw lsp` client (`vscode-languageclient` 9.0.1, pinned): diagnostics on open/change/save, completion, hover with kit notes, go-to-definition, outline and references. / `uw lsp` istemcisi eklendi.
- Added the command-palette actions **UW: Check project**, **UW: Fix imports** and **UW: Build**; their output goes to the **UW** output channel. / Komut paletine üç UW komutu eklendi.
- Added `THIRD_PARTY_NOTICES.md` (licenses of the bundled LSP client packages) and `build-vendor.mjs` to regenerate `vendor/languageclient.js`. / Paketlenen LSP istemcisinin lisans bildirimleri ve vendor paketini yeniden üreten betik eklendi.
- The extension version `0.3.1` matches the `uw` crate version in the workspace `Cargo.toml` (`0.3.1`). / Eklenti sürümü `uw` sürümüyle aynıdır.

## Features / Özellikler

- Highlighting: `override script./menu./dialog.` (with `-> number|text`, `when`), `on game.*` and `on <event>(…) max N`, `native()`, `class`, `import … as`, `every … when`, `while … max N`, `wait <event>(…) when`, `let`/`const`/`var`, `inline fn`, the `flow` type, tuples, `{…}` interpolation inside text, numbers, colours, comments.
- Snippets: `override script`, `override menu`, `on game`, `on max`, `wait when`, `fn`, `inline fn`, `class`, `import`, `import as`, `let`, `every`, `every when`, `while`, `screen`, `for`, `flow start`, `flow after` — every body is checked with `uw check` (see Tests).
- LSP client (`vscode-languageclient`) starts `uw lsp` over stdio using `uw.path`: diagnostics on open/change/save, completion, hover with the kit's notes and traps, go-to-definition, document outline, references.
- Fallback: the client module is bundled in `vendor/languageclient.js`; if it cannot be loaded, `uw` is missing, or `uw.lsp.enabled` is false, highlighting and snippets work and the older one-shot CLI completion/hover/check helpers are used.
- File icon, brackets, auto-closing pairs, indentation, `//` comments.

### Commands / Komutlar

All commands use the `uw.path` binary and write their output to the **UW** output channel. The project folder is the active `.uw` file's project (`uw.toml`/`main.uw` folder); otherwise the first workspace folder. / Bütün komutlar `uw.path` ikilisini kullanır ve çıktıyı **UW** kanalına yazar. Proje klasörü etkin `.uw` dosyasının projesidir (`uw.toml`/`main.uw` klasörü); yoksa ilk çalışma klasörüdür.

| Command Palette / Komut Paleti | Runs / Çalıştırır | What it does / Ne yapar |
|---|---|---|
| **UW: Check project** (`uw.checkProject`) | `uw check <project folder>` | Parses and checks the mod without building. / Modu derlemeden ayrıştırıp hata kontrolünden geçirir. |
| **UW: Fix imports** (`uw.fixImports`) | `uw fix imports --write <project folder>` | Adds missing `import` lines to `main.uw` (suggests `as` for clashing names). / `main.uw` dosyasına eksik `import` satırlarını ekler (çakışan adlar için `as` önerir). |
| **UW: Build** (`uw.build`) | `uw build <project folder>` | Builds the mod with the Module System kit and installs it. / Modu Module System kitiyle derler ve kurar. |

If `uw` is missing you get one short notice and nothing crashes. / `uw` yoksa tek bir kısa bilgi mesajı görürsünüz; hiçbir şey çökmez.

## Install / Kurulum

From the repository root, one command packs the extension (with the LSP client included) and installs it into VS Code. It needs neither `npm` nor internet:

```
uw install-editor          # or: cargo run -p uw_cli -- install-editor
```

`uw install-editor` reads `editors/vscode`, regenerates the grammar's `kinds` list from `kit-meta` in memory (the checkout is not rewritten), writes a deterministic `.vsix`, and runs `code --install-extension <file> --force`. Useful flags: `--no-install` only writes the `.vsix`, `--out <file.vsix>` chooses its path, `--source <folder>` (or `UW_EDITOR_DIR`) points at another copy of this folder, `--code <code.cmd>` picks the VS Code CLI. Reload VS Code after installing.

Release users can alternatively download `uw-lang-vscode.vsix` from [Releases](https://github.com/RobloxPro1453/uw-lang/releases/latest) and choose *Install from VSIX…* in VS Code.

### LSP client (bundled; no npm needed)

`extension.js` starts `uw lsp` with `vscode-languageclient`. If `require('vscode-languageclient/node')` is not available (the installed VSIX has no `node_modules/`), it loads the committed self-contained bundle `vendor/languageclient.js` (esbuild bundle of `vscode-languageclient` 9.0.1, the `/node` entry, ~348 KiB). `uw install-editor` always packs that bundle (and `THIRD_PARTY_NOTICES.md`) and skips `node_modules/` entirely, so packing and installing need no `npm install`, no build step and no network; the installed extension only needs the `uw` binary (`uw.path` or PATH). If the client really cannot be loaded (or `uw` is missing), highlighting, snippets and the built-in one-shot CLI helpers keep working.

The bundled client's licenses (the package and its embedded dependencies: `vscode-languageserver-protocol`, `vscode-jsonrpc`, `vscode-languageserver-types`, `semver`, `minimatch`, `brace-expansion`, `balanced-match`) are in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). `package.json` pins `vscode-languageclient` to the exact version in the bundle header (`9.0.1`).

To regenerate `vendor/languageclient.js` (needs Node and `npm`; fetches the exact pinned versions once, then bundles offline):

```
node editors/vscode/build-vendor.mjs                 # writes vendor/languageclient.js
node editors/vscode/build-vendor.mjs --out other.js  # optional other output path
```

`build-vendor.mjs` pins `vscode-languageclient` 9.0.1, its embedded dependencies and esbuild (`0.28.2`), bundles the `/node` entry as minified CommonJS with `vscode` external, prepends the same version/license header comment (`THIRD_PARTY_NOTICES.md`), and writes byte-identical output on repeated runs. When you bump the client version, update `CLIENT_VERSION` and the pinned versions in the script, `package.json`, and `THIRD_PARTY_NOTICES.md` together.

`editors/vscode/pack.py` is the older Python packer still used by the GitHub release workflow (`release.yml`). Unlike `uw install-editor` it does not install anything and does not use the kit sources in memory: it rewrites `syntaxes/uw.tmLanguage.json` in place, then zips this folder as-is, including `node_modules/` if you happen to have run `npm install --omit=dev` (dot-folders, `test/`, `pack.py`, `.gitignore` and old `.vsix` files are skipped). It also packs `vendor/languageclient.js`, so its VSIX contains the LSP client without npm too. For local use, prefer `uw install-editor`.

## Settings / Ayarlar

| Setting / Ayar | Default / Varsayılan | Description / Açıklama |
|---|---|---|
| `uw.path` | `uw` | **TR:** `uw` komutunun yolu; `uw lsp` dil sunucusu ve komut paleti eylemleri bunu kullanır. PATH'teyse `uw` bırakın; değilse tam yolu yazın (ör. `%USERPROFILE%\.cargo\bin\uw.exe`). **EN:** Path to the `uw` command, used for `uw lsp` and the palette commands. Leave `uw` when it is on `PATH` (`cargo install --path crates/uw_cli`); otherwise give the full path, e.g. `%USERPROFILE%\.cargo\bin\uw.exe`. |
| `uw.lsp.enabled` | `true` | **TR:** `uw lsp` dil sunucusunu stdio üzerinden başlatır (tanılar, tamamlama, hover, tanıma git, anahat, referanslar). `false` yaparsanız yalnız yedek tek seferlik CLI yardımcıları kullanılır. **EN:** Starts the `uw lsp` language server over stdio (diagnostics, completion, hover, go-to-definition, outline, references). Set `false` to use only the fallback one-shot CLI helpers. |

If `uw` cannot be found the extension shows one short Turkish/English notice and stays silent; highlighting, snippets (and the fallback CLI helpers) keep working. You can also set `uw.path` to the full binary path. / `uw` bulunamazsa eklenti tek bir kısa Türkçe/İngilizce bildirim gösterip susar; renklendirme, snippet'ler (ve yedek CLI yardımcıları) çalışmaya devam eder.

## Tests

```
cargo test -p uw_cli --test vscode_grammar
node editors/vscode/test/core.test.js
node editors/vscode/test/parse.test.js
node editors/vscode/test/words.test.js
node editors/vscode/test/hover.test.js
node editors/vscode/test/keywords.test.js
node editors/vscode/test/grammar.test.js
node editors/vscode/test/snippets.test.js
node editors/vscode/test/lsp.test.js
node editors/vscode/test/lsp_e2e.test.js
node editors/vscode/test/vendor.test.js
node editors/vscode/test/commands.test.js
```

`core.test.js`, `snippets.test.js` and `lsp_e2e.test.js` use the `uw` on `PATH` unless `UW_BIN` is set (e.g. `UW_BIN=target/debug/uw.exe`). If `uw` cannot be found, `snippets.test.js` and `lsp_e2e.test.js` print `skipped` and exit 0. / `uw` bulunamazsa `snippets.test.js` ve `lsp_e2e.test.js` `skipped` yazıp 0 ile çıkar.

## Files

`package.json` (manifest, `vscode-languageclient` dependency and palette commands), `extension.js` (LSP client, palette commands, plus CLI fallback diagnostics/completion/hover), `vendor/languageclient.js` (committed esbuild bundle of `vscode-languageclient`, shipped in the VSIX), `THIRD_PARTY_NOTICES.md` (licenses of the bundled client packages), `build-vendor.mjs` (regenerates the vendor bundle with pinned versions), `syntaxes/uw.tmLanguage.json` (grammar), `snippets/uw.json`, `language-configuration.json`, `icons/` (file and extension icons), `pack.py` (legacy release packer), `test/`.
