# Changelog

## Unreleased

- **A field on an object that is not there is safe:** with `last = none`, `last.hits` reads 0 and `last.hits = 3` does nothing (also `pos` and list fields); it used to be a script error in game. `uw build --debug` prints the line. Objects from `for a in agent` cost nothing more.
- **More mistakes caught by the build:** a written index past the end of a class's list field; `wait` in an answer to the engine (`override script.game_x -> number`); a warning when a flow that waits seconds is only started on the map, where seconds stand still.
- **Words of earlier drafts** (`int`, `yesno`, `record`, `group`, `pub`, `flow fn`, `wrap`, `disable`) say what to write today. `migrate to N { … }` is read and says what it waits for.
- **The grammar of the language** is written down in full (`docs/dil/CORE-v0.md`, Appendix A) and a test keeps its words equal to the parser's.
- **A flow can run another flow:** `wait f(x)` goes on when `f` has ended, `let x = wait f()` takes its answer. A `let` in a block no longer writes over an outer name it hides across a `wait`, and a handle names one run: an old handle never sees or cancels a later run of the same flow.
- **`override` reaches all 27 kit tables:** triggers by number (`trigger[n]`, `simple_trigger[n]`, `mission_template.<name>[n]`, `presentation.<name>[n]`), names the kit repeats (`item.tutorial_sword#2`), and `if c { … } else { native() }` in options, dialog lines and triggers. **Fix:** every `override dialog.<state>[n]` body failed in the build (two arguments were swapped).
- **Engine hooks with two answers:** `override script.game_get_item_extra_text(..) -> (text, color)`, `-> (text, bool)` for notes, `-> (number, number)` for `reg0` + `reg1`. An empty `override script.x { }` warns and points to `when false`.
- **`native.lock` also covers** replaced menu options, dialog lines and triggers. The build ends with a list of every Native entry the mod changes and whether it is locked (also in `report.txt`).
- **`uw view dialog.<state>`, `menu.<name>`, `script.<name>`** print the names `override` takes.
- **`uw create <name>` starts a mod in the UW language** (`main.uw` + `features/`). **Behaviour change:** the whole-Native export is now only `uw new <folder> --from native`. `uw check` and `uw build` always agree on what kind of project a folder is.
- **304 of the kit's 306 readers have a word** (`item.weight`, `faction.color`, `entry_point.position(0)`), and all 45 overlay operations can be called (`ui.check_box()`, `ui.text_box()`, …; `trigger.text` reads a text box). **Fix:** bit operations on kit constants (`text.flag.center_justify | …`) gave 0. Probe mod: `examples/probes/ui_probe`.
- **Fix:** `x + f()` reads `x` before `f` runs, also when `f` changes `x`.
- **`uw build --debug`:** a class constructor with no free row, and a read or write on a freed instance, print a line in game.
- **Example mod, Kalradya: Mürekkep Yolu** (`examples/merchant/`): a three-city trade route with real cargo, deadlines, reputation and a ledger.
- **Fix (`wait 1 day`, `after 3 days`):** started right after a new game began, they ended up to 6 hours early (the engine's hour counter still reads 0 at 6 in the morning).
- **Your own events:** declare with `event quest_done(q: number)`, raise with `emit quest_done(3)`, listen from any file with `on quests.quest_done(q) when q == 3 { … }`. An event that would raise itself forever is a build error.
- **`wait` inside `if`, `for` and `while`, and `return` in a flow:** `for i in 0..3 { spawn(i); wait 2 seconds }` works as written. `break`, `continue` and `return` work around a `wait`; a `for` with a `wait` goes over a range or a list. A loop that turns without meeting a `wait` goes on in the next frame after 100 turns, so it cannot freeze the game.
- **Fix (names in blocks):** a `let`, `for` variable or `let (a, b)` inside a block no longer writes over an outer name it hides: `let n = 1; if c { let n = 2 }` leaves the outer `n` at 1.
- **`list[5] of number`** is accepted (the same as `list[5]`), also for class fields and parameters.
- **Fix (`override` `when`):** the condition is checked for side effects like every other `when`, and `reg0` is saved around it so neither the new body nor Native's body sees the condition's value. A `when` split on `game_start` no longer pulls `on game.start` code into the Native branch.
- **Fix (`-> text` answers):** a `-> text` function must return a text on every path; a path that fell through used to hand back whatever string register was left. `game_get_multiplayer_game_type_enum` answers in `reg0` + `reg1`, so a single `-> number` is now rejected.
- **Fix (`native.lock`, std):** a menu override with `when` is locked because it keeps Native's enter block in its `else_try`; a standard-library function called only from an `override` is no longer dropped as unused.
- **Kit trap notes on every error path (L3k):** `uw build` (old/core/record projects), `uw check` (text and `--json` help), `uw log` (SCRIPT ERROR opcode shown as the operation name from `kit-meta/easy/ops.json`) and the VS Code core hover ("Kit tuzağı" line) show the matching trap note.
- **`override` answers text and may be conditional:** `override script.game_X(p) -> text { return "…" }` (channel from the kit's comment: `s0` or `result_string`), `-> number` on `reg0`-only hooks; `override script.x when c { … }` (new body if `c` holds, Native's otherwise), `override menu.x when c {…}`. **Behaviour change:** an untyped number parameter of an override is now read at x1000 scale (before, `amount >= 100` really compared against 100.000).
- **`native.lock` covers more:** whole-record overrides (every table with a ref_tag; repeated names as `name#n`) and menus whose opening block you replace are locked too. Not locked: menu text, option edits, `native()` wraps, dialog lines.
- **`uw explain <name>` shows the kit's meaning and trap notes** (`kit-meta/anlam/`, built into `uw`); `uw build` / `uw check` errors add the matching trap line as `note: kit trap`.
- **`override` for menus, menu options, dialog lines and records:** `override menu.<name> ("text")? {…}`, `override menu.<name>.<option> ("text")? (when c)? {…}` (`when false` hides it), `override dialog.<state>[n] …` (Native's lines count from 0), `override <kind>.<name> { fields }`. Names are checked against the atlas ("did you mean"). Probe mod: `examples/probes/override_menu_probe`.
- **`native.lock` is part of `uw build`:** the fingerprints of the Native scripts you override or wrap are locked; if the kit changes, the build stops before installing anything. `uw build --relock <table>.<id>` (or `--relock all`) accepts the change. Commit `native.lock`.
- **`override script.<name>` (ROADMAP E, DIL_V1 §14):** change a Native script by its name: `{ … }` replaces its body, `when false` empties it, `{ a; native(); b }` runs `a` before and `b` after Native's own body (each part guarded, wraps chain), `override script.game_X(p) -> number { return v }` answers an engine hook through `set_trigger_result`. One owner per replaced script. Probe mod: `examples/probes/override_probe`.
- **Engine hooks (`on game.<hook>`, DIL_V1 §14):** every one of the kit's 49 `game_*` scripts (`kit-meta/hooks.toml`) can now be listened to, not only `game.start`; the listener goes to the end of Native's body. Six hooks the 1.174 engine looks for but the kit lacks (`kit-meta/engine_hooks.toml`, names from the engine's own log, e.g. `game.character_screen_requested`) become new scripts. `on game.<hook>(p)` gets the hook's first parameter; `reg0` is kept on hooks that answer in it. Probe mod: `examples/probes/hook_probe`.
- **Fix:** a failing `when` on `on game.start` or `on menu.<name>.enter` silently skipped every listener written after it: each listener is now its own `try_begin … try_end`.
- **D1 (partial):** the parser reads `wait 2 seconds`, `wait until c`, `wait f()`, `wait event(x) when c`, `start f()`, `emit e()`, `event e(..)` and `fn f() max N`; the words stay free as names elsewhere.
- **D2 (partial):** a `fn` with `wait` in it is a flow: `start f()` returns a `flow` handle (`var h: flow`, `none` by default), with `h.running`, `h.cancel()`, `f.cancel_all()`, `f.count`; calling a flow plainly, `start` on a non-flow and `max` outside 1..255 are errors.
- **D3 (partial):** flows are cut at their own-level `wait`s into a start script and a step script; locals read after a `wait` are kept in saved globals, text/positions/lists crossing a `wait` are an error.
- **D4 (partial):** one `script_uw_flow_step` steps every flow, called each mission frame and by an interval-0 simple trigger on the map.

## [0.1.0] - 2026-12-02

- **License:** switched from MIT / Apache-2.0 to **PolyForm Noncommercial License 1.0.0** (`LICENSE` + `NOTICE`): free for noncommercial modding, learning, and open-source development; commercial use and resale prohibited without permission.
- **Fix (`uw_kitrun`):** `parse_bat_steps` now parses both bare `python process_*.py` (as shipped in official unmodified TaleWorlds Module System 1.171 `build_module.bat`) and `python.exe process_*.py`, while skipping `rem` / `::` comment lines.
- **Standalone Windows release (no Rust required):** `.github/workflows/release.yml` builds a statically linked Windows `uw.exe` (`x86_64-pc-windows-msvc`, `+crt-static`), bundles trimmed portable Python 2.7.18 + PSF license and example mods into `uw-v0.1.0-windows-x64.zip`, and publishes ready-to-play compiled `.txt` overlays for `examples/company` and `examples/alex` in `uw-v0.1.0-examples-compiled.zip` plus `SHA256SUMS.txt`.
- **Automatic Module System 1.171 setup (`uw setup`):** on first run (`uw setup` or `uw build`), UW downloads official TaleWorlds `mb_warband_module_system_1171.zip` directly from `download.taleworlds.com`, verifies its hardcoded SHA-256 checksum, safely extracts it (with zip-slip rejection) into `%LOCALAPPDATA%\uw\` (or `UW_HOME`), and generates `atlas.json` via embedded `atlas_dump.py` using bundled Python 2.7 (`-B -E -s`). Zero TaleWorlds files are stored in Git or release archives.
- **Embedded schemas & stdlib:** all 27 `kit-meta/records/*.toml` schemas and `lib/core.uw` are compiled into `uw.exe` as standalone fallbacks, so `uw.exe` compiles mods from any folder without a repository checkout.
- **Flexible `uw build` / `uw check`:** running bare `uw build` (or `uw check`) directly inside a mod folder or its `features/` subfolder resolves the mod root automatically without needing `cd ..`.
- **Broader Warband auto-detection:** checks `UW_MODULES`, Steam default paths, Steam `libraryfolders.vdf` extra drives, Windows Registry (`SteamPath` / `Mount&Blade Warband`), and GOG Galaxy default paths.

## Unreleased

- Language (B2.3, C3.3): kept texts in numbers and richer class fields: `var log: list[32] of text` (`log[i] = "…"`, `log[i] += …`, `let t = log[i]`), `var party.nick: text max 256` (`p.nick = "…"`), each element a hidden troop that never moves when the list grows (old saves keep their texts; an agent cannot keep a text); a class may now hold `name: text` and `items: list[4] (of troop)` fields, and its `max` may grow inside the rows its columns reserved (a power of two), while growing past them is error E8.
- Language (C3.3, part): a class can hold a position: `class Spot max 4 { home: pos }`, `Spot(home = a.position)`, `s.home = p`, `let p = s.home`, `s.home.y` (four columns: x, y, z and the turn around z; warning W1). A text field still waits for kept texts (B2.3) and says so.
- Language (C1.2k): engine names follow the module path: `features/sistemler/stamina.uw` builds `uw_sistemler_stamina_drain`, `lib/sight.uw` builds `uw_lib_sight_…` (code still writes `stamina.drain()`); a project built before keeps its old names (`slots.lock` without `[modules]`), so saved games are safe.
- Language (C1.3, decided): a `lib/` (and `std`) file may listen to events (`on`/`every`), as DIL_V1 §9 says; it runs only where it is imported. Privacy (`_x`) now also covers the standard library files.
- Build (C1.4): `slots.lock` keeps each file's engine-name part under `[modules]`; the same file always builds the same script/global names, a file moved by hand stops the build with a hint, and `uw rename module features/x.uw features/a/x.uw` moves it keeping its saved names.
- Language (C1.5): `import std.math` (or `import std.math as m`) names a standard library file built into `uw` (`crates/uw_core/std/`, written in UW; new `std/math.uw` with `min`, `max`, `clamp`); unknown `std.x`, a project `std/` folder, or a project file with the same name as an imported std file are errors.
- Language (B2.6, done): `fn spot() -> pos { return a.position }` gives a position back (four numbers in the compiler's own registers, built again by the caller: `let p = spot()`; `n = spot()` is an error), and `var troop.home: pos` / `var agent.home: pos` keeps a position on every object as four fields in `slots.lock` (`t.home = a.position`, `let p = t.home`, `t.home.x`; warning W1). A `pos` parameter now counts as four of the engine's 15 parameters.
- Language (C1.2–C1.3): two names that would become the same engine name (`fn b_c` in `a.uw` and `fn c` in `a_b.uw` → `uw_a_b_c`) and an `import … as y` whose `y` is already another file's or this file's name are now compile errors naming both places; a top-level name starting with `_` is private to its file (`stamina._left` from another file is an error with a hint).
- Language (B2.6, partly): `pos`: `var home: pos` is kept in the save as four numbers (x, y, z, turn around z; warning W1: a tilt is not kept), `fn f(p: pos)` takes a position (passed as a copy), `home.x` / `p.x` read numbers, `let q = p` is a copy, and `n = p` (a pos given to a number) is now an error that names `p.x` / `p.y` / `p.z` instead of silently copying a register number. `-> pos` returns and `pos` on every object come later.
- Language (B2.1, B2.5): temporary text. `let t = "Gold {gold}"`, `t += "!"`, `fn greet(who: text) -> text { return "Hi {who}" }` keep text in the compiler's own string registers (no Native register is touched). A text made before a function call, read inside a later `after`/`every` block, or made before a loop that calls a function is a clear compile error (the call reuses the registers; keep it in a `var … : text`). The kit's in-place text operations work on such a text by their kit names (`text.encode_url(t)`, `if text.is_empty(t)`, `let d = text.store_date(24)`); Warband 1.171 has no length, substring, to-number or two-text comparison, so none is invented.
- Language (C3.1–C3.2): `class Camp max 16 { nights = 0; owner: troop; fn rest(self) { … } }`. `Camp(nights = 2)` takes a free row (or gives `none` when all are taken), `c.nights` reads and writes the row, `c.rest()` calls a method, `c.free()` gives the row back, `for k in Camp where …` goes over the live rows. A class is a kind (`fn keep(k: Camp)`). Fields live in hidden columns kept in `slots.lock`; `text`/`pos` fields come later (C3.3).
- Language (C1): a `lib/` folder of library files, built only when imported (`import lib.sight` → `lib/sight.uw`); `import lib.building as mill` lets `mill.cost()` name that file (C1.2); an import cycle is an error; `import std.…` says the standard library is not built yet; a project whose `main.uw` imports nothing gets a warning. New `uw fix imports [folder] [--write]` prints (or adds to `main.uw`) the import lines for the `features/` files `main.uw` does not reach.
- Language (C2.1, C2.4): `when c { on …; every …; when … }` runs every listener inside only while `c` holds; `every 1 hour when c { }`; `every frame { }`. The old item-level `while c { }` still builds and warns toward `when c { every frame { } }` (B3.2).
- Language (B3.3–B3.5, B2.4): typed parameters (`n: number`, `ok: bool`, `a: agent`), defaults (`mult: number = 1`), named arguments (`damage(10, mult = 2)`), `-> number` / `-> bool` (a `-> bool` function is a condition and gives false on a path with no `return`), `inline fn` (written into each call: no script, no 15-argument limit, joins the caller's condition), and list parameters passed by reference (`fn top(l: list of agent)`).
- Fix (B1.3): `true` now equals a holding condition (`x = a > 1; x == true` holds; a kit condition used as a value gives the same), and `call.script(99999)` no longer stops the kit's build.
- Compiler: the core lowering (`crates/uw_core/src/lower/mod.rs`, 5600 lines) is split into 16 files without changing its output (B0.3), guarded by a golden net of 52 cases (`crates/uw_core/tests/golden`, `UW_BLESS=1`) and kit-build digests of the five example projects (B0.1, B0.2).

- Language (B3.1): `while cond max N { }` (without `max` a loop stops after 10 000 turns instead of freezing the game), `break` and `continue` in `for` and `while`, including loops over the engine's objects.
- Language (B3.7): operators `%`, `&`, `|`, `^`, `<<`, `>>`; a chained comparison `a < b < c` is now an error that suggests `a < b and b < c`.
- Language (B3.8): aggregates `count v in S where c`, `any`/`all`, and `sum`/`min`/`max e for v in S [where c]`.
- Language (B2.7): tuples: `return (a, b)`, `let (a, b) = f()`, `let t = f()` + `t.0`, and kit operations with several results give a tuple. Values travel in the compiler's own registers, never Native's.
- Feature (A1.3): `uw log` reads Warband's `rgl_log.txt` (next to the Modules folder) after playing a core project and draws every script error of the last game session at its `.uw` file and line, in the same layout as build errors; `uw build` now leaves a `sourcemap.json` for it. `examples/log_probe` (A1.4) is a small mod that is wrong on purpose, to capture a real log.
- Fix: a core project without object fields now gets its `slots.lock` on the first build (its second build was refused).
- Feature (A1.1): `uw build --debug` on a core project prints, in game, every part of each `when` of a menu option, a talk line, a menu's `on enter` and an `on` event with `yes`/`NO` and the left side's value of a comparison (`[uw features/camp.uw:5] option rest: gold >= 500 -> NO (400)`). Mission events print at most every 2 s; a `when` calling a function that changes things is left whole and the build says why. Without `--debug` the output is unchanged.
- Feature (A1.2): core project errors are drawn like the old front end's: `--> file:line:col`, the source line, `^^^` under the place, and each `did you mean` as its own `help:` line. `uw check --json` now gives the editor the exact columns and the suggestion.
- Fix (A0, Native memory safety): UW slots, registers and records no longer land where Native writes. Slot bases come from `kit-meta/slot_bases.toml` (troop ≥ 464, party ≥ 534), registers from measured Native-free pools (`s27/28/29/36/37`, `pos53..59`, `reg52..59`; `s64..s67` and `pos63` banned), event→table checks from `kit-meta/event_tables.toml`, hardwired gaps filled, `uw build --relock-native`, missing-`slots.lock` guard, `cooldown` removed from the compiler, closed word list + determinism tests. CodeRabbit audit: a text with more text values than string registers is now a compile error; `py/registers.py` refuses an empty/missing kit instead of overwriting metadata.
- Fix (`examples/company`, play test round 2 #1–#7): parchment is an overlay (no stuck blank screen), "Return" buttons, V = battle cry, training course on open ground and cancelled on scene change, no fireplace in the inn, map-menu screens always open the hub in map mode.
- Design (Stop S1/S2): `docs/meclis/v2/STRES_LND.md` filled — 113 Light & Darkness mechanics (95 full, 6 partial, 2 engine limit, 3 unverified, 7 out of scope; zero language gaps) and 10-mechanic Native/UW/v1 comparison; new council agenda items G7–G9 in `S3_GUNDEM.md`.

- Fix (CodeRabbit audit): 18 fixes across compiler, kitrun, CLI, flagship mod, Python tools, and workflows — separate `[list_end_<kind>]` slot lock bounds (preventing `<name>_end` field collisions while preserving legacy locks), reject locked lists overlapping Native kit slots on both unchanged and growing builds, guard dynamic `rows[i].prop = v` writes before resolving the object, include menus/options/dialogs/scene-prop triggers in `drop_unused_std` reachability, preserve live `let` position registers and exclude Native-reserved `pos63` (`pos56..pos62`), resolve project functions before kit scripts in expressions, keep fractional precision in numeric comparisons with kit globals (while rejecting text comparisons), keep raw object IDs returned by functions in kit calls, load player aspects from `kit-meta/core/aspects.toml`, record `uw.failed-stamp` on failed self-updates, preserve `Kept` variable order in `merge_variables`, fix `examples/company` battle mission reset, lord-only rank-3 greeting, and map-mode hub buttons, reject invalid citations in `py/anlam_check.py`, block cross-origin bearer-key redirect leaks (CWE-201) in `py/describe.py`, and harden autonomous loop/recovery rules.
- Tooling: permanently integrate CodeRabbit CLI (`.coderabbit.yaml` V2 code-only filters + automated agent review and decision workflow in `AGENTS.md`, `docs/DEVELOPMENT.md`, `docs/WORKER.md`).

- Fix (A0, saves): object fields could take slot numbers Native already uses. A town is a party, and the kit keeps a town's trade good prices in slots 250–283 and its productions in 500–533; a `var party.x` got 250 and read Native's prices (the flagship mod's rumours all said "sickness"; the alex mill). The kit's top slot per object is now read from its data: every `slot_*` family of the object (party, town, center, village, castle, cattle; troop, lady, lord) and every `…_begin` range up to its `_end` or its length (`num_trade_goods`, or the size of the table it names). Town, castle and village fields share the party numbering. A field locked below the kit's top is an error that says to delete its `slots.lock` line.
- Fix (A0.3): feature lists lived in the slots of the kit's first troop, the player; they now live on a hidden troop of the mod's own (`trp_uwstore`). Old saves of a mod with lists lose the lists' values once.

- Fix (found in the flagship mod's first play test): an early `return` inside an `if` or a `for` did not stop the function; the statements after it ran too (`company.pay` paid and then answered "not paid"; a dice bet with an empty purse was still played). `return` now sets a flag and every later statement, and every later turn of a loop, runs only while it is clear. A `return` that ends the function is unchanged.
- Fix: a kit getter compared with a kit thing (`game.current_scene == scene.town_6_center`) compared the value in thousandths with the thing's id and never held; a comparison with an object now takes both sides as the engine holds them.
- Fix: a text given to a function (`add_button(0, "Pay")`) arrived as a number and showed an unrelated game text; it is now a compile error that says how to write it.

- Flagship mod `examples/company/` (Free Company of Calradia): 3,041 lines of UW in 11 files, builds with the kit into 14,103 generated Module System lines. Play test in `docs/CHECKUP.md`.
- Fix: a dialog line from a state the mod itself opens (`reply lord_pretalk -> my_state …`, then `talk my_state -> …`) broke the kit build ("no dialog line starts at state"); such lines now go at the end of the table. A state nothing leads to is still an error.

Note: v1 (DIL_V1) removes the short forms `menu`/`talk`/`extend`/`screen`; see DIL_V1 §19.

- Fix (K-RENK): a colour set on a screen part (`t.color = #E8D9A0`, `bg.color = #0E1116`) came out divided by 1000, so every screen colour turned dark blue. A value now carries its own scale: the engine's own number (a colour, a record, a kit constant or global, an object) goes into a kit word as it is; only a UW number is turned into whole units.
- Fix (K-SİMGE): `party.main_party.icon = map_icon.town` sent icon 0 because the word's reader (`party_get_icon`, whole units) set the unit for its writer too. A kit word's writer now keeps its own unit (`party_set_icon` takes the icon's id), so any party can wear any map icon, a town's included.

- README rewritten with the new UWLANG logo and banner; `uw coverage` now reports four numbers out of the engine's 1,060 operations: 1,013 named, 663 compiled, 7 test-proven, 0 proven in game. `uw --help` uses a neutral rename example.
- Fix (review by Qwen): `a or b` joined the two sides with `this_or_next|` even when the right side was an `and` or computed something first, so `alive or gold > 100` held whenever gold was over 100 and `a or (b and c)` read as `(a or b) and c`. Now the sides join only when the right side is a pure condition chain; otherwise the flag form keeps the meaning. Tests `crates/uw_core/tests/logic.rs`.
- Fix (review by Qwen): in `if … else` and `while … otherwise`, a failing operation inside the `then` part (a `fn` call, a kit condition) ran the `else` part too; the `then` part now has its own `try`.
- A name of yours that hides a kit word (`var display: ui`, then `display.message(…)`) is named in the error, with the fix.
- The kit's own scripts: `script.give_center_to_faction(party.riverhold, faction.kingdom_1)` calls `script_give_center_to_faction` with the values as the engine holds them; used as a value it gives the script's answer (`reg0`).
- Scene prop events: `on scene_prop.<name>.<event>(p: prop) { … }` goes into that scene prop record's own trigger list (`ti_on_scene_prop_hit`, `init`, `destroy`, `use`, …), for a kit record or a `new` one; `on mission.scene_prop_*` says where it belongs. Exam `features/tree.uw` (numpad 7): plant a destructible tree, cut it down, it falls and gives wood.
- New records in the core language: `new troop river_guard like swadian_recruit { name "River Guard" plural_name "River Guards" }` copies a kit record with the written fields changed (the fields in the kit's record layout, `kit-meta/records`, checked by the record layer); code names it like a kit record (`troop.river_guard`). Every record appended to a table keeps its place in `slots.lock` (`[new_troops]` …), shared with the hidden troops of text variables, so a later addition never moves an earlier one in old saves. Exam `features/guards.uw`.
- Dialog lines: `talk start -> lord_start "Ah, my friend!" when <cond> { … }` (the other side says it) and `reply <from> -> <to> "…"` (the player picks it) go in front of the kit's own lines of that state, so a condition overrides a Native line. Exam `features/friend.uw`: a lord with relation above 10 greets you as a friend.
- The kit's own object slots by their easy names: `t.occupation` is `slot_troop_occupation` (kit-meta/easy/slots.json), read and written as the engine holds it.
- Fix: a yes/no value is the number 1 (`is_lord(t) == 1` holds); a kit constant compared with a kit value is not divided; a kit global or slot used as a UW number (arithmetic, `return`, a UW variable, `"{…}"`) is scaled right.
- Exam `features/story.uw` (numpad 6): a visual-novel talk screen with the kit's portrait overlay, the speaker's name, a line and two choices that branch; written with no new compiler word.
- `rows[i].position = (…)`: a property of a list element is set directly (the list needs a kind: `list[5] of ui`).
- A position local reads its axes: `p.x`, `p.y`, `p.z` in metres. Exam `features/race.uw` (numpad 4 / numpad 5): three flags spawn 30 m apart ahead of you, pass them in order, your time goes into the five best kept in the save, and a ranking screen shows them.
- Positions as names: `let p = player.agent.position` (or `let p = (0.5, 0.25)`) names the position, and the kit's position words take it (`pos.move_y(p, -800)`, `mission.cam_set_position(p)`, `b.position = p`). Exam `features/cinema.uw` (numpad 3): the camera rises behind you and glides forward under a chapter title.
- The kit's own global variables: `global.current_town` reads and writes `$current_town` as the engine holds it (an id or a whole number; `global.g_cheat_mode == 1`). Names come from the kit's `variables.txt` through the atlas (`globals`, new field: dump the atlas again). Exam `features/mill.uw`: build a mill in a village for 500 denars, it pays 20 a day and stays in the save.
- Menus: `menu NAME { text = "Nights: {n}" on enter { … } option ID "Text" when <cond> { … } }` makes a game menu (open it with `NAME.jump()`); `extend menu.camp { option … }` adds options to a kit menu. Exam `features/camp.uw`: Camp → "Set up a camp here" → rest 8 hours.
- Kit words take their optional parameters too: `game.rest(8)` and `game.rest_interactive(8, 5, 1)` are one word (kit words 610 → 663).
- `import sistemler.stamina`: files under `features/` subfolders are read, and `main.uw` decides what is built. When it imports anything, only the import chain is built and every other file gets a "not built" warning; without imports every file is built as before. Two files of one name, or an import of a missing file, are errors.
- Text variables: `var title: text = "Notes"` (or `var log = ""`) keeps text in the save; `title = "…{n}…"`, `log += ", more"`, `"{title}"` shows it, `if log == ""` tests it. Warband cannot compare two texts, so only `== ""` / `!= ""` are allowed. Exam `features/notes.uw` (numpad 2).
- Fix: an empty text (`ui.text("")`) no longer shifts every later text on screen by one (the phone exam showed each line's neighbour); `player.name` can be read.
- Fix: texts on screens and in messages no longer shift to a neighbouring text after a rebuild. A saved game keeps the numbers of quick strings and global variables, and the kit numbered them by first use, so a new text early in the build moved every later one. `uw build` now keeps the last build's order in `variables.lock` and `quick_strings.lock` next to `slots.lock` (commit them) and only appends.
- VS Code extension 0.2.0 for the core language: highlighting (colours, units, `{…}` in text), completion after a dot from the compiler's own words (`uw words --core`), hover with the kit's Turkish notes, errors on save (`uw check` now checks core projects), snippets.
- `features/` subfolders with `.uw` files are now an error instead of being skipped silently.

- Position parameters also take the kit's position values (`a.position`, `player.agent.position`), not only `(x, y)`.
- Fix: a whole-game getter is an object only when its kit operation makes one (`create_*`); `game.distance_between_positions_in_meters` is a number again.
- Stealth exam `features/stealth.uw`: crouching shortens how far enemies see you; a warning when one does.

- An unknown word suggests up to three close kit words, each with the kit's own Turkish note from `kit-meta/aciklama` (`did you mean `agent.hit_points`? (Karakterin can puanını okur …)`).

- Live names: a top-level `let gold = player.gold` is read from the engine at every use, never a stale copy.

- Inventory exam `features/roster.uw` (R): the troops in your party and how many of each, with the kit's own party words; kit methods that write a result first are values, and getter calls named after a kind give that kind (`player.stack_get_troop_id(i)`).

- Kit getters named after a kind give an object of it: `a.troop_id.name`, `let t = a.troop_id`.

- The player is one object: `player.stamina`, `player.gold`, `player.add_item(…)` go to the side of the hero that has the word (body, troop or main party); ambiguous words name both explicit forms. `player.name` sets the troop's and the main party's name.
- Fix: fields on kit things (`troop.player.mark`) were not found.

- Standard library written in UW, shipped with the compiler: `ui.panel(x1, y1, x2, y2)` draws a rectangle from corner to corner; unused helpers are left out of the build.
- Screens take the presentation record's own fields: `background_mesh = mesh.load_window`, `presentation_flags`.
- Functions can return an object (`fn panel(…): ui`).
- An event's `when` is now the trigger's condition, so a failing one leaves the event to the engine (Esc closes a screen only while it is up).
- Fix: kit functions and conditions about another thing take it as an argument (`ui.mesh(mesh.white_plane)`, `game.is_presentation_active(sheet)`) instead of being read as that thing's property.
- Fix: the self-update builds the new `uw` in a staging folder and swaps it in, so the `uw` on PATH is never missing.
- Exams: the calculator, spreadsheet and phone screens have a background panel, an X button and Esc handling.

- Engine events: `on mission.<event>(a: agent) when … { }` for every one of the kit's `ti_on_*` mission events, named as the kit names them (`agent_hit`, `agent_killed_or_wounded`, …).
- Exams: `features/killfeed.uw` (who fell), `features/phone.uw` (a phone screen in battle: live clock, friends standing, a button that heals).

- Lists of objects: `var boxes: list[16] of ui`; an element read into a `let` or a `for` variable takes that kind's words.
- Spreadsheet exam `examples/alex/features/sheet.uw`: a 4×4 grid of number cells with row, column and total sums, kept in the saved game.

- Screens: `screen NAME { on load { … } on event_state_change(o) { … } }` builds a presentation from the kit's own parts (`ui.button`, `ui.text`, `ui.number_box`, …) and events; `NAME.start()` opens it. Objects made by kit calls keep their kind (`b.text`, `b.position = (x, y)`); `var b: ui` holds one.
- Positions are written `(x, y)` or `(x, y, z)` wherever the kit takes one.
- Easy names: `overlay_set_position` is `ui.position` (was `pos.overlay_set`), `overlay_animate_to_position` is `ui.animate_to_position`.

- Lists: `var cells: list[64]`, `var troop.notes: list[8]`, `cells[i]`, `cells.length`, `for x in cells`; stored in saved slots kept in `slots.lock`, with out-of-range indexes guarded.
- Kit functions that produce a result are values (`math.random_in_range(1, 100)`), not only statements.

- Values have kinds: a loop variable or typed parameter (`fn heal(a: agent)`) takes every word of its kind (`a.hit_points`, `a.stamina`).
- `for` over every object of a kind, filtered with `where`: `for a in agent where a.is_alive`, `for t in troop where t.is_hero`; number ranges `for i in 0..10`.
- An installed `uw` keeps itself current: when the compiler source it was built from is newer, it reinstalls itself with cargo on start and runs the command with the new binary (`UW_NO_SELF_UPDATE=1` turns this off).
- Fix: a `for` range counted in thousandths (10 became 10000 iterations); it now counts whole numbers.

- Text with values: `"Gold: {gold}"` shows numbers (whole units) and text constants inside any text; HUD labels with values follow them every frame.
- Text values from the kit: `{troop.player.name}`, `{party.main_party.name}` and every `str_store_*` operation by its kit name (`text.store_date(24)`); using a text as a number is a compile error.

## 0.1.0 - Initial public release

First public version of UW, a general-purpose modding language and compiler for Mount & Blade: Warband 1.174 that compiles through the official Module System 1.171.

### Language

- Constants, saved variables, per-object fields with value ranges (`var agent.stamina = 100 in 0..100`) and local `let` bindings.
- Functions (`fn`) callable within a feature or across feature files, with up to 15 parameters.
- Continuous blocks (`while ... otherwise`), scheduled blocks (`every`, `after ... as`, `cancel`) and engine events (`on game.start`, `on menu.<name>.enter`, `on key.pressed(...)`).
- Literals with units: percentages, colors, durations and rates (`15 per second`); fixed-point scaling is handled by the compiler.
- HUD parts (`ui.bar`, `ui.text`) collected into one shared presentation.
- Engine vocabulary generated from the kit: readable names for all 1,060 operations and for constants and records; 901 of the 1,060 operations are reachable from the core language.

### Compiler and tools

- `uw build` checks a project, compiles it with the Module System in an isolated staging copy, prints a static operation-cost report and installs the mod.
- Object-field slot numbers are locked in `slots.lock` so saved games stay valid.
- Time-based blocks of all features are merged into one campaign-clock trigger and one mission-frame trigger.
- `uw check`, `uw words`, `uw explain`, `uw browse`, `uw find`, `uw graph`, `uw rename`, `uw coverage`, `uw view`, `uw create`.
- A decompiler that renders Native's operation blocks and records as UW text.
- VS Code extension with highlighting, diagnostics, completion and hover.
- Examples: `alex`, `steve`, `praven_start`, `menu_demo`.
