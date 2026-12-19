# UW for VS Code

**TR:** Mount & Blade: Warband modlama dili UW için eklenti. `.uw` dosyalarını renklendirir, `.uw` açılınca `uw lsp` dil sunucusunu stdio üzerinden başlatır ve sunucunun bildirdiği bütün özellikleri açar: tanılar, tamamlama, hover (kit notları ve tuzakları), imza yardımı, tanıma git, anahat, referanslar, yeniden adlandırma, kod eylemleri, çalışma alanı sembolleri ve semantic tokens (üretilen gramerin tema kapsamlarıyla eşlenir). Durum çubuğunda derleme durumu ve hata/uyarı sayısı görünür. `uw.path` PATH'te yoksa çalışma alanındaki `target/debug/uw(.exe)` ve `target/release/uw(.exe)` aranır; hiçbiri yoksa tek bir kısa uyarı gösterilir ve temel özellikler çalışmaya devam eder.

**EN:** Editor support for the UW modding language (Mount & Blade: Warband). Highlighting, snippets, and the `uw lsp` language server over stdio with every capability it advertises enabled: diagnostics, completion, hover (kit notes and traps), signature help, definition, outline, references, rename, code actions, workspace symbols and semantic tokens (mapped to the generated grammar's theme scopes). The status bar shows build status and the error/warning count. When `uw.path` is not on PATH the workspace's `target/debug/uw(.exe)` and `target/release/uw(.exe)` are tried; if nothing is found one short warning is shown and basic features keep working.

## Changes / Değişiklikler

### 0.3.1 — LSP client / LSP istemcisi

- Added the bundled `uw lsp` client (`vscode-languageclient` 9.0.1, pinned): diagnostics on open/change/save, completion, hover with kit notes, go-to-definition, outline and references. / `uw lsp` istemcisi eklendi.
- Added the command-palette actions **UW: Check project**, **UW: Fix imports** and **UW: Build**; their output goes to the **UW** output channel. / Komut paletine üç UW komutu eklendi.
- Added `THIRD_PARTY_NOTICES.md` (licenses of the bundled LSP client packages) and `build-vendor.mjs` to regenerate `vendor/languageclient.js`. / Paketlenen LSP istemcisinin lisans bildirimleri ve vendor paketini yeniden üreten betik eklendi.
- The extension version `0.3.1` matches the `uw` crate version in the workspace `Cargo.toml` (`0.3.1`). / Eklenti sürümü `uw` sürümüyle aynıdır.

## Features / Özellikler

- Highlighting: `override script./menu./dialog.` (with `-> number|text`, `when`), `on game.*` and `on <event>(…) max N`, `native()`, `class`, `import … as`, `every … when`, `while … max N`, `wait <event>(…) when`, `let`/`const`/`var`, `inline fn`, the `flow` type, tuples, `{…}` interpolation inside text, numbers, colours, comments.
- Snippets: `override script`, `override menu`, `on game`, `on max`, `wait when`, `fn`, `inline fn`, `class`, `import`, `import as`, `let`, `every`, `every when`, `while`, `screen`, `for`, `flow start`, `flow after` — every body is checked with `uw check` (see Tests).
- LSP client (`vscode-languageclient` 9.0.1) starts `uw lsp` over stdio using the resolved `uw` command. Every capability `uw lsp` advertises in `initialize` is enabled: push diagnostics on open/change/save (`uw` collection), completion (`.` trigger), hover with the kit's notes and traps, signature help (`(`, `,` triggers), go-to-definition, document outline, references, rename (cross-file edits plus the saved-game warning notification), code actions (unused-import quickfix and `uw fix imports` source action), workspace symbols, and full-document semantic tokens.
- Semantic tokens theme mapping: `contributes.semanticTokenScopes` maps every token type and modifier of the server's legend (`crates/uw_cli/src/lsp/semantic.rs`: `keyword`, `type`, `function`, `variable`, `parameter`, `property`, `struct`, `class`, `enumMember`, `event`, `namespace`, `method`; `declaration`, `readonly`, `defaultLibrary`) to scopes produced by the generated TextMate grammar (`syntaxes/uw.tmLanguage.json`, same `uw words --editor-json` source as `studio/src/generated/uwTokens.json` and `tools/gen_editor_assets.py`), so semantic colours follow the active theme the same way the grammar does. Hover/completion markdown is rendered trusted; the diagnostics collection is named `uw`.
- Status bar (`UW`, left): build status (`derleniyor…` → `derlendi` / `derleme başarısız`), check progress, and the error/warning count kept in sync with VS Code diagnostics (LSP push diagnostics or the fallback CLI collection). Clicking runs **UW: Projeyi denetle**; the tooltip also shows the language-server state and the resolved `uw` command.
- Command resolution: `uw.path` is expanded (`%VAR%`, `~`); an explicit path wins. The default `uw` is looked up on PATH first, then in each workspace folder as `target/debug/uw(.exe)`, `target/release/uw(.exe)`, `uw(.exe)`, `bin/uw(.exe)`. If nothing is found the extension shows one short warning and the status bar shows `uw bulunamadı`; changing `uw.path` re-resolves the command.
- Fallback: the client module is bundled in `vendor/languageclient.js`; if it cannot be loaded, `uw` is missing, or `uw.lsp.enabled` is false, highlighting and snippets work and the older one-shot CLI completion/hover/check helpers are used (their check also updates the status bar counts).
- File icon, brackets, auto-closing pairs, indentation, `//` comments.

### Commands / Komutlar

All commands use the resolved `uw` binary, write their output to the **UW** output channel, and show a warning (with the exit code and a pointer to that channel) when the CLI fails. The project folder is the active `.uw` file's project (`uw.toml`/`main.uw` folder); otherwise the first workspace folder. / Bütün komutlar çözülen `uw` ikilisini kullanır, çıktıyı **UW** kanalına yazar ve CLI başarısız olursa çıkış koduyla kanala işaret eden bir uyarı gösterir. Proje klasörü etkin `.uw` dosyasının projesidir (`uw.toml`/`main.uw` klasörü); yoksa ilk çalışma klasörüdür.

| Command Palette / Komut Paleti | Runs / Çalıştırır | What it does / Ne yapar |
|---|---|---|
| **UW: Projeyi denetle** (`uw.checkProject`) | `uw check --json <project folder>` | Checks without building; prints `file:line:col: severity [code]: message` per diagnostic and the summary in the **UW** channel, updates the status bar's error/warning count and warns when problems are found. / Derlemeden denetler; her tanıyı ve özeti **UW** kanalına yazar, durum çubuğundaki hata/uyarı sayısını günceller ve sorun varsa uyarır. |
| **UW: İçe aktarmaları düzelt** (`uw.fixImports`) | `uw fix imports --write <project folder>` | Adds missing `import` lines to `main.uw` (suggests `as` for clashing names). / `main.uw` dosyasına eksik `import` satırlarını ekler (çakışan adlar için `as` önerir). |
| **UW: Derle** (`uw.build`) | `uw build <project folder>` | Builds the mod with the Module System kit and installs it; the status bar follows derleniyor… → derlendi / derleme başarısız. / Modu Module System kitiyle derler ve kurar; durum çubuğu derleniyor… → derlendi / derleme başarısız adımlarını gösterir. |
| **UW: Oyun günlüğü** (`uw.log`) | `uw log <project folder>` | Reads Warband's `rgl_log.txt` and points the last session's script errors at `.uw` file and line. / Warband'ın `rgl_log.txt` dosyasını okuyup son oturumun betik hatalarını `.uw` dosya ve satırına eşler. |
| **UW: Rapor** (`uw.report`) | `uw report <project folder>` | Prints the one-block mod report (kind, `.uw` files, locks, tables touched, check summary). / Tek bloklu mod raporunu gösterir (tür, `.uw` dosyaları, kilitler, dokunulan tablolar, denetim özeti). |

If `uw` is missing you get one short warning and nothing crashes. / `uw` yoksa tek bir kısa uyarı görürsünüz; hiçbir şey çökmez.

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
| `uw.path` | `uw` | **TR:** `uw` komutunun yolu; `uw lsp` dil sunucusu, durum çubuğu ve komut paleti bunu kullanır. PATH'teyse `uw` bırakın; PATH'te yoksa çalışma alanında `target/debug/uw(.exe)` (sonra `target/release/uw(.exe)`) aranır ve hiçbiri yoksa tek bir uyarı gösterilir. Başka yerdeyse tam yolu yazın (ör. `%USERPROFILE%\.cargo\bin\uw.exe`); `%VAR%` ve `~` genişletilir. **EN:** Path to the `uw` command used by `uw lsp`, the status bar and the palette commands. Leave `uw` when it is on `PATH` (`cargo install --path crates/uw_cli`); otherwise the workspace's `target/debug/uw(.exe)` and `target/release/uw(.exe)` are tried, and one warning is shown when nothing is found. Give the full path when it lives elsewhere; `%VAR%` and `~` are expanded. |
| `uw.lsp.enabled` | `true` | **TR:** `uw lsp` dil sunucusunu stdio üzerinden başlatır: tanılar, tamamlama, hover, imza yardımı, tanıma git, anahat, referanslar, yeniden adlandırma, kod eylemleri, çalışma alanı sembolleri ve semantic tokens. `false` yaparsanız yalnız yedek tek seferlik CLI yardımcıları kullanılır. **EN:** Starts the `uw lsp` language server over stdio: diagnostics, completion, hover, signature help, go-to-definition, outline, references, rename, code actions, workspace symbols and semantic tokens. Set `false` to use only the fallback one-shot CLI helpers. |

If `uw` cannot be found the extension shows one short Turkish/English warning and the status bar shows `UW: uw bulunamadı`; highlighting, snippets (and the fallback CLI helpers) keep working. You can also set `uw.path` to the full binary path. / `uw` bulunamazsa eklenti tek bir kısa Türkçe/İngilizce uyarı gösterir, durum çubuğu `UW: uw bulunamadı` yazar; renklendirme, snippet'ler (ve yedek CLI yardımcıları) çalışmaya devam eder.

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
node editors/vscode/test/status.test.js
node editors/vscode/test/uwpath.test.js
node editors/vscode/test/lsp_features.test.js
node editors/vscode/test/lsp_all_features_e2e.test.js
```

`core.test.js`, `snippets.test.js`, `lsp_e2e.test.js` and `lsp_all_features_e2e.test.js` use the `uw` on `PATH` unless `UW_BIN` is set (e.g. `UW_BIN=target/debug/uw.exe`). If `uw` cannot be found, `snippets.test.js`, `lsp_e2e.test.js` and `lsp_all_features_e2e.test.js` print `skipped` and exit 0. / `uw` bulunamazsa `snippets.test.js`, `lsp_e2e.test.js` ve `lsp_all_features_e2e.test.js` `skipped` yazıp 0 ile çıkar.

## Files

`package.json` (manifest, `vscode-languageclient` dependency, palette commands, `semanticTokenScopes` theme mapping and settings), `extension.js` (LSP client options, `uw.path` resolution, status bar, palette commands, plus CLI fallback diagnostics/completion/hover), `vendor/languageclient.js` (committed esbuild bundle of `vscode-languageclient`, shipped in the VSIX), `THIRD_PARTY_NOTICES.md` (licenses of the bundled client packages), `build-vendor.mjs` (regenerates the vendor bundle with pinned versions), `syntaxes/uw.tmLanguage.json` (grammar), `snippets/uw.json`, `language-configuration.json`, `icons/` (file and extension icons), `pack.py` (legacy release packer), `test/`.
