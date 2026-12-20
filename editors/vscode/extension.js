'use strict';

// T-101: `.uw` dosyaları açılınca ve kaydedilince `uw check --json <klasör>` çalışır, çıktısındaki her
// hata kırmızı dalgalı çizgi ve Problems panelinde görünür. Düz CommonJS'tir: npm paketi gerekmez ve
// `vscode` yalnızca `activate` içinde çağrılır, böylece bu dosya `node` ile de yüklenebilir
// (editors/vscode/test/parse.test.js).

const { spawn } = require('child_process');
const fs = require('fs');
const os = require('os');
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
    const child = spawn(command, args, {
      cwd: opts.cwd,
      windowsHide: true,
      stdio: ['ignore', 'pipe', 'pipe'],
      env: Object.assign({}, process.env, { UW_NO_SELF_UPDATE: '1' }),
    });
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
/// Short bilingual warning shown once when the configured `uw` command cannot be found on PATH or
/// in the workspace build outputs.
function missingUwMessage(command) {
  return `uw bulunamadı ("${command}"). uw'yu PATH'e ekleyin, çalışma alanında derleyin (target/debug/uw) veya "uw.path" ayarını doldurun. / uw not found ("${command}"). Add uw to PATH, build it in the workspace (target/debug/uw) or set "uw.path".`;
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

// ---------------------------------------------------------------------------
// `uw.path` resolution: configured path, PATH, then workspace build outputs.
// ---------------------------------------------------------------------------

/// Expand `%VAR%` and a leading `~` in a configured `uw.path` value.
function expandConfiguredPath(raw, env = process.env, homedir = os.homedir()) {
  let value = String(raw == null ? '' : raw).trim();
  if (value === '') return DEFAULT_COMMAND;
  value = value.replace(/%([^%]+)%/g, (whole, name) => {
    if (env[name] !== undefined) return env[name];
    const upper = name.toUpperCase();
    for (const key of Object.keys(env)) {
      if (key.toUpperCase() === upper && env[key] !== undefined) return env[key];
    }
    return whole;
  });
  if (value === '~' || value.startsWith('~/') || value.startsWith('~\\')) {
    // `~\bin\uw.exe` is written with Windows separators, whatever system reads it.
    const rest = value.startsWith('~\\') ? value.slice(2).split('\\') : [value.slice(2)];
    value = rest.join('') === '' ? homedir : path.join(homedir, ...rest);
  }
  return value;
}

/// The `uw.path` setting (trimmed), defaulting to `uw`.
function configuredUwPath(vscode) {
  try {
    const configured = vscode.workspace.getConfiguration('uw').get('path', DEFAULT_COMMAND);
    if (typeof configured === 'string' && configured.trim() !== '') return configured.trim();
  } catch (error) {
    /* configuration unavailable: keep the default */
  }
  return DEFAULT_COMMAND;
}

/// Workspace folders as file-system paths.
function workspaceRootPaths(vscode) {
  const roots = [];
  const folders = (vscode.workspace && vscode.workspace.workspaceFolders) || [];
  for (const folder of folders) {
    const fsPath = folder && folder.uri && folder.uri.fsPath;
    if (typeof fsPath === 'string' && fsPath !== '') roots.push(fsPath);
  }
  const legacy = vscode.workspace && vscode.workspace.rootPath;
  if (typeof legacy === 'string' && legacy !== '' && !roots.includes(legacy)) roots.push(legacy);
  return roots;
}

function isPathLikeCommand(command) {
  return path.isAbsolute(command) || command.includes('/') || command.includes('\\');
}

/// Workspace build outputs tried when the default `uw` is not on PATH, in order:
/// `target/debug/uw(.exe)`, `target/release/uw(.exe)`, then `uw(.exe)` and `bin/uw(.exe)` at the root.
function workspaceUwCandidates(vscode, platform = process.platform) {
  const names = platform === 'win32' ? ['uw.exe', 'uw'] : ['uw'];
  const out = [];
  for (const root of workspaceRootPaths(vscode)) {
    for (const base of [['target', 'debug'], ['target', 'release']]) {
      for (const name of names) out.push(path.join(root, ...base, name));
    }
    for (const name of names) out.push(path.join(root, name));
    for (const name of names) out.push(path.join(root, 'bin', name));
  }
  return out;
}

function fileExists(file) {
  try {
    return fs.statSync(file).isFile();
  } catch (error) {
    return false;
  }
}

/// Resolve the `uw` command. An explicit `uw.path` wins; the default `uw` is looked up on PATH
/// first and then in the workspace's build outputs. A relative configured path is resolved against
/// the first workspace folder (or the cwd). `source` is one of `configured`, `path`,
/// `workspace` or `missing`.
async function resolveUwCommand(vscode, options = {}) {
  const platform = options.platform || process.platform;
  const exists = options.commandExists || commandExists;
  const isFile = options.fileExists || fileExists;
  const raw = options.configured !== undefined ? options.configured : configuredUwPath(vscode);
  let command = expandConfiguredPath(raw);
  const configured = String(raw == null ? '' : raw).trim();
  const defaultPath = configured === '' || command === DEFAULT_COMMAND;
  // `C:\Tools\uw.exe` is a full path too when the settings are read on Linux.
  if (isPathLikeCommand(command) && !path.isAbsolute(command) && !path.win32.isAbsolute(command)) {
    const root = workspaceRootPaths(vscode)[0] || process.cwd();
    command = path.resolve(root, command);
  }
  if (await exists(command)) {
    if (!defaultPath || isPathLikeCommand(command)) return { command, source: 'configured' };
    return { command, source: 'path' };
  }
  if (defaultPath) {
    for (const candidate of workspaceUwCandidates(vscode, platform)) {
      if (isFile(candidate) && (await exists(candidate))) {
        return { command: candidate, source: 'workspace' };
      }
    }
  }
  return { command, source: 'missing' };
}

// ---------------------------------------------------------------------------
// Status bar: build status and diagnostic counts.
// ---------------------------------------------------------------------------

/// Plain Turkish status-bar text/tooltip for the current state.
function renderStatus(state) {
  const s = Object.assign(
    { build: 'idle', check: 'idle', errors: null, warnings: 0, lsp: 'off', missingTool: false, command: '' },
    state || {},
  );
  const buildLabels = { idle: 'hazır', running: 'derleniyor…', ok: 'derlendi', failed: 'başarısız' };
  const lspLabels = { off: 'kapalı', running: 'çalışıyor', failed: 'başlatılamadı', missing: 'uw bulunamadı' };
  let text;
  if (s.missingTool) {
    text = '$(warning) UW: uw bulunamadı';
  } else {
    let prefix = '';
    let label = 'UW';
    if (s.build === 'running') {
      prefix = '$(sync~spin) ';
      label = 'UW: derleniyor…';
    } else if (s.build === 'ok') {
      prefix = '$(check) ';
      label = 'UW: derlendi';
    } else if (s.build === 'failed') {
      prefix = '$(error) ';
      label = 'UW: derleme başarısız';
    } else if (s.check === 'running') {
      prefix = '$(sync~spin) ';
      label = 'UW: denetleniyor…';
    } else if (s.errors !== null) {
      prefix = s.errors > 0 ? '$(error) ' : '$(check) ';
      label = 'UW';
    }
    let counts = '';
    if (s.errors !== null) {
      counts = `${s.errors} hata`;
      if (s.warnings > 0) counts += `, ${s.warnings} uyarı`;
    }
    text = prefix + label + (counts ? (label === 'UW' ? `: ${counts}` : ` · ${counts}`) : '');
  }
  const lspShown = s.missingTool ? 'missing' : s.lsp;
  const lines = [`UW dil sunucusu: ${lspLabels[lspShown] || lspShown}`];
  lines.push(`Derleme: ${buildLabels[s.build] || s.build}`);
  if (s.check === 'running') lines.push('Denetim: sürüyor…');
  if (s.errors !== null) lines.push(`Sorunlar: ${s.errors} hata, ${s.warnings} uyarı`);
  if (s.command) lines.push(`Komut: ${s.command}`);
  if (s.missingTool) {
    lines.push("uw bulunamadı. PATH'e ekleyin, çalışma alanında derleyin (target/debug/uw) ya da uw.path ayarını doldurun.");
  } else {
    lines.push('Tıkla: projeyi denetle');
  }
  return { text, tooltip: lines.join('\n') };
}

/// Create the UW status bar item (clicking runs `uw.checkProject`) with a small mutable controller.
function createStatusBar(vscode, context) {
  const state = {
    build: 'idle',
    check: 'idle',
    errors: null,
    warnings: 0,
    lsp: 'off',
    missingTool: false,
    command: '',
  };
  let item = null;
  if (vscode.window && typeof vscode.window.createStatusBarItem === 'function') {
    const alignment =
      vscode.StatusBarAlignment && vscode.StatusBarAlignment.Left !== undefined ? vscode.StatusBarAlignment.Left : 1;
    item = vscode.window.createStatusBarItem(alignment, 100);
    if (item) {
      item.name = 'UW';
      item.command = 'uw.checkProject';
      if (context && Array.isArray(context.subscriptions)) context.subscriptions.push(item);
    }
  }
  const controller = {
    state,
    item,
    refresh() {
      if (!item) return;
      const view = renderStatus(state);
      item.text = view.text;
      item.tooltip = view.tooltip;
    },
    update(patch) {
      Object.assign(state, patch || {});
      this.refresh();
    },
    setBuild(build) {
      state.build = build;
      this.refresh();
    },
    setCheck(check) {
      state.check = check;
      this.refresh();
    },
    setCounts(errors, warnings) {
      state.errors = Number.isFinite(errors) ? Math.max(0, Math.trunc(errors)) : null;
      state.warnings = Number.isFinite(warnings) ? Math.max(0, Math.trunc(warnings)) : 0;
      this.refresh();
    },
    setLsp(lsp) {
      state.lsp = lsp;
      this.refresh();
    },
    setMissingTool(missing, command) {
      state.missingTool = Boolean(missing);
      if (state.missingTool) state.lsp = 'missing';
      else if (state.lsp === 'missing') state.lsp = 'off';
      if (typeof command === 'string' && command !== '') state.command = command;
      this.refresh();
    },
    setCommand(command) {
      state.command = command || '';
      this.refresh();
    },
    text() {
      return renderStatus(state).text;
    },
  };
  controller.refresh();
  if (item && typeof item.show === 'function') item.show();
  return controller;
}

/// Count `uw` error/warning diagnostics across every URI VS Code knows (LSP push diagnostics or the
/// fallback CLI collection). Returns null when the API is unavailable.
function countVscodeDiagnostics(vscode) {
  if (!vscode.languages || typeof vscode.languages.getDiagnostics !== 'function') return null;
  const sev = vscode.DiagnosticSeverity || {};
  const error = sev.Error !== undefined ? sev.Error : 0;
  const warning = sev.Warning !== undefined ? sev.Warning : 1;
  let errors = 0;
  let warnings = 0;
  const all = vscode.languages.getDiagnostics() || [];
  for (const entry of all) {
    const list = Array.isArray(entry) ? entry[1] : entry;
    if (!Array.isArray(list)) continue;
    for (const diagnostic of list) {
      if (!diagnostic) continue;
      const source = diagnostic.source == null ? 'uw' : String(diagnostic.source);
      if (source !== 'uw' && !source.startsWith('uw-')) continue;
      if (diagnostic.severity === error) errors += 1;
      else if (diagnostic.severity === warning) warnings += 1;
    }
  }
  return { errors, warnings };
}

/// Keep the status bar's error/warning counts in sync with VS Code's diagnostics (the LSP client's
/// push diagnostics and the fallback CLI collection both fire `onDidChangeDiagnostics`).
function watchDiagnosticCounts(vscode, status, context) {
  if (!status) return;
  if (!vscode.languages || typeof vscode.languages.onDidChangeDiagnostics !== 'function') return;
  const refresh = () => {
    const counts = countVscodeDiagnostics(vscode);
    if (counts) status.setCounts(counts.errors, counts.warnings);
  };
  const disposable = vscode.languages.onDidChangeDiagnostics(refresh);
  if (disposable && context && Array.isArray(context.subscriptions)) context.subscriptions.push(disposable);
}

// ---------------------------------------------------------------------------
// LSP client options and feature coverage.
// ---------------------------------------------------------------------------

/// Capabilities `uw lsp` advertises in `initialize` (`crates/uw_cli/src/lsp.rs`); the extension
/// relies on every one of them.
const LSP_SERVER_CAPABILITIES = [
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

/// Client options shared by the extension and its tests. vscode-languageclient registers every
/// feature the server advertises (completion, hover, signature help, definition, references,
/// rename, code actions, document + workspace symbols, semantic tokens, push diagnostics) from
/// `initialize`; these options add the UW document selector, the `uw` diagnostics collection and
/// trusted markdown rendering for hover/completion docs.
function languageClientOptions(outputChannel) {
  return {
    documentSelector: [{ scheme: 'file', language: 'uw' }],
    outputChannel,
    diagnosticCollectionName: 'uw',
    markdown: { isTrusted: true },
  };
}

/// Start `uw lsp` over stdio with vscode-languageclient. Returns the running client, or
/// `undefined` after a single short notice/fallback when the dependency, `uw` or the server is
/// missing; the declarative grammar/snippets stay active in every case.
async function startLanguageClient(vscode, context, command, notices, status) {
  let languageclient;
  try {
    languageclient = require('vscode-languageclient/node');
  } catch (error) {
    // The installed VSIX ships no node_modules: use the self-contained bundle packed in vendor/.
    try {
      languageclient = require(path.join(__dirname, 'vendor', 'languageclient.js'));
    } catch (bundleError) {
      if (status) status.setLsp('failed');
      notices.missingClient();
      return undefined;
    }
  }
  const { LanguageClient } = languageclient || {};
  if (typeof LanguageClient !== 'function') {
    if (status) status.setLsp('failed');
    notices.missingClient();
    return undefined;
  }
  if (!(await commandExists(command))) {
    if (status) status.setMissingTool(true, command);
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
    languageClientOptions(outputChannel),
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
    if (status) status.setLsp('failed');
    notices.lspFailed();
    return undefined;
  }
  if (status) {
    status.setMissingTool(false, command);
    status.setCommand(command);
    status.setLsp('running');
  }
  if (typeof client.onDidChangeState === 'function') {
    try {
      const stopped = languageclient.State && languageclient.State.Stopped;
      const stateSubscription = client.onDidChangeState((event) => {
        if (event && stopped !== undefined && event.newState === stopped && status) status.setLsp('off');
      });
      if (stateSubscription) context.subscriptions.push(stateSubscription);
    } catch (stateError) {
      /* optional status hook: never let it fail activation */
    }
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

function activateCliFeatures(vscode, context, commandFor, notices, status) {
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
        if (status) status.setMissingTool(true, command);
        notices.missingTool();
      } else {
        vscode.window.showWarningMessage(`uw check çalıştırılamadı: ${(error && error.message) || error}`);
      }
      return;
    }

    const parsed = parseCheckOutput(stdout);
    const byFile = new Map();
    let errors = 0;
    let warnings = 0;
    for (const item of parsed) {
      const { start, end } = item.range;
      const diagnostic = new vscode.Diagnostic(
        new vscode.Range(start.line, start.character, end.line, end.character),
        item.message,
        severities[item.severity] || vscode.DiagnosticSeverity.Error,
      );
      diagnostic.source = SOURCE;
      if (item.code !== undefined) diagnostic.code = item.code;
      if (item.severity === 'warning') warnings += 1;
      else if (item.severity === 'error' || !item.severity) errors += 1;
      const list = byFile.get(item.file);
      if (list) list.push(diagnostic);
      else byFile.set(item.file, [diagnostic]);
    }

    collection.clear();
    for (const [file, list] of byFile) collection.set(vscode.Uri.file(file), list);
    if (status) status.setCounts(errors, warnings);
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

/// Palette commands. `build`, `fixImports`, `log` and `report` stream the `uw` CLI output into
/// the "UW" channel; `checkProject` runs `uw check --json`, prints one readable line per
/// diagnostic plus the summary and updates the status bar's error/warning counts.
const COMMAND_SPECS = [
  { id: 'uw.checkProject', title: 'UW: Projeyi denetle', kind: 'check', label: 'check' },
  {
    id: 'uw.fixImports',
    title: 'UW: İçe aktarmaları düzelt',
    kind: 'stream',
    label: 'fix imports',
    args: ['fix', 'imports', '--write'],
  },
  { id: 'uw.build', title: 'UW: Derle', kind: 'build', label: 'build', args: ['build'] },
  { id: 'uw.log', title: 'UW: Oyun günlüğü', kind: 'stream', label: 'log', args: ['log'] },
  { id: 'uw.report', title: 'UW: Rapor', kind: 'stream', label: 'report', args: ['report'] },
];

/// Last `{"summary":{"errors":N,"warnings":M}}` line of `uw check --json`, or undefined.
function parseCheckSummary(text) {
  let summary;
  for (const raw of String(text == null ? '' : text).split(/\r?\n/)) {
    const line = raw.trim();
    if (line === '') continue;
    let item;
    try {
      item = JSON.parse(line);
    } catch (e) {
      continue;
    }
    if (item && typeof item === 'object' && item.summary && typeof item.summary === 'object') {
      const errors = item.summary.errors;
      const warnings = item.summary.warnings;
      if (typeof errors === 'number' && typeof warnings === 'number') summary = { errors, warnings };
    }
  }
  return summary;
}

/// One output-channel line for a parsed diagnostic: `file:line:col: severity [code]: message`.
function formatDiagnosticLine(diag) {
  const severity = diag.severity || 'error';
  const code = diag.code ? ` [${diag.code}]` : '';
  const start = diag.range.start;
  const message = String(diag.message || '').replace(/\s*\r?\n+\s*/g, ' ');
  return `${diag.file}:${start.line + 1}:${start.character + 1}: ${severity}${code}: ${message}`;
}

/// Palette commands: run the resolved `uw` binary (configured `uw.path`, PATH, workspace build)
/// and show output/errors in the "UW" output channel plus a warning on failure. A missing binary
/// gives the same single short warning as the rest of the extension.
function registerUwCommands(vscode, context, commandFor, notices, status, runtime) {
  const channel = vscode.window.createOutputChannel('UW');
  context.subscriptions.push(channel);
  const rt = Object.assign(
    { spawn, commandExists, fileExists, capture: runUwCapture, platform: process.platform },
    runtime || {},
  );
  const showWarning = (message) => {
    if (typeof vscode.window.showWarningMessage === 'function') void vscode.window.showWarningMessage(message);
  };
  const resolveForRun = async () => {
    const resolved = await resolveUwCommand(vscode, {
      configured: commandFor(),
      commandExists: rt.commandExists,
      fileExists: rt.fileExists,
      platform: rt.platform,
    });
    if (resolved.source === 'missing') {
      if (status) status.setMissingTool(true, resolved.command);
      notices.missingTool();
      return undefined;
    }
    if (status) {
      status.setMissingTool(false, resolved.command);
      status.setCommand(resolved.command);
    }
    return resolved.command;
  };
  const withFolder = (prefix) => (folder) => (folder ? [...prefix, folder] : prefix);

  const stream = (spec) => async () => {
    const command = await resolveForRun();
    if (!command) return;
    const folder = commandFolder(vscode);
    const args = withFolder(spec.args)(folder);
    if (typeof channel.show === 'function') channel.show(true);
    channel.appendLine(`> ${spec.label}: ${command} ${args.join(' ')}`);
    if (spec.kind === 'build' && status) status.setBuild('running');
    await new Promise((resolve) => {
      let child;
      try {
        child = rt.spawn(command, args, {
          cwd: folder || process.cwd(),
          windowsHide: true,
          stdio: ['ignore', 'pipe', 'pipe'],
          env: Object.assign({}, process.env, { UW_NO_SELF_UPDATE: '1' }),
        });
      } catch (error) {
        channel.appendLine(`uw çalıştırılamadı: ${(error && error.message) || error}`);
        showWarning(`uw ${spec.label} çalıştırılamadı: ${(error && error.message) || error}`);
        if (spec.kind === 'build' && status) status.setBuild('failed');
        resolve();
        return;
      }
      let settled = false;
      const finish = () => {
        if (settled) return;
        settled = true;
        resolve();
      };
      if (child.stdout) {
        child.stdout.setEncoding('utf8');
        child.stdout.on('data', (chunk) => channel.append(chunk));
      }
      if (child.stderr) {
        child.stderr.setEncoding('utf8');
        child.stderr.on('data', (chunk) => channel.append(chunk));
      }
      child.on('error', (error) => {
        if (error && error.code === 'ENOENT') {
          if (status) status.setMissingTool(true, command);
          notices.missingTool();
        } else {
          channel.appendLine(`uw çalıştırılamadı: ${(error && error.message) || error}`);
          showWarning(`uw ${spec.label} çalıştırılamadı: ${(error && error.message) || error}`);
        }
        if (spec.kind === 'build' && status) status.setBuild('failed');
        finish();
      });
      child.on('close', (code) => {
        if (settled) return; // an error was already reported
        channel.appendLine(`[${spec.label} çıkış kodu ${code === null ? '?' : code}]`);
        if (spec.kind === 'build' && status) status.setBuild(code === 0 ? 'ok' : 'failed');
        if (code !== 0) {
          showWarning(
            `uw ${spec.label} başarısız (çıkış kodu ${code === null ? '?' : code}). Ayrıntılar "UW" çıktı kanalında.`,
          );
        }
        finish();
      });
    });
  };

  const check = async () => {
    const command = await resolveForRun();
    if (!command) return;
    const folder = commandFolder(vscode);
    const args = withFolder(['check', '--json'])(folder);
    if (typeof channel.show === 'function') channel.show(true);
    channel.appendLine(`> check: ${command} ${args.join(' ')}`);
    if (status) status.setCheck('running');
    let result;
    try {
      result = await rt.capture(command, args, { cwd: folder || process.cwd(), timeoutMs: 120000 });
    } catch (error) {
      if (status) status.setCheck('idle');
      if (error && error.code === 'ENOENT') {
        if (status) status.setMissingTool(true, command);
        notices.missingTool();
      } else {
        channel.appendLine(`uw check çalıştırılamadı: ${(error && error.message) || error}`);
        showWarning(`uw check çalıştırılamadı: ${(error && error.message) || error}`);
      }
      return;
    }
    const { code, stdout, stderr } = result;
    const diagnostics = parseCheckOutput(stdout);
    for (const diagnostic of diagnostics) channel.appendLine(formatDiagnosticLine(diagnostic));
    const summary = parseCheckSummary(stdout);
    if (summary) {
      channel.appendLine(`özet: ${summary.errors} hata, ${summary.warnings} uyarı`);
      if (status) status.setCounts(summary.errors, summary.warnings);
    } else if (typeof stdout === 'string' && stdout.trim() !== '') {
      channel.appendLine(stdout.trimEnd());
    }
    if (typeof stderr === 'string' && stderr.trim() !== '') channel.appendLine(stderr.trimEnd());
    channel.appendLine(`[check çıkış kodu ${code === null ? '?' : code}]`);
    if (status) status.setCheck('idle');
    if (code !== 0) {
      const problems = summary ? summary.errors + summary.warnings : diagnostics.length;
      showWarning(
        problems > 0
          ? `uw check: ${problems} sorun bulundu. Ayrıntılar "UW" çıktı kanalında.`
          : `uw check başarısız (çıkış kodu ${code === null ? '?' : code}). Ayrıntılar "UW" çıktı kanalında.`,
      );
    }
  };

  for (const spec of COMMAND_SPECS) {
    const handler = spec.kind === 'check' ? check : stream(spec);
    context.subscriptions.push(vscode.commands.registerCommand(spec.id, handler));
  }
}

async function activate(context) {
  const vscode = require('vscode');
  let resolvedCommand = expandConfiguredPath(configuredUwPath(vscode));
  const commandFor = () => resolvedCommand;
  let missingToolNotified = false;
  let missingClientNotified = false;
  let lspFailedNotified = false;
  const notices = {
    missingTool() {
      if (missingToolNotified) return;
      missingToolNotified = true;
      const show =
        typeof vscode.window.showWarningMessage === 'function'
          ? vscode.window.showWarningMessage
          : vscode.window.showInformationMessage;
      void show.call(vscode.window, missingUwMessage(commandFor()));
    },
    missingClient() {
      if (missingClientNotified) return;
      missingClientNotified = true;
      if (typeof vscode.window.showWarningMessage === 'function') {
        void vscode.window.showWarningMessage(
          'UW LSP istemcisi yüklenemedi (vscode-languageclient yok); temel özellikler çalışıyor.',
        );
      } else {
        void vscode.window.showInformationMessage(
          'UW LSP istemcisi yüklenemedi (vscode-languageclient yok); temel özellikler çalışıyor. / UW LSP client unavailable (vscode-languageclient missing); basic features still work.',
        );
      }
    },
    lspFailed() {
      if (lspFailedNotified) return;
      lspFailedNotified = true;
      if (typeof vscode.window.showWarningMessage === 'function') {
        void vscode.window.showWarningMessage('uw lsp başlatılamadı; temel özellikler çalışıyor.');
      } else {
        void vscode.window.showInformationMessage(
          'uw lsp başlatılamadı; temel özellikler çalışıyor. / Could not start uw lsp; basic features still work.',
        );
      }
    },
  };
  const status = createStatusBar(vscode, context);
  registerUwCommands(vscode, context, commandFor, notices, status);
  watchDiagnosticCounts(vscode, status, context);
  const refreshCommand = async () => {
    const resolved = await resolveUwCommand(vscode, { commandExists, fileExists });
    resolvedCommand = resolved.command;
    status.setCommand(resolved.command);
    if (resolved.source === 'missing') {
      status.setMissingTool(true, resolved.command);
      notices.missingTool();
    } else {
      status.setMissingTool(false, resolved.command);
    }
    return resolved;
  };
  if (typeof vscode.workspace.onDidChangeConfiguration === 'function') {
    const subscription = vscode.workspace.onDidChangeConfiguration((event) => {
      if (!event || typeof event.affectsConfiguration !== 'function' || event.affectsConfiguration('uw.path')) {
        void refreshCommand();
      }
    });
    if (subscription && Array.isArray(context.subscriptions)) context.subscriptions.push(subscription);
  }
  const initial = await refreshCommand();
  const lspEnabled = vscode.workspace.getConfiguration('uw').get('lsp.enabled', true) !== false;
  let client;
  if (lspEnabled) {
    if (initial.source === 'missing') notices.missingTool();
    else client = await startLanguageClient(vscode, context, commandFor(), notices, status);
  } else {
    status.setLsp('off');
  }
  if (!client) {
    // No LSP: keep the older one-shot CLI helpers (and the declarative highlighting,
    // which never depends on a process). If `uw` is missing they simply return nothing.
    activateCliFeatures(vscode, context, commandFor, notices, status);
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
  expandConfiguredPath,
  configuredUwPath,
  workspaceRootPaths,
  workspaceUwCandidates,
  resolveUwCommand,
  renderStatus,
  createStatusBar,
  countVscodeDiagnostics,
  watchDiagnosticCounts,
  LSP_SERVER_CAPABILITIES,
  languageClientOptions,
  COMMAND_SPECS,
  parseCheckSummary,
  formatDiagnosticLine,
};
