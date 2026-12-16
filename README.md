<p align="center">
  <img src="assets/readme/banner.jpg" alt="UWLANG: a general-purpose programming language and desktop workbench for Mount &amp; Blade: Warband mods" width="100%">
</p>

<p align="center">
  <a href="https://github.com/RobloxPro1453/uw-lang/releases/latest"><img src="https://img.shields.io/badge/download-v0.3.0%20Windows-3e7b4f?style=flat-square" alt="Download v0.3.0 for Windows"></a>
  <a href="docs/guide.md"><img src="https://img.shields.io/badge/docs-language%20guide-2f5d8a?style=flat-square" alt="Language guide"></a>
  <a href="https://discord.gg/cjKbchTa2c"><img src="https://img.shields.io/badge/discord-join-6e4a7e?style=flat-square&logo=discord&logoColor=white" alt="Discord"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-PolyForm%20NC%201.0-555555?style=flat-square" alt="PolyForm Noncommercial 1.0.0"></a>
</p>

**UWLANG (UW)** is a general-purpose programming language, Rust compiler (`uw`), and desktop workbench (**UW Studio**) for **Mount & Blade: Warband 1.174**.

If TaleWorlds' Module System is **Assembly**, UW is **Python**. You write clean `.uw` files with typed variables, functions, classes, flows, events, menus, dialogs, and records. The compiler manages registers, slot allocation, fixed-point (`×1000`) arithmetic, and save-compatible lock files — then compiles through the official Module System 1.171 into an ordinary Warband module.

> **Goal of v1:** Everything the Module System can do — both Native expansions and `base: empty` total conversions — without having to fight the Module System.  
> **Pre-release (`v0.3.0`):** Working mods compile and run in Warband today, but v1 is still in active development. Keep backups of saves you care about.

---

## What UW Looks Like

### General-purpose building blocks (no hardcoded mechanics)

A village mill that pays daily income (adapted from [`examples/alex`](examples/alex)):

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

UW has no built-in "mill", "sprint", or "stealth" keywords. Mechanics are ordinary user code composed from fields, functions, menus, and events.

### Override and wrap Native safely by name

```uw
// Soldiers cost 1 denar per week; heroes cost nothing.
override script.game_get_troop_wage(troop, party) -> number {
    if troop.is_hero {
        return 0
    }
    return 1
}

// Intercept custom settlement encounters while keeping Native intact.
on game.event_party_encounter(enc) when enc == party.kuzey_hisari {
    menu.open(menu.kuzey_hisari_menu)
}
```

Scripts, hooks, menus, dialogs, triggers, and records across all **27 Warband tables** can be created (`new`), extended (`extend`), or overridden (`override` with optional `native()`). If Native ever diverges from a lock, the compiler stops and tells you.

### Flows over time & pure-UW standard library

```uw
import std.geo
import lib.map_zones

class Camp max 16 {
    name: text
    nights = 0
}

fn rest(c: Camp) {
    wait 8 hours
    c.nights += 1
    display.message("{c.name}: {c.nights} nights")
}

every 1 hours {
    let p = party.main_party.position
    if map_zones.in_northern_pass(p.x, p.y) {
        // Your own patrol, ambush, or spawn rules in pure UW
    }
}
```

### What the compiler handles for you

<p align="center">
  <img src="assets/one-line.svg" alt="One line of UW and the fourteen Module System operations it compiles to" width="100%">
</p>

---

## UW Studio & Unified CLI

Both the **`uw` CLI** and the **UW Studio** desktop workbench ship together in a single standalone Windows release (`uw-v0.3.0-windows-x64.zip`) with bundled portable Python 2.7.

| Area | What you get in `v0.3.0` |
|---|---|
| **Code Editor & LSP v2** | Monaco editor with authentic UW v1 highlighting, live diagnostics, structured hover documentation (`std.*`, workspace symbols, locals, Atlas entries + engine trap callouts), signature help, `F12` Go-to-Definition, `Ctrl+Shift+O` outline, and `uw lsp` for external editors. |
| **Map Editor 2.0 (2D & 3D)** | Real Calradia `map.txt` terrain (41,387 triangles) in both 2D raster and interactive Three.js 3D (`OrbitControls`, elevation slider, Raycaster pin picking). Photoshop-style layer panel, 4-tab Location Studio (`Genel`, `İkon`, `Menü`, `Sahne`), and spatial polygon/circle/route layers that export pure-UW `lib/map_zones.uw`. |
| **Data & World Tools** | Schema-typed **Table Editor** for all 27 Warband tables, **Native Atlas & `uw view` Code Inspector** (1-click `override` / `when false`), **Dialog Flow Graph**, **Character Studio**, **3D BRF Mesh & Texture Viewer**, **Asset Audit**, **Translation Editor**, **In-Process Simulator (`uw sim`)**, and **Packaging Wizard**. |
| **Workbench Ergonomics** | 4 themes (**Koyu**, **Açık**, textured medieval **UWLang**, OS-following **Sistem**), full window & dock layout persistence, virtualized Explorer (up to 100k files), adaptive context menus, and 1-click **PATH sync** (`uw` + `uw studio`). |

---

## Getting Started

### Windows (recommended)

Download `uw-v0.3.0-windows-x64.zip` from [Releases](https://github.com/RobloxPro1453/uw-lang/releases/latest) and extract it. Nothing else needs to be installed — only Mount & Blade: Warband 1.174.

Double-click **`uw-studio.exe`**, or use the CLI directly:

```powershell
uw studio                    # launch UW Studio desktop workbench
uw create my_mod             # create a Native-based UW mod
uw new total_mod --preset empty  # create a total-conversion mod from scratch
uw check my_mod              # type, scale, and record check without building
uw build my_mod              # compile via Module System 1.171 into Warband/Modules
uw decompile --core Native   # read Native in clean UW syntax (95.4% readable)
uw version                   # show active binary, version, and update channel
uw update                    # self-update installed PATH binaries from GitHub Releases
```

On first run, `uw setup` downloads the official Module System 1.171 directly from TaleWorlds, verifies its SHA-256 checksum, and generates `atlas.json` automatically. Native is never modified.

### From source (Rust)

```sh
git clone https://github.com/RobloxPro1453/uw-lang.git
cd uw-lang
cargo run -q -p uw_cli -- build examples/alex
```

<p align="center">
  <img src="assets/readme/pipeline.svg" alt="How a mod is built: .uw files, uw build, Module System 1.171, Warband" width="100%">
</p>

---

## Core Principles

1. **A language, not a feature pack.** The compiler knows zero gameplay concepts. Sprinting, diplomacy, caravans, and custom zones are normal code written in UW.
2. **Engine vocabulary comes from the kit.** Operations, hooks, tables, and constants are extracted from Module System 1.171 — never guessed or invented.
3. **Zero ceiling (100% Module System power).** When the high-level syntax isn't enough, all 1,060 engine operations, 94 hooks, and `ms { ... }` escape blocks live in the same language.
4. **Native expansions & total conversions.** Extend Native by name or build an entire world from scratch on `base: empty` across all 27 Warband tables.
5. **Save-game safety first.** Global variable indices, slots, quick strings, and flow IDs live in append-only lock files with compile-time save-break checks.

---

## Current Status (`v0.3.0`)

Every metric below is measured directly from the repository (no hand-estimated percentages):

| Metric | Measured Result | Notes |
|---|---|---|
| **Official v1 Capability** | **57.1%** (core S–D **69.4%**) | Weighted evidence ladder (`docs/bilgi/ilerleme-yuzdesi.md`) |
| **Native Readability (`uw view`)** | **95.4%** (`81,416 / 85,308` ops) | `8,002 / 9,113` whole blocks (**87.8%**); v1 ≥95% gate passed |
| **Native Round-Trip Fidelity** | **100%** (`32 / 32` `.txt` files) | `9,113 / 9,113` op blocks & `12,815 / 12,815` records byte-identical |
| **Strict Coverage (`uw coverage --strict`)** | **84.0%** | Ops `1,055 / 1,060` (**99.5%**), `ti_*` `45 / 45` (**100%**), `game_*` `49 / 49` (**100%**), tables `92 / 135` (**68.1%**) |
| **Pure-UW Standard Library** | **10 auto-discovered modules** | `math`, `ui`, `list`, `text`, `geo`, `rand`, `curve`, `time`, `settings`, `debug` |
| **Total Conversion (`base: empty`)** | **27 / 27 Warband tables** | Proven from scratch without `like` (`uw new --preset empty`) |
| **Open-Source Mod Parity Suite** | **3 / 3 verified on `uw_sim`** | `parite_1` (Diplomacy), `parite_2` (Freelancer), `parite_3` (Floris/Bannerpage) |
| **Automated Test Suite** | **2,449 Rust `#[test]`** | `2,358` compiler/CLI + `91` Studio backend + Python runtime & generator gates |

<details>
<summary><b>Milestones from first commit to v0.3.0</b></summary>
<br>

| Date (2026) | Milestone | Highlights |
|---|---|---|
| **14–15 Nov** | Foundations | Rust compiler skeleton; all 12,815 records across 27 tables round-tripped; 32/32 byte-identical Native rebuild |
| **21–29 Nov** | Core Language v1 | General-purpose language with kit-derived vocabulary, `import`, menus, dialogs, `new`, saved text, v1 spec frozen |
| **2–7 Dec** | Safety & Reach (`v0.1.0` → `v0.2.0`) | Native memory safety, `override`/`native()`, `on game.<hook>`, `wait`/`start`/`event`, all 27 table overrides |
| **10–12 Dec** | Checker, `uw_sim` & Coverage | Type/scale checker in `uw build`, liveness register allocator, unified diagnostics, strict coverage **84.0%**, 100% Native round-trip |
| **14–15 Dec** | Unified Studio & CLI | Enterprise UW Studio overhaul (25 panels, 4 themes, full layout persistence, BRF UV fix), unified `uw studio`/`version`/`update` |
| **16 Dec** | **`v0.3.0` Maturation** | `uw view` **95.4%**, 10 auto-discovered `std.*` modules, `base: empty` 27/27 tables, 3/3 mod parity proofs, Monaco LSP v2, Map Editor 2.0 (2D/3D Calradia + Location Studio + end-to-end fixes), clean-room `uw setup` fix |

Full history is in [CHANGELOG.md](CHANGELOG.md).

</details>

---

## Documentation & Community

| Resource | Description |
|---|---|
| [Language Guide (EN)](docs/guide.md) | Concise reference of UW syntax and features |
| [Kullanıcı Kılavuzu (TR)](docs/kilavuz/UW_KILAVUZU.md) | Complete Turkish handbook |
| [Examples](examples/) | Real mods to build, inspect, and dissect (`alex`, `company`, `merchant`, `parite_1..3`) |
| [VS Code Extension](editors/vscode) | Syntax highlighting, diagnostics, hover, and completion (`.vsix` in Releases) |
| [Architecture](docs/ARCHITECTURE.md) · [Development](docs/DEVELOPMENT.md) | Compiler internals, workspace layout, and testing workflow |

Issues and pull requests are welcome. Run `cargo test --workspace` (or targeted crate tests locally) before opening a PR, and keep gameplay logic out of the compiler.

<br>

<p align="center"><sub>
  <a href="LICENSE">PolyForm Noncommercial License 1.0.0</a> — free for noncommercial use.<br>
  Unofficial. Not affiliated with or endorsed by TaleWorlds Entertainment. Mount &amp; Blade and Warband are trademarks of their respective owners.<br>
  This repository contains no TaleWorlds assets or Module System source.
</sub></p>
