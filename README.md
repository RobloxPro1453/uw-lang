<p align="center">
  <img src="assets/readme/banner.jpg" alt="UWLANG, Universal Warband. A programming language for Warband mods: readable code in, a normal module out." width="100%">
</p>

<p align="center">
  <a href="docs/guide.md"><img src="https://img.shields.io/badge/guide-English-2f5d8a?style=flat-square" alt="Guide in English"></a>
  <a href="docs/kilavuz/REHBER.md"><img src="https://img.shields.io/badge/rehber-T%C3%BCrk%C3%A7e-a23b2a?style=flat-square" alt="Guide in Turkish"></a>
  <a href="https://github.com/RobloxPro1453/uw-lang/actions/workflows/ci.yml"><img src="https://github.com/RobloxPro1453/uw-lang/actions/workflows/ci.yml/badge.svg?branch=main" alt="Tests"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-PolyForm%20NC%201.0-6b5e4e?style=flat-square" alt="License: PolyForm Noncommercial 1.0.0"></a>
</p>

**UW is a programming language for *Mount & Blade: Warband* 1.174 mods.** It looks like Pascal and reads like English.
One command writes the whole game out as text you can read. You add a file of your own, try it without starting the
game, and build a normal Warband module.

You do not need to know the Module System.

## A whole mod

A mill you can build in any town. It pays every day, and brings a new soldier with it. This is all of it:

```pascal
record Town;                              // every town has this now, kept in the save
  mill: integer;
end;

extend menu Town;                         // the game's own town menu
begin
  option 'Build a mill (300 denars).' when currentTown.mill = 0 and Player.gold >= 300 do
  begin
    dec(Player.gold, 300);
    currentTown.mill := 1;
    message('{currentTown.name} has a mill.');
  end;
end;

every 24 hours do
begin
  for town in towns do
    if town.mill = 1 then
      inc(Player.gold, 20);
end;

troop MillGuard like SwadianFootman;      // that soldier once more, with these lines new
begin
  name := 'Mill Guard';
  pluralName := 'Mill Guards';
  level := 25;
end;
```

Try it in the terminal, without the game:

```text
> go Praven
> pick "Build a mill"
  * Praven has a mill.
  gold -300 (now 700)
> wait 3 days
  gold +20 (now 720)
  gold +20 (now 740)
  gold +20 (now 760)
```

This example, and every one in the guide, is built and played by the tests of the compiler.

## How it goes

<p align="center">
  <img src="assets/readme/pipeline.svg" alt="uw new writes the game as text, you add .uw files, uw play and uw test try them without the game, uw build makes the module" width="100%">
</p>

```sh
uw new mymod          # the whole game as text you can read and change
cd mymod
uw check              # are there mistakes?
uw play               # play its menus, talks and days here, without the game
uw test               # a robot plays it and looks for faults
uw build              # make the mod and put it in the game's Modules folder
```

## What you get

| | |
|---|---|
| **The game, readable** | Every troop, item, menu, talk, quest, scene and script of Native in its own small file, under its own name. Unchanged, it builds back to the same game: all 12,815 records are compared. |
| **Your files stay yours** | `extend` adds to what the game has. No fixed folders and nothing to register: any `.uw` file, anywhere in the mod. |
| **No Module System chores** | No `reg0`, no slot numbers, no `try_begin`, no order of files. The compiler does it, and keeps numbers in place so that old saves go on working. |
| **Nothing out of reach** | All 1,060 operations of the engine can be called by name when the easy words are not enough. |
| **Screens in a few lines** | `screen` and `hud` with labels, buttons, sliders, lists and pictures, laid out from the top down. A part that would not fit is an error. |
| **Mistakes said plainly** | The file, the line and what to write instead, with the nearest name there is. |

## Ready pieces

`uw add bank` copies a finished piece into your mod, with a test of its own. It is yours then: read it, change it.

| Piece | What it adds |
|---|---|
| [`bank`](pieces/bank/bank.uw) | savings in every town, with interest |
| [`caravan`](pieces/caravan/caravan.uw) | a caravan of your own that trades between the towns |
| [`challenge`](pieces/challenge/challenge.uw) | fights in the arena for a growing purse |
| [`courier`](pieces/courier/courier.uw) | letters to carry between towns, against the clock |
| [`ferry`](pieces/ferry/ferry.uw) | ships between towns by the sea |
| [`hunt`](pieces/hunt/hunt.uw) | hunting from the camp, once a day |
| [`investor`](pieces/investor/investor.uw) | shares in the shops of every town, on a screen of their own |
| [`smith`](pieces/smith/smith.uw) | a smith who forges you a sword while the days go by |
| [`workshop`](pieces/workshop/workshop.uw) | a workshop in any town that earns by the week and can grow |
| [`rumours`](pieces/rumours/rumours.uw) | a tavern keeper who sells rumours of where the lords are |
| [`spy`](pieces/spy/spy.uw) | a spy who names the weakest lord of each kingdom |
| [`trainer`](pieces/trainer/trainer.uw) | lessons in riding and power strike |

A folder or the address of a git repository works too: `uw add https://github.com/you/repo#inn`.

## Install

You need Windows, *Mount & Blade: Warband* 1.174 and [Rust](https://rustup.rs). UW reads the installed game and never
changes its files.

```sh
git clone https://github.com/RobloxPro1453/uw-lang.git
cd uw-lang
cargo install --path crates/uw_cli
uw install-editor     # VS Code: colours, completion, mistakes as you type (or: uw install-editor zed)
```

> [!NOTE]
> The installer under [Releases](https://github.com/RobloxPro1453/uw-lang/releases) is **0.3.1, which is older than the
> language on this page**. Until the next release, build UW from source as above.

## When you are stuck

| Command | What it does |
|---|---|
| `uw words money` | words and examples about a topic |
| `uw explain KingHarlaus` | what a name of the game is, and where it stands |
| `uw compare "<mod>"` | what an installed mod changes in the game |
| `uw balance` | your new troops and items beside the game's of the same cost |
| `uw log` | reads the game's log after you played |

`uw --help --all` lists every command. Some of its messages are still in Turkish.

## Where it stands

UW is not finished, and it is honest about what is proven.

- **Proven by tests:** the game's text builds back to the same records; the guide's examples and the pieces build and
  play in UW's own simulator.
- **Not proven yet:** most of the newest parts have not been tried in the running game. `uw play` does not draw screens
  or fight battles, and `uw test` says what it could not try.
- **Keep a copy of your saves** before you play with a mod you are working on.

What changed lately is in the [changelog](CHANGELOG.md).

## Read on

| | |
|---|---|
| [Writing a mod in UW](docs/guide.md) | the language, from the first menu to screens and battles |
| [UW ile mod yazmak](docs/kilavuz/REHBER.md) | the same guide in Turkish |
| [Pieces](pieces/README.md) | small, whole mods to learn from |
| [Architecture](docs/ARCHITECTURE.md) and [development](docs/DEVELOPMENT.md) | how the compiler works, how to build and test it |
| [The older syntax](docs/guide-classic.md) | with `{ }` and `fn`; the mods in [`examples/`](examples/README.md) are written in it |

Issues and pull requests are welcome. One rule for the compiler: it knows no game mechanic. Stamina, banks and caravans
are mods written in UW, not words of the language.

---

<p align="center"><sub>
  Free for noncommercial use under the <a href="LICENSE">PolyForm Noncommercial License 1.0.0</a>.<br>
  An independent project, not affiliated with or endorsed by TaleWorlds Entertainment. Mount &amp; Blade and Warband are trademarks of their respective owners.<br>
  This repository holds no files of the game and no Module System source.
</sub></p>
