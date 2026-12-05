# UWLANG — a programming language for Mount & Blade: Warband modding

<p align="center">
  <img src="assets/uwlang-banner.png" alt="UWLANG (Universal Warband): a programming language and compiler for Mount &amp; Blade: Warband modding" width="100%">
</p>

<p align="center">
  <b>A general-purpose programming language for <i>Mount &amp; Blade: Warband</i> modding.</b><br>
  Write ordinary code. Get the official Module System 1.171.
</p>

<p align="center">
  <a href="https://github.com/RobloxPro1453/uw-lang/releases/latest"><img src="https://img.shields.io/badge/download-Windows%20v0.1.0%20(no%20Rust)-2E7D32" alt="Download Windows release"></a>
  <a href="https://uwlang.manus.space"><img src="https://img.shields.io/badge/website-uwlang.manus.space-8B4513" alt="UWLANG website"></a>
  <a href="https://discord.gg/cjKbchTa2c"><img src="https://img.shields.io/badge/Discord-join-5865F2?logo=discord&logoColor=white" alt="Discord"></a>
  <img src="https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-555" alt="License">
  <img src="https://img.shields.io/badge/language%20design-v1%20frozen-2E7D32" alt="Language design">
</p>

---

**UWLANG** (also written *UWLang*, short for *Universal Warband Language*; source files end in `.uw`) is an open-source
programming language and compiler for **Mount &amp; Blade: Warband** mods. It replaces hand-written Module System
Python (registers, slot numbers, fixed-point math) with readable code, and compiles to the official **Module System
1.171** for Warband 1.174. [Website](https://uwlang.manus.space) · [Language reference](docs/guide.md) ·
[Flagship mod](examples/company/) · [Discord](https://discord.gg/cjKbchTa2c)

## Overview

Warband's Module System is effectively an assembly language. Authors manage registers and slot numbers by hand,
encode every fraction as a fixed-point integer, and express control flow through nested `try_begin` blocks. A single
reused slot or missing `val_mul` corrupts a mod without any diagnostic.

UW is a high-level language that compiles to that Module System, in the way Python relates to the machine beneath it.
It provides variables, functions, types, modules, events and records, and leaves registers, slots, fixed-point
scaling and record numbering to the compiler. The output is ordinary Module System source, built by the kit's own
scripts.

Three principles govern the design:

- **A language, not a feature pack.** The compiler contains no gameplay concepts. Stamina, stealth, a camp or a
  tournament is user code written with general constructs.
- **Engine vocabulary comes from the kit.** Operations, hooks, tables, fields and constants are read from the
  official Module System; nothing is invented or hard-coded by name.
- **No ceiling.** All 1,060 engine operations, 94 trigger and `game_*` hooks and 27 record tables remain reachable,
  with an inline escape hatch to raw Module System as the last resort. UW supports both mods on top of Native and
  total conversions that define every table from scratch.

## Example

The UW v1 syntax. A camp menu, plus one option added to Native's own Camp menu:

```uw
var nights = 0

new menu.campsite {
    text = "You pitch your tents beside the road. Nights spent in camp: {nights}."
    new option.rest {
        text = "Rest until morning"
        on pick { nights += 1; game.rest_interactive(8, 5, 1); screen.return() }
    }
    new option.leave { text = "Break camp"; on pick { screen.return() } }
}

new menu.camp.option.set_up_camp {
    text = "Set up a camp here"
    on pick { menu.campsite.jump() }
}
```

Code that runs over time reads as straight-line code; the compiler turns it into a state machine:

```uw
fn farewell(father: agent) {
    wait 3 seconds
    story.say(troop.alex_father, "Take my bow.")
    wait until story.open == 0
}

on mission.after_mission_start when said_goodbye == 0 { start farewell(troop.alex_father.agent) }
```

Every engine word is checked against the kit at compile time, and every error is reported as `file:line:column`
with a suggested fix.

## Showcase mod: Free Company of Calradia

A playable test mod written entirely in UW (the flagship, a larger economy and trading mod, is planned): [`examples/company/`](examples/company/). Build a mercenary company in
Calradia: renown and morale, ranks, daily wages and desertion, a contract board, a battle cry and kill streaks, world
events, a timed training course, camp feasts and a dice game, a three-chapter story with two endings, nine screens,
and one hub reached from a key, a desk in Praven and the map menus.

**2,988 lines of UW in 11 files → 14,146 lines of generated Module System**, built by the official 1.171 kit
(measured 2026-11-30, after the first play test). No compiler word for any of these mechanics: functions, variables, events, screens, menus,
dialog lines and the kit's own operations.

## Language at a glance

| Area | Constructs |
|---|---|
| Values | `number` (fixed-point handled by the compiler), `bool`, `text`, `pos`, lists, tuples, kit object types |
| Code | `fn`, `if`/`else`, `for … in … where`, `while … max`, aggregates (`count`, `sum`, `any` …), function values |
| Types | `class Name max N { … }`, fields on existing objects (`var troop.loyalty = 50`) |
| Modules | one file = one module, `import` chains, file-private names, conditional systems with `when` |
| Events and time | `on <kit event>`, `every 0.5 seconds`, user events (`event` / `emit`), flows with `wait` and `start` |
| Records | `new <table>.<name>` for all 27 tables, `override` to replace, wrap (`native()`) or disable Native records |
| Saves | lock files keep slots, globals and record numbers stable; a save-impact report on every build |
| Escape hatch | `ms { … }` for inline Module System operations |

The complete definition is the [UW v1 language specification](docs/meclis/v2/DIL_V1.md) (Turkish).

## Roadmap

The language design is frozen apart from one final pass (stop S) that tests it against a complete existing mod and
simplifies the syntax before implementation begins. The rest is implementation, organised as a build book of sequential stops; each
stop lists its steps by file and crate, its tests, its in-game exam and its save-compatibility checks.
Full detail: [docs/ROADMAP.md](docs/ROADMAP.md) (Turkish).

| Stop | Goal | State |
|---|---|---|
| **S** | Stress test and simplicity pass: every mechanic of a large existing mod written in v1; syntax simplified where v1 is longer than it needs to be | **In progress** (stress test done: 95 of 113 mechanics fully written, no language gap; simplification council next) |
| **A0** | Native memory safety: UW data never shares slots or registers with Native; closed keyword list enforced by test | **Done** (2026-12-02) |
| **A** | Field truth: runtime diagnostics (`uw build --debug`, `uw log`) and a single in-game experiment round | **In progress** (`--debug` and rich errors done; `uw log` next) |
| **B0** | Compiler skeleton: one type checker, an intermediate representation, a simulator, the grammar as a contract | Planned |
| **B** | Complete value model: scaled numbers, booleans, text, positions, tuples, function values, loop control | **In progress** (loops, `break`/`continue`, operators, aggregates and tuples done; booleans, lists of every kind and full functions next) |
| **C** | Modules and systems: import-driven activation, `when`, `class`, record literals | Planned |
| **E** | Overriding Native by name: `override`, `native()`, `when false`, `game_*` hooks, fingerprint locks | Planned |
| **D** | Code over time: `wait`, `start`, flows, user events | Planned |
| **F** | Reading Native: `uw view` renders at least 95% of Native as UW | Planned |
| **G** | Native as a UW project (`uw new --from native`); retirement of the legacy front end | Planned |
| **H** | The remaining engine surface: every operation, every trigger hook, presentations, escape hatch | Planned |
| **I** | Building from an empty world: `base = "empty"` total conversions | Planned |
| **J** | Assets and maps: meshes, textures, sounds and the world map handled by the build | Planned |
| **K** | Standard library written in UW itself | Planned |
| **L** | Tooling: language server, VS Code integration, build reports | Planned |
| **M** | Robustness: full save compatibility, tick-cost limits, deterministic builds, fuzzing | Planned |
| **N** | Pilot mod and teaching material | Planned |
| **O** | v1 release gate | Planned |

Progress is measured by commands, not estimates: engine coverage (`uw coverage`), Native readability (`uw view`) and
exam programs passing in the game.

## Current status

UW is pre-release. The compiler in this repository implements a subset of v1 under the earlier syntax
([CORE-v0](docs/dil/CORE-v0.md), [guide](docs/guide.md)) and moves to v1 stop by stop.

Recent (December 2026): Native memory safety (A0) is complete; compile errors point at `file:line:column` with the
source line, a caret and `help:` suggestions; `uw build --debug` prints in game why each menu option, dialog line or
event condition holds or fails (`[uw features/camp.uw:5] option rest: gold >= 500 -> NO (400)`). The workspace test
suite has 697 tests (2026-12-05).

| Measure (2026-11-29) | Value |
|---|---|
| Engine operations with a UW name / compiled / covered by tests / proven in game | 1,013 / 663 / 7 / 0 of 1,060 |
| Native source readable as UW (`uw view`) | 10.6% |
| Exam programs passing in game | 1 of 11 |

> **Saves.** Since stop A0 (2026-12-02) UW data no longer shares slots or registers with Native. UW is still
> pre-release: keep backups of saves you care about.

## Download (Windows — no Rust required)

Pre-built Windows releases are on the [GitHub Releases](https://github.com/RobloxPro1453/uw-lang/releases/latest) page:

- **`uw-v0.1.0-windows-x64.zip`** — Standalone `uw.exe`, bundled portable Python 2.7.18, and the example mods (`company`, `alex`, `steve`, `praven_start`, `menu_demo`).
  1. Extract the ZIP anywhere and open PowerShell or Command Prompt in that folder.
  2. Run:
     ```powershell
     .\uw.exe build examples\company
     ```
     Or enter any mod folder and run `uw build` directly:
     ```powershell
     cd examples\company
     ..\..\uw.exe build
     ```
  3. On first run, `uw` automatically downloads the official TaleWorlds **Module System 1.171** directly from `download.taleworlds.com`, verifies its SHA-256 checksum, generates `atlas.json` under `%LOCALAPPDATA%\uw\`, compiles the mod, and installs it into your Warband `Modules/` folder without modifying `Native`. (Pass `--no-install` to compile without copying into Warband, or run `.\uw.exe setup` to prepare the kit first.)
- **`uw-v0.1.0-examples-compiled.zip`** — Ready-to-play compiled `.txt` overlays for `examples/company` (*Free Company of Calradia*) and `examples/alex`. Copy `Modules/Native` to a new folder, copy the `.txt` files over it, and launch Warband.

## Building from source

Requirements: Rust, Warband 1.174, and (optional — `uw setup` downloads it automatically) the official Module System 1.171 with Python 2.7. Neither the game nor the Module System is distributed with this repository.

```sh
git clone https://github.com/RobloxPro1453/uw-lang.git && cd uw-lang
cargo build --release -p uw_cli
cargo run -q -p uw_cli -- build examples/alex --no-install
```

If you already have the Module System on disk, place it in a `Module_system*` folder at the repository root or pass `--kit <dir>`. Without `--no-install` the mod is installed into Warband's `Modules/` folder (auto-detected via `UW_MODULES`, Steam `libraryfolders.vdf`, Windows Registry, or GOG). The Module System folder itself is never modified; every build runs in a fresh staging copy. `uw --help` lists all commands.

## Exam programs

UW is measured by real programs rather than by its feature list. [`examples/alex`](examples/alex) contains a small mod
in which every mechanic is plain user code; none of them added a word to the compiler. The v1 versions of the exams
are in [docs/meclis/v2/SINAVLAR.md](docs/meclis/v2/SINAVLAR.md).

| Program | Purpose |
|---|---|
| `stamina.uw`, `sprint.uw` | HUD stamina bar; hold a key to run |
| `headcount.uw` | Live count of allies and enemies on screen |
| `phone.uw`, `calc.uw`, `sheet.uw` | Interactive presentations: a clock, a calculator, a spreadsheet |
| `camp.uw`, `mill.uw` | A camp on the world map; a building in a village with daily income |
| `story.uw`, `friend.uw` | A visual-novel dialogue screen; relation-dependent dialogue |
| `race.uw`, `cinema.uw`, `tree.uw` | A timed race, a camera sequence, a destructible scene prop |

## Documentation

| Document | Content |
|---|---|
| [Language specification v1](docs/meclis/v2/DIL_V1.md) | Frozen design: grammar, types, modules, events, records, saves (Turkish) |
| [Roadmap](docs/ROADMAP.md) | The build book from A0 to v1 (Turkish) |
| [Language guide](docs/guide.md) | Tour of the language as the current compiler accepts it |
| [Architecture](docs/ARCHITECTURE.md) | Crates, staging, lock files, dispatchers |
| [Development](docs/DEVELOPMENT.md) | Building, testing, adding a language feature |
| [VS Code extension](editors/vscode) | Highlighting, diagnostics, completion, hover help |
| [Document map](docs/HARITA.md) | Index of every design, planning and progress document (Turkish) |

## Frequently asked questions

**What is UWLANG?** An open-source programming language and compiler for Mount &amp; Blade: Warband modding. You write
`.uw` files; the compiler produces ordinary Module System source and the kit's own scripts build the mod.

**Do I still need to learn the Module System?** No. UWLANG covers everything the Module System can do (all 1,060
engine operations) with readable code, and reports mistakes as `file:line` errors instead of silently corrupting a mod.

**Can UWLANG make a total conversion, or only patch Native?** Both: a mod on top of Native, or a mod that defines every
table from scratch.

**Is there a finished example?** Yes: [Free Company of Calradia](examples/company/), a mercenary-company test mod of about
3,000 lines of UWLANG that compiles to about 14,000 lines of Module System.

**Which Warband version?** Mount &amp; Blade: Warband 1.174 with the official Module System 1.171.

**Is it free?** Yes, for all noncommercial use (hobby modding, learning, open-source development, community mods) under the [PolyForm Noncommercial License 1.0.0](LICENSE). Commercial use or selling UWLANG/derivatives is not permitted without permission.

## Contributing

Issues and pull requests are welcome. Run `cargo build --workspace` and `cargo test --workspace` before submitting.
One rule shapes every change: the compiler gains only general language constructs, and gameplay belongs in user code.
New language constructs are added to the specification first.

The project is developed with AI agents under the [claudevolution](AGENTS.md) workflow. Decisions, lessons and plans
are kept in the repository (`AGENTS.md`, `.evrim/`, `docs/`), so a fresh clone carries the full working context. The
internal working documents are written in Turkish.

---

<p align="center">
  <img src="assets/uwlang-logo.png" alt="UWLANG" width="96">
</p>

<sub>Licensed under the [PolyForm Noncommercial License 1.0.0](LICENSE) (see [NOTICE](NOTICE)). Unofficial; not affiliated with or endorsed by
TaleWorlds Entertainment. Mount &amp; Blade and Warband are trademarks of their respective owners. This repository
contains no TaleWorlds assets or Module System source.</sub>
