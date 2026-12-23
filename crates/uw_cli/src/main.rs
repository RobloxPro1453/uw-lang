//! The `uw` command line tool.

mod anlam;
mod assets;
mod base;
mod build;
mod core_build;
mod core_build_map_preset;
mod core_build_empty;
mod core_build_hardwired;
mod core_build_native_empty;
mod core_build_scenes;
mod core_build_sounds;
mod debug_counters;
mod deps;
mod check;
mod lsp;
mod kept;
mod legacy_conv;
mod compare;
mod corpus;
mod patchload;
mod report;
mod play;
mod source;
mod sim;
mod tried;
mod tries;
mod why;
mod coverage;
mod decompile;
mod view;
mod readable;
mod easy;
mod effects;
mod embedded_meta;
mod examples;
mod explain;
mod extras;
mod fields;
mod flow_json;
mod roundtrip;
mod graph;
mod graph_export;
mod impact;
mod install_editor;
mod log;
mod native_guard;
mod model;
mod new;
mod build_project;
mod rename;
mod find;
mod fix;
mod self_update;
mod setup;
mod tr;
mod tui;
mod uw_names;
mod whereis;
mod add;
mod traps;
mod words;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const QUICK_HELP: &str = "\
UW — Mount & Blade: Warband 1.174 modlama dili ve derleyicisi

Kullanım:
  uw <komut> [seçenekler]

Temel Komutlar:
  uw studio [klasör]        UW Studio masaüstü arayüzünü açar
  uw create <mod-adı>       Yeni UW mod projesi oluşturur
  uw check [klasör]         Modu derlemeden hata kontrolünden geçirir
  uw build [klasör]         Modu derler ve Warband/Modules içine kurar (--verbose ile ayrıntılı)
  uw decompile <mod>        Derlenmiş Warband modunu .uw koduna çevirir
  uw new <mod-adı>          Oyunun tamamını değiştirilebilir .uw metni olarak açar (yalnız oyun yeter)
  uw compare <mod> [mod]    Bir modun oyunda neyi değiştirdiğini (ya da iki modun farkını) gösterir
  uw play [klasör]          Modu oyunu açmadan terminalde oynatır (menü, konuşma, günler)
  uw test [klasör]          Robot modu oynar, bozulan yeri dosya ve satırıyla söyler
  uw balance [klasör]       Asker, eşya ve kazancın dengesine bakar, göze batanı söyler
  uw setup                  İsteğe bağlı: Module System 1.171'i indirir (yerel değişken adları kitteki gibi olur)

İnceleme & Araçlar:
  uw words [arama]          Oyun kelimeleri, işlemler ve sabitler (Atlas)
  uw explain <ad>           Bir işlem veya oyun adının açıklamasını gösterir
  uw find <ad>              Proje genelinde referans arar
  uw graph [klasör]         Menü, diyalog ve betik akış grafını çıkarır
  uw sim <senaryo>          Betikleri oyun açmadan çalıştırır

Ekosistem & Güncelleme:
  uw add [parça]            Hazır bir parçayı (UW'ninki, klasör ya da GitHub adresi) moda ekler
  uw version                Sürüm, kurulum kanalı ve ikili dosya yollarını gösterir
  uw update [--check]       GitHub Releases üzerinden en son UW sürümüne günceller

Daha fazla bilgi:
  uw <komut> --help         Bir komutun tüm bayraklarını ve ayrıntılarını gösterir
  uw --help --all           Tüm gelişmiş ve dahili komutların tam listesini gösterir";

const USAGE: &str = "usage:
  uw studio [folder]
      launch the UW Studio desktop app (optionally opening the given mod folder)
  uw version [--json]
      print UW CLI version, install channel (dev vs release), binary path and Studio path
  uw update [--check] [--force] [--json]
      check GitHub Releases (RobloxPro1453/uw-lang) and update uw / uw-studio in place
  uw setup [--force] [--kit <folder>] [--python <python27.exe>]
      optional for `uw new` projects, which need only the game: download the official TaleWorlds Module System 1.171
      and build atlas.json, for the kit's own names of local variables (`uw create` mods get it on their first build)
  uw create <mod name>
      start a new UW mod folder here (`main.uw` at the root; put `.uw` files in any folder);
      then `cd <mod name>` and `uw check` or `uw build`
  uw check [folder] [--json] [--atlas <atlas.json>]
      parse and check a UW mod (`main.uw` at the root, `.uw` files in any folders) or a `uw new --from native` project (`uw.lock`) without building;
      --json: one JSON object per error, then {\"summary\":{\"errors\":N,\"warnings\":M}}
      core projects: the summary adds \"assumed_number\":K only when K>0 for suppressed assumed-number notes;
      \"warnings\" counts shown warnings only, so the suppressed count rides separately (additive field)
  uw build [folder] [--no-install] [--no-cache] [--json] ...
      --no-cache: run every kit step again instead of reusing an unchanged earlier result
      no folder = this folder; builds a UW mod (`main.uw` at the root, `.uw` files in any folders) or a `uw new --from native` project (`uw.lock`)
  uw build <mod folder> [--debug] [--no-install] [--modules <Warband/Modules>] [--kit <kit>] [--python <python27.exe>]
      check the .uw files, build them with the Module System kit and install the mod;
      --debug: in game every menu prints its id, so you see what to override
      --json: NDJSON events on stdout ({\"event\":\"start|checked|generated|experiment|building|built|compared|installed|output|wrote|relocked|warning|error|done\", ...});
      `compared` is build-project-only (whole-table `checked` carries {modules}); `checked` is {files,changes} legacy vs {files,name} core;
      diagnostics carry the `uw check --json` fields, the last line is {\"event\":\"done\",\"status\":\"ok|error\",\"summary\":{\"errors\":N,\"warnings\":M}};
      start line absent on usage errors; error+done only
      --relock <table>.<id> | all: a Native entry the mod changes was changed in the kit (native.lock);
      after looking at the change, accept the kit's new version
      --save-break-ok: accept a change that breaks old saves instead of refusing to install
  uw why \"<error text>\"
      explain a pasted error with the kit trap notes for the names in it (incl. OPCODE <n> mentions);
      `uw why <folder>` runs `uw check` (its diagnostics carry the same notes)
  uw experiment --experiment <patch.py|-> --staging <built mod folder> [--out <copy folder>] [--atlas <p>] [--kit <folder>]
      apply a one-off raw Module System patch (A6 experiments the language cannot write yet) to a COPY
      of a built mod's staging folder; the original and the kit are never touched; unknown ops are refused
  uw tries \"<error text>\"
      like `uw why`, but per matching kit trap prints the summary then the fix to try
  uw tried <name> pass|fail \"<note>\" [--file <CHECKUP.md>]
      append one outcome line to the end of docs/CHECKUP.md (found upward from here, or --file);
      existing text is kept byte for byte and the write is atomic (temp + rename), so a failure changes nothing
  uw report [folder] [--atlas <p>] [--no-check] [--out <file>]
      one-block mod report (kind, .uw files, locks, tables touched, check summary; no personal paths)
  uw llm [folder] [--out <file>] [--atlas <p>] [--no-check]
      an LLM-facing markdown summary of the project (layout, vocabulary pointers, kit trap list)
  uw play [folder] [--script <file>] [--seed <n>] [--strict]
      play the mod's menus, conversations, scripts and days in the terminal, without the game;
      type help inside; --script (or piped input) runs a list of commands, and a failed `expect`
      makes the exit code 1; --strict stops at the first problem
  uw test [folder] [--days <n>] [--steps <n>] [--longer <n>] [--seed <n>] [--all]
      a robot plays the mod: it makes every choice it finds in menus, conversations and screens, fights your
      missions, begins and ends your quests and lets days pass; it says which of your blocks it did not reach,
      then names what broke, the file and line, and the shortest way to see it yourself; what the game does
      without the mod is left out (--all shows it); *.play files of the project run first as your own tests
  uw add [<piece> | <folder> | <git address>[#<folder in it>]] [--to <folder>] [--mod <folder>]
      copies a piece somebody wrote in UW into the mod; without a name it lists the ones that come with UW;
      again, it brings the new version, and stops if you changed the copy
  uw balance [folder] [--days <n>] [--all]
      sets the mod's troops beside the game's of the same wage and its items beside the game's of the same
      worth, names what stands out, and what some quiet days do to the player's purse with and without the mod
  uw sim <scenario.json> | uw sim --list
      run a Module System scenario headlessly (no game): globals/scripts/run/calls in JSON,
      NDJSON out (start, message, state{globals,trigger_result,steps,log_messages,visitors,camera,relations,...}, done); exit 1 on any sim error;
      `--list` prints one JSON line with the op classes the sim executes (and refuses everything else loudly)
  uw lsp
      minimal LSP server over stdio: initialize, didOpen/didChange/didSave -> publishDiagnostics
      (full `uw check` on open/save, parse-only on change), textDocument/hover (the `uw explain`
      text for the word under the cursor), textDocument/completion (project words + the core
      vocabulary, filtered by the fragment at the cursor); any LSP editor can point at it
  uw log [folder] [--modules <Warband/Modules>] [--file <rgl_log.txt>] [--map <sourcemap.json>]
      read Warband's rgl_log.txt (next to the Modules folder) after playing a core project and point
      every script error of the last game session at its .uw file and line (needs one `uw build` first)
  uw fix imports [folder] [--write] [--remove-unused] [--json]
      print the `import` lines main.uw lacks for project `.uw` files it does not reach;
      --write: add them to main.uw after its own imports;
      --remove-unused: list unused imports outside main.uw (--write removes them);
      --json: print suggestions/removals as a JSON array of {file, line, text, action}
  uw fmt [paths...] [--write] [--check] [--diff] [--json] [--list-different] [--fail-fast] [--quiet]
         [--stdin [--name <file.uw>]] [--lines A-B] [--indent spaces|tab] [--indent-width N]
         [--max-width N] [--line-ending auto|lf|crlf]
      format UW core files (4 spaces, soft width 100, keeps the file's CRLF/LF and BOM);
      default is read-only: lists files that would change, exits 0 clean / 1 changes / 2 refused;
      --write: atomically rewrite only changed files; a refused file is left byte-identical;
      --check and --list-different: read-only checks; --diff: unified diff; --json: NDJSON
      {file,changed,ok,reason?}; --fail-fast stops at the first change/refusal; --quiet hides
      the human listing; --stdin reads stdin and prints the formatted text (never writes disk);
      --lines A-B: only complete top-level items inside those 1-based lines;
      `// uw fmt: off/on/ignore` regions and raw record bodies keep their exact bytes
  uw graph <thing> [--depth N] [--mermaid] [--html <file.html>] [--tr <languages/tr dir>]
      what <thing> leads to, as a tree (or a Mermaid chart / an HTML page with the drawing)
  uw graph --project <core mod folder> [--json <flow.json>] [<menu>]
      the flow of a core-language project (lowered); menus nothing reaches are marked unreachable
  uw graph --json <flow.json> [<thing>]
      the whole menu flow for graph_viewer;
      <thing> (optional) becomes the starting point, otherwise the game's own starts
  uw browse [--atlas <atlas.json>] [--tr <languages/tr dir>] [search]
      look around Native in a window: type to search, Enter to follow who uses what
  uw explain [--all] [--json] [--atlas <atlas.json>] [--tr <languages/tr dir>] <thing> [folder]
      <thing>: a name or part of one (praven, p_town_6, mnu_camp, merchant), a global
      ($g_player_luck), an operation (call_script) or a constant; also a core word
      (agent.hit_points, math.clamp) or a diagnostic code (E2, E0302)
      --json: one object {\"name\",\"kind\",\"native_id\",\"text\"} (text = the plain output)
      [folder]: with --json, the project folder whose names.uw is read (default: this folder)
      --tr: the official Turkish csv folder (Modules/Native/languages/tr), to show the
      Turkish in-game text too (the default install is used when it is not given)
  uw words [<part of a name>] [folder] [--json] [--atlas <atlas.json>]
      every name a .uw file may use (game names, lib/fns words, object fields, keywords),
      one per line: --json gives {\"label\",\"kind\",\"detail\"} (kind: name|word|field|keyword)
      --core: core-language words as JSON lines; --editor-json: one JSON document for editor generators
  uw easy [--atlas <atlas.json>] [--header <header_operations.py>] [--out <dir>]
      generate the easy vocabulary for every kit operation (writes kit-meta/easy)
  uw decompile [folder] [--out <dir>] [--atlas <atlas.json>] [--core]
      read a compiled mod folder's .txt files (scripts.txt, troops.txt, ...) and write UW text
      into <folder>/uw (one <table>.uw per table plus <table>/<entry>.uw per entry, rawops.json,
      REPORT.txt); no kit Python needed; --core also writes the readable core-dialect view
      per entry under uw/core/
  uw roundtrip [--atlas <atlas.json>] [--out <dir>] [--failures N] [--schemas <dir>] [--names]
      decompile every Native operation block to UW, compile it back and compare;
      prints the share that comes back identical, writes the text to target/uw-native;
      --schemas: the record schema folder (kit-meta/records when not given): every record is
      printed and parsed back too, and written to target/uw-native/records;
      --names: print the game names (`praven`) instead of the kit references (`p_town_6`)
  uw roundtrip --txt <compiled mod folder> [--out <dir>] [--failures N]
      the same compile-back-and-compare proof over a real mod's .txt operation blocks
      (scripts/menus/dialogs/mission templates/presentations/triggers) and its records
  uw new <mod name>
      a folder with the whole of Native as UW text: change any line, then run `uw build` in it
  uw new <dir> --from native [--atlas <atlas.json>]
      the same, said in full
  uw new <dir> --preset native|empty
      write a fresh core project skeleton for the chosen base (uw.toml, main.uw, a starter features/ folder);
      refuses a folder that already has files
  uw new <dir> --empty
      shorthand for `uw new <dir> --preset empty` (uw.toml with base = \"empty\", main.uw, a starter features/ folder)
  uw new --check <dir>
      read such a folder back and name the records that are not Native's any more; installs nothing
  uw compare \"<mod>\" [\"<another mod>\"] [<name>] [--full] [--only troops,items] [--out <file.md>]
      what a mod changes in the game: how many troops, items, menus … are changed, new or gone, and what changed in each;
      with two mods (or two versions of one), what the second has another way than the first;
      inside a `uw new` project without a mod: what you changed so far.
      <mod> is a name in the game's Modules folder, a folder, or a `uw new` project;
      <name> (`knight`) or --only (kinds or names) shows just those; --full shows the changed lines;
      --out writes all of it to a file
  uw build-project <dir> [--compare-native] [--no-install] [--verbose]
      write the project folder's whole tables, build them with the kit and install the mod;
      --compare-native: say how many output files are byte-identical to Native;
      --verbose: print every translation line a suffix rule changed
  uw build-project --native-check
      the same, but the modules come from the atlas values themselves
  uw rename <record> \"<new name>\" [--list] [--yes] [--texts all|1,3]
      rename a record and every text that mentions it: its own name, the project's other record
      texts and its languages/<lang>/*.csv translations (the old name is replaced inside each
      text, so \"Praven Şehri\" becomes \"Yeni Praven Şehri\");
      --list: only list what would change; --yes: write every group without asking;
      --texts all|1,3: write only the numbered other texts (the record's own name is renamed too)
  uw rename <dir> <record> \"<new name>\" ...
      the same, for the project folder <dir>
  uw rename module <old file> <new file> [<dir>]
      move a core project file (x.uw -> a/x.uw) keeping its engine names, so
      saved games keep its values (slots.lock [modules]); a file moved by hand fails the build
  uw find \"<text>\" [<dir>] [--part] [--json]
      every project text that contains <text>: the .uw record texts and the
      languages/<lang>/*.csv translations; a whole word by default, --part also matches
      inside a word; --json: one object per hit (file, line, record, field, text)
  uw coverage [--all] [--json] [--atlas <atlas.json>] [--golden <dir>] [--gold <cells.txt>]
      how much of the Module System UW can write today, proven by a golden test: every record
      table x {new, like, override, disable, hook}, every ti_* hook kind and every operation name;
      --json: the same as one object; --all: the empty hook and op cells too
  uw corpus <mods folder> [--atlas <atlas.json>] [--out <dir>]
      read real mods' Python sources as text (one sub-folder per mod) and write usage statistics
      to kit-meta/corpus: how often each kit operation and ti_* kind is used and by how many mods,
      and per mod the scripts/presentations Native does not have (no mod code is copied)
  uw install-editor [vscode] [--source <editors/vscode folder>] [--out <file.vsix>] [--code <code.cmd>] [--no-install]
  uw install-editor zed [--source <editors/zed folder>] [--data-dir <Zed user data folder>] [--print|--dry-run] [--replace]
      vscode (default): pack the VS Code extension into a .vsix and install it into VS Code
      (`code --install-extension <file> --force`); --no-install only packs;
      zed: link editors/zed as a Zed dev extension (`uw install-editor zed --help`)
  uw view [--verify] [--atlas <atlas.json>] [--txt <folder>] [--limit N] [<table>.<name>[#<n>]]
      read Native in the core dialect: per-table written/unwritten lines with `--verify`
      (optionally on a `.txt` folder, optionally limited), or one record shown whole
  uw deps [<dir>]
      clone the git dependencies pinned in uw.toml [deps] (a rev is required) and print their SHAs
  uw tr stats|check|export|import|context|baseline|add-language|glossary ...
      translation workspace: language CSV status, TR001–TR015 checks, import/export
      (warband-csv / bilingual-csv / json), context, baseline, add-language and glossary
      (run `uw tr --help` for the full subcommand list and options)
  uw --version";

/// Where the atlas lives unless `--atlas` / `UW_ATLAS` says otherwise (docs/DEVELOPMENT.md).
pub const ATLAS_REL: &str = "target/uw-staging/atlas.json";

fn main() -> ExitCode {
    uw_atlas::pace::mark("begun");
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = self_update::ensure_current(&args) {
        return code;
    }
    let (args, counters) = match debug_counters::take_counters_flag(&args) {
        Ok(pair) => pair,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    if counters {
        debug_counters::begin();
    }
    // `--no-cache` (any command that runs the kit): skip the kit-step cache and run the
    // Module System steps in full. The cache reads `UW_NO_CACHE`, so the flag sets it.
    let no_cache = args.iter().any(|a| a == "--no-cache");
    let args: Vec<String> = args.into_iter().filter(|a| a != "--no-cache").collect();
    if no_cache {
        // SAFETY: set at startup, before any thread is spawned.
        unsafe { std::env::set_var("UW_NO_CACHE", "1") };
    }
    // Polish (Tur11): `--help`/`-h`/`help` print usage instead of reaching a subcommand that
    // would only refuse the flag as unknown. `uw <cmd> --help` prints just that command's
    // section(s) of USAGE; a command with no section falls back to the whole text.
    if let Some(code) = help_exit(&args) {
        return code;
    }
    let code = match args.first().map(String::as_str) {
        Some("--version") | Some("-V") => {
            println!("uw {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("version") => self_update::cmd_version(&args[1..]),
        Some("update") => self_update::cmd_update(&args[1..]),
        Some("studio") => self_update::cmd_studio(&args[1..]),
        Some("setup") => setup::cmd(&args[1..]),
        Some("explain") => cmd_explain(&args[1..]),
        Some("browse") => cmd_browse(&args[1..]),
        Some("create") => cmd_create(&args[1..]),
        Some("check") => check::cmd(&args[1..]),
        Some("lsp") => lsp::cmd(&args[1..]),
        Some("sim") => sim::cmd(&args[1..]),
        Some("play") => play::cmd(&args[1..]),
        Some("test") => play::robot::cmd(&args[1..]),
        Some("balance") => play::balance::cmd(&args[1..]),
        Some("experiment") => patchload::cmd(&args[1..]),
        Some("why") => why::cmd(&args[1..]),
        Some("tries") => tries::cmd(&args[1..]),
        Some("tried") => tried::cmd(&args[1..]),
        Some("report") => report::cmd(&args[1..]),
        Some("llm") => report::llm_cmd(&args[1..]),
        Some("build") => cmd_build_any(&args[1..]),
        Some("graph") => cmd_graph(&args[1..]),
        Some("roundtrip") => roundtrip::cmd(&args[1..]),
        Some("decompile") => decompile::cmd(&args[1..]),
        Some("new") => new::cmd(&args[1..]),
        Some("compare") => compare::cmd(&args[1..]),
        Some("build-project") => build_project::cmd(&args[1..]),
        Some("rename") if args.get(1).map(String::as_str) == Some("module") => rename_module(&args[2..]),
        Some("rename") => rename::cmd(&args[1..]),
        Some("words") => words::cmd(&args[1..]),
        Some("easy") => easy::cmd(&args[1..]),
        Some("find") => find::cmd(&args[1..]),
        Some("coverage") => coverage::cmd(&args[1..]),
        Some("view") => match view::cmd(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("error: {message}");
                ExitCode::FAILURE
            }
        },
        Some("install-editor") => install_editor::cmd(&args[1..]),
        Some("add") => add::cmd(&args[1..]),
        Some("deps") => deps::cmd(&args[1..]),
        Some("corpus") => corpus::cmd(&args[1..]),
        Some("log") => log::cmd(&args[1..]),
        Some("fix") => fix::cmd(&args[1..]),
        Some("fmt") => fmt_cmd(&args[1..]),
        Some("tr") => tr::cmd(&args[1..]),
        _ => {
            println!("uw v{}", env!("CARGO_PKG_VERSION"));
            println!();
            println!("{QUICK_HELP}");
            ExitCode::SUCCESS
        }
    };
    if counters {
        debug_counters::print_report(has_json_flag(&args));
    }
    code
}

// ---------------------------------------------------------------------------------------------
// `uw fmt`: formatter CLI over `uw_fmt` (docs/bilgi/derleyici/FMT.md §6).
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct FmtOptions {
    paths: Vec<PathBuf>,
    write: bool,
    check: bool,
    diff: bool,
    json: bool,
    list_different: bool,
    fail_fast: bool,
    quiet: bool,
    stdin: bool,
    name: Option<String>,
    lines: Option<(usize, usize)>,
    indent_tab: Option<bool>,
    indent_width: Option<usize>,
    max_width: Option<usize>,
    line_ending: Option<uw_fmt::LineEnding>,
}

fn fmt_usage_error(message: &str) -> ExitCode {
    eprintln!("error: {message}");
    eprintln!("run `uw fmt --help` for usage");
    ExitCode::from(2)
}

fn fmt_parse_args(args: &[String]) -> Result<(FmtOptions, uw_fmt::FormatConfig), String> {
    let mut opts = FmtOptions::default();
    let mut it = args.iter();
    let mut positional_only = false;
    while let Some(arg) = it.next() {
        if positional_only {
            opts.paths.push(PathBuf::from(arg));
            continue;
        }
        let value = |it: &mut std::slice::Iter<'_, String>, flag: &str| -> Result<String, String> {
            it.next().cloned().ok_or_else(|| format!("{flag} needs a value"))
        };
        match arg.as_str() {
            "--" => positional_only = true,
            "--write" => opts.write = true,
            "--check" => opts.check = true,
            "--diff" => opts.diff = true,
            "--json" => opts.json = true,
            "--list-different" => opts.list_different = true,
            "--fail-fast" => opts.fail_fast = true,
            "--quiet" => opts.quiet = true,
            "--stdin" => opts.stdin = true,
            "--name" => opts.name = Some(value(&mut it, "--name")?),
            "--lines" => {
                let raw = value(&mut it, "--lines")?;
                let (a, b) = raw
                    .split_once('-')
                    .ok_or_else(|| format!("--lines expects A-B (for example 10-40), got '{raw}'"))?;
                let a: usize = a.parse().map_err(|_| format!("--lines: '{a}' is not a line number"))?;
                let b: usize = b.parse().map_err(|_| format!("--lines: '{b}' is not a line number"))?;
                if a == 0 || b < a {
                    return Err(format!("--lines expects 1 <= A <= B, got '{raw}'"));
                }
                opts.lines = Some((a, b));
            }
            "--indent" => {
                let raw = value(&mut it, "--indent")?;
                match raw.as_str() {
                    "spaces" => opts.indent_tab = Some(false),
                    "tab" => opts.indent_tab = Some(true),
                    other => return Err(format!("--indent expects spaces or tab, got '{other}'")),
                }
            }
            "--indent-width" => {
                let raw = value(&mut it, "--indent-width")?;
                let n: usize = raw.parse().map_err(|_| format!("--indent-width: '{raw}' is not a number"))?;
                if n == 0 || n > 32 {
                    return Err("--indent-width must be between 1 and 32".to_owned());
                }
                opts.indent_width = Some(n);
            }
            "--max-width" => {
                let raw = value(&mut it, "--max-width")?;
                let n: usize = raw.parse().map_err(|_| format!("--max-width: '{raw}' is not a number"))?;
                if n == 0 {
                    return Err("--max-width must be greater than 0".to_owned());
                }
                opts.max_width = Some(n);
            }
            "--line-ending" => {
                let raw = value(&mut it, "--line-ending")?;
                opts.line_ending = Some(match raw.as_str() {
                    "auto" => uw_fmt::LineEnding::Auto,
                    "lf" => uw_fmt::LineEnding::Lf,
                    "crlf" => uw_fmt::LineEnding::Crlf,
                    other => return Err(format!("--line-ending expects auto, lf or crlf, got '{other}'")),
                });
            }
            other if other.starts_with('-') => return Err(format!("unknown option '{other}'")),
            path => opts.paths.push(PathBuf::from(path)),
        }
    }
    if opts.stdin && !opts.paths.is_empty() {
        return Err("--stdin cannot be combined with file or folder paths".to_owned());
    }
    if opts.stdin && opts.write {
        return Err("--stdin never writes files; drop --write".to_owned());
    }
    if opts.write && (opts.check || opts.diff) {
        return Err("--write cannot be combined with --check or --diff".to_owned());
    }
    if opts.indent_tab == Some(true) && opts.indent_width.is_some() {
        return Err("--indent-width applies to `--indent spaces`; tabs are one level each".to_owned());
    }
    let mut cfg = uw_fmt::FormatConfig::default();
    if opts.indent_tab == Some(true) {
        cfg.indent = uw_fmt::Indent::Tab;
    } else if let Some(width) = opts.indent_width {
        cfg.indent = uw_fmt::Indent::Spaces(width);
    }
    if let Some(width) = opts.max_width {
        cfg.max_width = width;
    }
    if let Some(ending) = opts.line_ending {
        cfg.line_ending = ending;
    }
    Ok((opts, cfg))
}

/// Collects the `.uw` files of one directory target using the project scan rules (hidden folders,
/// `target`, `node_modules`, nested projects and a root `std/` are skipped; the entry file is
/// included). Returns the root-relative display paths and the actual paths.
fn fmt_dir_files(root: &Path) -> Vec<(String, PathBuf)> {
    let entry = uw_core::project::entry_file(root);
    let mut files: Vec<(String, PathBuf)> = uw_core::project::project_uw_files(root);
    if root.join(&entry).is_file() {
        files.push((entry.clone(), root.join(&entry)));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

/// Resolves the CLI targets into `(shown, path)` pairs. `shown` is the path the user wrote (or
/// target-joined relative path for directory scans).
fn fmt_collect_targets(paths: &[PathBuf]) -> Result<(Vec<(String, PathBuf)>, Vec<PathBuf>), String> {
    let targets: Vec<PathBuf> = if paths.is_empty() { vec![PathBuf::from(".")] } else { paths.to_vec() };
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    let mut seen: std::collections::BTreeSet<PathBuf> = std::collections::BTreeSet::new();
    let mut lock_roots: Vec<PathBuf> = Vec::new();
    for target in &targets {
        let meta = std::fs::metadata(target).map_err(|e| format!("{}: {e}", target.display()))?;
        if meta.is_dir() {
            lock_roots.push(target.clone());
            let files = fmt_dir_files(target);
            for (rel, path) in files {
                let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                if seen.insert(key) {
                    let shown = if target == Path::new(".") {
                        path.display().to_string()
                    } else {
                        target.join(&rel).display().to_string()
                    };
                    out.push((shown, path));
                }
            }
        } else if meta.is_file() {
            let parent = target
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            lock_roots.push(parent);
            let key = std::fs::canonicalize(target).unwrap_or_else(|_| target.clone());
            if seen.insert(key) {
                out.push((target.display().to_string(), target.clone()));
            }
        } else {
            return Err(format!("{}: not a regular file or folder", target.display()));
        }
    }
    Ok((out, lock_roots))
}

/// Writes `text` next to `path` and renames it over the old file, so a failure leaves the
/// original untouched. Same contract as `rename.rs`'s atomic writer: temp file in the same
/// folder opened with `create_new`, `write_all` + `sync_all`, read-only bit cleared only for the
/// replace and put back, temp removed on any error.
fn fmt_write_atomic(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    static TEMP_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file.uw".to_owned());
    let mut temp = None;
    let mut file = None;
    for _ in 0..128 {
        let n = TEMP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let candidate = parent.join(format!(".{name}.uw-fmt-{}-{n}.tmp", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(opened) => {
                temp = Some(candidate);
                file = Some(opened);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{}: {e}", candidate.display())),
        }
    }
    let (Some(temp), Some(mut file)) = (temp, file) else {
        return Err(format!("{}: could not create a temporary file next to it", path.display()));
    };
    let written = file.write_all(text.as_bytes()).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = written {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("{}: {e}", temp.display()));
    }
    let was_read_only = std::fs::metadata(path).is_ok_and(|meta| meta.permissions().readonly());
    let set_read_only = |read_only: bool| {
        let mut permissions = std::fs::metadata(path).ok()?.permissions();
        permissions.set_readonly(read_only);
        std::fs::set_permissions(path, permissions).ok()
    };
    if was_read_only {
        set_read_only(false);
    }
    if let Err(e) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        if was_read_only {
            set_read_only(true);
        }
        return Err(format!("{}: {e}", path.display()));
    }
    if was_read_only {
        set_read_only(true);
    }
    Ok(())
}

fn fmt_diff_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<&str> = text.split('\n').collect();
    if text.ends_with('\n') {
        lines.pop();
    }
    lines.into_iter().map(|line| line.strip_suffix('\r').unwrap_or(line)).collect()
}

/// A unified diff (one hunk around the changes, 3 lines of context) between `old` and `new`.
fn fmt_unified_diff(old: &str, new: &str, shown: &str) -> String {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Op {
        Equal,
        Delete,
        Insert,
    }
    let a = fmt_diff_lines(old);
    let b = fmt_diff_lines(new);
    if a == b {
        return String::new();
    }
    let mut pre = 0usize;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0usize;
    while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] {
        suf += 1;
    }
    let am = &a[pre..a.len() - suf];
    let bm = &b[pre..b.len() - suf];
    let mut ops: Vec<(Op, &str)> = Vec::new();
    for &line in &a[..pre] {
        ops.push((Op::Equal, line));
    }
    if am.len().saturating_mul(bm.len()) > 4_000_000 {
        for &line in am {
            ops.push((Op::Delete, line));
        }
        for &line in bm {
            ops.push((Op::Insert, line));
        }
    } else {
        let cols = bm.len() + 1;
        let mut dp = vec![0u32; (am.len() + 1) * cols];
        for i in (0..am.len()).rev() {
            for j in (0..bm.len()).rev() {
                dp[i * cols + j] = if am[i] == bm[j] {
                    dp[(i + 1) * cols + j + 1] + 1
                } else {
                    dp[(i + 1) * cols + j].max(dp[i * cols + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0usize, 0usize);
        while i < am.len() && j < bm.len() {
            if am[i] == bm[j] {
                ops.push((Op::Equal, am[i]));
                i += 1;
                j += 1;
            } else if dp[(i + 1) * cols + j] >= dp[i * cols + j + 1] {
                ops.push((Op::Delete, am[i]));
                i += 1;
            } else {
                ops.push((Op::Insert, bm[j]));
                j += 1;
            }
        }
        while i < am.len() {
            ops.push((Op::Delete, am[i]));
            i += 1;
        }
        while j < bm.len() {
            ops.push((Op::Insert, bm[j]));
            j += 1;
        }
    }
    for &line in &a[a.len() - suf..] {
        ops.push((Op::Equal, line));
    }
    let first_change = ops.iter().position(|(op, _)| *op != Op::Equal).unwrap_or(0);
    let last_change = ops.iter().rposition(|(op, _)| *op != Op::Equal).unwrap_or(ops.len().saturating_sub(1));
    let hunk_start = first_change.saturating_sub(3);
    let hunk_end = (last_change + 4).min(ops.len());
    let old_before = ops[..hunk_start].iter().filter(|(op, _)| matches!(op, Op::Equal | Op::Delete)).count();
    let new_before = ops[..hunk_start].iter().filter(|(op, _)| matches!(op, Op::Equal | Op::Insert)).count();
    let old_count = ops[hunk_start..hunk_end].iter().filter(|(op, _)| matches!(op, Op::Equal | Op::Delete)).count();
    let new_count = ops[hunk_start..hunk_end].iter().filter(|(op, _)| matches!(op, Op::Equal | Op::Insert)).count();
    let old_start = if old_count == 0 { old_before } else { old_before + 1 };
    let new_start = if new_count == 0 { new_before } else { new_before + 1 };
    let mut out = String::new();
    out.push_str(&format!("--- {shown}\n+++ {shown}\n@@ -{old_start},{old_count} +{new_start},{new_count} @@\n"));
    for (op, line) in &ops[hunk_start..hunk_end] {
        let sign = match op {
            Op::Equal => ' ',
            Op::Delete => '-',
            Op::Insert => '+',
        };
        out.push(sign);
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn fmt_json_line(shown: &str, changed: bool, ok: bool, reason: Option<&str>) -> String {
    let mut value = serde_json::json!({ "file": shown, "changed": changed, "ok": ok });
    if let Some(reason) = reason {
        value["reason"] = serde_json::json!(reason);
    }
    value.to_string()
}

fn fmt_run_stdin(opts: &FmtOptions, cfg: &uw_fmt::FormatConfig) -> ExitCode {
    use std::io::{Read, Write};
    let shown = opts.name.clone().unwrap_or_else(|| "<stdin>".to_owned());
    let mut bytes = Vec::new();
    if let Err(e) = std::io::stdin().lock().read_to_end(&mut bytes) {
        eprintln!("{shown}: could not read stdin: {e}");
        return ExitCode::from(2);
    }
    let source = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => {
            eprintln!("{shown}: input is not valid UTF-8; nothing was written");
            return ExitCode::from(2);
        }
    };
    let result = match opts.lines {
        Some((a, b)) => uw_fmt::format_lines(&source, cfg, a, b),
        None => uw_fmt::format_text(&source, cfg),
    };
    match result {
        Ok(formatted) => {
            if opts.diff {
                if !opts.quiet {
                    print!("{}", fmt_unified_diff(&source, &formatted.text, &shown));
                }
                return if formatted.changed { ExitCode::from(1) } else { ExitCode::SUCCESS };
            }
            if opts.json {
                println!("{}", fmt_json_line(&shown, formatted.changed, true, None));
                return ExitCode::SUCCESS;
            }
            if opts.check {
                return if formatted.changed { ExitCode::from(1) } else { ExitCode::SUCCESS };
            }
            if !opts.quiet {
                let mut stdout = std::io::stdout().lock();
                if let Err(e) = stdout.write_all(formatted.text.as_bytes()).and_then(|()| stdout.flush()) {
                    eprintln!("{shown}: could not write stdout: {e}");
                    return ExitCode::from(2);
                }
            }
            ExitCode::SUCCESS
        }
        Err(refusal) => {
            eprintln!("{shown}: {refusal}");
            ExitCode::from(2)
        }
    }
}

fn fmt_cmd(args: &[String]) -> ExitCode {
    let (opts, cfg) = match fmt_parse_args(args) {
        Ok(pair) => pair,
        Err(message) => return fmt_usage_error(&message),
    };
    if opts.stdin {
        return fmt_run_stdin(&opts, &cfg);
    }
    let (files, lock_roots) = match fmt_collect_targets(&opts.paths) {
        Ok(collected) => collected,
        Err(message) => return fmt_usage_error(&message),
    };
    // `--write` holds the project lock (the same OS file lock as `uw rename`) on every target
    // root before touching any file; a lock held by another run means nothing is written here.
    let mut _locks: Vec<rename::ProjectLock> = Vec::new();
    if opts.write {
        let mut roots: Vec<PathBuf> = lock_roots
            .iter()
            .map(|root| std::fs::canonicalize(root).unwrap_or_else(|_| root.clone()))
            .collect();
        roots.sort();
        roots.dedup();
        for root in roots {
            match rename::ProjectLock::hold(&root) {
                Ok(lock) => _locks.push(lock),
                Err(message) => {
                    eprintln!("error: {message}");
                    return ExitCode::from(2);
                }
            }
        }
    }
    let mut any_failed = false;
    let mut any_changed = false;
    for (shown, path) in &files {
        let outcome: Result<(String, uw_fmt::Formatted), String> = (|| {
            let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let source = String::from_utf8(bytes)
                .map_err(|_| format!("{}: file is not valid UTF-8; nothing was written", path.display()))?;
            let formatted = match opts.lines {
                Some((a, b)) => uw_fmt::format_lines(&source, &cfg, a, b),
                None => uw_fmt::format_text(&source, &cfg),
            }
            .map_err(|refusal| refusal.to_string())?;
            Ok((source, formatted))
        })();
        match outcome {
            Ok((source, formatted)) => {
                let changed = formatted.changed;
                let mut ok = true;
                let mut reason: Option<String> = None;
                if opts.write {
                    if changed {
                        match fmt_write_atomic(path, &formatted.text) {
                            Ok(()) => {}
                            Err(message) => {
                                ok = false;
                                reason = Some(format!("could not write: {message}"));
                            }
                        }
                    }
                } else if changed {
                    any_changed = true;
                    if opts.diff && !opts.quiet {
                        print!("{}", fmt_unified_diff(&source, &formatted.text, shown));
                    } else if !opts.quiet && !opts.json {
                        println!("{shown}");
                    }
                }
                if opts.json {
                    println!("{}", fmt_json_line(shown, changed, ok, reason.as_deref()));
                } else if let Some(reason) = &reason {
                    eprintln!("{shown}: {reason}");
                }
                if !ok {
                    any_failed = true;
                }
                if opts.fail_fast && (!ok || (!opts.write && changed)) {
                    break;
                }
            }
            Err(reason) => {
                any_failed = true;
                if opts.json {
                    println!("{}", fmt_json_line(shown, false, false, Some(&reason)));
                } else {
                    eprintln!("{shown}: {reason}");
                }
                if opts.fail_fast {
                    break;
                }
            }
        }
    }
    if any_failed {
        ExitCode::from(2)
    } else if !opts.write && any_changed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// The usage section(s) for one command: every `  uw <cmd> …` block of [`USAGE`] with its
/// indented continuation lines. Empty when the command has no section (hidden commands).
fn usage_section(cmd: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for line in USAGE.lines() {
        let head = line.strip_prefix("  uw ");
        let is_head = head.is_some_and(|rest| rest.split_whitespace().next() == Some(cmd));
        if is_head || (inside && line.starts_with("      ")) {
            inside = true;
            out.push_str(line);
            out.push('\n');
        } else if head.is_some() {
            inside = false;
        }
    }
    out
}

/// `uw --help`, `uw help [cmd]`, `uw <cmd> --help`: prints usage (full or one command's
/// section) and exits success. `None` when the arguments are not a help request.
fn help_exit(args: &[String]) -> Option<ExitCode> {
    let first = args.first()?.as_str();
    let is_help = |s: &str| matches!(s, "--help" | "-h" | "help");
    let cmd = if is_help(first) {
        // `uw --help`, `uw help`, `uw help <cmd>`: a following word names the command.
        match args.get(1).map(String::as_str) {
            Some(cmd) if !is_help(cmd) && !cmd.starts_with('-') => Some(cmd),
            _ => None,
        }
    } else if args.get(1).is_some_and(|second| is_help(second)) {
        Some(first)
    } else {
        return None;
    };
    let show_all = args.iter().any(|a| a == "--all");
    match cmd {
        Some(cmd) => {
            let section = usage_section(cmd);
            if section.is_empty() {
                println!("`{cmd}` için özel yardım bölümü bulunamadı; genel kullanım:\n");
                println!("{QUICK_HELP}");
            } else {
                print!("{section}");
            }
        }
        None if show_all => {
            println!("uw v{}", env!("CARGO_PKG_VERSION"));
            println!("{USAGE}");
        }
        None => {
            println!("uw v{}", env!("CARGO_PKG_VERSION"));
            println!();
            println!("{QUICK_HELP}");
        }
    }
    Some(ExitCode::SUCCESS)
}

struct Common {
    all: bool,
    atlas: Option<PathBuf>,
    tr: Option<PathBuf>,
    words: Vec<String>,
}

fn parse(args: &[String]) -> Result<Common, String> {
    let mut common = Common { all: false, atlas: None, tr: None, words: Vec::new() };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--all" => common.all = true,
            "--atlas" => match it.next() {
                Some(path) => common.atlas = Some(PathBuf::from(path)),
                None => return Err("--atlas needs a path".into()),
            },
            "--tr" => match it.next() {
                Some(path) => common.tr = Some(PathBuf::from(path)),
                None => return Err("--tr needs a path".into()),
            },
            _ => common.words.push(arg.clone()),
        }
    }
    Ok(common)
}

/// The atlas file: `--atlas`, else `UW_ATLAS`, else the one found in this/parent folder or standalone cache.
pub(crate) fn atlas_path(path: Option<PathBuf>) -> Result<PathBuf, String> {
    path.or_else(|| std::env::var_os("UW_ATLAS").map(PathBuf::from))
        .or_else(find_atlas)
        .ok_or_else(no_atlas)
}

/// What to say when neither the game nor an atlas of the kit is here.
pub(crate) fn no_atlas() -> String {
    "Warband was not found, and UW reads the game's words and records from it. Say where its Modules folder is with \
     `UW_MODULES=<Warband>/Modules`, or run `uw setup` to use the Module System kit instead"
        .to_owned()
}

pub fn load(path: Option<PathBuf>) -> Result<model::Model, String> {
    let path = atlas_path(path)?;
    let atlas = uw_atlas::Atlas::from_path(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(model::Model::new(atlas))
}

/// [`load_named_in`] for the working folder.
fn load_named(path: Option<PathBuf>) -> Result<model::Model, String> {
    let dir = std::env::current_dir().map_err(|err| format!("current folder: {err}"))?;
    load_named_in(path, &dir)
}

/// [`load`] with the game names installed before the model is built (rows keep their labels): `dir`'s
/// own `names.uw` when it has one, otherwise the derived Native names. A bad `names.uw` is an error,
/// never a silent fallback (same rule as `uw build`). The atlas is looked for from `dir` too, so a
/// project folder can be explained from anywhere.
fn load_named_in(path: Option<PathBuf>, dir: &Path) -> Result<model::Model, String> {
    let path = atlas_path(path.or_else(|| build::find_up(dir, ATLAS_REL)))?;
    let mut atlas = uw_atlas::Atlas::from_path(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    if dir.join(uw_decomp::names::FILE).is_file() {
        new::install_names(&mut atlas, dir)?;
    } else {
        let names = uw_decomp::names::derive(&atlas);
        atlas.set_game_names(&uw_decomp::names::pairs(&names));
    }
    Ok(model::Model::new(atlas))
}

/// Adds the official Turkish texts: from `dir` (`--tr`), else the default install when there is one.
/// A machine without the translation keeps the English-only model (no error).
fn add_tr(model: model::Model, dir: Option<PathBuf>) -> Result<model::Model, String> {
    match dir {
        Some(dir) => tr::load_dir(&dir)
            .map(|map| model.with_tr(map))
            .map_err(|err| format!("{}: {err}", dir.display())),
        None => {
            let Some(dir) = tr::default_dir() else { return Ok(model) };
            match tr::load_dir(&dir) {
                Ok(map) => Ok(model.with_tr(map)),
                // The folder can disappear between the check and the read: English only then.
                Err(_) => Ok(model),
            }
        }
    }
}

/// The folder itself, or the only project in it: who asks from beside their mod means the mod.
pub(crate) fn near_project(dir: PathBuf) -> PathBuf {
    let project = |dir: &Path| dir.join(uw_core::project::UW_TOML_FILE).is_file();
    if project(&dir) {
        return dir;
    }
    let mut inside = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| project(path));
    match (inside.next(), inside.next()) {
        (Some(only), None) => only,
        _ => dir,
    }
}

fn cmd_explain(args: &[String]) -> ExitCode {
    // `--json` and the trailing project folder are read here: the shared parse joins every other word
    // into the thing to explain, so "merchant quest" keeps working.
    let mut json = false;
    let mut plain: Vec<String> = Vec::new();
    for arg in args {
        if arg == "--json" {
            json = true;
        } else {
            plain.push(arg.clone());
        }
    }
    let common = match parse(&plain) {
        Ok(common) => common,
        Err(message) => return fail(&message),
    };
    if common.words.is_empty() {
        return fail(&format!("what should I explain?\n{USAGE}"));
    }
    let mut words = common.words;
    // `uw explain --json <thing> [folder]`: the last word is the project folder when it is one on
    // disk (a name like "merchant quest" is not).
    let mut folder = None;
    if json && words.len() > 1 && Path::new(&words[words.len() - 1]).is_dir() {
        folder = words.pop().map(PathBuf::from);
    }
    let thing = words.join(" ");
    let dir = match folder.map(Ok).unwrap_or_else(std::env::current_dir).map(near_project) {
        Ok(dir) => dir,
        Err(err) => return fail(&format!("current folder: {err}")),
    };
    let model = match load_named_in(common.atlas, &dir).and_then(|model| add_tr(model, common.tr)) {
        Ok(model) => model,
        Err(message) => return fail(&message),
    };
    if json {
        return match explain::explain_json(&model, &thing, common.all) {
            Ok(object) => {
                println!("{object}");
                ExitCode::SUCCESS
            }
            Err(message) => fail(&message),
        };
    }
    // an operation by its kit name: how a mod writes it
    let said = uw_names::said(&model.atlas, &thing);
    let written = said.as_deref().map_or(thing.as_str(), |said| said.split('(').next().unwrap_or(said));
    if let Some(text) = examples::language(&thing) {
        print!("{text}");
        return ExitCode::SUCCESS;
    }
    let mine = whereis::said(&dir, written, common.all);
    let used = mine.as_ref().map(|mine| mine.used.as_str()).unwrap_or_default();
    if let Some(mine) = mine.as_ref().filter(|mine| !mine.written.is_empty()) {
        print!("{}\n{used}", mine.written);
        return ExitCode::SUCCESS;
    }
    let told = explain::explain(&model, &thing, common.all);
    // a word of the mod itself; what the kit has under names like it says nothing of it
    if !used.is_empty() && told.as_ref().map_or(true, |text| text.starts_with(&format!("'{thing}' is not"))) {
        print!("{thing}\n{used}");
        return ExitCode::SUCCESS;
    }
    match told {
        Ok(text) => {
            print!("{text}");
            if let Some(said) = &said {
                println!("\nin UW: {said}");
            }
            print!("{}{used}", if used.is_empty() { "" } else { "\n" });
            ExitCode::SUCCESS
        }
        Err(message) => fail(&message),
    }
}

fn cmd_browse(args: &[String]) -> ExitCode {
    let common = match parse(args) {
        Ok(common) => common,
        Err(message) => return fail(&message),
    };
    let model = match load_named(common.atlas).and_then(|model| add_tr(model, common.tr)) {
        Ok(model) => model,
        Err(message) => return fail(&message),
    };
    match tui::run(&model, &common.words.join(" ")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => fail(&format!("terminal: {err}")),
    }
}

fn cmd_build(args: &[String]) -> ExitCode {
    let json = has_json_flag(args);
    if json {
        build::json_begin();
        setup::progress_to_stderr();
    }
    let mut opts = build::Options {
        dir: PathBuf::new(),
        atlas: None,
        kit: None,
        python: None,
        modules: None,
        install: true,
        debug: false,
        relock_native: false,
        relock: Vec::new(),
        save_break_ok: false,
        json: false,
        verbose: std::env::var_os("UW_VERBOSE").is_some(),
        experiment: None,
    };
    let mut dir = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = |flag: &str| it.next().map(PathBuf::from).ok_or(format!("{flag} needs a path"));
        let result = match arg.as_str() {
            "--debug" => {
                opts.debug = true;
                Ok(())
            }
            "--relock-native" => {
                opts.relock_native = true;
                Ok(())
            }
            "--save-break-ok" => {
                opts.save_break_ok = true;
                Ok(())
            }
            "--relock" => match it.next() {
                Some(path) => {
                    opts.relock.push(path.clone());
                    Ok(())
                }
                None => Err("--relock needs <table>.<id> (e.g. scripts.game_start) or `all`".to_owned()),
            },
            "--experiment" => match it.next() {
                Some(path) => {
                    opts.experiment = Some(PathBuf::from(path));
                    Ok(())
                }
                None => Err("--experiment needs a file (or - for stdin)".to_owned()),
            },
            "--no-install" => {
                opts.install = false;
                Ok(())
            }
            "--json" => {
                opts.json = true;
                Ok(())
            }
            "--verbose" | "-v" => {
                opts.verbose = true;
                Ok(())
            }
            "--atlas" => value("--atlas").map(|p| opts.atlas = Some(p)),
            "--kit" => value("--kit").map(|p| opts.kit = Some(p)),
            "--python" => value("--python").map(|p| opts.python = Some(p)),
            "--modules" => value("--modules").map(|p| opts.modules = Some(p)),
            _ if dir.is_none() => {
                dir = Some(PathBuf::from(arg));
                Ok(())
            }
            _ => Err(format!("unexpected argument '{arg}'\n{USAGE}")),
        };
        if let Err(message) = result {
            return if json { build::json_finish(false, Some(&message)) } else { fail(&message) };
        }
    }
    let Some(dir) = dir else {
        let message = format!("which mod folder should I build?\n{USAGE}");
        return if json { build::json_finish(false, Some(&message)) } else { fail(&message) };
    };
    opts.dir = dir;
    if json {
        build::json_event(serde_json::json!({"event": "start", "dir": opts.dir.display().to_string()}));
    }
    let result = if core_build::is_core_project(&opts.dir) { core_build::run(opts) } else { build::run(opts) };
    match result {
        Ok(()) => if json { build::json_finish(true, None) } else { ExitCode::SUCCESS },
        Err(message) => if json { build::json_finish(false, Some(&message)) } else { fail(&message) },
    }
}

/// True when `--json` is among `args` as a flag (not swallowed as another flag's value).
fn has_json_flag(args: &[String]) -> bool {
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--atlas" | "--kit" | "--python" | "--modules" | "--relock" | "--experiment" => {
                it.next();
            }
            "--json" => return true,
            _ => {}
        }
    }
    false
}

fn cmd_graph(args: &[String]) -> ExitCode {
    let mut depth = 4usize;
    let mut mermaid = false;
    let mut html: Option<PathBuf> = None;
    let mut json: Option<PathBuf> = None;
    let mut atlas = None;
    let mut tr_dir = None;
    let mut project: Option<PathBuf> = None;
    let mut words = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--depth" => match it.next().and_then(|d| d.parse().ok()) {
                Some(d) => depth = d,
                None => return fail("--depth needs a number"),
            },
            "--mermaid" => mermaid = true,
            "--html" => match it.next() {
                Some(p) => html = Some(PathBuf::from(p)),
                None => return fail("--html needs a file name"),
            },
            "--json" => match it.next() {
                Some(p) => json = Some(PathBuf::from(p)),
                None => return fail("--json needs a file name (for example flow.json)"),
            },
            "--atlas" => match it.next() {
                Some(p) => atlas = Some(PathBuf::from(p)),
                None => return fail("--atlas needs a path"),
            },
            "--project" => match it.next() {
                Some(p) => project = Some(PathBuf::from(p)),
                None => return fail("--project needs a mod folder"),
            },
            "--tr" => match it.next() {
                Some(p) => tr_dir = Some(PathBuf::from(p)),
                None => return fail("--tr needs a path"),
            },
            _ => words.push(arg.clone()),
        }
    }
    if let Some(dir) = project {
        return graph_project(dir, atlas, &words, depth, mermaid, html, json);
    }
    if let Some(path) = json {
        return graph_json(atlas, tr_dir, &words, &path);
    }
    if words.is_empty() {
        return fail(&format!("what should I draw?\n{USAGE}"));
    }
    let model = match load_named(atlas).and_then(|model| add_tr(model, tr_dir)) {
        Ok(model) => model,
        Err(message) => return fail(&message),
    };
    let query = words.join(" ");
    let Some(root) = model.resolve(&query) else {
        // Not exact: the same match list as `uw explain`.
        return match explain::explain(&model, &query, false) {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(message) => fail(&message),
        };
    };
    const MAX_NODES: usize = 120;
    if let Some(path) = html {
        let page = graph_export::html(&model, &root, depth, MAX_NODES);
        if let Err(err) = std::fs::write(&path, page) {
            return fail(&format!("{}: {err}", path.display()));
        }
        println!("wrote {} (open it in a browser)", path.display());
    } else if mermaid {
        print!("{}", graph_export::mermaid(&model, &root, depth, MAX_NODES));
    } else {
        print!("{}", graph::render_text(&graph::tree(&model, &root, depth)));
    }
    ExitCode::SUCCESS
}

/// `uw graph --json <file> [<thing>]`: writes the uw-flow/1 document for graph_viewer.
fn graph_json(atlas: Option<PathBuf>, tr_dir: Option<PathBuf>, words: &[String], path: &Path) -> ExitCode {
    let model = match load_named(atlas).and_then(|model| add_tr(model, tr_dir)) {
        Ok(model) => model,
        Err(message) => return fail(&message),
    };
    let mut roots = Vec::new();
    if !words.is_empty() {
        let query = words.join(" ");
        // A bare menu name (`start_phase_2`) is accepted too: the viewer only starts from menus.
        let found = model.resolve(&query).or_else(|| model.resolve(&format!("menu_{query}")));
        let Some(root) = found else {
            return fail(&format!("no single thing is called \"{query}\"; try `uw explain {query}`"));
        };
        let id = model.label(&root);
        roots.push(flow_json::Root { id, why: "chosen on the command line".into() });
    }
    // descriptions written by py/describe.py, found like the atlas (this or a parent folder)
    let desc = std::env::current_dir()
        .ok()
        .and_then(|cwd| cwd.ancestors().map(|d| d.join("kit-meta/aciklama")).find(|p| p.is_dir()))
        .map(|dir| flow_json::Descriptions::load(&dir))
        .unwrap_or_default();
    let doc = flow_json::flow(&model.atlas, roots, "uw graph --json", &desc);
    let missing: Vec<&str> = doc["roots"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["id"].as_str())
        .filter(|id| !doc["nodes"].as_array().is_some_and(|ns| ns.iter().any(|n| n["id"] == *id)))
        .collect();
    if !missing.is_empty() {
        return fail(&format!(
            "{} is not on the menu flow (graph_viewer starts from menus); try a menu_... name",
            missing.join(", ")
        ));
    }
    let text = match serde_json::to_string_pretty(&doc) {
        Ok(text) => text,
        Err(err) => return fail(&err.to_string()),
    };
    if let Err(err) = std::fs::write(path, text + "
") {
        return fail(&format!("{}: {err}", path.display()));
    }
    println!("{} -> {} (open it in graph_viewer)", flow_json::summary(&doc), path.display());
    ExitCode::SUCCESS
}

/// `uw graph --project <core mod folder> [--json <file>] [<menu>]`: the flow of a
/// core-language project (lowered, not the legacy parse), with unreachable menus marked.
fn graph_project(
    dir: PathBuf,
    atlas: Option<PathBuf>,
    words: &[String],
    depth: usize,
    mermaid: bool,
    html: Option<PathBuf>,
    json: Option<PathBuf>,
) -> ExitCode {
    let atlas_path = match crate::atlas_path(atlas) {
        Ok(path) => path,
        Err(message) => return fail(&message),
    };
    let atlas = match uw_atlas::Atlas::from_path(&atlas_path) {
        Ok(atlas) => atlas,
        Err(err) => return fail(&format!("{}: {err}", atlas_path.display())),
    };
    let desc = std::env::current_dir()
        .ok()
        .and_then(|cwd| cwd.ancestors().map(|d| d.join("kit-meta/aciklama")).find(|p| p.is_dir()))
        .map(|dir| flow_json::Descriptions::load(&dir))
        .unwrap_or_default();
    let query = words.join(" ");
    // Build once without roots to resolve a command-line menu name, then rebuild with it
    // marked as the root (lowering is deterministic, so the second pass is the same flow).
    let mut roots = Vec::new();
    if !query.is_empty() {
        let probe = match flow_json::flow_for_core_project(&dir, &atlas, Vec::new(), "uw graph --project", &desc) {
            Ok(doc) => doc,
            Err(message) => return fail(&message),
        };
        let Some(root) = flow_json::core_root(&probe, &query) else {
            return fail(&format!("no single menu is called \"{query}\" in this project; try a menu name it adds or extends"));
        };
        roots.push(flow_json::Root { id: root.id.clone(), why: "chosen on the command line".into() });
    }
    let doc = match flow_json::flow_for_core_project(&dir, &atlas, roots, "uw graph --project", &desc) {
        Ok(doc) => doc,
        Err(message) => return fail(&message),
    };
    if let Some(path) = json {
        let text = match serde_json::to_string_pretty(&doc) {
            Ok(text) => text,
            Err(err) => return fail(&err.to_string()),
        };
        if let Err(err) = std::fs::write(&path, text + "\n") {
            return fail(&format!("{}: {err}", path.display()));
        }
        println!("{} -> {} (open it in graph_viewer)", flow_json::summary(&doc), path.display());
        return ExitCode::SUCCESS;
    }
    if query.is_empty() {
        return fail("what should I draw? pass the menu name to start from (or --json for the whole flow)");
    }
    let Some(root) = flow_json::core_root(&doc, &query) else {
        return fail(&format!("no single menu is called \"{query}\" in this project"));
    };
    const MAX_NODES: usize = 120;
    if let Some(path) = html {
        let page = graph_export::html_from_flow(&doc, &root.id, depth, MAX_NODES);
        if let Err(err) = std::fs::write(&path, page) {
            return fail(&format!("{}: {err}", path.display()));
        }
        println!("wrote {} (open it in a browser)", path.display());
    } else if mermaid {
        print!("{}", graph_export::mermaid_from_flow(&doc, &root.id, depth, MAX_NODES));
    } else {
        print!("{}", graph::render_flow_text(&graph::tree_from_flow(&doc, &root.id, depth)));
    }
    ExitCode::SUCCESS
}

/// The UW folder (atlas, kit-meta, kit): dev repo checkout if present, else standalone data dir.
pub(crate) fn uw_home() -> Option<PathBuf> {
    setup::dev_repo_root().or_else(|| Some(setup::data_dir()))
}

/// A Windows `\\?\` long-path prefix removed (canonicalize adds it; it only confuses readers).
pub(crate) fn plain(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(rest) => PathBuf::from(rest),
        None => path,
    }
}

/// Resolves `dir` relative to `cwd`. When `dir` is `.` inside any subfolder of a core mod
/// (its `uw.toml` entry or `main.uw` in a parent folder, at any depth and under any folder name)
/// or a subfolder of a `uw create` project (`uw.lock` in a parent folder), walks up to the mod
/// root so bare `uw build` works without `cd ..`.
fn resolve_mod_dir_in(cwd: &Path, dir: &Path) -> PathBuf {
    let mut absolute = if dir == Path::new(".") {
        cwd.to_path_buf()
    } else if dir.is_absolute() {
        dir.to_path_buf()
    } else {
        cwd.join(dir)
    };
    if dir == Path::new(".")
        && !core_build::is_core_project(&absolute)
        && !absolute.join("uw.lock").is_file()
    {
        if let Some(mod_root) = absolute.ancestors().skip(1).find(|anc| core_build::is_core_project(anc))
        {
            absolute = mod_root.to_path_buf();
        } else if let Some(proj_root) =
            absolute.ancestors().skip(1).find(|anc| anc.join("uw.lock").is_file())
        {
            absolute = proj_root.to_path_buf();
        }
    }
    plain(absolute)
}

/// Resolves `dir` to an absolute path from the current working directory.
pub(crate) fn enter_home(dir: &Path) -> Result<PathBuf, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    Ok(resolve_mod_dir_in(&cwd, dir))
}

/// What kind of project folder `dir` is — shared by `uw check` and `uw build` so they never disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProjectKind {
    /// Core UW mod (`main.uw` at the root; other `.uw` files in any folders; `lib/` is libraries).
    Core,
    /// Whole-Native record export (`uw.lock`, made by `uw new <dir> --from native`).
    WholeTable,
    /// Legacy patch folder (`mod <name>` syntax, no `uw.lock`).
    LegacyFolder,
}

/// Classifies `dir` identically for `uw check` and `uw build`. A folder that mixes `uw.lock` (whole-Native
/// record export) with a core-language entry file (`uw.toml`'s `entry`, else `main.uw`) is rejected with
/// an actionable message, and an invalid or missing `uw.toml` entry is reported as an error.
pub(crate) fn detect_project(dir: &Path) -> Result<ProjectKind, String> {
    let entry = uw_core::project::entry_file_checked(dir)?;
    let uw_toml = dir.join(uw_core::project::UW_TOML_FILE);
    let has_lock = dir.join("uw.lock").is_file();
    if uw_toml.is_file() && !has_lock && !dir.join(&entry).is_file() {
        return Err(format!(
            "{}: entry = \"{entry}\" names a file that does not exist",
            uw_toml.display()
        ));
    }
    let is_core = core_build::is_core_project(dir);
    match (is_core, has_lock) {
        (true, true) => Err(format!(
            "{}: both `uw.lock` (a whole-Native record export from `uw new --from native`) and core-language `{entry}` are present; \
             core UW code (`var`, `import`, `fn`, `on`) does not belong inside a `uw.lock` export — \
             start a core mod in its own folder with `uw create <mod_name>`, or remove `{entry}` to edit exported Native records",
            dir.display()
        )),
        (true, false) => Ok(ProjectKind::Core),
        (false, true) => Ok(ProjectKind::WholeTable),
        (false, false) => Ok(ProjectKind::LegacyFolder),
    }
}

/// `uw create <name>`: start a new core UW mod (`<name>/main.uw` + a starter `<name>/features/` folder).
fn cmd_create(args: &[String]) -> ExitCode {
    if args.iter().any(|arg| arg == "--from") {
        return fail("for a whole-Native record export use `uw new <dir> --from native`; `uw create <mod name>` starts a core UW mod (`main.uw` at the root, other `.uw` files in any folder)");
    }
    let [name] = args else {
        return fail("usage: uw create <mod name>   (makes `<mod name>/main.uw` and a starter `features/` folder in this folder)");
    };
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return fail(&format!("mod name '{name}' may only use letters, digits and _"));
    }
    let dir = match enter_home(Path::new(name)) {
        Ok(dir) => dir,
        Err(message) => return fail(&message),
    };
    if dir.exists() {
        return fail(&format!("'{}' already exists; pick another mod name or delete it first", dir.display()));
    }
    let features = dir.join("features");
    if let Err(e) = std::fs::create_dir_all(&features) {
        return fail(&format!("{}: {e}", features.display()));
    }
    let entry = uw_core::project::entry_file(&dir);
    let entry_uw = dir.join(&entry);
    let starter = format!(
        "// {name} — UW mod entry point (`uw check`, `uw build`)\n\
         // Put .uw files in any folder you like and link them here with `import folder.file`\n\
         // (the file is `folder/file.uw`; `features/` is just a starter folder).\n\
         \n\
         on game.start {{\n\
             display.message(\"{name} loaded\")\n\
         }}\n"
    );
    if let Err(e) = std::fs::write(&entry_uw, starter) {
        return fail(&format!("{}: {e}", entry_uw.display()));
    }
    println!("created {} ({entry}, plus a starter features/ folder)", dir.display());
    println!("next:  cd {name}   then   uw check   or   uw build");
    ExitCode::SUCCESS
}

/// `uw build [dir] [flags]`: no folder = this folder. Uses [`detect_project`] so `uw check` and
/// `uw build` always choose the same project mode (or report the exact same error).
fn cmd_build_any(args: &[String]) -> ExitCode {
    let json = has_json_flag(args);
    if json {
        setup::progress_to_stderr();
    }
    let mut rest: Vec<String> = args.to_vec();
    // The folder is the first word that is not a flag nor a flag's value.
    let given = build_folder_index(&rest);
    let dir = match given {
        Some(i) => PathBuf::from(rest.remove(i)),
        None => PathBuf::from("."),
    };
    let early_fail = |message: &str| -> ExitCode {
        if json {
            build::json_begin();
            build::json_finish(false, Some(message))
        } else {
            fail(message)
        }
    };
    let dir = match enter_home(&dir) {
        Ok(dir) => dir,
        Err(message) => return early_fail(&message),
    };
    let dir = dir.canonicalize().unwrap_or(dir);
    let dir_text = dir.display().to_string();
    let dir_text = dir_text.strip_prefix(r"\\?\").unwrap_or(&dir_text).to_string();
    let dir = PathBuf::from(&dir_text);
    let kind = match detect_project(&dir) {
        Ok(kind) => kind,
        Err(message) => return early_fail(&message),
    };
    let mut forwarded = vec![dir_text];
    forwarded.extend(rest);
    match kind {
        // The A6.0 hook lives in the core/legacy overlay sequence (`build::build_checked_with`);
        // a whole-table build writes its modules by another route, so refuse the flag there
        // with a clear message instead of letting it fall through as an unknown argument.
        ProjectKind::WholeTable if forwarded.iter().any(|a| a == "--experiment") => early_fail(
            "--experiment is supported for core and legacy `uw build` projects only; this is a \
             whole-table (uw.lock) project (its overlay is written by `uw build-project`): \
             remove --experiment, or run `uw experiment` on a built folder instead",
        ),
        ProjectKind::WholeTable => build_project::cmd(&forwarded),
        ProjectKind::Core | ProjectKind::LegacyFolder => cmd_build(&forwarded),
    }
}

/// Index of the folder argument in `uw build` args: the first word that is not a flag nor a
/// flag's value. `--experiment <file|->` is a value flag (`-` counts as its value), so its
/// argument is never mistaken for the folder; value-less flags take one step.
fn build_folder_index(args: &[String]) -> Option<usize> {
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--atlas" | "--kit" | "--python" | "--modules" | "--experiment" => i += 2,
            flag if flag.starts_with('-') => i += 1,
            _ => return Some(i),
        }
    }
    None
}

/// The kit's atlas, else one read from the game's own Native.
pub(crate) fn find_atlas() -> Option<PathBuf> {
    setup::find_existing_atlas(None).or_else(|| {
        setup::game_atlas().unwrap_or_else(|message| {
            eprintln!("the game's Native does not read: {message}");
            None
        })
    })
}

/// `uw rename module <old.uw> <new.uw> [<dir>]` (C1.4): moves a core project file keeping its saved names.
fn rename_module(args: &[String]) -> ExitCode {
    let (old, new, dir) = match args {
        [old, new] => (old, new, Path::new(".")),
        [old, new, dir] => (old, new, Path::new(dir.as_str())),
        _ => return fail("usage: uw rename module <old file> <new file> [<project dir>], e.g. x.uw a/x.uw"),
    };
    let dir = match enter_home(dir) {
        Ok(dir) => dir,
        Err(message) => return fail(&message),
    };
    match core_build::rename_module(&dir, old, new) {
        Ok(done) => {
            println!("{done}");
            ExitCode::SUCCESS
        }
        Err(message) => fail(&message),
    }
}

pub(crate) fn fail(message: &str) -> ExitCode {
    eprintln!("error: {message}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod fmt_cmd_tests {
    use super::*;

    fn fmt_args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn fmt_temp(name: &str) -> PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "uw-fmt-cli-{}-{name}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fmt_temp_files(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".tmp"))
            .collect()
    }

    #[test]
    fn fmt_args_parse_and_reject_conflicts() {
        let (opts, cfg) = fmt_parse_args(&fmt_args(&[
            "--max-width", "80", "--indent", "tab", "--line-ending", "crlf", "--check", "a.uw",
        ]))
        .unwrap();
        assert_eq!(opts.paths, vec![PathBuf::from("a.uw")]);
        assert!(opts.check && !opts.write);
        assert_eq!(cfg.max_width, 80);
        assert_eq!(cfg.indent, uw_fmt::Indent::Tab);
        assert_eq!(cfg.line_ending, uw_fmt::LineEnding::Crlf);
        let (_, cfg) = fmt_parse_args(&fmt_args(&["--indent", "spaces", "--indent-width", "2"])).unwrap();
        assert_eq!(cfg.indent, uw_fmt::Indent::Spaces(2));
        for bad in [
            vec!["--nope"],
            vec!["--write", "--check", "a.uw"],
            vec!["--write", "--diff", "a.uw"],
            vec!["--lines", "0-2"],
            vec!["--lines", "5-2"],
            vec!["--indent-width", "0"],
            vec!["--max-width", "0"],
            vec!["--indent", "tabs"],
            vec!["--line-ending", "mac"],
            vec!["--stdin", "a.uw"],
            vec!["--stdin", "--write"],
            vec!["--indent", "tab", "--indent-width", "2"],
        ] {
            assert!(fmt_parse_args(&fmt_args(&bad)).is_err(), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn fmt_atomic_write_replaces_preserves_read_only_and_leaves_no_temp() {
        let dir = fmt_temp("atomic");
        let file = dir.join("a.uw");
        std::fs::write(&file, "const A=1\n").unwrap();
        fmt_write_atomic(&file, "const A = 1\n").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "const A = 1\n");
        assert!(fmt_temp_files(&dir).is_empty(), "no temp file remains: {:?}", fmt_temp_files(&dir));
        // Read-only targets are still replaced atomically and keep their read-only bit.
        let mut perms = std::fs::metadata(&file).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&file, perms).unwrap();
        fmt_write_atomic(&file, "const A = 2\n").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "const A = 2\n");
        assert!(std::fs::metadata(&file).unwrap().permissions().readonly());
        let mut perms = std::fs::metadata(&file).unwrap().permissions();
        perms.set_readonly(false);
        std::fs::set_permissions(&file, perms).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fmt_unified_diff_and_json_shapes() {
        let diff = fmt_unified_diff("const A=1\nconst B=2\n", "const A = 1\nconst B=2\n", "x.uw");
        assert!(diff.starts_with("--- x.uw\n+++ x.uw\n@@ -1,2 +1,2 @@\n"), "{diff}");
        assert!(diff.contains("-const A=1\n+const A = 1\n const B=2\n"), "{diff}");
        assert_eq!(fmt_unified_diff("same\n", "same\n", "x.uw"), "");
        let ok: serde_json::Value = serde_json::from_str(&fmt_json_line("a.uw", true, true, None)).unwrap();
        assert_eq!(ok["file"], "a.uw");
        assert_eq!(ok["changed"], true);
        assert_eq!(ok["ok"], true);
        assert!(ok.get("reason").is_none());
        let bad: serde_json::Value =
            serde_json::from_str(&fmt_json_line("b.uw", false, false, Some("parse error"))).unwrap();
        assert_eq!(bad["ok"], false);
        assert_eq!(bad["reason"], "parse error");
    }

    #[test]
    fn fmt_directory_scan_skips_hidden_target_nested_std_and_includes_entry() {
        let root = fmt_temp("scan");
        std::fs::create_dir_all(root.join("features")).unwrap();
        std::fs::create_dir_all(root.join(".hidden")).unwrap();
        std::fs::create_dir_all(root.join("target")).unwrap();
        std::fs::create_dir_all(root.join("nested")).unwrap();
        std::fs::create_dir_all(root.join("std")).unwrap();
        std::fs::write(root.join("main.uw"), "const A=1\n").unwrap();
        std::fs::write(root.join("features").join("a.uw"), "const B=1\n").unwrap();
        std::fs::write(root.join(".hidden").join("x.uw"), "const X=1\n").unwrap();
        std::fs::write(root.join("target").join("y.uw"), "const Y=1\n").unwrap();
        std::fs::write(root.join("nested").join("main.uw"), "const N=1\n").unwrap();
        std::fs::write(root.join("std").join("z.uw"), "const Z=1\n").unwrap();
        let (files, locks) = fmt_collect_targets(&[root.clone()]).unwrap();
        let names: Vec<String> = files.iter().map(|(shown, _)| shown.replace('\\', "/")).collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names.iter().any(|n| n.ends_with("main.uw")), "{names:?}");
        assert!(names.iter().any(|n| n.ends_with("features/a.uw")), "{names:?}");
        assert_eq!(locks, vec![root.clone()]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn fmt_cli_read_write_refusal_lines_and_quiet() {
        let dir = fmt_temp("cli");
        let file = dir.join("main.uw");
        let other = dir.join("other.uw");
        std::fs::write(&file, "const   A=1\n").unwrap();
        std::fs::write(&other, "const B = 2\n").unwrap();
        let path = file.display().to_string();
        let other_path = other.display().to_string();
        let dir_path = dir.display().to_string();
        // Default read mode: reports a difference, writes nothing.
        assert_eq!(fmt_cmd(&fmt_args(&[&path])), ExitCode::from(1));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "const   A=1\n");
        assert_eq!(fmt_cmd(&fmt_args(&["--quiet", &dir_path])), ExitCode::from(1));
        // --check clean / --json shapes.
        assert_eq!(fmt_cmd(&fmt_args(&["--check", &dir_path])), ExitCode::from(1));
        assert_eq!(fmt_cmd(&fmt_args(&["--json", "--check", &other_path])), ExitCode::SUCCESS);
        assert_eq!(fmt_cmd(&fmt_args(&["--diff", &path])), ExitCode::from(1));
        // --write rewrites atomically, then the project is clean.
        assert_eq!(fmt_cmd(&fmt_args(&["--write", &dir_path])), ExitCode::SUCCESS);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "const A = 1\n");
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "const B = 2\n");
        assert!(fmt_temp_files(&dir).is_empty());
        assert_eq!(fmt_cmd(&fmt_args(&["--check", &dir_path])), ExitCode::SUCCESS);
        // A refusal leaves the bad file byte-identical, exits 2, still formats the good one.
        let bad = dir.join("bad.uw");
        std::fs::write(&bad, "fn broken( {\n").unwrap();
        std::fs::write(&file, "const   C=3\n").unwrap();
        assert_eq!(fmt_cmd(&fmt_args(&["--write", &dir_path])), ExitCode::from(2));
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), "fn broken( {\n");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "const C = 3\n");
        std::fs::remove_file(&bad).unwrap();
        // --lines only touches a complete top-level item in range.
        std::fs::write(&file, "const A=1\n\nconst B=2\nconst C=3\n").unwrap();
        assert_eq!(fmt_cmd(&fmt_args(&["--lines", "3-3", &path])), ExitCode::from(1));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "const A=1\n\nconst B=2\nconst C=3\n");
        // Invalid UTF-8 is refused and untouched.
        let bytes_file = dir.join("bytes.uw");
        std::fs::write(&bytes_file, b"const A=1\n\xff").unwrap();
        assert_eq!(fmt_cmd(&fmt_args(&["--write", &bytes_file.display().to_string()])), ExitCode::from(2));
        assert_eq!(std::fs::read(&bytes_file).unwrap(), b"const A=1\n\xff");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fmt_write_holds_the_project_lock_and_changes_nothing_when_busy() {
        let dir = fmt_temp("lock");
        let file = dir.join("main.uw");
        std::fs::write(&file, "const   A=1\n").unwrap();
        let lock = rename::ProjectLock::hold(&dir).expect("first owner");
        let code = fmt_cmd(&fmt_args(&["--write", &dir.display().to_string()]));
        assert_eq!(code, ExitCode::from(2));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "const   A=1\n");
        drop(lock);
        let code = fmt_cmd(&fmt_args(&["--write", &dir.display().to_string()]));
        assert_eq!(code, ExitCode::SUCCESS);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "const A = 1\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_section_keeps_only_the_named_commands_blocks() {
        // Tur11-P1: `uw <cmd> --help` prints only that command's section(s), continuations included.
        let new_section = usage_section("new");
        assert!(new_section.contains("uw new <dir> --empty"), "{new_section}");
        assert!(new_section.contains("refuses a folder that already has files"), "{new_section}");
        assert!(!new_section.contains("\n  uw build"), "other commands stay out:\n{new_section}");
        // `build` has two usage blocks; both belong to the section.
        let build_section = usage_section("build");
        assert!(build_section.contains("uw build [folder]"), "{build_section}");
        assert!(build_section.contains("uw build <mod folder>"), "{build_section}");
        assert!(!build_section.contains("\n  uw new"), "{build_section}");
        assert!(usage_section("no-such-command").is_empty());
    }

    #[test]
    fn resolve_mod_dir_walks_up_from_features_and_keeps_mod_root() {
        let base = std::env::temp_dir().join(format!("uw-resolve-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let mod_root = base.join("company");
        let features = mod_root.join("features");
        std::fs::create_dir_all(&features).unwrap();
        std::fs::write(mod_root.join("main.uw"), "import hub\n").unwrap();
        std::fs::write(features.join("hub.uw"), "fn foo() {}\n").unwrap();

        // Running `uw build` directly inside the mod folder returns the mod folder.
        assert_eq!(resolve_mod_dir_in(&mod_root, Path::new(".")), mod_root);
        // Running `uw build` inside `features/` walks up to the mod root.
        assert_eq!(resolve_mod_dir_in(&features, Path::new(".")), mod_root);
        // Passing an explicit path from parent keeps that path.
        assert_eq!(resolve_mod_dir_in(&base, Path::new("company")), mod_root);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_mod_dir_walks_up_from_any_subfolder_to_first_main_uw() {
        let base = std::env::temp_dir().join(format!("uw-resolve-any-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        // Free layout: no `features/` folder, and the root is found from any depth.
        let mod_root = base.join("free_mod");
        let deep = mod_root.join("sistemler").join("ekonomi").join("pazar").join("fiyat");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(mod_root.join("main.uw"), "import sistemler.ekonomi.pazar.fiyat\n").unwrap();
        // A lone `.uw` file in a subfolder does not make that subfolder the project root.
        std::fs::write(deep.join("notlar.uw"), "var x = 1\n").unwrap();
        assert_eq!(resolve_mod_dir_in(&deep, Path::new(".")), mod_root);
        assert_eq!(resolve_mod_dir_in(&mod_root.join("sistemler"), Path::new(".")), mod_root);

        // The nearest `main.uw` above is the root: a nested core project stops the walk.
        let inner = mod_root.join("sistemler").join("ic_mod");
        let inner_deep = inner.join("a").join("b").join("c");
        std::fs::create_dir_all(&inner_deep).unwrap();
        std::fs::write(inner.join("main.uw"), "import a.b.c.x\n").unwrap();
        assert_eq!(resolve_mod_dir_in(&inner_deep, Path::new(".")), inner);

        // A folder holding its own `main.uw` stays itself.
        assert_eq!(resolve_mod_dir_in(&inner, Path::new(".")), inner);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn experiment_flag_value_is_never_the_folder_or_a_json_flag() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        // `--experiment <file|->` consumes its value wherever it stands, so the folder search
        // (and the `--json` scan) skip it — `-` is a value, never the folder.
        assert_eq!(build_folder_index(&args(&["--experiment", "deney.py", "proj"])), Some(2));
        assert_eq!(build_folder_index(&args(&["--experiment", "-", "proj"])), Some(2));
        assert_eq!(build_folder_index(&args(&["proj", "--experiment", "deney.py"])), Some(0));
        assert_eq!(build_folder_index(&args(&["--json", "--experiment", "-"])), None);
        assert!(!has_json_flag(&args(&["--experiment", "--json"])));
        assert!(has_json_flag(&args(&["--experiment", "deney.py", "--json"])));
    }
}
