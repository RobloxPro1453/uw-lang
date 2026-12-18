'use strict';

// T-101: `.uw` dosyaları açılınca ve kaydedilince `uw check --json <klasör>` çalışır, çıktısındaki her
// hata kırmızı dalgalı çizgi ve Problems panelinde görünür. Düz CommonJS'tir: npm paketi gerekmez ve
// `vscode` yalnızca `activate` içinde çağrılır, böylece bu dosya `node` ile de yüklenebilir
// (editors/vscode/test/parse.test.js).

const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const SOURCE = 'uw';
const DEFAULT_COMMAND = 'uw';
/// İmlecin altındaki ad: `$global`, `:local`, noktalı nesne adı (`player.gold`), `#dup` eki
/// (`language-configuration.json` içindeki kelime deseniyle aynı).
const WORD_PATTERN = /(?:[$:][A-Za-z0-9_]+)|(?:[A-Za-z_][A-Za-z0-9_]*(?:#[0-9]+)?(?:\.[A-Za-z_][A-Za-z0-9_]*)*)/;

/// `uw check --json` çıktısı: satır başına bir JSON nesnesi, son satır `{"summary":{...}}`.
/// Nesneleri VS Code'un beklediği biçime çevirir: satır/sütun 0 tabanlı, `help` mesaja eklenir.
function parseCheckOutput(text) {
  const diagnostics = [];
  for (const raw of String(text == null ? '' : text).split(/\r?\n/)) {
    const line = raw.trim();
    if (line === '') continue;
    let item;
    try {
      item = JSON.parse(line);
    } catch (e) {
      continue; // tanı değil (kullanım metni, yarım satır): yoksay
    }
    if (typeof item !== 'object' || item === null) continue;
    // `{"summary":{...}}` satırında `file` yoktur; böyle satırlar tanı üretmez.
    if (typeof item.file !== 'string' || typeof item.line !== 'number') continue;
    const startLine = Math.max(item.line - 1, 0);
    const startCharacter = Math.max((typeof item.column === 'number' ? item.column : 1) - 1, 0);
    let endLine = typeof item.end_line === 'number' ? Math.max(item.end_line - 1, 0) : startLine;
    let endCharacter = typeof item.end_column === 'number' ? Math.max(item.end_column - 1, 0) : startCharacter;
    if (endLine < startLine || (endLine === startLine && endCharacter < startCharacter)) {
      endLine = startLine;
      endCharacter = startCharacter;
    }
    const message = typeof item.message === 'string' ? item.message : '';
    diagnostics.push({
      file: item.file,
      range: {
        start: { line: startLine, character: startCharacter },
        end: { line: endLine, character: endCharacter },
      },
      severity: typeof item.severity === 'string' ? item.severity : 'error',
      code: item.code == null ? undefined : String(item.code),
      message: typeof item.help === 'string' && item.help !== '' ? message + '\n' + item.help : message,
    });
  }
  return diagnostics;
}

/// `uw words --json` çıktısı: satır başına bir JSON nesnesi `{"label","kind","detail"}`.
/// Tamamlama listesi için sade nesnelere çevirir; boş ve JSON olmayan satırları yoksayar.
function parseWords(text) {
  const words = [];
  for (const raw of String(text == null ? '' : text).split(/\r?\n/)) {
    const line = raw.trim();
    if (line === '') continue;
    let item;
    try {
      item = JSON.parse(line);
    } catch (e) {
      continue; // kelime değil (kullanım metni, yarım satır): yoksay
    }
    if (typeof item !== 'object' || item === null) continue;
    if (typeof item.label !== 'string' || item.label === '') continue;
    if (typeof item.kind !== 'string' || item.kind === '') continue;
    words.push({
      label: item.label,
      kind: item.kind,
      detail: typeof item.detail === 'string' ? item.detail : '',
    });
  }
  return words;
}

/// `uw explain --json` çıktısı: tek bir JSON nesnesi `{"name","kind","native_id","text"}`.
/// Boş ya da JSON olmayan çıktıda `undefined` döner (açıklama yok).
function parseExplain(text) {
  const stdout = String(text == null ? '' : text).trim();
  if (stdout === '') return undefined;
  let item;
  try {
    item = JSON.parse(stdout);
  } catch (e) {
    return undefined; // JSON değil (kullanım metni, yarım çıktı): açıklama yok
  }
  return typeof item === 'object' && item !== null ? item : undefined;
}

/// Hover'da görünecek markdown: `uw explain --json` nesnesinden (`{name,kind,native_id,text}`) adı,
/// ne olduğunu, Native kimliğini ve düz metni yazar. `vscode` çağırmaz; gösterilecek bir şey yoksa
/// `undefined` döner.
function hoverMarkdown(obj) {
  if (typeof obj !== 'object' || obj === null) return undefined;
  const name = typeof obj.name === 'string' ? obj.name : '';
  const kind = typeof obj.kind === 'string' ? obj.kind : '';
  const id = typeof obj.native_id === 'string' ? obj.native_id : '';
  const text = typeof obj.text === 'string' ? obj.text : '';
  if (name === '' && text === '') return undefined;
  const lines = [];
  if (name !== '') lines.push(kind === '' ? `**${name}**` : `**${name}** — *${kind}*`);
  else if (kind !== '') lines.push(`*${kind}*`);
  if (id !== '') lines.push(`Native: \`${id}\``);
  if (text !== '') {
    if (lines.length > 0) lines.push('');
    lines.push('```text', text.replace(/\s+$/, ''), '```');
  }
  return lines.join('\n');
}

/// Dosyanın en yakın `uw.toml` ya da `main.uw` (yeni dil projesi) içeren üst klasörü; yoksa kendi klasörü.
function projectFolder(file) {
  const own = path.dirname(file);
  let dir = own;
  for (;;) {
    if (fs.existsSync(path.join(dir, 'uw.toml')) || fs.existsSync(path.join(dir, 'main.uw'))) return dir;
    const parent = path.dirname(dir);
    if (parent === dir) return own;
    dir = parent;
  }
}

/// Yeni dil projesi mi: klasörde `main.uw` var ve eski dilin `mod` satırı yok (derleyicinin kuralıyla aynı).
function isCoreProject(folder) {
  try {
    const text = fs.readFileSync(path.join(folder, 'main.uw'), 'utf8');
    return !text.split(/\r?\n/).some((line) => line.trimStart().startsWith('mod '));
  } catch (e) {
    return false;
  }
}

// ---------------------------------------------------------------- yeni dil (çekirdek) sözlüğü

/// Dilin anahtar kelimeleri: `kit-meta/core/words.toml` içindeki `[[word]]` sözleşmesinin tamamı
/// (çekirdek + legacy_short), artı bağlam kelimeleri `per` ve `list`: nokta yazılmadan önceki tamamlama.
const CORE_KEYWORDS = [
  'import', 'const', 'let', 'var', 'fn', 'inline', 'class', 'of', 'in', 'on', 'when', 'while', 'otherwise',
  'every', 'after', 'wait', 'until', 'start', 'event', 'emit', 'ms', 'as', 'cancel', 'if', 'else', 'for',
  'where', 'return', 'break', 'continue', 'max', 'and', 'or', 'not', 'true', 'false', 'per', 'list', 'new',
  'override', 'like', 'before', 'ui', 'screen', 'menu', 'option', 'extend', 'talk', 'reply', 'migrate', 'to',
];

/// `uw words --core` çıktısı (satır başına bir JSON nesnesi): derleyicinin kendi sözlüğü, kitin Türkçe
/// açıklamalarıyla. Bozuk satırlar yoksayılır.
function parseCoreWords(text) {
  const words = [];
  for (const raw of String(text == null ? '' : text).split(/\r?\n/)) {
    const line = raw.trim();
    if (line === '') continue;
    let item;
    try {
      item = JSON.parse(line);
    } catch (e) {
      continue;
    }
    if (typeof item !== 'object' || item === null || typeof item.name !== 'string' || typeof item.path !== 'string') continue;
    words.push({
      path: item.path,
      subject: typeof item.subject === 'string' ? item.subject : '',
      name: item.name,
      params: Array.isArray(item.params) ? item.params.filter((p) => typeof p === 'string') : [],
      uses: Array.isArray(item.uses) ? item.uses : [],
      onObject: item.on_object === true,
      native: typeof item.native === 'string' ? item.native : '',
      note: typeof item.note === 'string' ? item.note : '',
      long: typeof item.long === 'string' ? item.long : '',
      traps: Array.isArray(item.traps) ? item.traps.filter((t) => typeof t === 'string') : [],
      vector: item.vector === true,
    });
  }
  return words;
}

/// Sözlükteki her öznenin kelimeleri: `agent` → [{name: 'hit_points', …}, …].
function indexBySubject(words) {
  const map = new Map();
  for (const word of words) {
    const subject = word.subject.split('.').pop();
    if (!map.has(subject)) map.set(subject, []);
    map.get(subject).push(word);
  }
  return map;
}

/// Bir belgedeki adların türleri (derleyicinin "türlü değerler" kuralına yakın, metinden okunur):
/// `var b: ui`, `fn f(a: agent)`, `for a in agent`, `on mission.x(a: agent)`, ekran olayının bağlı adı (`ui`),
/// `screen s` (presentation), `let p = ui.button(…)` / `let t = a.troop_id`, `list[4] of ui`.
function documentKinds(text, bySubject) {
  const kinds = new Map();
  const isKind = (word) => bySubject.has(word);
  const src = String(text == null ? '' : text);
  for (const m of src.matchAll(/\bvar\s+([A-Za-z_]\w*)\s*:\s*list\s*\[[^\]]*\]\s*of\s+([A-Za-z_]\w*)/g)) kinds.set(m[1] + '[]', m[2]);
  for (const m of src.matchAll(/\bvar\s+([A-Za-z_]\w*)\s*:\s*([A-Za-z_]\w*)\b(?!\s*\[)/g)) if (m[2] !== 'list') kinds.set(m[1], m[2]);
  for (const m of src.matchAll(/\bfn\s+\w+\s*\(([^)]*)\)/g)) {
    for (const p of m[1].matchAll(/([A-Za-z_]\w*)\s*:\s*([A-Za-z_]\w*)/g)) kinds.set(p[1], p[2]);
  }
  for (const m of src.matchAll(/\bon\s+mission\.\w+\s*\(\s*([A-Za-z_]\w*)\s*:\s*([A-Za-z_]\w*)\s*\)/g)) kinds.set(m[1], m[2]);
  for (const m of src.matchAll(/\bon\s+(?!mission\.)\w+\s*\(\s*([A-Za-z_]\w*)\s*\)/g)) kinds.set(m[1], 'ui');
  for (const m of src.matchAll(/\bscreen\s+([A-Za-z_]\w*)/g)) kinds.set(m[1], 'presentation');
  for (const m of src.matchAll(/\bfor\s+([A-Za-z_]\w*)\s+in\s+([A-Za-z_]\w*)\b/g)) {
    if (isKind(m[2])) kinds.set(m[1], m[2]);
    else if (kinds.has(m[2] + '[]')) kinds.set(m[1], kinds.get(m[2] + '[]'));
  }
  for (const m of src.matchAll(/\blet\s+([A-Za-z_]\w*)\s*=\s*([A-Za-z_][\w.]*)(\s*\(|\s*\[)?/g)) {
    const kind = chainKind(m[2], kinds, bySubject, m[3] && m[3].trim() === '(', m[3] && m[3].trim() === '[');
    if (kind) kinds.set(m[1], kind);
  }
  return kinds;
}

/// A word named after a kind gives that kind (`troop_id` → `troop`, `stack_get_troop_id` → `troop`).
function suffixKind(word, bySubject) {
  const m = /^(?:.*_)?([a-z]+)_(?:id|no)$/.exec(word);
  return m && bySubject.has(m[1]) ? m[1] : undefined;
}

/// The kind of a dotted chain (`a.troop_id`, `ui.button`, `player`): the first word's kind, then each word
/// named after a kind. `called` when `(` follows (a call that makes an object, `ui.button(…)`).
function chainKind(chain, kinds, bySubject, called, indexed) {
  const parts = String(chain).split('.');
  let kind;
  const first = parts[0];
  if (parts.length === 1 && indexed) return kinds.get(first + '[]');
  if (kinds.has(first)) kind = kinds.get(first);
  else if (first === 'player') kind = 'player';
  else if (bySubject.has(first)) kind = first;
  if (kind === undefined) return undefined;
  for (let i = 1; i < parts.length; i += 1) {
    const word = parts[i];
    if (i === 1 && parts.length >= 2 && bySubject.has(first) && !kinds.has(first) && first !== 'player') {
      // `ui.button(…)`: a whole-game word that makes an object of its subject (the kit's `create_*`).
      const entry = (bySubject.get(first) || []).find((w) => w.name === word);
      if (entry && entry.native.startsWith('create_') && called) return first;
      if (entry) return suffixKind(word, bySubject);
      continue; // `troop.player`: a kit thing of that kind
    }
    const next = suffixKind(word, bySubject);
    if (next === undefined) return i === parts.length - 1 ? undefined : kind;
    kind = next;
  }
  return kind;
}

/// The subjects whose words apply after `<kind>.`: the player is one object (body, troop, party).
function subjectsOf(kind) {
  if (kind === 'player') return ['agent', 'troop', 'party', 'player'];
  return [kind];
}

/// Markdown for one word: the path to write, what it does in Turkish (the kit's own notes), the Native op.
function coreMarkdown(word) {
  const lines = ['```uw', word.path.replace(/\{([^}]*)\}/g, '$1'), '```'];
  if (word.note) lines.push(word.note);
  if (word.long) lines.push('', word.long);
  for (const trap of word.traps || []) lines.push('', '> **Kit tuzağı:** ' + String(trap).replace(/\s*\n+\s*/g, ' '));
  const uses = { value: 'okunur', set: 'yazılır (`=`)', condition: 'koşul', action: 'eylem', std: 'standart kütüphane (UW ile yazılı)' };
  const kinds = word.uses.map((u) => uses[u] || u).join(', ');
  const tail = [];
  if (kinds) tail.push(kinds);
  if (word.native) tail.push('Native: `' + word.native + '`');
  if (tail.length) lines.push('', '*' + tail.join(' · ') + '*');
  return lines.join('\n');
}

/// What to offer after `chain.` on a line: the words of the chain's kind (or of a whole-game subject).
function completionsAfter(chain, kinds, bySubject) {
  const first = String(chain).split('.')[0];
  const isObject = kinds.has(first) || first === 'player' || String(chain).includes('.');
  const kind = chainKind(chain, kinds, bySubject, false, false) || (bySubject.has(first) ? first : undefined);
  if (kind === undefined) return [];
  const out = [];
  const seen = new Set();
  for (const subject of subjectsOf(kind)) {
    for (const word of bySubject.get(subject) || []) {
      // On an object, the words that work on one; on a bare subject word (`ui.`, `game.`), all of its words.
      if (isObject && !word.onObject && !word.uses.includes('std') && subject !== 'player') continue;
      const key = word.name + '/' + word.params.length;
      if (seen.has(key)) continue;
      seen.add(key);
      out.push(word);
    }
  }
  return out;
}

// ---------------------------------------------------------------------------
// uw koşucuları: çıktı tavanı + süre aşımı/kill + çıkış kodu/stderr denetimi.
// Bozuk ya da takılan bir `uw`, boş stdout ile "temiz" diye geçemez: her
// olağandışı durum reject olur; çağıranlar hatayı gösterir ve eski tanıları
// (check) olduğu gibi bırakır.
// ---------------------------------------------------------------------------

/// stdout için sert tavan (karakter): sözlük/check çıktıları bundan küçük
/// olmalı; aşan süreç öldürülür.
const MAX_CAPTURE_CHARS = 16 * 1024 * 1024;
/// stderr kuyruğu için saklanan üst sınır (hata mesajına gider).
const MAX_STDERR_CHARS = 8000;

function runUwCapture(command, args, options) {
  const opts = options || {};
  const timeoutMs = opts.timeoutMs || 30000;
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd: opts.cwd, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    let stdout = '';
    let stderr = '';
    let settled = false;
    const fail = (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      reject(error);
    };
    const timer = setTimeout(() => {
      try {
        child.kill('SIGKILL');
      } catch (e) {
        /* süreç zaten gitti */
      }
      const error = new Error(`uw zaman aşımına uğradı (${Math.round(timeoutMs / 1000)} sn)`);
      error.code = 'ETIMEDOUT';
      fail(error);
    }, timeoutMs);
    child.stdout.setEncoding('utf8');
    child.stdout.on('data', (chunk) => {
      stdout += chunk;
      if (stdout.length > MAX_CAPTURE_CHARS) {
        try {
          child.kill('SIGKILL');
        } catch (e) {
          /* süreç zaten gitti */
        }
        fail(new Error(`uw çıktısı sınırını aştı (${MAX_CAPTURE_CHARS} karakter)`));
      }
    });
    child.stderr.setEncoding('utf8');
    child.stderr.on('data', (chunk) => {
      stderr = (stderr + chunk).slice(-MAX_STDERR_CHARS);
    });
    child.on('error', fail);
    child.on('close', (code) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolve({ code, stdout, stderr });
    });
  });
}

function exitError(what, code, stderr) {
  const tail = String(stderr || '').trim();
  return new Error(`${what} başarısız (çıkış kodu ${code})${tail ? ': ' + tail : ''}`);
}

/// `uw check --json <folder>`: çözülünce stdout. Çıkış kodu 0 (temiz) ya da
/// 1 (tanılar stdout'ta) beklenir; özet satırı (`{"summary":...}`) yoksa ya
/// da kod başka türlü geldiyse reject — bozuk `uw` asla "temiz" sayılmaz.
function runCheck(command, folder) {
  return runUwCapture(command, ['check', '--json', folder], { timeoutMs: 120000 }).then(({ code, stdout, stderr }) => {
    if (code !== 0 && code !== 1) throw exitError('uw check', code, stderr);
    if (!/"summary"\s*:/.test(stdout)) {
      throw exitError('uw check (çıktıda özet satırı yok)', code, stderr);
    }
    return stdout;
  });
}

/// `uw words --json`: çözülünce kelimelerin stdout'u. Komut projenin klasöründe çalışır, böylece
/// CLI atlası klasörün üst klasörlerinde bulur.
function runWords(command, folder) {
  return runUwCapture(command, ['words', '--json'], { cwd: folder }).then(({ code, stdout, stderr }) => {
    if (code !== 0) throw exitError('uw words', code, stderr);
    return stdout;
  });
}

/// `uw explain --json <ad> <klasör>`: çözülünce stdout. Komut projenin klasöründe çalışır ve klasörü
/// de verir, böylece CLI projenin kendi `names.uw` dosyasını okur.
function runExplain(command, name, folder) {
  return runUwCapture(command, ['explain', '--json', name, folder], { cwd: folder }).then(({ code, stdout, stderr }) => {
    if (code !== 0) throw exitError('uw explain', code, stderr);
    return stdout;
  });
}

/// `uw words --core`: çözülünce stdout (dilin bütün kelimeleri, derleyicinin kendisinden).
function runCoreWords(command) {
  return runUwCapture(command, ['words', '--core'], {}).then(({ code, stdout, stderr }) => {
    if (code !== 0) throw exitError('uw words --core', code, stderr);
    return stdout;
  });
}

/// The core language's editor help: completion after `x.`, hover with the kit's Turkish notes. Everything
/// comes from `uw words --core`, so the editor knows exactly what the compiler knows.
/// Short bilingual notice shown once when the configured `uw` command cannot be found.
function missingUwMessage(command) {
  return `uw bulunamadı ("${command}"). uw'yu PATH'e ekleyin veya "uw.path" ayarını doldurun. / uw not found ("${command}"). Add uw to PATH or set "uw.path".`;
}

/// Whether `command` can be spawned. `uw --version` is a cheap probe; ENOENT/EACCES reject,
/// while a found-but-slow command is treated as available (the LSP start itself decides).
function commandExists(command) {
  return new Promise((resolve) => {
    let child;
    try {
      child = spawn(command, ['--version'], {
        windowsHide: true,
        stdio: 'ignore',
        env: Object.assign({}, process.env, { UW_NO_SELF_UPDATE: '1' }),
      });
    } catch (error) {
      resolve(false);
      return;
    }
    let settled = false;
    const finish = (ok) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      if (ok) {
        try {
          child.kill();
        } catch (error) {
          /* süreç zaten bitti */
        }
      }
      resolve(ok);
    };
    const timer = setTimeout(() => finish(true), 3000);
    child.once('error', () => finish(false));
    child.once('spawn', () => finish(true));
    child.once('exit', () => finish(true));
  });
}

/// Start `uw lsp` over stdio with vscode-languageclient. Returns the running client, or
/// `undefined` after a single short notice/fallback when the dependency, `uw` or the server is
/// missing; the declarative grammar/snippets stay active in every case.
async function startLanguageClient(vscode, context, command, notices) {
  let languageclient;
  try {
    languageclient = require('vscode-languageclient/node');
  } catch (error) {
    // The installed VSIX ships no node_modules: use the self-contained bundle packed in vendor/.
    try {
      languageclient = require(path.join(__dirname, 'vendor', 'languageclient.js'));
    } catch (bundleError) {
      notices.missingClient();
      return undefined;
    }
  }
  const { LanguageClient } = languageclient || {};
  if (typeof LanguageClient !== 'function') {
    notices.missingClient();
    return undefined;
  }
  if (!(await commandExists(command))) {
    notices.missingTool();
    return undefined;
  }
  const outputChannel = vscode.window.createOutputChannel('UW Language Server');
  const client = new LanguageClient(
    'uw-lsp',
    'UW Language Server',
    {
      command,
      args: ['lsp'],
      // vscode-languageclient appends `--stdio` when `transport: TransportKind.stdio` is
      // given for an executable, but `uw lsp` takes no flags: leaving transport unset uses
      // the same stdio pipes without the extra argument.
      options: {
        windowsHide: true,
        env: Object.assign({}, process.env, { UW_NO_SELF_UPDATE: '1' }),
      },
    },
    {
      documentSelector: [{ scheme: 'file', language: 'uw' }],
      outputChannel,
    },
  );
  // Failures are handled here (one short notice + CLI fallback); do not also let the
  // client library pop up its own English error dialog.
  if (typeof client.showNotificationMessage === 'function') {
    client.showNotificationMessage = () => {};
  }
  try {
    await client.start();
  } catch (error) {
    try {
      await client.stop();
    } catch (stopError) {
      /* başlatılamayan istemci zaten durdu */
    }
    outputChannel.appendLine(`uw lsp başlatılamadı: ${(error && error.message) || error}`);
    outputChannel.dispose();
    notices.lspFailed();
    return undefined;
  }
  context.subscriptions.push(outputChannel, {
    dispose: () => {
      void client.stop();
    },
  });
  return client;
}

function activateCore(vscode, context, commandFor) {
  let loaded;
  const vocabulary = () => {
    if (!loaded) {
      loaded = runCoreWords(commandFor())
        .then((text) => {
          const words = parseCoreWords(text);
          return { words, bySubject: indexBySubject(words) };
        })
        .catch(() => {
          // Başarısız sonuç önbelleğe yapışmaz: `uw` sonradan kurulursa/
          // PATH'e girerse bir sonraki hover/tamamlama yeniden dener.
          loaded = undefined;
          return { words: [], bySubject: new Map() };
        });
    }
    return loaded;
  };
  const isCore = (document) =>
    document && document.uri.scheme === 'file' && isCoreProject(projectFolder(document.uri.fsPath));

  const item = (word, range) => {
    const kind = word.uses.includes('action')
      ? vscode.CompletionItemKind.Method
      : word.uses.includes('condition')
        ? vscode.CompletionItemKind.EnumMember
        : word.uses.includes('std')
          ? vscode.CompletionItemKind.Function
          : vscode.CompletionItemKind.Property;
    const it = new vscode.CompletionItem(word.name, kind);
    if (word.params.length > 0) {
      const args = word.params.map((p, i) => '${' + (i + 1) + ':' + p + '}').join(', ');
      it.insertText = new vscode.SnippetString(word.name + '(' + args + ')');
    }
    it.detail = word.note || word.path;
    it.documentation = new vscode.MarkdownString(coreMarkdown(word));
    if (range) it.range = range;
    return it;
  };

  context.subscriptions.push(
    vscode.languages.registerCompletionItemProvider(
      'uw',
      {
        async provideCompletionItems(document, position) {
          if (!isCore(document)) return undefined;
          const { bySubject } = await vocabulary();
          const prefix = document.lineAt(position).text.slice(0, position.character);
          const kinds = documentKinds(document.getText(), bySubject);
          const dotted = /([A-Za-z_][\w.]*)\.(\w*)$/.exec(prefix);
          if (dotted) return completionsAfter(dotted[1], kinds, bySubject).map((word) => item(word));
          const out = CORE_KEYWORDS.map((k) => new vscode.CompletionItem(k, vscode.CompletionItemKind.Keyword));
          for (const subject of bySubject.keys()) {
            if (subject) out.push(new vscode.CompletionItem(subject, vscode.CompletionItemKind.Module));
          }
          for (const name of kinds.keys()) {
            if (!name.endsWith('[]')) {
              const it = new vscode.CompletionItem(name, vscode.CompletionItemKind.Variable);
              it.detail = kinds.get(name);
              out.push(it);
            }
          }
          for (const m of document.getText().matchAll(/\b(?:fn|var|let|const)\s+([A-Za-z_]\w*)/g)) {
            if (!kinds.has(m[1])) out.push(new vscode.CompletionItem(m[1], vscode.CompletionItemKind.Variable));
          }
          return out;
        },
      },
      '.',
    ),
    vscode.languages.registerHoverProvider('uw', {
      async provideHover(document, position) {
        if (!isCore(document)) return undefined;
        const range = document.getWordRangeAtPosition(position, WORD_PATTERN);
        if (!range) return undefined;
        const text = document.getText(range);
        // The part up to the hovered word: `player.agent.position` hovered on `agent` is `player.agent`.
        const at = position.character - range.start.character;
        const end = text.indexOf('.', at);
        const upto = end < 0 ? text : text.slice(0, end);
        const parts = upto.split('.');
        if (parts.length < 2) return undefined;
        const last = parts.pop();
        const chain = parts.join('.');
        const { bySubject } = await vocabulary();
        const kinds = documentKinds(document.getText(), bySubject);
        let found = completionsAfter(chain, kinds, bySubject).filter((w) => w.name === last);
        if (found.length === 0 && bySubject.has(parts[0])) found = bySubject.get(parts[0]).filter((w) => w.name === last);
        if (found.length === 0) return undefined;
        return new vscode.Hover(new vscode.MarkdownString(found.map(coreMarkdown).join('\n\n---\n\n')), range);
      },
    }),
  );
}

function activateCliFeatures(vscode, context, commandFor, notices) {
  const collection = vscode.languages.createDiagnosticCollection('uw');
  context.subscriptions.push(collection);
  activateCore(vscode, context, commandFor);

  const severities = {
    error: vscode.DiagnosticSeverity.Error,
    warning: vscode.DiagnosticSeverity.Warning,
    info: vscode.DiagnosticSeverity.Information,
    hint: vscode.DiagnosticSeverity.Hint,
  };
  // Sıra koruması: art arda iki kayıt, sırası ters biten `uw check` ile eski
  // tanıları yeni sanmasın — yalnız en son başlayan kontrol yazabilir.
  let checkSeq = 0;

  const check = async (document) => {
    if (!document || document.languageId !== 'uw' || document.uri.scheme !== 'file') return;
    const seq = ++checkSeq;
    const command = commandFor();
    let stdout;
    try {
      stdout = await runCheck(command, projectFolder(document.uri.fsPath));
      if (seq !== checkSeq) return; // daha yeni bir kontrol başladı
    } catch (error) {
      if (seq !== checkSeq) return;
      if (error && error.code === 'ENOENT') {
        notices.missingTool();
      } else {
        vscode.window.showWarningMessage(`uw check çalıştırılamadı: ${(error && error.message) || error}`);
      }
      return;
    }

    const byFile = new Map();
    for (const item of parseCheckOutput(stdout)) {
      const { start, end } = item.range;
      const diagnostic = new vscode.Diagnostic(
        new vscode.Range(start.line, start.character, end.line, end.character),
        item.message,
        severities[item.severity] || vscode.DiagnosticSeverity.Error,
      );
      diagnostic.source = SOURCE;
      if (item.code !== undefined) diagnostic.code = item.code;
      const list = byFile.get(item.file);
      if (list) list.push(diagnostic);
      else byFile.set(item.file, [diagnostic]);
    }

    collection.clear();
    for (const [file, list] of byFile) collection.set(vscode.Uri.file(file), list);
  };

  context.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument(check),
    vscode.workspace.onDidSaveTextDocument(check),
  );

  // T-104: otomatik tamamlama. `uw words --json` klasör başına bir kez çalışır (önbellek);
  // `names.uw`, `lib/` ya da `fns/` altındaki bir dosya kaydedilince liste tazelenir.
  const words = new Map();
  const completionKinds = {
    name: vscode.CompletionItemKind.Variable,
    word: vscode.CompletionItemKind.Function,
    field: vscode.CompletionItemKind.Field,
    keyword: vscode.CompletionItemKind.Keyword,
  };
  const wordsFor = (folder) => {
    if (!words.has(folder)) {
      const command = commandFor();
      // Başarısız sonuç önbelleğe kalıcı yazılmaz (uçuş sırasındaki tekilleme
      // sürer): sonraki çağrı yeniden dener, kurulan `uw` hemen tanınır.
      const pending = runWords(command, folder)
        .then(parseWords)
        .catch(() => {
          words.delete(folder);
          return [];
        });
      words.set(folder, pending);
    }
    return words.get(folder);
  };

  // T-110: üstüne gelince açıklama. `uw explain --json <ad> <klasör>` ad başına bir kez çalışır
  // (önbellek); CLI adı bilmiyorsa (yerel bir `fn` gibi) kelime önbelleğinin tek satırı gösterilir.
  const explanations = new Map();
  const explainFor = (folder, name) => {
    const key = folder + '\u0000' + name;
    if (!explanations.has(key)) {
      const command = commandFor();
      // Başarısız sonuç önbelleğe kalıcı yazılmaz: sonraki hover yeniden dener.
      const pending = runExplain(command, name, folder)
        .then(parseExplain)
        .catch(() => {
          explanations.delete(key);
          return undefined;
        });
      explanations.set(key, pending);
    }
    return explanations.get(key);
  };
  context.subscriptions.push(
    vscode.languages.registerHoverProvider('uw', {
      async provideHover(document, position) {
        if (!document || document.uri.scheme !== 'file') return undefined;
        if (isCoreProject(projectFolder(document.uri.fsPath))) return undefined; // the core hover answers
        const range = document.getWordRangeAtPosition(position, WORD_PATTERN);
        if (!range) return undefined;
        const name = document.getText(range);
        if (name === '') return undefined;
        const folder = projectFolder(document.uri.fsPath);
        let markdown = hoverMarkdown(await explainFor(folder, name));
        if (markdown === undefined) {
          const found = (await wordsFor(folder)).find((word) => word.label === name);
          if (!found) return undefined;
          markdown = hoverMarkdown({ name, kind: found.kind, native_id: '', text: found.detail });
        }
        if (markdown === undefined) return undefined;
        return new vscode.Hover(new vscode.MarkdownString(markdown), range);
      },
    }),
    vscode.languages.registerCompletionItemProvider('uw', {
      async provideCompletionItems(document) {
        const folder = projectFolder(document.uri.fsPath);
        if (isCoreProject(folder)) return undefined; // the core completion answers
        const found = await wordsFor(folder);
        return found.map((word) => {
          const item = new vscode.CompletionItem(
            word.label,
            completionKinds[word.kind] || vscode.CompletionItemKind.Text,
          );
          if (word.detail !== '') item.detail = word.detail;
          return item;
        });
      },
    }),
    vscode.workspace.onDidSaveTextDocument((document) => {
      if (!document || !document.uri || document.uri.scheme !== 'file') return;
      const file = document.uri.fsPath;
      const name = path.basename(file);
      const parent = path.basename(path.dirname(file));
      if (name === 'names.uw' || parent === 'lib' || parent === 'fns') {
        words.clear();
        explanations.clear();
      }
    }),
  );
}

/// The folder a command-palette command works on: the active `.uw` file's project, else the
/// first workspace folder, else the active file's folder (undefined: let `uw` use the cwd).
function commandFolder(vscode) {
  const active = vscode.window.activeTextEditor;
  const document = active && active.document;
  const file =
    document && document.uri && document.uri.scheme === 'file' && document.uri.fsPath ? document.uri.fsPath : '';
  if (file && document.languageId === 'uw') return projectFolder(file);
  const folders = vscode.workspace.workspaceFolders;
  if (folders && folders.length > 0 && folders[0].uri && folders[0].uri.fsPath) return folders[0].uri.fsPath;
  if (file) return projectFolder(file);
  return undefined;
}

/// Palette commands (`uw.checkProject`, `uw.fixImports`, `uw.build`): run the configured `uw`
/// binary and stream its stdout/stderr into the "UW" output channel. A missing binary gives the
/// same single short notice as the rest of the extension.
function registerUwCommands(vscode, context, commandFor, notices) {
  const channel = vscode.window.createOutputChannel('UW');
  context.subscriptions.push(channel);

  const run = (label, argsFor) => async () => {
    const command = commandFor();
    if (!(await commandExists(command))) {
      notices.missingTool();
      return;
    }
    const folder = commandFolder(vscode);
    const args = argsFor(folder);
    if (typeof channel.show === 'function') channel.show(true);
    channel.appendLine(`> ${label}: ${command} ${args.join(' ')}`);
    await new Promise((resolve) => {
      let child;
      try {
        child = spawn(command, args, {
          cwd: folder || process.cwd(),
          windowsHide: true,
          stdio: ['ignore', 'pipe', 'pipe'],
          env: Object.assign({}, process.env, { UW_NO_SELF_UPDATE: '1' }),
        });
      } catch (error) {
        channel.appendLine(`uw çalıştırılamadı: ${(error && error.message) || error}`);
        resolve();
        return;
      }
      let settled = false;
      const finish = () => {
        if (settled) return;
        settled = true;
        resolve();
      };
      child.stdout.setEncoding('utf8');
      child.stdout.on('data', (chunk) => channel.append(chunk));
      child.stderr.setEncoding('utf8');
      child.stderr.on('data', (chunk) => channel.append(chunk));
      child.on('error', (error) => {
        if (error && error.code === 'ENOENT') notices.missingTool();
        else channel.appendLine(`uw çalıştırılamadı: ${(error && error.message) || error}`);
        finish();
      });
      child.on('close', (code) => {
        channel.appendLine(`[${label} çıkış kodu ${code === null ? '?' : code}]`);
        finish();
      });
    });
  };

  const withFolder = (prefix) => (folder) => (folder ? [...prefix, folder] : prefix);
  context.subscriptions.push(
    vscode.commands.registerCommand('uw.checkProject', run('check', withFolder(['check']))),
    vscode.commands.registerCommand(
      'uw.fixImports',
      run('fix imports', withFolder(['fix', 'imports', '--write'])),
    ),
    vscode.commands.registerCommand('uw.build', run('build', withFolder(['build']))),
  );
}

async function activate(context) {
  const vscode = require('vscode');
  const commandFor = () => {
    const configured = vscode.workspace.getConfiguration('uw').get('path', DEFAULT_COMMAND);
    return configured || DEFAULT_COMMAND;
  };
  let missingToolNotified = false;
  let missingClientNotified = false;
  let lspFailedNotified = false;
  const notices = {
    missingTool() {
      if (missingToolNotified) return;
      missingToolNotified = true;
      void vscode.window.showInformationMessage(missingUwMessage(commandFor()));
    },
    missingClient() {
      if (missingClientNotified) return;
      missingClientNotified = true;
      void vscode.window.showInformationMessage(
        'UW LSP istemcisi yüklenemedi (vscode-languageclient yok); temel özellikler çalışıyor. / UW LSP client unavailable (vscode-languageclient missing); basic features still work.',
      );
    },
    lspFailed() {
      if (lspFailedNotified) return;
      lspFailedNotified = true;
      void vscode.window.showInformationMessage(
        'uw lsp başlatılamadı; temel özellikler çalışıyor. / Could not start uw lsp; basic features still work.',
      );
    },
  };
  registerUwCommands(vscode, context, commandFor, notices);
  const lspEnabled = vscode.workspace.getConfiguration('uw').get('lsp.enabled', true) !== false;
  let client;
  if (lspEnabled) {
    client = await startLanguageClient(vscode, context, commandFor(), notices);
  }
  if (!client) {
    // No LSP: keep the older one-shot CLI helpers (and the declarative highlighting,
    // which never depends on a process). If `uw` is missing they simply return nothing.
    activateCliFeatures(vscode, context, commandFor, notices);
  }
}

function deactivate() {}

module.exports = {
  activate,
  deactivate,
  missingUwMessage,
  commandExists,
  parseCheckOutput,
  parseWords,
  parseExplain,
  hoverMarkdown,
  WORD_PATTERN,
  parseCoreWords,
  indexBySubject,
  documentKinds,
  chainKind,
  completionsAfter,
  coreMarkdown,
  isCoreProject,
  projectFolder,
  commandFolder,
  registerUwCommands,
};
