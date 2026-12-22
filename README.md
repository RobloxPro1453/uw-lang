<p align="center">
  <img src="assets/readme/banner.jpg" alt="UWLANG: Programming Language, Compiler, and Desktop Workbench for Mount &amp; Blade: Warband" width="100%">
</p>

<p align="center">
  <a href="https://github.com/RobloxPro1453/uw-lang/releases/latest"><img src="https://img.shields.io/badge/release-v0.3.1%20Windows-3e7b4f?style=flat-square" alt="Release v0.3.1 Windows"></a>
  <a href="docs/guide.md"><img src="https://img.shields.io/badge/documentation-Language%20Reference-2f5d8a?style=flat-square" alt="Language Reference"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-PolyForm%20NC%201.0-555555?style=flat-square" alt="PolyForm Noncommercial 1.0.0"></a>
</p>

## Overview

**UWLANG (`uw`)** is a statically checked, general-purpose programming language, Rust compiler toolchain, and integrated desktop workbench (**UW Studio**) targeting **Mount & Blade: Warband 1.174**.

Source programs are authored in modular `.uw` files with typed declarations, functions, classes, event handlers, asynchronous flows, menus, dialogs, and structured table records. The compiler performs parsing, type and fixed-point scale verification, register and slot allocation, and save-compatible index locking before emitting validated Module System 1.171 sources to produce a standard Warband module.

The objective of v1 is full functional parity with the official Module System 1.171 across both Native-derived modules and standalone (`base: empty`) total conversions.

> **Status (`v0.3.1` — Pre-release):** The toolchain compiles and installs playable Warband modules. The v1 specification is frozen while compiler verification and in-game validation continue; maintain backups of production save files.

---

## Architecture & Design Invariants

- **Domain-Agnostic Language Semantics:** The compiler defines no gameplay-specific keywords or built-in mechanics. All game systems are implemented in user-level `.uw` code using general-purpose language primitives.
- **Kit-Derived Engine Vocabulary:** Operations, engine hooks, record schemas, and constants are extracted programmatically from Module System 1.171 (`atlas.json` and `kit-meta/`) rather than manually mirrored.
- **Complete Engine Access:** All 1,060 engine operations, 94 trigger and script hooks (`45 ti_*`, `49 game_*`), and 27 data tables are addressable directly from `.uw`, with inline `ms { ... }` blocks available where raw operation sequences are required.
- **Dual Target Model:** Projects may extend or override Native records and scripts by symbol name, or initialize an independent world on `base: empty` declaring all 27 tables without Native inheritance.
- **Save-Game Index Stability:** Global variables, object slots, quick strings, and flow identifiers are persisted in append-only lock files (`variables.lock`, `slots.lock`, `quick_strings.lock`, `flows.lock`). Breaking index shifts are detected and rejected prior to output emission.

---

## The Game as Text: `uw new`

`uw new my_mod` writes all of Native as readable Pascal-like cards, and `uw build` turns them back into a module that is
byte for byte the game's until you change something. A mod is a file of your own beside them:

```pascal
record Town;                              // every town has this now, kept in the save
  mill: integer;
end;

extend menu Town;                         // the game's own town menu
begin
  option BuildMill 'Build a mill (300 denars).' when currentTown.mill = 0 and Player.gold >= 300 do
  begin
    dec(Player.gold, 300);
    currentTown.mill := 1;
    message('{currentTown} has a mill.');
  end;
end;

every 24 hours do
begin
  for town in towns do
    if town.mill = 1 then
      inc(Player.gold, 20);
end;

troop MillGuard like SwadianFootman;      // that card once more, with these lines new
begin
  name := 'Mill Guard';
  pluralName := 'Mill Guards';
  level := 25;
end;
```

`uw play my_mod` tries it in the terminal without the game, `uw test my_mod` lets a robot look for what it broke.

---

## Language Specification Examples

The core language of `uw create`, for mods written from an empty folder:

### Declarations, Record Extensions & Scheduled Execution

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

### Symbol Overrides & Engine Hook Binding

```uw
// Override a Native script while preserving full type checking.
override script.game_get_troop_wage(troop, party) -> number {
    if troop.is_hero {
        return 0
    }
    return 1
}

// Intercept an engine hook conditionally without altering Native behavior elsewhere.
override script.game_event_party_encounter(other) {
    display.message("Encounter initialized")
    native()
}
```

### Persistent Classes, Asynchronous Flows & Pure-UW Standard Library

```uw
import std.geo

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
    if geo.in_circle(p.x, p.y, -95, 26, 12) {
        display.message("Entered Praven perimeter")
    }
}
```

### Lowering Output Comparison

<p align="center">
  <img src="assets/one-line.svg" alt="Lowering comparison: one UW statement to fourteen Module System operations" width="100%">
</p>

---

## Toolchain & Desktop Workbench

The **`uw` CLI** and **UW Studio** (Tauri / Rust backend + React / Monaco frontend) are distributed as a single unified Windows package with bundled portable Python 2.7.

| Component | Technical Capabilities (`v0.3.0`) |
|---|---|
| **Compiler & Checker (`uw`)** | Static parser, type and fixed-point (`×1000`) scale checker, liveness-based register allocation, save-break lock validation, Native decompiler (`uw decompile --core`), structural reader (`uw view`), headless VM simulator (`uw sim`), and self-updating PATH management (`uw version`, `uw update`). |
| **Language Server (`uw lsp`) & Editor** | Stdio JSON-RPC Language Server (`textDocument/publishDiagnostics`, `hover`, `completion`, `definition`, `documentSymbol`, `references`). Integrated Monaco editor with syntax highlighting, structured hover documentation (`std.*`, workspace symbols, locals, Atlas entries, engine trap notices), signature help, and `F12` navigation. |
| **Map Editor 2.0 (2D / 3D)** | Calradia `map.txt` terrain renderer (41,387 triangles) in both 2D raster and interactive Three.js 3D (`OrbitControls`, elevation scale, Raycaster selection). Layer management (`Katmanlar`), 4-tab location editor (`Genel`, `İkon`, `Menü`, `Sahne`) with automatic `main.uw` import synchronization, and spatial zone/route export to deterministic pure-UW `lib/map_zones.uw`. |
| **Data, Asset & Diagnostics Suite** | Schema-typed Table Editor across all 27 Warband tables, Native Atlas & `uw view` code inspector with atomic `override` scaffolding, Dialog Flow Graph, Character Studio, 3D BRF mesh/texture viewer, Asset Audit, Translation Editor, Watch runner, and release Packaging Wizard. |
| **Workbench Architecture** | Persistent dock, window, sidebar, and console layout; virtualized workspace explorer (100,000-file capacity); adaptive context menus; 4 themes (`Koyu`, `Açık`, `UWLang`, OS-synchronized `Sistem`); one-click User PATH installation. |

---

## Installation & Build Pipeline

### Windows Installer (Recommended)

Download and execute **`uw-v0.3.1-setup.exe`** from [GitHub Releases](https://github.com/RobloxPro1453/uw-lang/releases/latest). The single-file installer deploys `uw-studio.exe`, `uw.exe`, bundled portable Python 2.7, and reference examples into `%LOCALAPPDATA%\UW\bin` without administrator privileges, registers `uw` on User `PATH`, and creates Start Menu and Desktop shortcuts. A portable archive (`uw-v0.3.1-windows-x64.zip`) is also provided in the same release. No external Rust or Python installation is required; only Mount & Blade: Warband 1.174 is needed.

Launch **`uw-studio.exe`** directly or invoke the CLI:

```powershell
uw studio                         # Launch UW Studio desktop workbench
uw new my_mod                     # All of Native as readable UW text, to change in place
uw new x --from "<mod>"            # The same for any installed mod, or for a Module System source folder
uw add bank                       # Copy a ready piece into your mod (see pieces/)
uw play my_mod                    # Try menus, talk and days on the map in the terminal, without the game
uw test my_mod                    # A robot plays the mod and says what it broke, and how to get there
uw balance my_mod                 # New troops and items beside the game's of the same cost
uw compare "<mod>" ["<mod>"]       # What a mod changes in the game, or how two mods differ
uw create my_mod                  # An empty mod that adds to Native
uw new total_mod --preset empty   # Initialize a standalone empty-base project
uw check my_mod                   # Run parser, type, scale, and record diagnostics
uw build my_mod                   # Compile and deploy to Modules/
uw decompile --core Native        # Decompile Native into readable UW core syntax
uw version                        # Print active binary version and update channel
uw update                         # Synchronize installed PATH binaries with GitHub Releases
```

A project needs only `main.uw` at its root; other `.uw` files may live in any folder, and `import` names a file by its path from the root (dots separate folders; the older `features/` location still works):

```uw
// main.uw
import systems.stamina    // reads systems/stamina.uw, else features/systems/stamina.uw
```

`uw new` and the projects it makes need only the game: UW reads the installed `Native` and never modifies it. The game's files do not hold the names of local variables, so UW names them after what they hold. `uw setup` is optional there: it downloads the official Module System 1.171 archive from TaleWorlds, verifies its SHA-256 digest and generates `atlas.json`, which has the names Native's authors used. Mods made with `uw create` do need the kit; their first build fetches it.

### Building from Source

Requires Rust (stable toolchain):

```sh
git clone https://github.com/RobloxPro1453/uw-lang.git
cd uw-lang
cargo run -q -p uw_cli -- build examples/alex
```

<p align="center">
  <img src="assets/readme/pipeline.svg" alt="Build pipeline: .uw source files to Module System 1.171 to Warband module outputs" width="100%">
</p>

---

## Verification & Coverage Metrics (`v0.3.0`)

All figures below are derived directly from automated repository measurements:

| Axis | Measured Result | Verification Basis |
|---|---|---|
| **Weighted v1 Capability** | **57.1%** (S–D core: **69.4%**) | Evidence-ladder standard ([`docs/bilgi/ilerleme-yuzdesi.md`](docs/bilgi/ilerleme-yuzdesi.md)) |
| **Native Readability (`uw view`)** | **95.4%** (`81,416 / 85,308` ops) | `8,002 / 9,113` complete blocks (**87.8%**); exceeds v1 95% threshold |
| **Native Round-Trip Fidelity** | **100.0%** (`32 / 32` `.txt` outputs) | `9,113 / 9,113` operation blocks and `12,815 / 12,815` records byte-identical |
| **Strict Coverage (`uw coverage --strict`)** | **84.0%** overall | Ops `1,055 / 1,060` (**99.5%**), `ti_*` `45 / 45` (**100%**), `game_*` `49 / 49` (**100%**), tables `92 / 135` (**68.1%**) |
| **Standard Library (`std/*`)** | **10 auto-discovered modules** | `math`, `ui`, `list`, `text`, `geo`, `rand`, `curve`, `time`, `settings`, `debug` |
| **Total Conversion (`base: empty`)** | **27 / 27 Warband tables** | Verified from-scratch declaration without `like` (`uw new --preset empty`) |
| **Open-Source Mod Parity Suite** | **3 / 3 verified on `uw_sim`** | `examples/parite_1` (Diplomacy), `parite_2` (Freelancer), `parite_3` (Floris/Bannerpage) |
| **Automated Test Suite** | **2,449 Rust `#[test]` cases** | `2,358` compiler/CLI tests + `91` Studio backend tests + Python runtime & generator gates |

<details>
<summary><b>Release & Development Milestones</b></summary>
<br>

| Period (2026) | Milestone | Summary |
|---|---|---|
| **14–15 Nov** | Compiler Foundations | Rust workspace architecture; 12,815 records across 27 tables round-tripped; 32/32 byte-identical Native rebuild |
| **21–29 Nov** | Core Language v1 | Kit-derived vocabulary, module imports, menus, dialogs, record declarations, saved text, frozen v1 specification |
| **2–7 Dec** | Safety & Coverage (`v0.1.0`–`v0.2.0`) | Native memory safety, `override`/`native()`, `on game.<hook>`, `wait`/`start`/`event`, all 27 table overrides |
| **10–12 Dec** | Static Checker & `uw_sim` | Type/scale checker in `uw build`, liveness register planner, unified diagnostic codes, strict coverage 84.0%, 100% Native round-trip |
| **14–15 Dec** | Unified Studio & CLI | Desktop workbench redesign (25 panels, 4 themes, persistent layout, BRF UV fix), unified `uw studio`/`version`/`update` CLI |
| **16 Dec** | **`v0.3.0`** | `uw view` 95.4%, 10 auto-discovered `std.*` modules, `base: empty` 27/27 tables, 3/3 mod parity proofs, Monaco LSP v2, Map Editor 2.0 (2D/3D + Location Studio), clean-room `uw setup` fix |

Complete change log: [CHANGELOG.md](CHANGELOG.md).

</details>

---

## Documentation & Resources

| Document | Scope |
|---|---|
| [Writing a mod in UW (EN)](docs/guide.md) | The language, by examples that are built and tested |
| [Classic syntax (EN)](docs/guide-classic.md) | The older `{ }` syntax |
| [Kullanıcı Kılavuzu (TR)](docs/kilavuz/UW_KILAVUZU.md) | Comprehensive Turkish reference manual |
| [Architecture](docs/ARCHITECTURE.md) · [Development](docs/DEVELOPMENT.md) | Crate architecture, build stages, and multi-tier testing guide |
| [Examples](examples/) | Reference projects (`alex`, `company`, `merchant`, `parite_1`–`parite_3`) |
| [VS Code Extension](editors/vscode) | Grammar, completion, diagnostics, and hover integration (`.vsix` in Releases) |

Contributions are welcome via issues and pull requests. Ensure affected test suites pass prior to submission and preserve the domain-agnostic compiler boundary.

---

<p align="center"><sub>
  Licensed under <a href="LICENSE">PolyForm Noncommercial License 1.0.0</a> (free for noncommercial use).<br>
  Independent project; not affiliated with or endorsed by TaleWorlds Entertainment. Mount &amp; Blade and Warband are trademarks of their respective owners.<br>
  This repository distributes no TaleWorlds proprietary assets or Module System source files.
</sub></p>
