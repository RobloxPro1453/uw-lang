<p align="center">
  <img src="assets/uwlang-banner.png" alt="UWLANG, Universal Warband" width="100%">
</p>

<h3 align="center">A programming language for Mount &amp; Blade: Warband modding</h3>

<p align="center">
  Write readable code. Get the official Module System 1.171.
</p>

<p align="center">
  <a href="https://github.com/RobloxPro1453/uw-lang/releases/latest"><img src="https://img.shields.io/badge/download-Windows%20v0.1.0-3e7b4f?style=flat-square" alt="Download"></a>
  <a href="docs/guide.md"><img src="https://img.shields.io/badge/docs-language%20guide-2f5d8a?style=flat-square" alt="Language guide"></a>
  <a href="https://discord.gg/cjKbchTa2c"><img src="https://img.shields.io/badge/discord-join-6e4a7e?style=flat-square&logo=discord&logoColor=white" alt="Discord"></a>
  <img src="https://img.shields.io/badge/tests-1034%20passing-3e7b4f?style=flat-square" alt="1034 tests passing">
  <img src="https://img.shields.io/badge/status-pre--release-a23b2a?style=flat-square" alt="Pre-release">
</p>

<p align="center">
  <a href="#what-it-looks-like">What it looks like</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#where-we-are">Where we are</a> ·
  <a href="#from-the-first-day-to-today">History</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#documentation">Documentation</a>
</p>

<br>

UWLANG is a compiler for Warband 1.174 mods. Source files end in `.uw` and read like an ordinary programming language.
The compiler handles what the Module System leaves to the author: registers, slot numbers, fixed-point arithmetic,
`try_begin` flags and record numbering. Its output is standard Module System source, built by the official kit.

| | |
|---|---|
| **Goal of v1** | Everything the Module System can do, written in plain UW: every open-source Warband mod can be rewritten in UW alone |
| **Scope** | Mods on top of Native and total conversions that define every table from scratch |
| **Engine reach** | All 1,060 kit operations, every `game_*` hook and `ti_*` trigger, all 27 record tables |
| **Showcase in progress** | A detailed trade-empire mod, written in UW, for the community |

## What it looks like

A building that pays daily income, from the [`examples/alex`](examples/alex) test mod:

```uw
var party.mill
var mills = 0

fn has_mill(v: party) {
    return v.mill
}

fn build_mill(v: party) {
    v.mill = 1
    mills += 1
    player.remove_gold(300)
}

extend menu.village {
    option build_mill "Build a mill here (300 denars)" when player.gold >= 300 and has_mill(global.current_town) == 0 {
        build_mill(global.current_town)
    }
}

every 1 day {
    if mills > 0 {
        player.add_gold(20 * mills)
        display.message("Your {mills} mill(s) paid {20 * mills} denars.")
    }
}
```

The language has no built-in notion of buildings or income. The mill is a field on a village, an option added to
Native's village menu and a daily block, all written with general constructs.

<p align="center">
  <img src="assets/one-line.svg" alt="One line of UW becomes seven lines of Module System" width="100%">
</p>

### Changing Native by its name

Any Native script can be replaced, turned off or wrapped, and any engine hook answered. Both examples below were
tried in game ([`examples/probes`](examples/probes)):

```uw
// Soldiers cost 1 denar a week, heroes nothing: the engine asks this hook for every wage.
override script.game_get_troop_wage(troop, party) -> number {
    if troop.is_hero {
        return 0
    }
    return 1
}

// Native's encounter code still runs where native() stands.
override script.game_event_party_encounter(other) {
    display.message("an encounter starts")
    native()
}

// C on the map: block the engine's character screen and show our own.
on game.character_screen_requested {
    game.trigger_result = 1
    sheet.start()
}
```

`on game.<hook>` reaches the kit's 49 hooks and six more that the 1.174 engine looks for by name although the kit
never defines them; their names were found in the game's own log.

### More of the language

```uw
import std.math

class Camp max 16 { nights = 0; name: text; home: pos }

var party.nick: text max 256
var log: list[32] of text

fn rest_a_while(c: Camp) {
    wait 2 seconds
    c.nights = min(c.nights + 1, 7)
}
```

`import std.math` brings `min`, `max` and `clamp` from the standard library, itself written in UW. Engine names follow
the file path (`features/systems/stamina.uw` builds `uw_systems_stamina_…`), and `uw rename module` moves a file
without losing saved names.

## How it works

<p align="center">
  <img src="assets/readme/pipeline.svg" alt="How a mod is built: .uw files, uw build, Module System 1.171, Warband" width="100%">
</p>

| Principle | Meaning |
|---|---|
| A language, not a feature pack | The compiler contains no gameplay mechanics. Sprinting, stealth or trade are user code. |
| Engine words come from the kit | Operations, hooks, tables and constants are read from the official Module System, never invented. |
| No ceiling | When the easy layer is not enough, every engine operation and table is still reachable without leaving the language. |
| Saved games stay safe | Slot numbers live in lock files that only grow; UW data never lands in Native's slot or register ranges. |

## Where we are

<p align="center">
  <!-- progress is computed, never estimated: run ilerleme.cmd (assets/readme/make-progress.ps1) -->
  <img src="assets/readme/progress.svg" alt="Road to v1: about 22 percent of the whole v1 tested (24 claimed), about 53 percent of the usable core language tested (57 claimed)" width="100%">
</p>

The language design is frozen ([specification](docs/meclis/v2/DIL_V1.md)). The compiler in this repository already
builds working mods; the roadmap moves it to the full v1 language stop by stop. The bar above is computed from the
roadmap's check boxes, weighted by the size of each stop.

| Stop | Subject | Steps done |
|---|---|---|
| S | Stress test of the design, simplicity pass | 2 of 4 |
| A0 | Native memory safety | 11 of 11 |
| A | Everything works in game, or the reason is known | 9 of 30 |
| B0 | Compiler skeleton | 4 of 9: the grammar is written down and held to the parser |
| B | Complete value types, functions, loops | 12 of 22 |
| C | Modules, conditional systems, own types | 10 of 24 |
| **E** | **Overriding Native by name (current stop)** | 18 of 27: all 27 kit tables can be overridden; scripts and engine hooks proven in game, the rest waits for play tests |
| D | Code over time (`wait`, `start`, events) | 10 of 19: `wait` in blocks, flows that wait for flows, own events |
| F–O | Reading Native, the full engine, empty base, assets, standard library, tools, robustness, pilot, v1 gate | planned |
| P–R | Blind test on a large mod, root-cause review, final seal | after v1 |

| | |
|---|---|
| **Done** | Native memory safety; errors with `file:line:column` and suggestions; in-game condition tracing (`uw build --debug`); game log mapping (`uw log`); loops, tuples, aggregates; typed, default and named arguments, `inline fn`; conditional systems (`when c { … }`); library files (`lib/`); `class` with number, object, text, list and position fields; module names and `import std.math`; every engine hook; `override script.x`; a start with no character creation |
| **Now** | Stop E: `override` reaches every kit table, triggers and repeated names included; `native.lock` covers what the mod replaces; `uw view` prints the names to override. Left: play tests and new kingdoms inside Native's ranges |
| **Next** | `wait` for an event, editor support (`uw lsp`), more of the standard library, new kingdoms and towns inside Native's ranges |
| **Tests** | 1034 passing (`cargo test --workspace`) |
| **Test mod** | [Free Company of Calradia](examples/company/): 3,586 lines of UW in 11 files |

UWLANG is pre-release. Keep backups of saves you care about.

## From the first day to today

| Date (2026) | Milestone | What it brought |
|---|---|---|
| 14–15 Nov | Foundations | Research and architecture; Rust compiler skeleton; 12,815 records of all 27 tables read and written back; a project dumped from Native rebuilds all 32 output files byte for byte; first test mod tried in game |
| 16 Nov | Readable modding | Object-style writing, `fn`, `every`, translations, first VS Code extension |
| 21–22 Nov | A new core language | Engine words read from the kit; time, HUD and keys; 17 open-source mods studied |
| 25 Nov | General language, no feature packs | 901 of 1,060 engine operations reachable from the core language |
| 26 Nov | Public repository | The source goes online |
| 28 Nov | Building blocks | Values in text, lists, screens, mission events, a first standard library written in UW; 1,013 operations named |
| 29 Nov | Whole mods in UW | `import`, menus, dialog lines, new records, saved text; in-game test rounds; v1 specification frozen and the roadmap written |
| 30 Nov | A large test mod | Free Company of Calradia; its first play test led to compiler fixes |
| 2 Dec | Safe for saved games | Native memory safety (stop A0); standalone Windows release v0.1.0; 113 mechanics of a large story mod checked against the specification, with no missing language construct |
| 5 Dec | Debugging and the language proper | Errors with `file:line:column`, `uw build --debug`, `uw log`; loops, operators, aggregates, tuples, typed and `inline` functions, `when` blocks, `lib/`, `class`; compiler split into smaller files |
| 6 Dec | Text, positions, modules, code over time | Kept text lists and `class` fields of text, list and position type; module-path engine names and `uw rename module`; `import std.math`; first slice of `wait` / `start` flows |
| 6 Dec (later) | Bending the engine | `on game.<hook>` for every engine hook, six of them found only in the game's own log; `override script.x` (replace, turn off, wrap with `native()`, answer a hook); a start with no character creation, proven in game; 25 more kit readers; a lock on changed Native scripts; project documents reorganised, finished work archived |
| 7 Dec | Time and reach | `wait` inside loops and for other flows, `event` / `emit`; `override` for all 27 tables, hooks with two answers; 304 of 306 kit readers and all 45 overlay operations; a small trade mod as an example |

Entries up to 25 November come from the [progress archive](docs/arsiv/progress-2026-11.md); the public commit history
starts on 26 November. Details per change are in the [changelog](CHANGELOG.md) and the [progress log](docs/PROGRESS.md).

## Getting started

**Windows release.** Download `uw-v0.1.0-windows-x64.zip` from [Releases](https://github.com/RobloxPro1453/uw-lang/releases/latest),
extract it, and start a new mod or build an example:

```powershell
.\uw.exe create my_mod
cd my_mod
..\uw.exe check
..\uw.exe build
```

Or build the bundled showcase mod directly:

```powershell
.\uw.exe build examples\company
```

On first run `uw` downloads the official Module System 1.171 from TaleWorlds, verifies its checksum, compiles the mod and
installs it into Warband's `Modules` folder.

**From source.** Requires Rust and Warband 1.174.

```sh
git clone https://github.com/RobloxPro1453/uw-lang.git && cd uw-lang
cargo run -q -p uw_cli -- build examples/alex --no-install
```

## Documentation

| | |
|---|---|
| [Language guide](docs/guide.md) | The language as the current compiler accepts it |
| [Specification v1](docs/meclis/v2/DIL_V1.md) | The frozen v1 design (Turkish) |
| [Roadmap](docs/ROADMAP.md) | Open work from here to v1 (Turkish; finished items in `docs/arsiv/`) |
| [Architecture](docs/ARCHITECTURE.md) | Crates, build pipeline, hooks and overrides, lock files |
| [Development](docs/DEVELOPMENT.md) | Building, testing, adding a language feature, roadmap format |
| [VS Code extension](editors/vscode) | Highlighting, diagnostics, completion |

## Contributing

Issues and pull requests are welcome. Run `cargo build --workspace` and `cargo test --workspace` before submitting.
The compiler gains only general language constructs; gameplay belongs in user code. Working documents are in Turkish
and are listed in the [document map](docs/HARITA.md).

<br>

<p align="center">
  <img src="assets/uwlang-logo.png" alt="UWLANG" width="72">
</p>

<p align="center"><sub>
  <a href="LICENSE">PolyForm Noncommercial License 1.0.0</a>. Free for noncommercial use.<br>
  Unofficial. Not affiliated with or endorsed by TaleWorlds Entertainment. Mount &amp; Blade and Warband are trademarks of their respective owners.<br>
  This repository contains no TaleWorlds assets or Module System source.
</sub></p>
