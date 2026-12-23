# Architecture

## 1. Principle: the Module System is assembly, UW is Python

UW is a general-purpose, high-level language targeting the Warband 1.174 virtual machine. It is neither a small patching tool nor a library of ready-made mechanics.

- **No built-in mechanics.** The compiler knows only general language constructs (`const`, `var`, `let`, `fn`, `if` / `else`, `for`, `while ... max N` with `break` / `continue`, tuples, aggregates (`count`, `sum`, ...), `every`, `after`, `on`, `ui.*`; current front end, v1 list: DIL_V1 §2). Gameplay mechanics are user code in `.uw` files of the mod (any folder; `features/` is only a convention).
- **Words come from the game.** Engine objects (`agent`, `troop`, `party`, `faction`, `scene`, `menu`, `item`, `quest`, ...), their properties and methods, and the engine constants are generated from the Module System 1.171 kit (`kit-meta/easy/ops.json`, `kit-meta/easy/constants.json`, `kit-meta/records/*.toml`), never invented.
- **No ceiling.** The goal is access to all 1,060 operations, the trigger and `game_*` hooks, and the 27 tables without leaving the language. Assembly-level burdens are the compiler's job: register conflicts, fixed-point scaling, `slots.lock`, `try_begin` / `neg|` / `this_or_next|` flags, a single frame/clock dispatcher and a single HUD presentation.

## 2. Build pipeline

There are two. Mods made with `uw new` (the language of [guide.md](guide.md), `native_text = 4` in `uw.toml`) need only
the installed game:

```
 the game's text + your own *.uw, in any folder
      |
      v  uw_core::pascal    reads the Pascal form into plain lines (loops, screens, records, cards, talks)
      v  uw_core::native    one plain line -> operations, by the words of kit-meta/easy
      v  uw_decomp::project puts `extend`, `like` and new records together with the game's
      v  uw_decomp::txt     writes the game's .txt files; numbers in saves are kept by uw.lock
 <Warband>/Modules/<mod>/
```

`uw play`, `uw test` and `uw balance` run the same records in `uw_sim`, without writing a module.

The rest of this section is the older one, for mods in the classic syntax (`uw create`, [guide-classic.md](guide-classic.md)),
which runs the Module System kit:

```
 main.uw + project *.uw in any folders (+ slots.lock)
      |
      v  uw_core   parse -> lower -> schedulers / HUD / fixed-point math / slot lock
 Lowered (scripts, triggers, presentations, menu and script additions, records)
      |
      v  uw_cli::core_build -> uw_check   verify every name against the atlas, suggest close names
 Checked (verified module patches and new records)
      |
      v  uw_emit   wrappers for changed modules + uw_runtime.py + ID_*.py pre-writes
 target/uw-build/<mod>/staging/   an isolated copy of the Module System
      |
      v  uw_kitrun   runs the kit's process_*.py steps with Python 2.7 (-B -E -s)
 Compiled .txt files
      |
      v  uw_cli::build   installs only into a folder carrying UW's own .uw-installed marker
 <Warband>/Modules/<mod>/
```

The build also writes `sourcemap.json` (script name and operation index to `.uw` file and line) next to the staging
copy. `uw log` reads Warband's `rgl_log.txt` and uses that map to turn script errors into `file:line` messages.
`uw build --debug` adds trace operations that print, in game, each part of a `when` condition with `yes` / `NO`.

## 3. Crates

| Crate | Role |
|---|---|
| `uw_core` | Main language front end (target design DIL_V1; CORE-v0 = current state): block-syntax parser, lowering (`lower/`), kit vocabulary binding (`lower/kit.rs`), schedulers (`lower/time.rs`), HUD compiler (`lower/ui.rs`), classes (`lower/class.rs`), kept text (`lower/text_runs.rs`), `wait`/`start` flows (`lower/flow.rs`), the built-in standard library written in UW (`std/*.uw`), aggregates (`lower/agg.rs`), tuples (`lower/tuple.rs`), slot lock (`slots.rs`) and the Native-as-UW viewer (`view.rs`). |
| `uw_easy` | Generates the readable vocabulary for kit operations and constants (`kit-meta/easy/`). |
| `uw_atlas` | Index of the kit's identifiers, operations, constants and tables (`atlas.json` reader). |
| `uw_check` | Name, type and reference checker; produces the `Checked` patch and record representation. |
| `uw_emit` | Emits the Python 2.7 staging wrappers (`module_*.py`), `uw_runtime.py` helpers and `ID_*.py` pre-writes. |
| `uw_kitrun` | Builds a clean staging copy of the kit on every build and runs its `process_*.py` scripts; the kit folder is never written. |
| `uw_core::native` | The text of Native's code in a `uw new <mod>` project (`native_text = 3` in `uw.toml`; 2 is the same text with the kit's names, `uw_atlas::speech` gives the new ones): one statement is one operation; the writer proposes, the reader (`native::read`) decides, and `uw_cli::readable` refuses to write a record that does not read back as itself. `native::tidy` joins several operations into one line and keeps Native's own operations for lines nobody changed. Record shapes: `uw_decomp::records::form`; taken-out records: `uw_decomp::project::removed`; editors: `uw_cli::lsp::native_text`. |
| `uw_decomp` | Decompiler turning Native's operation blocks and table records into readable UW (`uw roundtrip`, `uw new --from native`, `uw view`). |
| `uw_diag` | Source spans, line/column calculation and "did you mean ...?" diagnostics. |
| `uw_cli` | The `uw` command-line tool, including the core project build (`core_build.rs`) and the game log reader (`log.rs`). For `uw new` projects: `play.rs` (menus, talk and the map in the terminal), `play/robot.rs` (`uw test`), `play/balance.rs`, `compare.rs`, `source.rs` (opens a Module System source folder), `fields.rs` (a modder's own fields; their slot numbers stay in `fields.lock`). |
| `uw_sim` | Runs operation blocks without the game. A block is prepared once (`ready.rs`: names of operations as an enum from `known.rs`, places of locals and globals), then run by `ops.rs` / `v09.rs`; a copy of a game shares what did not change (`shared.rs`, `slots.rs`). |
| `uw_studio` | UW Studio windowless core library (no binary, no window): the `rawops.json` model + xref (`engine.rs`, format `uw-rawops/1`, xref keyed by stable block labels, not text offsets), decompile-folder loading (`storage.rs`) and the `uw-flow/1` model/projection (`data.rs`, `flow_from_rawops`). The desktop app is **Tauri v2 + React** under `studio/` (`studio/src-tauri/` shell → this library; `studio/src/` front end, 14 dockview panel kinds + Explorer sidebar — measured 2026-12-10: 15 folders under `studio/src/panels/` = welcome, editor, flow, decompile, console, problems, forge, photo, model3d, play, translate, atlas, team, assets as dock panels, plus explorer mounted in the `SideBar` component, not a dock panel). The old egui shell is archived (`docs/arsiv/uw_studio_egui_kabugu/`); its dead `layout.rs`/`text.rs` remnants were deleted in the 2026-12-10 cleanup (T5). |
| `uw_syntax`, `uw_lower` | Older record-oriented front end (files starting with `mod <name>`), kept for compatibility and golden tests; retiring (ROADMAP E14 bridge, G9 delete). |

## 4. Design rules

0. **A Pascal project (`native_text = 4`) is built without the kit.** `uw_decomp/src/txt/write.rs` writes the game's `.txt` files from the records; `UW_WITH_KIT=1` still runs the kit's own steps, to compare the two. The rules on the kit below are for the other kinds of project. What the project was last read as is kept in its `target/uw-cache/` (`uw_cli/src/kept.rs`), keyed by the content of every project file, the atlas and the program itself; `UW_NO_CACHE=1` reads everything anew.
1. **The kit is read-only.** The Module System folder is never written; builds run in a fresh staging copy.
2. **Native plus difference, deterministic.** Records the modder did not touch stay byte-identical to Native. The same input yields the same output on every machine.
3. **Save-game safety.** Slot numbers for object fields (for example `var agent.stamina`) are locked in `slots.lock`. The file only grows; the number of a deleted field is not reused. Since A0 (2026-12-02) fields start above the kit's own slot ranges (`kit-meta/slot_bases.toml`), registers come from Native-free pools (`kit-meta/registers.toml`) and lists live on the hidden troop `trp_uwstore`; lock format 2 is ROADMAP B1.4. Since C1.4 `slots.lock` also has a `[modules]` table (file path to engine-name part, so a module keeps its script and global names); `uw rename module <old> <new>` moves a file together with its entry.
4. **One dispatcher, one HUD.** However many feature files exist, the compiler emits at most one campaign-clock trigger (`script_uw_game_clock`), one frame trigger and one start trigger per mission (`script_uw_mission_frame`), and one shared HUD presentation (`prsnt_uw_hud`). Work with the same period is spread across time slices, and the per-frame operation cost is reported.
5. **Transparent fixed point.** All numbers in the language are thousandths-fixed-point (`0.5` is `500`). The compiler converts scale at engine boundaries (using the parameter information in `ops.json`) and preserves it across multiplication and division.
6. **Engine hooks and overrides are data-driven.** `on game.<hook>` (`lower/items.rs` `game_hook_item`) accepts every hook in `kit-meta/hooks.toml` (the kit's 49 `game_*` scripts) and `kit-meta/engine_hooks.toml` (scripts the 1.174 engine looks up by name but the kit lacks; names from `rgl_log.txt`, answer channels only once a game test showed them). A kit hook gets the listener appended after its Native body (`hook_appends`); an engine-only hook becomes a new script (`hook_scripts`). Each listener is wrapped in its own `try_begin … try_end`, and `reg0` is saved and restored around it when the hook answers through `reg0`. `override script.<name>` (`override_item`) has four forms: replace (one owner per script, `native_replaced`), `when false` (empty body), `native()` wrap (before part prepended, after part appended, wraps chain in import order), and `-> number` on a hook (answer through `set_trigger_result`, copied into `reg0` because Native's callers sum it from there). Parameter kinds come from the written kind, then the kit's hook comment (`Hook::param_kind`, `lower/kit.rs`), then the parameter name; an object read as a plain number would be divided like a UW number. Menus, dialog lines and records are not overridable yet (ROADMAP E11).
7. **`native.lock`.** `crates/uw_core/src/native_lock.rs` reads and writes the lock of fingerprints (`sha1(repr(entry))`, computed by the kit's Python in `py/uw_runtime.py` `fingerprint` / `expect`) of every Native script a mod overrides or wraps; `crates/uw_cli/src/native_guard.rs` wires it into `uw build`: a changed Native script stops the build before anything is installed, until `--relock <table>.<id>` / `--relock all`. The file grows only, like `slots.lock`. Locked: overridden scripts, whole-record overrides (every table with a ref_tag) and menus whose opening block is replaced; not locked: menu text, option edits, `native()` wraps, dialog lines (ROADMAP E8k). `crates/uw_cli/src/anlam.rs` serves the kit's meaning and trap notes (`kit-meta/anlam/`, embedded) to `uw explain` and as `note: kit trap` lines in build errors.
8. **Kit readers are generated, not listed.** Getters whose object is not their own subject (`store_character_level(<destination>, <troop_id>)`) become both a call (`game.character_level(troop.player)`) and a word of the object's kind (`troop.player.character_level`, `player.character_level`) by one rule over every kit operation of that shape (`foreign_object_getters`, `lower/kit.rs`; test `crates/uw_core/tests/foreign_getters.rs`).
9. **Safe installation.** `uw build` overwrites only a mod folder carrying its own `.uw-installed` marker, never a Warband mod the user installed by hand.

## 5. Feature adı ve modül adı

Every project `.uw` file carries two different names; keep them apart.

- **Feature name** (`ast::File::feature`) is the name the mod's code uses for the file's namespace (`stamina.MAX`, `import` bindings). `read_project` in `crates/uw_cli/src/core_build.rs` derives it from the project scan: a file whose stem is unique in the project keeps its stem byte-for-byte (`features/sistemler/stamina.uw` → `stamina`; existing names and locks stay unchanged). Only files sharing a stem get a path-derived feature from `module_part` (`ozellikler/stamina.uw` → `ozellikler_stamina`, `_2`/`_3` on clashes in sorted path order). It follows the free folder layout and is recomputed on every scan, so adding a same-named file or moving a file can change it; an import binding (`import a.b as x`, stored in `File::bindings` by `imported_files`) changes only how the importer's code spells the target.
- **Module name** (`ast::File::module`) is the engine-name part: every name that goes into the game or a lock is built from it — script names `uw_<module>_<name>`, generated globals `$uw_<module>_<name>`, and kept list/text/class names (`uwlist_<module>_…`, `uwtext_<module>_…`, `uwclass_<module>_…`). `assign_modules` in `crates/uw_cli/src/core_build.rs` takes it from the file's `[modules]` entry in `slots.lock` (format 2, path → part); a file seen for the first time gets `module_part(path)` (`features/sistemler/stamina.uw` → `sistemler_stamina`, `features/mill.uw` → `mill`, root `kok.uw` → `kok`, `lib/sight.uw` → `lib_sight`, `main.uw` → `main`). A lock from before `[modules]` keeps each file's stem (the older rule).
- **Why separate.** The feature name serves the language's namespaces and may be recomputed from the folder layout; the module name is what saved games, `slots.lock` and generated engine names already contain, so it must stay tied to the file itself. `[modules]` binds the module name to the file's path: a file moved by hand leaves a new path alongside a gone entry, and `assign_modules` refuses the build (old saved names would change) with a message pointing at `uw rename module`. That command moves the file, moves its `[modules]` entry, and rewrites every `import` line reaching it (adding `as <old bound>` when the bound name would change); all edits are staged first and rolled back on failure. UW Studio's Explorer move updates the same entry for `.uw` files and folders holding them (refusing or rolling back the move if the lock cannot be written) and reminds the modder to update the import line.
