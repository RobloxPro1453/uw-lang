# UW for VS Code

**TR:** Mount & Blade: Warband modlama dili UW için eklenti. `.uw` dosyalarını renklendirir, yazarken `nesne.` sonrası öneri verir, bir kelimenin üstüne gelince kitin Türkçe notunu ve "Kit tuzağı" uyarısını gösterir, kaydedince hataları kırmızı çizgiyle işaretler.

**EN:** Editor support for the UW modding language (Mount & Blade: Warband). Highlighting, completion, hover with the kit's notes and traps, diagnostics on save.

## Features / Özellikler

- Highlighting: `override script./menu./dialog.` (with `-> number|text`, `when`), `on game.*`, `native()`, `class`, `import … as`, `every … when`, `while … max N`, `inline fn`, tuples, `{…}` interpolation inside text, numbers, colours, comments.
- Snippets: `override script`, `override menu`, `on game`, `fn`, `inline fn`, `class`, `import`, `every`, `every when`, `while`, `screen`, `for`.
- Hover: what a word is, its Native id, and a quoted **Kit tuzağı** (trap) note.
- Completion after `x.`; diagnostics from `uw check --json` on open and on save (Problems panel).
- File icon, brackets, auto-closing pairs, indentation, `//` comments.

## Install / Kurulum

Download `uw-lang-vscode.vsix` from [Releases](https://github.com/RobloxPro1453/uw-lang/releases/latest) and choose *Install from VSIX…* in VS Code. Or build it from the repository root:

```
python editors/vscode/pack.py
code --install-extension editors/vscode/uw-lang-<version>.vsix --force
```

Or copy the folder to `%USERPROFILE%\.vscode\extensions\uw-lang.uw-lang-<version>` (remove older `uw-lang.uw-lang-*` folders first) and restart VS Code. The extension needs no `node_modules` and no network.

## Settings / Ayarlar

| Setting | Default | Meaning |
|---|---|---|
| `uw.path` | `uw` | The `uw` command. Leave as `uw` when it is on `PATH` (`cargo install --path crates/uw_cli`); otherwise give the full path, e.g. `%USERPROFILE%\.cargo\bin\uw.exe`. |

If `uw` cannot be found the extension shows one notice and stays silent; highlighting and snippets keep working.

## Tests

```
cargo test -p uw_cli --test vscode_grammar
node editors/vscode/test/core.test.js
node editors/vscode/test/parse.test.js
node editors/vscode/test/words.test.js
node editors/vscode/test/hover.test.js
```

## Files

`package.json` (manifest), `extension.js` (diagnostics, completion, hover), `syntaxes/uw.tmLanguage.json` (grammar), `snippets/uw.json`, `language-configuration.json`, `icons/` (file and extension icons), `test/`.
