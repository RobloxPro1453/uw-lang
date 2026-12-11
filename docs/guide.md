# UW language guide

This guide describes what the current compiler accepts. Its formal definition is [dil/CORE-v0.md](dil/CORE-v0.md); the
frozen v1 design, which the compiler moves to stop by stop, is [meclis/v2/DIL_V1.md](meclis/v2/DIL_V1.md) (Turkish).

## 1. What UW is

Warband's official Module System 1.171 works like assembly: even dividing a number or drawing a small bar requires numbered registers (`reg0`, `s1`, `pos1`), hand-maintained slot numbers, fixed-point multipliers (`x1000`) and low-level tuples.

UW plays the role of a high-level language on top of it:

- It has no built-in sprint, stealth or stamina feature. It provides general constructs (`var`, `let`, `const`, `fn`, `if` / `else`, `for`, `while`, `every`, `after`, `on`, `ui.*`) and the engine's own vocabulary (`agent`, `troop`, `party`, `scene`, `menu`, `faction`, ...).
- Any mechanic is written by the modder in a few dozen lines. The compiler handles slot numbers (`slots.lock`), merges timed blocks into single triggers, and builds and installs the result.

## 2. Project structure

Start a new UW mod with one command:

```
uw create my_mod
cd my_mod
uw check
uw build
```

`uw create my_mod` creates a plain core-language folder (`main.uw` + `features/`):

```
my_mod/
  main.uw            game-wide flow and start rules
  slots.lock         slot numbers kept by the compiler (keeps saved games valid; do not delete)
  features/
    stamina.uw       one feature per file, each with its own namespace
    sprint.uw
```

(To export all Native table records as editable text instead, use `uw new <dir> --from native` — that creates a `uw.lock` whole-table project, separate from a core `main.uw` mod.)

Build and install:

```
uw build my_mod
```

`uw build my_mod --no-install` compiles without writing into the Warband folder.

## 3. Language basics

### 3.1 Variables and object fields

```uw
const MAX_STAMINA = 100

// Saved variable (lives in the save game)
var counter = 0

// A new field on every agent; writes are clamped to 0..100
var agent.stamina = 100 in 0..MAX_STAMINA
```

- `let x = 10` is a temporary that lives only in its `{ ... }` block.
- Literals: decimals (`0.5`), percentages (`150%`), colors (`#3FA34D`), durations (`2 seconds`, `6 hours`, `3 days`) and rates (`15 per second`).
- `+ - * /` and `+= -= *= /=` keep the engine's fixed-point scale automatically (`2 * 3` is `6`, `6 / 2` is `3`).

### 3.1b Persistent lists (`list[N]`)

Persistent lists live in the save game with a fixed capacity (`1..4096`) locked in `slots.lock`. Elements start at `0` (or `""` for text lists). Out-of-bounds variable indices read `0` / `""` and ignore writes; out-of-bounds constant indices are a compile error.

```uw
var prices: list[4]
var squad: list[3] of troop
var notes: list[3] of text
var party.cargo: list[4]

fn total_prices(xs: list) -> number {
    let s = 0
    for x in xs {
        s += x
    }
    return s
}

fn demo_lists(p: party) -> number {
    prices[0] = 120
    prices[1] = 85
    squad[0] = troop.player
    notes[0] = "Grain shipment"
    notes[0] += " (Praven)"
    p.cargo[0] = 15
    let leader = squad[0]
    display.message("{notes[0]}: {leader.name}")
    return total_prices(prices) + prices.length + p.cargo[0]
}
```

- Feature lists (`var prices: list[4]`) are stored on the compiler's hidden troop `trp_uwstore` so they never collide with Native's slots.
- Object lists (`var party.cargo: list[4]`, `var troop.crew: list[3] of agent`) give every object of that kind its own persistent list.
- Function parameters accept any length of a feature list: `fn f(xs: list)` or `fn g(l: list of agent)`.
- Save safety: a list's slot range is locked in `slots.lock`. Growing a list into another field's slot is refused; give a larger list a new name.

### 3.1c Classes (`class`)

A `class` defines a fixed-capacity pool of persistent objects (`max 1..4096`) stored in save-game columns in `slots.lock`. Fields can be numbers (with defaults), engine objects or other classes, `text`, `pos`, or fixed `list[N]`.

```uw
class Caravan max 8 {
    owner: troop
    origin: party
    gold = 250
    label: text
    home: pos
    stock: list[4]

    fn profit(self, amount: number = 50) {
        self.gold += amount
    }

    fn is_rich(self) -> bool {
        return self.gold >= 500
    }
}

fn manage_caravans() -> number {
    let c = Caravan(owner = troop.player, origin = party.main_party, label = "Salt Run", home = (10, 20))
    if c != none {
        c.profit(amount = 100)
        c.stock[0] = 12
    }
    for k in Caravan where k.is_rich() {
        k.free()
    }
    return count k in Caravan
}
```

- Calling `Caravan(...)` claims the first free row or returns `none` (`-1`) if all `max` rows are in use; always check `if c != none`.
- Methods declare `self` as their first parameter and are called as `c.profit(...)`.
- `for k in Caravan` (with optional `where`) and aggregates (`count k in Caravan`, `sum k.gold for k in Caravan`) visit only live rows.
- `k.free()` releases the row so future calls to `Caravan(...)` can reuse it.
- A class is a type everywhere: `var main_caravan: Caravan`, `fn inspect(c: Caravan)`, `var fleet: list[4] of Caravan`.
- A `pos` field keeps `x`, `y`, `z` and rotation around `z` (compiler warning `W1`).

### 3.2 Time and continuous blocks

```uw
// Runs every frame; the if branch runs while the condition holds, the else branch when it does not
every frame {
    if key.held(alt) and player.agent.speed > 0.5 and player.agent.stamina > 0 {
        player.agent.speed_modifier = 150%
        player.agent.stamina -= 35 per second
    } else {
        player.agent.speed_modifier = 100%
    }
}

// On the campaign map, every 6 game hours
every 6 hours {
    troop.player.add_gold(50)
}

// A named delayed block that can be cancelled
after 3 days as truce_ends {
    // runs once, 3 game days from now
}
```

Cooldowns need no keyword: compare against `mission.time` (scene clock, seconds) or `game.current_hours` (campaign clock), for example `player.agent.rested_at = mission.time + 2 seconds`.

A function with `wait` in it is a **flow**: it runs alongside the rest of the mod and is started with `start`.

```uw
var waves: flow
var alarm = 0

fn attack(count: number) {
    for i in 0..count {
        if alarm == 2 {
            return                      // ends the flow
        }
        display.message("Wave {i + 1}")
        wait 20 seconds
    }
    wait until alarm == 0
    display.message("It is quiet again.")
}

fn sound_alarm() {
    if not waves.running {              // a second `start` would give `none`
        alarm = 1
        waves = start attack(3)
    }
}

fn stop_alarm() {
    if waves.running {
        waves.cancel()
    }
}
```

- Seconds and minutes run on the scene clock; hours, days and weeks on the campaign clock.
- `wait f(x)` runs another flow to its end and then goes on; `let x = wait f()` takes its answer. Only a flow (a function with `wait` in it) can be waited for; call any other function plainly.
- A handle (`let h = start f()`) names that one run: once it has ended, `h.running` is false and `h.cancel()` does nothing, even if `f` was started again.
- `wait` works inside `if`, `for` and `while`, with `break`, `continue` and `return` around it. A `for` with a `wait` may also go over the engine's objects (`for a in agent`): the walk is counted once and re-walked every turn, so the loop variable is re-bound against the live walk — an object gone since its turn shifts later turns by one, and a turn past the shrunken end does not run. Nothing stale is held across the wait.
- Numbers, bools and objects live on after a `wait`. Texts, positions, tuples and lists do not: keep them in a `var` or make them again.

### 3.3 Events and functions

```uw
fn give_reward(amount) {
    troop.player.add_gold(amount)
    return amount * 2
}

on game.start {
    let total = give_reward(250)
}

on menu.start_game_0.enter {
    scene.town_6_center.jump(0)
    screen.mission()
}

on key.pressed(q) {
    display.message("Q pressed")
}
```

- A function in another feature file is called with the file name: `stamina.refill(20)`.
- A function takes at most 15 parameters (a limit of the Warband virtual machine).

Loops, operators, aggregates and tuples:

```uw
fn first_square_over(limit) {
    let i = 0
    while true max 100 {        // without `max` a while stops after 10 000 turns
        if i * i > limit {
            break
        }
        i += 1
    }
    return i
}

fn split(n) {
    return (n / 2, n % 2)       // a tuple; `&`, `|`, `^`, `<<`, `>>` also exist
}

fn report() {
    let (half, rest) = split(7)
    let big = count i in 0..10 where i > 6      // 3; also any / all
    let total = sum i for i in 0..5 where i > 2 // 7; also min / max
}
```

`continue` skips the rest of a turn. `a < b < c` is an error: write `a < b and b < c`.

#### Your own events

```uw
// features/quests.uw
event quest_done(q: number, giver: troop)

fn finish(q: number) {
    emit quest_done(q, troop.player)
}
```

```uw
// any other file
on quests.quest_done(q, giver) when q == 3 {
    giver.add_gold(100)
}
```

`emit` runs every listener at once, before the next line. A `return` or a failed condition ends only its own listener, and nobody has to listen. Values can be numbers, bools, objects, lists and positions; keep a text in a `var`. An event cannot be raised from its own listener: use `after`, or a flow that waits first. Listeners run in the order of the file paths, then of the lines; do not build on that order.

### 3.4 HUD elements

```uw
ui.bar stamina_bar {
    value    = player.agent.stamina
    max      = 100
    position = bottom_left
    size     = (220, 14)
    color    = #3FA34D
    label    = "Stamina"
}
```

All `ui.*` parts are collected into a single shared presentation (`prsnt_uw_hud`); if a full-screen window closes it, the frame dispatcher reopens it.

### 3.5 The engine's own words

UW does not invent engine words. Every record and operation of the Module System kit is available through dotted names:

- Things: `troop.player`, `party.main_party`, `party.town_6`, `scene.town_6_center`, `faction.kingdom_1`, `item.practice_sword`, `menu.town`.
- Constants: `ca.strength`, `skl.ironflesh`, `wpt.one_handed_weapon`.
- Properties, queries and actions:
  - read and write: `player.agent.hit_points`, `player.agent.speed_modifier = 120%`
  - queries and conditions: `let gold = troop.player.gold`, `if troop.player.has_item_equipped(item.practice_sword) { ... }`
  - actions: `troop.player.add_item(item.practice_sword, 0)`, `party.main_party.relocate_near_party(party.town_6, 1)`

`uw words` lists every name a `.uw` file may use.

A getter whose object is not its own subject is both a call and a word of that object:
`game.character_level(troop.player)`, `troop.player.character_level` and `player.character_level` are the same kit
operation (`store_character_level`). The rule covers every kit operation of that shape; none is listed by hand.

### 3.6 Engine hooks and changing Native by name

**Listening to a hook.** Every `game_*` script the engine calls is reachable as `on game.<name>`: the kit's 49 hooks
(`kit-meta/hooks.toml`) and 6 hooks the 1.174 engine looks up by name although the kit does not define them
(`kit-meta/engine_hooks.toml`, names taken from the game's own `rgl_log.txt`, for example
`game.character_screen_requested` = C on the map). On a kit hook the block runs after Native's own body; on an
engine-only hook the build makes a script of that name. Each listener sits in its own `try` block, so a failing
`when` never skips Native or another listener. A name in parentheses gets the hook's first parameter; a hook is
answered with `game.trigger_result = …`.

```uw
// Block the engine's character screen and show your own (tested in game: examples/probes/start_probe)
on game.character_screen_requested {
    game.trigger_result = 1
    sheet.start()
}
```

**Changing a Native script by its name** (`override script.<name>`; parameters in parentheses take their kind from
what you write, else from the kit's comment on the hook, else from the name itself, as in `(troop, party)`):

- `override script.x(a, b) { … }` replaces Native's body. One override owns a script; a second full replacement is
  a build error.
- `override script.x when false` empties the script.
- `override script.x(a) { before; native(); after }` keeps Native's body where `native()` stands and runs your code
  around it. `native()` comes once; several wraps nest in import order.
- `override script.game_<hook>(a, b) -> number { … return v }` gives the hook's answer (`set_trigger_result`, also
  written to `reg0` because Native's own scripts read it there). `-> text` answers text hooks (channel `s0` or
  `result_string`, from the kit's comment); a wrong kind is an error that says which to write. An untyped number
  parameter of an override is read at x1000 scale, like UW numbers.
- `override script.x(a) when c { … }` runs your body when `c` holds and Native's otherwise (works with `-> T`;
  not together with `native()`).

```uw
// Every soldier costs 1 denar a week, heroes nothing (tested in game: examples/probes/override_probe)
override script.game_get_troop_wage(troop, party) -> number {
    if troop.is_hero {
        return 0
    }
    return 1
}
```

**Menus, options, dialog lines and records** use the same word (names are checked against the game's tables):

- `override menu.<name> ("new text")? { … }` runs your code after Native's menu opens and may change its title.
- `override menu.<name>.<option> ("new text")? (when c)? { … }` changes one option; `when false` hides it.
- `override dialog.<state>[n] …` changes dialog line `n` of a state (Native's lines count from 0).
- `override <kind>.<name> { field = value }` changes fields of one record (item, troop, party, ...).
- `override menu.<name> when c {…}` is conditional too. Not yet: option/dialog "Native or new" by condition, `name#n`, trigger overrides (ROADMAP E11k). Probe: `examples/probes/override_menu_probe`.

**`native.lock`** (next to `slots.lock`; commit it) records a fingerprint of every Native script you override or wrap.
If the kit changes, `uw build` stops before installing anything; after you have looked at the change run
`uw build --relock <table>.<id>` (or `--relock all`). Overridden scripts, whole-record overrides and menus whose opening block you replace are locked; menu text, option edits, `native()` wraps and dialog lines are not.

### 3.7 Reading Native

`uw view` reads the kit back in the core language. It writes nothing; a line the
language cannot write yet stays in the kit's own form — `(op, args…)` — in place,
never dropped, so the view is also the list of what is still missing.

- `uw view` — the measure: per table, how many operations become one line, and
  the operations most often left in kit form (`--top N` changes how many,
  `--atlas <file>` picks the atlas). The count is per line: structural and
  condition operations (`try_begin`, `eq`, …) count as left even when a block
  view writes them as `if`/`for`.
- `uw view menu.<name>` — one whole menu record: flags, text, mesh, the enter
  block and its menu jumps, and every option (`menu.<name>.<option>`) with its
  `when:` and `body:` blocks. An option the atlas cannot read as a list is shown
  as it is, never dropped.
- `uw view dialog.<state>` / `dialog.<state>[<n>]` — one whole dialog state (or
  one line), each line with its `dialog.<state>[<n>]` key (0-based, preparation
  lines included), speaker, `-> <next>`, text, `when:` and `body:`.
  `uw view dialogs` lists the states and counts.
- `uw view script.<name>` — one script's block.
- `uw view --verify` — recompiles every written line (and every fully written
  block whole) and compares the operation lists; it reports mismatches and exits
  non-zero on any (`--limit N` caps the blocks, `--txt <folder>` verifies a
  compiled mod folder). Mismatches remain today — slot writers dominate them —
  so no clean corpus is claimed.

Examples: `jump_to_scene` → `scene.town_6_center.jump(0)`;
`troop_raise_attribute` → `troop.player.raise_attribute(ca.strength, 3)`;
`(assign, $g_x, 1)` → `global.g_x = 1`; `val_add` → `x += 5`; a script call →
`script.change_troop_renown(troop.player, 5)`; a slot write →
`troop.player.renown = 500`; `str_store_string` → `text.store_string(s10, "…")`
(with UW escaping; a text carrying an engine `{…}` hole stays in kit form).
`try_begin/else_try/try_end` reads as `if/else if/else`; `eq/neq/lt/le/gt/ge` as
`==/!=/</<=/>/>=` (`neg` flips the sign, negated `is_between` reads
`not (v >= lo and v < hi)`), `this_or_next` as `or`; `try_for_*` reads as
`for a in agent where … { … }` (a backwards range stays in kit form). Numbers are
written in the engine's raw units (the view does no scale conversion — a bare
literal may not re-lower identically, and `--verify` counts that); Native globals
and registers are written (`global.g_x`, `reg3`, `s5`), except in the object seat
of a kit word, where the line stays in kit form. A bad target (unknown state,
menu or script; out-of-range line) is an error naming the valid range. The output
is a reading aid, not a compilable project — an editable dump is
`uw new --from native` (ROADMAP G).

## 4. Command-line tool

| Command | Purpose |
|---|---|
| `uw create <mod name>` | Start a new core UW mod (`<mod name>/main.uw` + `features/`). |
| `uw build [dir]` | Check the project, compile it with the kit in an isolated staging copy, print the cost report and install into Warband `Modules/` (`--no-install` skips installing; `--debug` makes every `when` of a menu option, dialog line or `on` event print its parts in game with `yes`/`NO`, e.g. `[uw features/camp.uw:5] option rest: gold >= 500 -> NO (400)`). Errors show `file:line:column`, the source line, a caret and `help:` suggestions. |
| `uw check [dir]` | Fast error check without building (`--json` is used by the editor extension). |
| `uw log [dir]` | Read Warband's `rgl_log.txt` after playing and show each script error at its `.uw` file and line (uses the `sourcemap.json` written by the last build). |
| `uw view` | Read Native in the core language: the measure, and one whole menu/dialog/script (`menu.<name>`, `dialog.<state>[<n>]`, `script.<name>`); lines the language cannot write stay in kit form (§3.7). `uw view --verify` checks that written lines recompile identically. |
| `uw coverage` | Show test coverage of tables, hooks and operations as four numbers out of 1060 operations: named / compiled / test-proven / proven in game (today 1013 / 663 / 7 / 0); `--all` for details. |
| `uw explain <name>` | Explain a Native record, who refers to it, and its translations. |
| `uw browse [search]` | Interactive terminal browser of Native data. |
| `uw find "<text>"` | Find every record and translation that contains a name or sentence. |
| `uw words` | List and search the vocabulary generated from the kit. |
| `uw rename <record> "<new name>"` | Rename a record and every text that mentions it, with backups. |

Run `uw --help` for the complete list and options.
