# UW for VS Code

**TR:** Mount & Blade: Warband modlama dili UW için eklenti. `.uw` dosyalarını renklendirir, `.uw` açılınca `uw lsp` dil sunucusunu başlatır (tanılar, tamamlama, hover, tanıma git, anahat, referanslar); `uw` bulunamazsa tek bir kısa bilgi mesajı verip temel özelliklerle çalışmaya devam eder.

**EN:** Editor support for the UW modding language (Mount & Blade: Warband). Highlighting, snippets, and the `uw lsp` language server (diagnostics, completion, hover, definition, outline, references). If `uw` is not found the extension shows one short notice and keeps basic features working.

## Features / Özellikler

- Highlighting: `override script./menu./dialog.` (with `-> number|text`, `when`), `on game.*`, `native()`, `class`, `import … as`, `every … when`, `while … max N`, `inline fn`, tuples, `{…}` interpolation inside text, numbers, colours, comments.
- Snippets: `override script`, `override menu`, `on game`, `fn`, `inline fn`, `class`, `import`, `every`, `every when`, `while`, `screen`, `for`.
- LSP client (`vscode-languageclient`) starts `uw lsp` over stdio using `uw.path`: diagnostics on open/change/save, completion, hover with the kit's notes and traps, go-to-definition, document outline, references.
- Fallback: if `uw` is missing (or `uw.lsp.enabled` is false / the client module is not packed), highlighting and snippets work and the older one-shot CLI completion/hover/check helpers are used.
- File icon, brackets, auto-closing pairs, indentation, `//` comments.

## Install / Kurulum

Download `uw-lang-vscode.vsix` from [Releases](https://github.com/RobloxPro1453/uw-lang/releases/latest) and choose *Install from VSIX…* in VS Code. Or build it from the repository root:

```
python editors/vscode/pack.py
code --install-extension editors/vscode/uw-lang-<version>.vsix --force
```

Or copy the folder to `%USERPROFILE%\.vscode\extensions\uw-lang.uw-lang-<version>` (remove older `uw-lang.uw-lang-*` folders first) and restart VS Code.

### LSP dependency and packing (`node_modules`)

The LSP client uses the `vscode-languageclient` runtime dependency declared in `package.json`. Install it before packing so the VSIX ships it:

```
cd editors/vscode
npm install --omit=dev
python pack.py
```

`pack.py` does **not** require `npm` itself: it walks this folder and includes `node_modules/` when present (skipping dot-folders such as `.bin`/`.vscode`, `test/`, `pack.py`, `.gitignore` and old `.vsix` files). The installed extension therefore needs no network at run time. Running `pack.py` without `node_modules` still works and produces a valid VSIX, but that copy has no LSP client and falls back to the built-in CLI helpers. `node_modules/` is ignored by git (`.gitignore` here).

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

`package.json` (manifest, `vscode-languageclient` dependency), `extension.js` (LSP client plus CLI fallback diagnostics/completion/hover), `syntaxes/uw.tmLanguage.json` (grammar), `snippets/uw.json`, `language-configuration.json`, `icons/` (file and extension icons), `pack.py`, `test/`.
