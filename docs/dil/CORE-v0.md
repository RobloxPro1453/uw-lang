# UW core language v0 — specification

> **Status:** describes what the current compiler (`uw_core`) implements. The frozen v1 design is
> [docs/meclis/v2/DIL_V1.md](../meclis/v2/DIL_V1.md); where the two differ, v1 is the target and §19 there lists the migration.

Design principle: **Module System = Assembly, UW = Python**. Engine words come from the kit, never
invented; every object can get fields; every UI part shares one property set.
Crate: `crates/uw_core` (AST in `src/ast.rs` is the contract between parser and lowering).

## 1. Files

- `main.uw`: the project entry (game-wide things: game start, player). UW imposes no folder name: every `.uw`
  file in the project root or under any folders is a feature. Scanning skips hidden folders, `target`,
  `node_modules`, the root `std/` folder and any folder with its own `main.uw` (a nested project). A file whose
  stem is unique in the project keeps the stem as its feature name (`features/sistemler/stamina.uw` → feature
  `stamina`; saved games and `slots.lock` keys stay the same). Files of one stem in different folders are
  allowed; those get a path-derived feature name (`ozellikler/stamina.uw` → `ozellikler_stamina`: `features/`
  dropped, folders joined with `_`; a clash with an already used name gets `_2`, `_3` in sorted path order).
  Order = `main.uw` first, then features sorted by path. Old-syntax files elsewhere keep compiling with the
  old front end.
- `import a.b` (folders joined by dots) brings a file in: it looks for `a/b.uw` from the project root, then
  for the older `features/a/b.uw`; there is no bare-name search across folders, so a single-word `import kok`
  only finds `kok.uw` (or `features/kok.uw`). A missing file is an error naming both places. `import a.b as x`
  binds the file to `x` instead of the last part `b`; the bound name is how code in that file reaches it
  (`x.f(…)`). The same bound name twice in one file is an error (it suggests `as`), and an `as` name cannot be
  another module's name or a top-level name of the same file. When `main.uw` imports anything, only `main.uw`
  and the files reachable through imports are built (a chain: `sprint.uw` importing `sistemler.stamina` brings
  it too; importing twice is harmless, a cycle is an error); every other file is a warning "not built". With
  no import in `main.uw` every file is built (files under `lib/` only when imported).
- Names declared in a file live in that feature's namespace (`stamina.MAX` from another file); object
  fields (`var agent.stamina`) are global to the mod (one field per object kind and name; a second
  declaration of the same field is an error naming both places).

## 2. Lexical

- Comments `//` to end of line. Identifiers `[A-Za-z_][A-Za-z0-9_]*`. Keywords (fixed list):
  `const var let fn on while in otherwise if else for where return and or not true false per`.
- Literals: integer `12`, decimal `0.5`, percent `150%`, rate `15 per second` (also `per minute`,
  `per hour`), color `#3FA34D`, string `"..."` (with `{expr}` interpolation), tuple `(220, 14)`,
  range `0..100` (only after `in` in a var declaration).

## 3. Grammar (v0)

The whole grammar is in [Appendix A](#appendix-a-grammar-ebnf), kept equal to the parser by a test.

## 4. Meaning (v0)

- Numbers are fixed-point: every UW number is stored ×1000 in the game (Native has integers only). The
  compiler preserves the ×1000 scale across `*`, `/`, `*=` and `/=` (`(a * b) / 1000`, `(a * 1000) / b`)
  and converts at the engine boundary (an engine op that takes an integer gets value/1000; a percent
  `150%` given to `agent.speed_modifier` becomes 150 because the op takes percent). Users never see this.
- User functions (`fn foo(a, b) { ... return x }`) lower to `script_uw_<feature>_<name>` and can be
  called within the same feature (`foo(1, 2)`) or across features (`other.foo(1, 2)`), both as statements
  and as value expressions (reading `reg0` into a fresh local; up to 15 parameters, the engine VM limit).
- `x += r per second` inside a continuous block (`while …`, `on mission.update`) adds `r × elapsed`
  where elapsed is the real time since the previous run (compiler-measured; `store_mission_timer_c_msec`,
  header_operations.py:1331). Outside a continuous block a rate is an error.
- `var … in lo..hi`: every write is clamped into the range.
- `var KIND.NAME = v`: a slot on that kind, number chosen by the compiler above every slot the kit uses for
  that kind; initialised to `v` when the object appears (agents: on spawn; others: at game start).
  The number is kept in the project's `slots.lock` and never changes (saved games store slots by number):
  new fields go above the kit's and the lock's numbers, a deleted field's number stays reserved (warning),
  and a kit that starts using a locked number is a build error §2).
- Feature variables: globals named `$uw_<feature>_<name>`.
- `on game.start` appends to Native's `game_start` after Native's own steps.
- `while in mission {}` and top-level `while cond {} otherwise {}` run every frame in every mission
  that has the player (compiler-generated dispatcher, §5). `otherwise` runs on every frame the
  condition is false.
- **Time** (D2). Seconds and minutes are *mission time* (real time spent in scenes, the saved clock
  `$uw_clock_ms`; it does not move on the campaign map). Hours, days and weeks are *game time* (campaign
  hours, `store_current_hours`; whole hours only, `every 1.5 hours` is an error).
  - `every D { … }` runs again and again; blocks of one clock and cadence are spread over the period
    (three `every 1 day` blocks first run at hours 0, 8, 16) so heavy work does not pile on one tick. The
    next run is one period after the actual run: a long pause never fires catch-up runs.
  - `after D (as NAME) { … }` (a statement) runs the block once, D from now; running the statement again
    restarts the wait. `cancel NAME` stops a pending one (same feature). The block runs later from the
    dispatcher, so it sees feature variables but not the `let`s around it. Not allowed inside `while`
    (it would restart every frame).
  - Reading the clock: `mission.time` is the mission clock in seconds (the one `every 0.5 seconds` runs on);
    game time is the kit's `game.current_hours`. A duration is a value of its clock: `2 seconds` = 2 (seconds),
    `1 day` = 24 (hours). A cooldown is the modder's code, not a word: `var agent.rested_at = 0`, `player.agent.rested_at = mission.time + 2 seconds`,
    `if mission.time >= player.agent.rested_at`. `var x cooldown` is an error that shows this; a std one
    written in UW comes with D9.
  - A rate (`15 per second`) is allowed only in a continuous block, where it means rate × frame time.
- **Own events and flows** (D5, DIL_V1 §10–11). `event NAME(params)` declares an event of the mod's own; `emit NAME(args)`
  runs every listener now (before the next statement); `on NAME(bindings) [when c] [max N] { … }` hears it. Listeners
  run in import order (the build's depth-first preorder from `main.uw`; same file line order), a `return` or a failed
  condition ends only its own listener, and raising an event from its own listener is a compile error. A `fn` with
  `wait` is a flow: `start f(..)` returns a `flow` handle (or `none` when every copy is busy), `wait f(..)` inside a
  flow waits for it to finish, `wait D` waits a duration, `wait until c` reads `c` each step, and
  `wait <event>(names) [when c]` waits for a user or kit event. `max N` (1..255, default 1) on an `fn` or on `on` of an
  own event sets concurrent copies. A waiting listener is an unnamed flow: `max` is accepted before or after `when`
  (once), `when` is checked before a copy slot is taken, and an `emit` while all copies run is dropped for that
  listener; `max` without `wait` and `wait`/`max` on an engine listener are errors. An event wait gives no value
  (`let x = wait <event>(..)` is an error: bind names in parentheses). Its hidden listener stores an event only while
  the flow is at that wait state and nothing is pending; `when` is tested at the event's arrival with the event
  values (a pre-wait `let` is not in scope: error), and the stored values resume the flow after the next step. Kit
  wait families are `mission.<trigger>`, `game.<hook>`, `scene_prop.<prop>.<trigger>` and `key.pressed` /
  `key.released`; `menu.*` waits are not built yet. In a key wait the first name selects the key and an optional
  second name binds the key's number (`wait key.pressed(alt, k) when k > 0`). `after D { B }` is a flow-sugar
  statement or value (`h = after 3 days { … }`); `every` stays its own item. The old spellings `cancel NAME` and
  `after … as NAME` are refused at parse time with the handle form (`var h: flow`, `h = after D { … }`,
  `h.cancel()`); handles have `.running`/`.cancel()`, flows have `.cancel_all()`/`.count`, and the same
  `wait`/`max`/`when` rules hold as in DIL_V1 §11. A text or position does not live across a `wait`.
- **Engine words come from the kit**. Every
  property, query, condition and action the language knows about the engine is read from the generated
  easy vocabulary (`kit-meta/easy/ops.json`, `crates/uw_core/src/lower/kit.rs`): `agent.speed` (the
  agent's velocity), `agent.speed_modifier`, `agent.hit_points`, `agent.is_alive`, `mission.timer_c_msec`,
  parameterized getters (`agent.wielded_item(hand)`), fixed-point math (`destination_fixed_point`),
  multi-argument setters/actions, and parameterized/subjectless conditions — reaching **901 / 1,060 (85.0%)** at the time (2026-11-29: 1,013 / 1,060, `uw coverage`)
  of all kit operations; trailing optional `[params]` stay at the engine default. `kit-meta/core/properties.toml`
  only holds mechanism the kit cannot name (`player.agent`, `mission.time`, key edges, `player.name`); it
  never reuses a kit name or holds a number (enforced by `tests/kit_vocab.rs`). Invented/mechanic verbs
  (`teleport`, `disable(native.*)`, `cooldown`) are explicitly forbidden.
  Meanings such as "is moving" and every threshold are the modder's code:
  `while key.held(alt) and player.agent.speed > 0.5 { … }`.
- **Values have kinds** (core council, `docs/arsiv/meclis-cekirdek/KARAR.md`). A value is a number, a text, a yes/no or
  an object of a kind: the singular of an atlas table (`troop`, `party`, `item`, `faction`) or the subject of kit
  operations (`agent`, `prop_instance`, `player`). A property or field is found from the value's kind, not from the
  words of the path: `a.hit_points` is `agent.hit_points` when `a` holds an agent. Kinds come from kit things
  (`party.town_6`), `for` variables, typed parameters (`fn heal(a: agent)`) and `let` from a value of known kind.
  An object local holds the engine's id as it is (never thousandths).
- **`for`**. One rule, no context words: a kind's name is every object of that kind, filtered with `where`.
  `for a in agent where a.is_alive { … }` uses the kit's loop for that kind (`try_for_<kind>s`, read from the
  operation names; its optional parameters are written as arguments, `for p in prop_instance(scene_prop.x)`);
  `for t in troop` goes over every id of the kind's table (the atlas count). `for i in 0..10` counts whole numbers,
  10 excluded, and `i` is a UW number. `mission.agents`-style words do not exist (error with the rule).
- **Lists** (core council S1). `var cells: list[64]` is 64 numbers, all 0 at first; `var troop.notes: list[8]` gives
  every troop 8. `cells[i]`, `cells[i] = v` (also `+=` …), `cells.length` (the fixed size), `for x in cells`.
  Elements live in consecutive hidden slots (a feature list on the kit's first troop, an object list on its
  object), numbered in `slots.lock` as `name = base` and `name_end = base + size`; a block never moves (saved
  games), may grow only into free slots, and a smaller list keeps its block. An index outside the list reads 0
  and writes nothing (a constant one is a compile error). `list[4] of ui` says every element holds an object of
  that kind, so `let t = sums[r]` and `for b in boxes` take that kind's words.
- **Screens** (dilim 3). `screen NAME { on <event> (o)? { … } }` is one presentation; its events are the kit's
  `ti_on_presentation_<event>` (`load`, `run`, `event_state_change`, `mouse_press`, `mouse_enter_leave`), the
  bound name gets the event's overlay (`trigger.param_2` … are the kit's other values). Inside, the modder uses the
  kit's parts: `ui.button("7")`, `ui.text("0")`, `ui.number_box(0, 100)`, … A kit call that makes an object has
  that object's kind (`ui.button` → `ui`), so `b.text = "…"`, `b.position = (x, y)`, `b.color = #fff` work;
  `var b: ui` keeps one in a feature variable. `NAME.start()` opens the screen, `presentation.duration = 0` closes
  it; while one is up the HUD waits (the engine shows one presentation at a time). Screen units: x 0..1, y 0..0.75.
- **A screen's record fields.** Inside `screen NAME { … }`, `background_mesh = mesh.load_window` and
  `presentation_flags = overlay.flag.read_only` (or a tuple) are the presentation record's own fields by their kit
  names (`kit-meta/records/presentations.toml`).
- **Functions that return an object:** `fn panel(x1, y1, x2, y2): ui { … return p }`; the caller's value takes
  that kind's words.
- **Standard library.** UW files shipped with the compiler (`crates/uw_core/std/*.uw`) are part of every project,
  written in UW like a feature (no compiler word): `std/ui.uw` gives `ui.panel(x1, y1, x2, y2)`, a rectangle from
  corner to corner. A helper nobody calls is left out; one the kit cannot build is an error only when called.
  `import std.<name>` clashes with a project file of the same feature name (`ui.uw` anywhere): the build errors
  rather than guess which `ui.x` is meant. A project `std/` folder with `.uw` files is refused too; own
  libraries go elsewhere (`lib/` by convention).
- **The player is one object** (core council S3, dilim 6). `player.X` goes to the one side of the hero that has
  X: the body in a mission (`player.agent`), the troop (`troop.player`) or the main party (`party.main_party`):
  `player.stamina`, `player.gold`, `player.add_item(item.x)`, `player.relocate_near_party(party.town_6, 1)`. A word
  on two sides is an error naming both explicit forms, which stay valid. `player.name` is the troop's and the main
  party's name. The kit's multiplayer `player.*` words work on values of kind `player` (`for p in player`).
  A field on a kit thing works the same way (`troop.player.mark`).
- **Messages.** An unknown word lists up to three close kit words with the kit's Turkish note on each
  (`kit-meta/aciklama/ops.json`, compiled in).
- **Live names** (core council S4). A top-level `let gold = player.gold` is worked out again at every read, so it
  never goes stale (a `var` is a saved copy). It is a name for an expression, like a `const`.
- **Getters that give an object.** A kit getter named `<kind>_id` or `<kind>_no` gives an object of that kind
  (`agent.troop_id` → troop), so `a.troop_id.name` and `let t = a.troop_id` take troop words; the id is never ×1000.
  The same holds for calls (`player.stack_get_troop_id(i)` → troop). A kit function or method that writes a result
  first is a value.
- **Engine events** (dilim 5). `on mission.<event> (a: kind)? (when …)? { … }` is the kit's `ti_on_<event>` (or
  `ti_<event>`) in every mission with the player: one rule for all of them (`agent_hit`, `agent_killed_or_wounded`,
  `item_picked_up`, `before_mission_start`, …). The bound name gets the first value, typed with the written kind;
  the others are `trigger.param_2` …; `game.trigger_result = v` answers an event that takes a result. The `when`
  is the trigger's condition, so a failing one leaves the event to the engine:
  `on mission.escape_pressed when game.is_presentation_active(sheet) { presentation.duration = 0 }`.
  Keys: `on key.pressed(k)` / `while key.pressed(k)`.
- **Positions.** Any kit parameter or setter that takes a position takes `(x, y)`, `(x, y, z)` or a position value of
  the kit (`a.position`). A whole-game getter gives an object only when its kit operation makes one (`create_*`).
- **Kit functions with a result** (`store_random_in_range(<destination>, …)`) are values: `math.random_in_range(1, 100)`.
- **Kit things** (D4b). A thing of the kit is written `<kind>.<kit name>`: `troop.player`, `party.town_6`
  (Praven), `scene.town_6_center`, `mission_template.town_center`, `menu.start_game_0`. The kind is the
  singular of the atlas table (`parties` → `party`), the name is the entry's name in the kit; the atlas must
  have it (no invented names). A thing takes only its own kind's words: `troop.player.name` is `troop.name`
  (never `player.*`, which is a multiplayer player's).
- **Kit actions** (D4b). A kit `method`/`function` is a statement: `scene.town_6_center.jump(0)`,
  `party.main_party.relocate_near_party(party.town_6, 1)`, `screen.mission()`. A parameter naming a thing
  takes its id as it is, a number goes in whole units, a text through a string register; an action has no
  value. A setter whose value is a thing takes the id as it is: `mission.jump = mission_template.town_center`.
- A kit constant is written by its easy name from `kit-meta/easy/constants.json` (`ca.strength` → `ca_strength`,
  `skill.*` are things: `skill.athletics`); it goes into an operation as it is. A kit parameter named `value`
  is the call's own argument (`troop.player.raise_attribute(ca.strength, 3)`).
- A text given to a kit operation goes in through one of the compiler's string registers (`s60..s67`,
  `str_store_string`), never as a bare quick string.
- `on menu.<name>.enter { … }` runs whenever the kit's menu opens, after the menu's own enter operations
  (appended to field 4 of the menu record). The engine opens `menu.start_game_0` right after `game.start`:
  that is where a mod skips character creation (`examples/alex/main.uw`).
- Numbers at the engine boundary: a kit value is whole units, so it is ×1000 when read and ÷1000 when
  written; an object (`{object}`) goes in as the engine's id, unscaled. `150%` is the number 150.
- A position value (`agent.speed`, `agent.position`) is read as `.x .y .z` (metres) or, used as a number,
  as its length in metres (`player.agent.speed > 0.5`, `player.agent.speed != 0`). The position registers are
  the compiler's (`pos56..pos63`), never written by the modder.
- A property with only a condition is a yes/no property: written bare it is a condition
  (`while player.agent.is_alive`), read as a value it is 1 or 0. A feature's own field or variable of the same
  name wins over it.
- `key.held(alt)`: true while the key is down (`key_is_down`, header_operations.py:70; key names from
  `key_*` constants, header_triggers.py, `key.left_alt` = 0x38; `alt` is an alias of `left_alt`).
- Errors are Turkish-friendly English messages with `file:line`, never a Python traceback.

### Menus (2026-11-29)

- `menu NAME { text = "…" (on enter { … })? (option ID "Text" (when <cond>)? { … })* }` → a `game_menus` record
  `mnu_uw_<feature>_<NAME>`; `NAME` is a `menu` object (`NAME.jump()` is the kit's `jump_to_menu`). The text is a
  record field: its `{…}` values are filled by operations emitted at the end of the enter block (after the modder's
  enter code); an option's by its condition block, before `when`. Option ids are `uw_<feature>_<ID>`.
- `extend menu.<kit menu> { option … }` appends options to a kit menu (after its own). Only menus can be extended yet.
- A record text may not be empty (the kit writes it as one word).

### Kit globals (2026-11-29)

- `global.<name>` is the kit's global variable `$<name>`; the name must be in the atlas' `globals` (the kit's
  `variables.txt`). Its value is the engine's, unscaled: an object id or a whole number. Compared with a number, the
  number is taken in whole units; assigned (`=` only), a UW number is converted to whole units, an object as it is.

### Dialog lines and kit slots (2026-11-29)

- `talk <from> -> <to> "Text" (when <cond>)? ({ … })?` / `reply …` → one `module_dialogs` record (`anyone` /
  `anyone|plyr`) put in front of the kit's lines of state `<from>` (lines of one state keep their order). The text's
  holes and `when` are the condition block, the block is the consequence.
- `<object>.<name>` that is no UW field but a kit slot (`kit-meta/easy/slots.json`, `troop.occupation` →
  `slot_troop_occupation`) reads/writes that slot as the engine holds it. Kit globals and kit slots are whole engine
  values; they are scaled ×1000 where a UW number is meant (arithmetic, `return`, a UW variable), shown as they are in
  `"{…}"`, and compared in whole units. A yes/no used as a value is the number 1 (held as 1000).

### New records (2026-11-29)

- `new <kind> <id> like <record> { <record layout> }`: the braces' text is the kit record layout (kit-meta/records,
  the layout `uw new --from native` writes); the record layer (`uw_check`, the same code as record files' `troop … like …`)
  copies `<record>` with those fields changed and checks the field names. `<kind>.<id>` names it in code.
- Appended records (new records, the hidden troops of text variables) are numbered per table in `slots.lock`
  `[new_<table>]`, one counter per table, emitted in that order. A troop gone from the source keeps a hidden placeholder;
  a record of another table gone from the source is an error (old saves count on its place).

### Scene prop events (2026-11-29)

- `on scene_prop.<name>.<event>(b: kind)? (when …)? { … }` → `(ti_on_scene_prop_<event>, ops)` appended to the record's
  trigger list (field 4) of the kit's or a `new` scene prop. `b` gets trigger param 1; `when` opens the body (a scene prop
  trigger has no condition block). `on mission.scene_prop_*` is an error naming this form.

### Kit scripts (2026-11-29)

- `script.<name>(args…)` → `call_script, "script_<name>", args…` for a script of the atlas' `scripts` table; arguments
  as the engine holds them (`engine_value`); as a value, `reg0` (raw).

### Loops, operators, aggregates, tuples (2026-12-05, DIL_V1 §4.5, §6)

- `while c max N { … }`: the kit's `try_for_range` with a stop flag; without `max` it stops after 10 000 turns.
  `break` and `continue` in `for` and `while` (also loops over the engine's objects); each must end its block.
- `%` (`store_mod` on thousandths), `&`, `|`, `^`, `<<`, `>>` (whole numbers, folded when constant).
  `a < b < c` is an error with the fix `a < b and b < c`.
- `count v in S [where c]`, `any`/`all v in S where c`, `sum`/`min`/`max e for v in S [where c]` (`lower/agg.rs`):
  a fresh accumulator and loop; `S` is anything `for` takes. `count`, `sum`, `max` … stay ordinary names where no
  aggregate can start (`let sum = 0`, `sum - 1`).
- `return (a, b)`, `let (a, b) = f()`, `let t = f()` with `t.0`, and kit operations with several results give a tuple
  (`lower/tuple.rs`). Values travel in the compiler's own registers (`kit-meta/registers.toml`), never `reg0`.

## 5. Generated infrastructure (compiler, invisible to the modder)

1. Dispatchers (D2; `crates/uw_core/src/lower/time.rs`). The hidden trigger count never grows with the
   mod: game clock = ONE simple trigger every game hour calling `script_uw_game_clock` (reads the hour once,
   runs each due `every`/`after`); mission clock = in every mission template that has the player agent,
   ONE trigger at interval 0 calling `script_uw_mission_frame` + ONE `ti_before_mission_start` trigger
   (marks the first frame). The frame script measures the frame's ms (`store_mission_timer_c_msec`,
   capped at 1000 ms so a stall fires no burst), adds it to `$uw_clock_ms`, runs the due mission-time
   blocks, then each continuous block in order, each in its own `try_begin … try_end` (a failing
   condition never stops another feature). `every` keeps its next due time in `$uw_<feature>_every<k>`,
   `after` in `$uw_<feature>_after_<name>` / `_after<k>` (0 = nothing pending).
   `lower::time::report` prints each block's operation count and the busiest/quietest game hour and the
   usual/worst frame (static count: a loop counts once).
2. Agent init (D4a): one `ti_on_agent_spawn` trigger per mission template writes every agent field's start
   value (clamped) into the spawned agent. A start value on another kind's field is an error for now.
   Build (D4a, `crates/uw_cli/src/core_build.rs`): a folder whose `main.uw` has no `mod` line is a core
   project; the dispatcher triggers go to every mission template except `multiplayer_*`.
3. HUD (D3; `crates/uw_core/src/lower/ui.rs`): ONE presentation `prsnt_uw_hud`
   (`prsntf_read_only | prsntf_manual_end_only`, no mesh). Load: `set_fixed_point_multiplier 1000`, every
   `ui.*` part's overlays (ids in `$uw_hud_<part>_*`), `presentation_set_duration 999999`. Run: each part's
   bound values (`value`, `max`, `visible`) read again every frame. No trigger of its own: the mission
   dispatcher starts it whenever `neg|is_presentation_active` (so it also comes back after a full-screen
   window wiped it). Screen: x 0..1000, y 0..750 (top = 750); `mesh_white_plane` is scaled 50 per screen unit.
4. Start flow (D4b): no compiler word. The modder writes it with kit things and actions in
   `on menu.start_game_0.enter` (`mission.jump = …`, `scene.<x>.jump(0)`, `screen.mission()`); the build
   appends the block to the kit menu's enter operations (`core_build.rs`, field 4).

## 6. UI parts

Every part (`bar`, `text`, `image`, `button`, `panel`) takes the same properties, all optional with defaults:
`position` (`bottom_left`, `top_right`, … or `(x, y)` in screen units 0..1000), `size (w, h)`, `color`,
`alpha` (0..100%), `texture` (mesh name), `background`, `font_size`, `label`, `visible` (expr).
`bar` adds `value`, `max`. A `panel { … }` holds other parts.

Lowered in v0 (D3): `ui.bar` (`value` required; `max` default 100, `position` default bottom_left, `size`
default (200, 12), `color` default #3FA34D, `background` default black at half the alpha, `alpha`, `label`,
`visible`) and `ui.text` (`label` required, `position`, `color` default white, `alpha`, `font_size` as a
percent, `visible`). Anchors: bottom_left, bottom_center, bottom_right, center_left, center, center_right,
top_left, top_center, top_right, 20 units from the edges. Position, size, colors and label are fixed when
the HUD opens; `value`, `max` and `visible` follow their expressions every frame. A label with `{…}` values
(`"Stamina: {player.agent.stamina}"`) opens filled and is written again every frame (D5); image/button/panel
come with `screen` (D6).

Text with values (D5): in any text, `{expr}` shows a number as whole units (`75.6` shows `75`) through the
compiler's own registers `reg52..reg59` (Native never uses them; at most 8 numbers in one text), a text
constant inline, a text value by its string register. Registers never show in UW code.
Text values come from the kit: every `str_store_*` operation is a value by its kit name
(`text.store_party_name(party.main_party)`, `text.store_date(24)`), and `str_store_<thing>_name` also reads
`<thing>.name` (`troop.player.name`, `party.main_party.name`, `agent.name`, …), next to the kit's `<thing>.name` setter.
A text is not a number: it can be shown, not stored in a variable, added or compared (a compile error).

## 7. Keys (D3)

`on key.pressed(q) { … }` runs on the frame the key goes down (the engine's edge, `key_clicked`);
`on key.released(q) { … }` on the frame it comes up (the dispatcher keeps last frame's state in
`$uw_<feature>_key<k>`). Both run inside the mission dispatcher, take `when <cond>`, add no trigger. The
name is a keyboard key when the kit has `key_<name>` (aliases of `key.held`: `alt` → `left_alt`), else a
game control the player can rebind (`gk_<name>`: `kick`, `jump`, …). In expressions: `key.held(q)`,
`key.pressed(q)`, `control.held(kick)`, `control.pressed(kick)`. The ops live in
`kit-meta/core/properties.toml`, not in the compiler.

## 8. Reading Native (`uw view`)

`uw view` is read-only: it writes Native down in the core language, one operation
per line (blocks as nested lines), and writes nothing to disk. It is how a modder
reads what the kit does — and its measure is the list of what the language cannot
say yet. It is not `uw roundtrip` (the older Native-shaped text, a separate thing),
not `uw new --from native` / `uw decompile` (an editable project), and not a project
you compile as it stands: lines the language cannot write stay in the kit's own form,
in place, so nothing is hidden.

### Commands

- `uw view [--atlas <atlas.json>] [--top N]` — the measure: per table, how many
  operations the language writes as one line (`written/total`, `N` = most often
  left operations first, default 20). Counting is per line (`Viewer::line`); an
  operation the atlas does not know counts as left under `code <n>`. Because the
  count is per line, structural and condition operations (`try_begin`, `eq`, …)
  count as left even when a block view writes them as `if`/`for` (below) — the
  measure is a debt list, not a block-readability score.
- `uw view dialogs` — every dialog state in kit order with its line count and
  its `dialog.<state>[0..N]` key range.
- `uw view dialog.<state>` / `uw view dialog.<state>[<n>]` — one whole state (or
  one line): a header naming the state and its `dialog.<state>[0..N]` range, then
  every line with its 0-based `dialog.<state>[<n>]` key (preparation lines
  included), its speaker as the atlas holds it, `-> <next>` state, text, and its
  `when:` / `body:` blocks (a consequence that jumps to a menu is noted beside it).
- `uw view menu.<name>` — one whole menu record: flags, text and mesh, the `enter:`
  block with its menu jumps, and every option as `menu.<name>.<option>`, each with
  its `when:` / `body:` blocks and jumps. An option the atlas does not read as a
  list is shown as it is, never dropped.
- `uw view script.<name>` — one script's block.
- `menu.<name>` and `script.<name>` accept a `#<n>` part (from 1) for a repeated
  name; a `#` part that is not a whole number from 1 is an error, never the first
  record. An unknown state, menu, script or out-of-range line index is an error
  naming the valid range / `uw view dialogs`.
- `uw view --verify [--atlas <atlas.json>] [--txt <folder>] [--limit N] [--top N]`
  — corpus check (F11): every written view line is recompiled on its own and every
  fully written block whole, and the lowered operation lists are compared with the
  originals. It prints block/operation counts (written, verified identical,
  mismatched, left), the most often mismatched/left operations, and a bounded set
  of sample mismatches; it exits non-zero when any written line or fully written
  block does not come back identical. It takes no target; `--txt` verifies a
  compiled `.txt` mod folder instead of the atlas blocks, `--limit N` caps the
  block count. Mismatches remain today (the slot writers dominate them — SAL-B09
  K1), so a clean corpus is not claimed.

There is no `uw view --help` (an argument starting with `-` other than
`--atlas`/`--top`/`--verify`/`--txt`/`--limit` is an error).

### How one operation is written

The viewer is the kit vocabulary turned the other way round: it is built from the
same `kit_properties()` words the lowering reads (`run` steps write a call, `set`
steps write an assignment, a one-step `cond` writes a yes/no word). Readings are
tried in order — the kit word, then the `call_script`, slot, text/position,
assignment/arithmetic and remaining-operations families — each earlier reading the
more specific shape (each written line is meant to re-lower to the same operation;
`--verify` is the corpus-wide check of that claim). Examples:

- `(jump_to_scene, "scn_town_6_center", 0)` → `scene.town_6_center.jump(0)`
- `(troop_raise_attribute, "trp_player", ca_strength, 3)` →
  `troop.player.raise_attribute(ca.strength, 3)`
- `(set_jump_mission, "mt_town_center")` → `mission.jump = mission_template.town_center`
- `(change_screen_mission)` → `screen.mission()`
- `(assign, $g_x, 1)` → `global.g_x = 1` (a first local write in a block reads `let`);
  `val_add`/`store_add` → `x += 5` / `x = a + b` (never silently fused to `+=`),
  `val_min`/`store_random_in_range` → `math.min(…)` / `math.random_in_range(…)`
- `(call_script, "script_change_troop_renown", "trp_player", 5)` →
  `script.change_troop_renown(troop.player, 5)`; a following `(assign, :dest, reg0)`
  fuses to `let dest = script.…(…)` only when the kit records that the answer comes
  back in `reg0`/`trigger_result`, otherwise `reg0` stays explicit
- `(troop_set_slot, "trp_player", slot_troop_renown, 500)` → `troop.player.renown = 500`;
  `(troop_get_slot, ":x", "trp_player", slot_troop_occupation)` →
  `let x = troop.player.occupation`
- `(str_store_string, s10, "@…")` → `text.store_string(s10, "…")` with UW escaping
  (`\"`, `\\`, `\n`, `\t`, `\{`, `\}`; the engine's `^` newline marker stays raw);
  `(position_set_x, pos53, 1500)` → `pos53.x = 1500`, a get into a local →
  `let dx = p.x`, moves/rotates/copies read as `p.move_y(0, 250)`-style calls
- getter-only kit words read as one assignment (`(agent_get_team, reg0, :a)` →
  `reg0 = a.team`), and a run word written with trailing optional arguments reads
  with those arguments appended

Arguments: an integer is written as the engine holds it (raw units — the viewer
does no scale conversion, so a bare literal in a scaled local context does not
re-lower identically; that is the open "Native context" scale caveat, and `--verify`
counts it); a text argument `@…` becomes `"…"` through the escaping above; a kit
constant becomes its dotted easy name (`ca_strength` → `ca.strength`), a record
reference becomes `<singular table>.<entry>` lowercased (`p_town_6` → `party.town_6`),
and only when the entry name is `[A-Za-z0-9_]`; a local `:town` becomes `town`.
A Native global (`$g_x` → `global.g_x`) and a register (`reg3`, `s5`, `pos1` — the
kit names stand as written and win over the easy-constant aliases) have written
forms as operands and places; a global or register in the *object* seat of a kit
word (`jump_to_menu $g_x`) still keeps the whole line in kit form.

### Conditions, loops and blocks

`try_begin … else_try … try_end` reads as `if … { … } else if … { … } else { … } }`.
The leading condition operations of a branch become one expression:

- `eq`/`neq`/`lt`/`le`/`gt`/`ge` → `==`/`!=`/`<`/`<=`/`>`/`>=`, with the negated
  sign under `neg` (`neg|lt` → `>=`); `is_between v, lo, hi` (not negated) →
  `v >= lo and v < hi`, negated → `not (v >= lo and v < hi)`.
- A one-step kit condition → its word (`agent.is_alive`, or `word(args)` when the
  word takes arguments); negated → `not <word>`.
- Sequential conditions join with `and`; a condition flagged `this_or_next` joins
  the next one with `or`, and an `or` group inside an `and` is parenthesised.
  A trailing `this_or_next` refuses the whole heading rather than dropping the relation.

`try_for_range` / `try_for_agents` / … read as the language's loop:
`for a in agent where a.is_alive { … }`, `for i in 0..10 { … }` (a range's ×1000
scaling `store_mul` is consumed into the loop variable), with a kind's extra
arguments as the kind call's arguments (`agent(pos, radius)`). A backwards range
has no language form and stays in kit form (its body still reads); so does a loop
head the language cannot write (a register destination, an unwritable bound).

A condition the language cannot write opens `if (kit conditions) {` and each such
operation follows inside as a `// (op, args…)` comment, marked unwritten. A
`try_begin` with no condition does not become an `if` (its body reads in
place); a missing `try_end` ends the view with `} // (no try_end)`.

### What stays in kit form (honest list)

Every line the language cannot write yet is printed exactly as the kit holds it —
e.g. `(neg|eq, :x, 0)` as a statement, an engine-hole text (`{reg3?daughter:son}` —
a closed `{…}` is never guessed into a UW hole, and control characters with no UW
escape stay raw), an unknown/ambiguous/cross-family/dynamic slot, or a
digit-leading slot tail — never dropped, and an operation code the atlas does not
know appears by number
(`unknown_op_<code>`). The measure's "most often left" list is this list, counted
per line (above); `--verify`'s mismatched list is the written lines that do not yet
recompile identically. Both are the language's debt list, not a failure of the view.

## Appendix A. Grammar (EBNF)

What the parser (`crates/uw_core/src/parse.rs`) accepts today; the v1 target is `docs/meclis/v2/DIL_V1.md` §3.
`crates/uw_core/tests/ebnf_words.rs` checks that every word in quotes is in `kit-meta/core/words.toml`, that every
word there is used here, and that every rule named here is written. `NAME`, `NUMBER`, `TEXT`, `COLOR` and `PERCENT`
are tokens; `fields` is the record layout of the kit table, read by the record layer. Lines end statements; a line
may go on after an operator or inside brackets.

```ebnf
file        = { import | item } ;
import      = "import" path [ "as" NAME ] ;
item        = const | var | fn | class | event | on | every | when_block | while_item
            | screen | menu | extend | talk | new | override | ui | migrate ;

(* declarations *)
const       = ( "const" | "let" ) NAME "=" expr ;          (* a top-level let is worked out at every read *)
var         = "var" [ NAME "." ] NAME [ ":" var_type ] [ "=" expr ] [ "in" expr ".." expr ] ;
var_type    = type [ "[" expr "]" ] [ "of" type ] [ "max" expr ] ;
fn          = [ "inline" ] "fn" NAME signature [ "max" expr ] block ;
signature   = "(" [ param { "," param } ] ")" [ ( "->" | ":" ) result ] ;
param       = ( "self" | NAME ) [ ":" param_type ] [ "=" expr ] ;
param_type  = type [ "of" type ] ;
result      = type | "(" type { "," type } ")" ;
type        = "number" | "bool" | "text" | "pos" | "list" | "flow" | NAME ;    (* NAME: a kit kind or a class *)
class       = "class" NAME "max" expr "{" { field | fn } "}" ;
field       = NAME [ ":" var_type ] [ "=" expr ] ;
event       = "event" NAME "(" [ bound { "," bound } ] ")" ;
migrate     = "migrate" "to" NUMBER block ;                 (* read, then refused: ROADMAP B3.9 *)

(* events and systems *)
on          = "on" path [ "(" [ bound { "," bound } ] ")" ] [ "when" expr ] [ "max" expr ] block ;  (* `max` may also precede `when`, once *)
bound       = NAME [ ":" type ] ;
every       = "every" expr [ "when" expr ] block ;
when_block  = "when" expr "{" { on | every | when_block } "}" ;
while_item  = "while" ( "in" path block | expr block [ "otherwise" block ] ) ;    (* old: write when *)

(* the kit's tables *)
new         = "new" ( NAME NAME "like" path "{" fields "}"
                    | path [ ( "before" | "after" ) path ] [ "when" expr ] "{" { setting | on } "}" ) ;
override    = "override" path ( "{" fields "}" | [ "[" NUMBER "]" ] [ signature ] [ TEXT ] [ "when" expr ] [ block ] ) ;
screen      = "screen" NAME "{" { setting | on } "}" ;
menu        = "menu" NAME "{" { setting | on | option } "}" ;
extend      = "extend" path "{" { option } "}" ;
option      = "option" NAME expr [ "when" expr ] block ;
talk        = ( "talk" | "reply" ) NAME "->" NAME expr [ "when" expr ] [ block ] ;
ui          = "ui" "." NAME NAME "{" { setting } "}" ;
setting     = NAME "=" expr ;

(* statements *)
block       = "{" { stmt } "}" ;
stmt        = let | assign | call | if | for | while | "break" | "continue" | return
            | wait | start | emit | after | cancel | attempt | require | ms ;
let         = "let" ( NAME | "(" NAME { "," NAME } ")" ) "=" expr ;
assign      = place ( "=" | "+=" | "-=" | "*=" | "/=" | "%=" ) expr ;
place       = path [ "[" expr "]" { "." NAME } ] ;
if          = "if" expr block [ "else" ( if | block ) ] ;
attempt     = "attempt" block { "else" [ "attempt" ] block } ;
require     = "require" expr ;
for         = "for" NAME "in" expr [ ".." expr ] [ "where" expr ] block ;
while       = "while" expr [ "max" expr ] block ;
return      = "return" [ expr ] ;
wait        = "wait" ( "until" expr | call [ "when" expr ] | expr ) ;
start       = "start" call ;
emit        = "emit" call ;
after       = "after" expr block ;              (* `after D { B }` is also a flow value; old `as NAME` refused *)
cancel      = "cancel" NAME ;                   (* reserved old spelling, refused with pointer to h.cancel() *)
ms          = "ms" "{" { ms_op } "}" ;
ms_op       = "(" ms_head "," [ ms_arg { "," ms_arg } ] ")" | ms_head "(" [ ms_arg { "," ms_arg } ] ")" ;
ms_head     = [ "this_or_next" "|" ] [ "neg" "|" ] NAME ;
ms_arg      = ":" NAME | "$" NAME | expr ;

(* expressions, loosest first *)
expr        = and_expr { "or" and_expr } ;
and_expr    = not_expr { "and" not_expr } ;
not_expr    = "not" not_expr | cmp_expr ;
cmp_expr    = bit_expr [ ( "==" | "!=" | "<" | "<=" | ">" | ">=" ) bit_expr ] ;   (* does not chain *)
bit_expr    = add_expr { ( "&" | "|" | "^" | "<<" | ">>" ) add_expr } ;
add_expr    = mul_expr { ( "+" | "-" ) mul_expr } ;
mul_expr    = unary { ( "*" | "/" | "%" ) unary } ;
unary       = "-" unary | primary | path "[" expr "]" ;
primary     = NUMBER | PERCENT | TEXT | COLOR | duration | rate | "true" | "false" | "none"
            | path | call | start | "wait" call | aggregate | "(" expr { "," expr } ")" ;
call        = path "(" [ arg { "," arg } ] ")" ;
arg         = [ NAME "=" ] expr ;
path        = NAME { "." ( NAME | NUMBER ) } ;
aggregate   = ( "count" | "any" | "all" ) NAME "in" expr [ "where" expr ]
            | ( "sum" | "min" | "max" ) expr "for" NAME "in" expr [ "where" expr ] ;
duration    = NUMBER unit ;
rate        = NUMBER "per" ( "second" | "minute" | "hour" ) ;
unit        = "frame" | "frames" | "second" | "seconds" | "minute" | "minutes"
            | "hour" | "hours" | "day" | "days" | "week" | "weeks" ;
```
