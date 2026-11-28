<p align="center">
  <img src="assets/uwlang-banner.png" alt="UWLANG · Universal Warband" width="100%">
</p>

<p align="center">
  <b>A programming language for <i>Mount &amp; Blade: Warband</i> modding.</b><br>
  Write ordinary code. Get the official Module System 1.171.
</p>

<p align="center">
  <a href="https://discord.gg/cjKbchTa2c"><img src="https://img.shields.io/badge/Discord-join-5865F2?logo=discord&logoColor=white" alt="Discord"></a>
  <img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-555" alt="License">
  <img src="https://img.shields.io/badge/status-experimental-C9A227" alt="Status">
</p>

---

Warband's Module System works like assembly. You juggle registers and slot numbers, keep every value in
fixed-point integers, and nest `try_begin` blocks inside each other. One forgotten `val_mul` or one reused slot
number breaks the mod, and nobody tells you why.

**UW is the language on top of it, the way Python sits on top of the machine.** It gives you variables, functions,
`if`, `for`, lists, text, events, screens and menus, then compiles everything to the official Module System and
builds it with the kit's own scripts. Nothing gameplay-specific is built in. Stamina, stealth, a camp or a
tournament is a few lines of your own code.

## A taste

A camp you can pitch from the world map, written in UW:

```uw
var nights = 0

menu campsite {
    text = "You pitch your tents beside the road. Nights spent in camp: {nights}."
    option rest "Rest until morning (8 hours)" {
        nights += 1
        game.rest_interactive(8, 5, 1)      // the kit's own rest_for_hours_interactive
        screen.return()
    }
    option leave "Break camp" {
        screen.return()
    }
}

extend menu.camp {                          // one more option in Native's Camp menu
    option set_up_camp "Set up a camp here" {
        campsite.jump()
    }
}
```

You get a `game_menus` record, an option added to Native's own menu, and a global kept in the save. Each
engine word is checked against the kit before the game ever starts.

## What the language gives you

- **Every engine operation, by a readable name.** The words come from the kit itself, so nothing is made up:
  `agent.hit_points`, `pos.move_y(p, 300)`, `game.rest(8)`. Today the core language can reach
  **1,013 of the engine's 1,060 operations**. Native's own globals (`global.current_town`), object slots
  (`t.occupation`) and scripts (`script.give_center_to_faction(…)`) are open to you too.
- **Ordinary programming.** `fn`, `if`/`else`, `for a in agent where …`, `list[16] of ui`, text variables
  (`var title: text`), live values (`let gold = player.gold`), `import` chains across folders.
- **The game's own building blocks.** `screen` (presentations with buttons, text and portraits), `menu` and
  `extend menu.x`, dialog lines (`talk start -> lord_start "…" when …`), events of missions and scene props,
  new records copied from the kit's (`new troop river_guard like swadian_recruit { … }`).
- **Safe for saves.** Slots, quick strings, globals and appended records keep their numbers in lock files.
  Adding a field next month never shifts an old save.
- **Errors in your words.** Every problem points at `file:line`. A typo gets the closest kit word suggested,
  together with what that word does.
- **Your kit stays clean.** The Module System folder is never written to. Each build runs in a fresh staging copy.

## Quick start

You need Rust, Warband 1.174, and the official Module System 1.171 with its Python 2.7 from TaleWorlds. Neither
comes with this repository.

```sh
git clone https://github.com/RobloxPro1453/uw-lang.git && cd uw-lang
cargo build --release -p uw_cli
cargo run -q -p uw_cli -- build examples/alex --no-install
```

Put the Module System in a `Module_system*` folder at the repository root, or pass `--kit <dir>`. Leave out
`--no-install` and the mod goes straight into Warband's `Modules/` folder. `uw --help` lists every command.

## The exam programs

UW is measured by real programs, not by its feature list. [`examples/alex`](examples/alex) holds a small mod
where every mechanic is plain user code. None of them added a word to the compiler; whenever one needed something
the language lacked, the language got a general feature instead.

| Program | What it does |
|---|---|
| `stamina.uw`, `sprint.uw` | A stamina bar on the HUD; hold Alt to run |
| `headcount.uw` | Friends and foes still standing, live on screen |
| `phone.uw` | A corner "phone" with a clock and a call button |
| `calc.uw`, `sheet.uw` | A calculator and a small spreadsheet built from buttons |
| `camp.uw`, `mill.uw` | A camp on the world map; a mill you build in a village that pays daily |
| `story.uw`, `friend.uw` | A visual-novel talk screen; lords who call you a friend |
| `race.uw`, `cinema.uw`, `tree.uw` | Flags to race through, a camera glide, a tree you cut down |

## Learn more

| | |
|---|---|
| [Language guide](docs/guide.md) | A tour of the language |
| [Specification](docs/dil/CORE-v0.md) | The core language in detail |
| [Architecture](docs/ARCHITECTURE.md) | How the compiler works |
| [Development](docs/DEVELOPMENT.md) | Building, testing, contributing |
| [VS Code](editors/vscode) | Highlighting, diagnostics, completion, hover help |
| [Document map](docs/HARITA.md) | Every design, planning and progress document (Turkish) |

## Status

Early and experimental. The syntax may still change. The compiler passes its full test suite, and every exam
program builds with the real kit, but in-game testing has only begun. Expect rough edges, and please
[tell us about them](https://discord.gg/cjKbchTa2c).

## Contributing

Issues and pull requests are welcome; run `cargo test --workspace` before you send one. One rule shapes the
project: the compiler only gains general language features, and gameplay belongs in user code.

UW is built together with AI agents under the [claudevolution](AGENTS.md) workflow. Its decisions, lessons and plans
live in the repository (`AGENTS.md`, `.evrim/`, `docs/`), so a fresh clone carries the full working context. The
internal working documents are written in Turkish.

---

<p align="center">
  <img src="assets/uwlang-logo.png" alt="UWLANG" width="96">
</p>

<sub>Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). Unofficial; not affiliated with or endorsed by
TaleWorlds Entertainment. Mount &amp; Blade and Warband are trademarks of their respective owners. This repository
contains no TaleWorlds assets or Module System source.</sub>
