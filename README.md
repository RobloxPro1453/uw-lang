<p align="center">
  <img src="assets/readme/banner.jpg" alt="UWLANG: a programming language for Mount &amp; Blade: Warband mods" width="100%">
</p>

<p align="center">
  <a href="https://github.com/RobloxPro1453/uw-lang/releases/latest"><img src="https://img.shields.io/badge/download-Windows-3e7b4f?style=flat-square" alt="Download for Windows"></a>
  <a href="docs/guide.md"><img src="https://img.shields.io/badge/read-language%20guide-2f5d8a?style=flat-square" alt="Language guide"></a>
  <a href="https://discord.gg/cjKbchTa2c"><img src="https://img.shields.io/badge/discord-join-6e4a7e?style=flat-square&logo=discord&logoColor=white" alt="Discord"></a>
</p>

UWLANG (UW) is a programming language and compiler for Warband 1.174 mods. You write variables, functions, events and
menus in `.uw` files; the compiler takes care of registers, slot numbers, fixed-point arithmetic and record numbering,
and the official Module System 1.171 does the final build. The result is an ordinary Warband module.

The goal of v1: everything the Module System can do, without having to know the Module System.

> **Pre-release.** Working mods can be built today, but the language is not finished. Keep backups of saves you care about.

## What it looks like

A mill you can build in any village, paying every day (a shorter form of the one in [`examples/alex`](examples/alex)):

```uw
var party.mill
var mills = 0

fn can_build(v: party) -> bool {
    return v.mill == 0 and player.gold >= 300
}

fn build_mill(v: party) {
    v.mill = 1
    mills += 1
    player.remove_gold(300)
}

extend menu.village {
    option build_mill "Build a mill here (300 denars)" when can_build(global.current_town) {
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

UW has no built-in buildings or income. The mill is a field on a village, an option in Native's village menu and a daily
block: general pieces, put together by the modder.

### Change Native by name

```uw
// Soldiers cost 1 denar a week, heroes nothing.
override script.game_get_troop_wage(troop, party) -> number {
    if troop.is_hero {
        return 0
    }
    return 1
}

// Native's own code still runs where native() stands.
override script.game_event_party_encounter(other) {
    display.message("an encounter starts")
    native()
}
```

Scripts, menus, dialog lines, triggers and records of all 27 tables can be changed this way. If the kit's version of
something you replaced ever changes, the build stops and tells you.

### Code that takes time

```uw
class Camp max 16 {
    name: text
    nights = 0
}

fn rest(c: Camp) {
    wait 8 hours
    c.nights += 1
    display.message("{c.name}: {c.nights} nights")
}
```

`start rest(camp)` runs it, and the game goes on while it waits.

### What the compiler does for you

<p align="center">
  <img src="assets/one-line.svg" alt="One line of UW and the fourteen Module System operations it becomes" width="100%">
</p>

## Getting started

**Windows.** Download the latest release from [Releases](https://github.com/RobloxPro1453/uw-lang/releases/latest) and
extract it — both the `uw` CLI and **UW Studio** desktop workbench live under one roof. Nothing else has to be installed,
only Warband 1.174.

```powershell
uw studio               # open the UW Studio desktop workbench
uw create my_mod        # create a new UW mod folder
uw check my_mod         # check without building
uw build my_mod         # compile with the kit and install into Warband/Modules
uw update               # update uw & uw-studio from GitHub Releases
```

Your code is in `my_mod\main.uw`. `uw build examples\alex` builds an example, `uw version` prints your active binary and
channel, and **Settings → PATH'e Kur / Eşitle** in UW Studio installs both `uw` and `uw studio` onto your User PATH in one
click (installed PATH copies auto-update against GitHub Releases; local dev `target/` builds never overwrite themselves).

**From source**, with Rust:

```sh
git clone https://github.com/RobloxPro1453/uw-lang.git
cd uw-lang
cargo run -q -p uw_cli -- build examples/alex
```

The first build downloads the Module System from TaleWorlds and checks it. The mod is installed into Warband's
`Modules` folder, beside Native, which is never modified.

<p align="center">
  <img src="assets/readme/pipeline.svg" alt="How a mod is built: .uw files, uw build, Module System 1.171, Warband" width="100%">
</p>

## Principles

- **A language, not a feature pack.** The compiler knows no gameplay. Sprinting, stealth and trade are code you write.
- **Engine words come from the kit.** Operations, hooks, tables and constants are read from the Module System, never invented.
- **No ceiling.** When the easy way is not enough, the engine's own operations are there, in the same language.
- **Saved games matter.** Numbers a save depends on live in lock files that only grow.

## Where we are

<p align="center">
  <img src="assets/readme/roadmap-progress.svg" alt="UWLANG live roadmap and progress dashboard" width="100%">
</p>

The design of v1 is frozen and the compiler is catching up with it. Progress is measured by the weighted standard in
`docs/bilgi/ilerleme-yuzdesi.md` (evidence ladder per stop; headline **45.8% of v1 capability, 67.9% of the S–D core**,
official measurement 2026-12-14, base `4c5745f0`, range 40.8–51.0%). The coverage axis is separate and is
not added to the headline: measured 2026-12-15 with `uw coverage --json --strict`, overall **84.0%** — operations 1055/1060
(99.5%; the five empty cells are by design: deprecated aliases, no written form, no signature evidence anywhere in
the kit), tables 92/135 (68.1%), `ti_*` hooks 45/45 (100%), `game_*` hooks 49/49 (100%); gold cells still 3. The
fn-value slice 1 is in (indirect calls through fn-typed parameters/locals; the in-game half is the owner's CHECKUP
item), the `ti_*` item/map-icon record triggers and simple-trigger events are written, and from-scratch `new` works
for the six ref-tag-less tables. Roundtrip measured 2026-12-13: all 9,113 Native operation blocks decompile and
recompile identically (100%), and all 12,815 records round-trip exact. The merchant example now carries a wired
caravan and a story layer (H1–H8, compiling with the real kit) and has had its first owner play test (ledger,
delivery and dialog verified in game; caravan dispatch fixed afterwards); the full trade-empire showcase still
waits for its remaining in-game proof.

<details>
<summary><b>Stop by stop</b></summary>
<br>

| Stop | Subject | Steps done |
|---|---|---|
| S | Stress test of the design, simplicity pass | 2 of 4 |
| A0 | Native memory safety | 11 of 11 |
| A | Everything works in game, or the reason is known | 9 of 30 |
| B0 | Compiler skeleton | 5 of 9: checker wired into `uw build`, diagnostic catalog unified, liveness-based minting in for text/position registers (numbers still use local `:_uwN`) |
| B | Complete value types, functions, loops | 14 of 22: type/scale data generated, scale inference in the checker |
| C | Modules, conditional systems, own types | 12 of 24: `when` named targets done, item-level `while` retired to a parse error |
| **E** | **Overriding Native by name (current stop)** | 18 of 27: all 27 kit tables can be overridden; scripts and engine hooks proven in game, the rest waits for play tests |
| D | Code over time (`wait`, `start`, events) | 11 of 19: flows lock (D6), event waits, listener `max` and key waits in; `after`-sugar target spelling remains |
| L | Tools (report, llm, graph, why) | 3 of 10: `uw report`/`llm`/`graph --project`/`why`/`tries` in; LSP untouched |
| F–O | Reading Native, the full engine, empty base, assets, standard library, tools, robustness, pilot, v1 gate | in progress (roundtrip 100% structured; engine words and hooks complete; empty base builds through the real kit; BRF viewer in Studio and a limited `ms{}` escape hatch exist; in-game proof pending) |
| P–R | Blind test on a large mod, root-cause review, final seal | after v1 |

2,277 `#[test]` functions under `crates/` (counted 2026-12-13 with `rg -c '#\[test\]' crates`); the earlier count was
2,233 on 2026-12-12. The `kit_identity` failure is closed (2026-12-11, filtered bless after a per-line diff read);
the full workspace gate is green (2,254 passed, 0 failed, 2026-12-13).
The largest test mod is [Free Company of Calradia](examples/company/).

</details>

<details>
<summary><b>From the first day to today</b></summary>
<br>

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
| 7 Dec | Time and reach | `wait` inside loops and for other flows, `event` / `emit`; `override` for all 27 tables, hooks with two answers; 304 of 306 kit readers and all 45 overlay operations; a small trade mod as an example; release v0.2.0 |
| 10 Dec | Revolution waves 6-7 (50-lane wave) | Decompile X5 gate now 32/32 rebuilt files byte-identical (item_kinds trailing-space fix); liveness-based register planning removes the false E5 pool-full errors; core type/scale checker wired into `uw build`; unified diagnostic catalog with canonical long codes (E030x/W030x); HUD keep-alive defers to all 49 Native presentations; `uw sim` models 128 ops (was 101); first 3 in-game-proved (gold) coverage cells (`menus.new`, `ti_on_agent_spawn`, `display_message`); key waits, Diplomacy overrides, farewell exam, fn-local lists, dotted `new <kind>.<id>`; hardening: slots lock (5 fixes), atlas duplicate dialog ids reachable, composed-depth stack guard, experiment loader (7 holes closed), BRF sibling material cache, Photocraft version compare (no silent downgrade); Studio gains save-conflict detection (store layer) and panel filters/exports |
| 11 Dec | Revolution waves 0-5 | Weighted progress standard adopted (headline ~33% of v1, ~61% of the usable core, measured 2026-12-11); register allocation planned (M1), type checker and `uw_sim` in; core coverage measured 2026-12-10: 1,038 of 1,060 operations reachable, 689 of 701 core words lowered, 0 cells proved in game yet; UW Studio on Tauri (14 dock panels + Explorer, Monaco, flow graph, BRF viewer, Photocraft photo bench opening in its own window); `uw graph --project`, `uw report`/`llm`/`tries`/`why`, `ms{}` escape hatch |
| 12 Dec | Coverage campaign waves 1–41 (Tur26) | Coverage overall 14.8% → 69.6% (`uw coverage --json`): operations 949/1060, `game_*` hooks 49/49 complete, `ti_*` hooks 34/45, tables 68/135, still 3 gold cells and 0 proof-less tags; merchant caravan wired in (record-reader fixes for `kind.name`/bare refs and dotted flag constants) plus a story layer (H1–H8) compiling with the real kit; fn-value slice 0 (`Ty::Fn` shape, const-alias calls lower, runtime value calls refused); record disable refusal pinned by design, `ti_*` item-event design drafted; waves 42–43 then pinned the last `player_*`/`team_*` and miscellaneous operations (1050/1060, 99.1%) and the first owner play test ran (merchant ledger/delivery/dialog proven in game; caravan party-id scaling and empty-base skins found and fixed from it) |
| 14–15 Dec | Unified UW Studio workbench & CLI ecosystem | 25 Studio panels overhauled into a clean minimalist enterprise workbench (centered search bar, uniform SVG dropdown icons, resizable/collapsible left rail, flush-right scrollbars, dynamic adaptive context menus, virtualized unlimited Explorer with folder-targeted create/rename/delete, BRF UV texture fix, real `map.txt` 41k-triangle terrain renderer, 4 themes: `Koyu`, `Açık`, textured medieval `UWLang`, `Sistem`); unified `uw studio`, `uw version`, `uw update` + GitHub Releases auto-updater + one-click PATH sync; readable Turkish `uw --help` and 4-step `uw build` output |

Every change is in the [changelog](CHANGELOG.md).

</details>

## Read more

| | |
|---|---|
| [Language guide](docs/guide.md) | The language as the compiler accepts it today |
| [Examples](examples/) | Mods to build, read and take apart |
| [VS Code extension](editors/vscode) | Highlighting, errors, completion (the `.vsix` is in Releases) |
| [Architecture](docs/ARCHITECTURE.md) · [Development](docs/DEVELOPMENT.md) | How the compiler works, how to change and test it |
| [User guide (Turkish)](docs/kilavuz/UW_KILAVUZU.md) | The full language handbook |

Issues and pull requests are welcome. Run `cargo test --workspace` first, and keep gameplay out of the compiler.

<br>

<p align="center"><sub>
  <a href="LICENSE">PolyForm Noncommercial License 1.0.0</a>. Free for noncommercial use.<br>
  Unofficial. Not affiliated with or endorsed by TaleWorlds Entertainment. Mount &amp; Blade and Warband are trademarks of their respective owners.<br>
  This repository contains no TaleWorlds assets or Module System source.
</sub></p>
