# Free Company of Calradia

The UW flagship mod: a playable *Mount & Blade: Warband* mod written entirely in UW, about 3,000 lines of code
in 11 files, built by the official Module System 1.171 kit with no hand-written Python.

You are Alex, a sellsword in Praven with 500 denars. Build the most feared free company in Calradia: earn renown,
keep your men paid and in good spirits, take contracts, train, carouse, and follow the story of an old captain's
broken banner.

| System | File | What the player gets |
|---|---|---|
| Company | `features/core/company.uw` | Renown (0–1000), morale (0–100), six ranks from Rabble to Legend of Calradia; the book every other system writes to |
| Hub | `features/hub.uw` | One screen for everything, reached three ways: **K** in any scene, the **pay desk** in the company's office in Praven (walk to it and use it), and **Company quarters** in the town and camp menus |
| Economy | `features/economy.uw` | Daily wages for every man; unpaid wages cost morale and men desert; a seven-day ledger screen; the paymaster's menu |
| Contracts | `features/contracts.uw` | A contract board in towns with three generated offers (bandit hunt, escort, garrison), deadlines, rewards and penalties; lords can hire the company |
| Battle | `features/battle.uw` | Stamina and sprinting, a battle cry that rallies the men near you, kill streaks, a rank-based damage bonus, a battle record screen |
| World | `features/world.uw` | Events every 12 hours (raids, merchants, plague, festivals), rumours and hardship on towns and villages, each kingdom's attitude to the company, "word on the roads" |
| Training | `features/training.uw` | A five-gate timed course with medals, a records screen with the best times |
| Camp | `features/camp.uw` | Feasts, drills, the men's tales, and a dice game screen with bets and streaks |
| Story | `features/story.uw` | "The Broken Banner": an old captain, three chapters gated by rank, branching choices and two endings, a story journal screen |
| HUD | `features/hud.uw` | Renown and morale bars on screen, the Company Sheet with stats and the ranks table, a pay chest, lords who know the company's name |

## What it shows about UW

Every engine word comes from the kit (things by their kit name, the kit's operations and constants); nothing in the
mod is a compiler word for "economy", "contract" or "battle cry". Measured on the build (2026-11-30):

| Construct | Count |
|---|---|
| Functions (`fn`) | 122 |
| Feature variables / object fields (`var`) | 180 |
| Constants | 130 |
| Event handlers (`on …`) | 32 |
| Timed blocks (`every`) / named delays (`after … as`) | 14 / 13 |
| Screens (presentations) | 9 |
| Menus / options added to Native menus (`extend menu`) | 11 / 12 |
| Dialog lines (`talk` / `reply`) | 27 |
| New records (`new scene_prop`, `new troop` …) | 10 |
| HUD parts | 17 |
| Lists | 22 |

The 2,988 lines of UW code (comments and blank lines not counted) become **14,146 lines of Module System** that the
compiler generated: registers, slot numbers, fixed-point scaling, `try_begin` blocks, trigger dispatchers.

## Timed delays (D4k pending)

Every delayed effect below currently uses today's spelling,
`after <duration> as NAME { … }` with `cancel NAME` (11 named delays,
18 cancels): camp `drill`, world `wld_contract_due`, battle `bat_cry_echo`,
training `trn_timeout` / `trn_shot_timeout`, economy `mutiny`, contracts
`hunt_deadline` / `escort_deadline` / `garrison_deadline`, story
`sty_captain_letter`, hud `hud_note_off`.

The frozen design (DIL_V1 §11, ROADMAP D4k) replaces this with a flow
handle: a file-scope `var NAME: flow`, then `NAME = after <duration> { … }`
to (re)arm and `NAME.cancel()` to call it off. That spelling does not parse
yet — there is no `after` expression in the grammar — so this mod keeps the
legacy form until the compiler slice lands. The migration is mechanical
when it does: no `after` body here reads a surrounding `let` (the legacy
detached block forbids it), every duration is a literal or a constant
holding one, and each name is armed in one function and cancelled from
others (menus, listeners, finishers). A golden slice of the current
lowering is pinned in `crates/uw_core/tests/golden/company_after/`.

## Build and play

```
uw build examples/company
```

installs the mod into Warband's `Modules/company`; add `--no-install` to only compile. Start a new game.

**Status:** builds with the official kit; the first play test (2026-11-30) found four compiler bugs (early `return`,
slot numbers inside Native's ranges, object comparisons, texts given to functions), all fixed in the compiler with tests,
and a dozen mod bugs, fixed in the mod. The second play test is in `docs/CHECKUP.md`. Character creation and the face editor still show at the start (a known engine-flow gap, see
`docs/CHECKUP.md`).

## How it was made

`main.uw` and the company core were written first; eight systems were written in parallel by cheap AI agents
(DeepSeek), each compiling its own file with the whole mod until it built; the hub, the merge and the fixes came
last. The language gaps the agents and the merge hit are listed in `docs/KNOWLEDGE.md` ("Flagship mod").
