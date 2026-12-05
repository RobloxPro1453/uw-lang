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

## How it works

<p align="center">
  <img src="assets/readme/pipeline.svg" alt="How a mod is built: .uw files, uw build, Module System 1.171, Warband" width="100%">
</p>

| Principle | Meaning |
|---|---|
| A language, not a feature pack | The compiler contains no gameplay mechanics. Every mechanic is user code. |
| Engine words come from the kit | Operations, hooks, tables and constants are read from the official Module System. |
| No ceiling | All 1,060 engine operations and 27 record tables remain reachable, for mods on Native and for total conversions. |

## Status

<p align="center">
  <img src="assets/readme/progress.svg" alt="Road to v1: about 8 percent of the whole v1, about 19 percent of the usable core language" width="100%">
</p>

The language design is frozen ([specification](docs/meclis/v2/DIL_V1.md)). The compiler in this repository already
builds working mods; the roadmap moves it to the full v1 language stop by stop.

| | |
|---|---|
| Done | Native memory safety, compile errors with `file:line:column` and suggestions, in-game condition tracing (`uw build --debug`), game log mapping (`uw log`), loops with `break`/`continue`, tuples, aggregates, full functions (typed, default and named arguments, `-> bool`, `inline fn`, list parameters), conditional systems (`when c { on …; every … }`, `every frame`), library files (`lib/`, `uw fix imports`), `class` |
| Next | Text and position values everywhere, `class` text/position fields, module names (`import … as`), code over time (`wait`) |
| Test suite | 816 tests, all passing |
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
