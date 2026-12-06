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
  <img src="https://img.shields.io/badge/status-pre--release-a23b2a?style=flat-square" alt="Pre-release">
</p>

<br>

UWLANG is a compiler for Warband 1.174 mods. Source files end in `.uw` and read like an ordinary programming language.
The compiler handles what the Module System leaves to the author: registers, slot numbers, fixed-point arithmetic and
record numbering. Its output is standard Module System source, built by the official kit.

## Example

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

### Newer features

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

`import std.math` brings `min`, `max` and `clamp` from the standard library built into `uw`.
Engine names follow the file path (`features/systems/stamina.uw` builds `uw_systems_stamina_…`), and
`uw rename module features/x.uw features/a/x.uw` moves a file without losing saved names.

## How it works

<p align="center">
  <img src="assets/readme/pipeline.svg" alt="How a mod is built: .uw files, uw build, Module System 1.171, Warband" width="100%">
</p>

| Principle | Meaning |
|---|---|
| A language, not a feature pack | The compiler contains no gameplay mechanics. Every mechanic is user code. |
| Engine words come from the kit | Operations, hooks, tables and constants are read from the official Module System. |
| No ceiling | All 1,060 engine operations and 27 record tables remain reachable, for mods on Native and for total conversions. |

## Where we are

<p align="center">
  <!-- progress is computed, never estimated: docs/ILERLEME.md, run ilerleme.cmd -->
  <img src="assets/readme/progress.svg" alt="Road to v1: about 17 percent of the whole v1 tested (19 claimed), about 41 percent of the usable core language tested (46 claimed)" width="100%">
</p>

The language design is frozen ([specification](docs/meclis/v2/DIL_V1.md)). The compiler in this repository already
builds working mods; the roadmap moves it to the full v1 language stop by stop.

### From the first day to today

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
| 6 Dec | Text, positions, modules, code over time | Kept text lists and `class` fields of text, list and position type; module-path engine names with a `[modules]` lock and `uw rename module`; `import std.math` (a standard library written in UW); `wait` / `start` flows (first slice); research on when a spawned agent counts as finished |
| 6 Dec (later) | Bending the engine | `on game.<hook>` for every engine hook, including six the 1.174 engine looks for but the kit lacks (found in the game's own log); `override script.x` replaces, turns off or wraps (`native()`) any Native script, and `-> number` answers an engine hook (troop wages); a start with no character creation, proven in game; 25 more kit readers; a Native-change lock; documents cleaned up (507 → 53 living files, the rest archived) and a knowledge index every session reads |

Entries up to 25 November come from the [progress archive](docs/arsiv/progress-2026-11.md) and [progress log](docs/PROGRESS.md);
the public commit history starts on 26 November. Details per change are in the [changelog](CHANGELOG.md).

### Stop by stop

| Stop | Subject | Roadmap steps ticked |
|---|---|---|
| S | Stress test of the design, simplicity pass | 2 of 4 |
| A0 | Native memory safety | 11 of 11 |
| A | Everything works in game, or the reason is known | 8 of 30 |
| B0 | Compiler skeleton | 3 of 9 |
| B | Complete value types, functions, loops | 8 of 22 |
| C | Modules, conditional systems, own types | 8 of 24 |
| D | Code over time (`wait`, `start`, events) | 4 of 8, parser and flow core only |
| E | Overriding Native by name (`override`, `native()`, engine hooks) | 8 of 21: scripts, hook listeners and answers proven in game; menus, dialog lines and records next |
| F–O | Reading Native, full engine, empty base, assets, library, tools, robustness, pilot, v1 gate | planned |

After v1 come a blind test, a design review and the final seal (stops P–R).

### Now and next

| | |
|---|---|
| Done | Native memory safety, compile errors with `file:line:column` and suggestions, in-game condition tracing (`uw build --debug`), game log mapping (`uw log`), loops with `break`/`continue`, tuples, aggregates, full functions (typed, default and named arguments, `-> bool`, `-> pos`, `inline fn`, list parameters), conditional systems (`when c { on …; every … }`, `every frame`), library files (`lib/`, `uw fix imports`), `class` with number, object, text, list and position fields, kept text lists, module names (`import … as`, `import std.math`, `uw rename module`), every engine hook (`on game.<hook>`), `override script.x` (replace, `when false`, `native()` wrap, `-> number` hook answer), a start with no character creation |
| Now | Stop E: `override` for menus, menu options, dialog lines and records (items, troops, parties); the Native-change lock in the build |
| Next | `wait` inside blocks, events, more of the standard library, new kingdoms and towns inside Native's ranges |
| Test suite | 903 tests passing |
| Test mod | [Free Company of Calradia](examples/company/): 3,586 lines of UW in 11 files |

UWLANG is pre-release. Keep backups of saves you care about.

## Getting started

**Windows release.** Download `uw-v0.1.0-windows-x64.zip` from [Releases](https://github.com/RobloxPro1453/uw-lang/releases/latest),
extract it, and run:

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
| [Roadmap](docs/ROADMAP.md) | Every stop from A0 to v1 (Turkish) |
| [Architecture](docs/ARCHITECTURE.md) | Crates, staging, lock files |
| [Development](docs/DEVELOPMENT.md) | Building, testing, adding a language feature |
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
