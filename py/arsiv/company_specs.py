# -*- coding: utf-8 -*-
"""Task specs T-218..T-225: DeepSeek writes the flagship mod's features (examples/company). Run once."""
import io, os
# This file lives in py/arsiv/, so the repo root is three levels up (was two: py/, not the root).
ROOT = os.environ.get("UW_REPO_ROOT") or os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
COMMON = u"""
## Known facts

- The language is the UW core language: **read `docs/dil/CORE-v0.md` fully first** (310 lines; it is the whole spec).
  Working examples of every construct: `examples/alex/main.uw` and `examples/alex/features/*.uw` (calc.uw = screens,
  race.uw = lists/positions/props, story.uw = portrait screen, sheet.uw, stealth.uw, camp.uw, mill.uw, tree.uw, notes.uw).
- The mod: `examples/company/` ("Free Company of Calradia"). `main.uw` starts the game; `features/core/company.uw` is the
  shared company state (read it). Call it from your file as `company.add_renown(25)`, `company.add_morale(-5)`,
  `company.earn(100)`, `company.pay(50)` (returns 1 if paid), `company.rank()` (0..5), `company.wage()`. Read its
  variables as `company.renown`, `company.morale`, `company.day` if that compiles; otherwise keep your own counters.
  Never edit `features/core/`.
- Engine words come ONLY from the kit: `kit-meta/easy/ops.json` (easy name <- native op), `kit-meta/easy/constants.json`,
  `kit-meta/easy/slots.json`, things by kit name (`troop.player`, `party.town_6`, `item.sword_medieval_a`, `menu.camp`,
  `scene.town_6_center`, `scene_prop.headquarters_flag_swadian`); look names up with grep. **Never invent a word.**
  Meaning of operations (Turkish, structured): `kit-meta/anlam/islemler/ops-0N.json` (type, unit, where it works).
- Build and test: `cargo run -q -p uw_cli -- build examples/company --no-install` (about 40 s; uses the kit). It prints
  `file:line` errors in plain English; the unknown-word error lists close kit words. It must end with `done`.
"""
RULES = u"""
## Rules for this mod

- Write ONLY your own file listed below. Do not edit `main.uw`, `features/core/`, other features, the compiler or docs.
- Names: every object field you declare (`var agent.x`, `var troop.x`, `var party.x`, `var town.x` ...) starts with
  `{p}_` (fields are global to the whole mod; other writers work in parallel). Keys: use ONLY {keys}.
- Real mod quality: a player-facing system with clear messages (`display.message("...")`), sensible numbers, comments
  that explain the design (`//`). Long and full: aim for **350-600 lines**, using as many language constructs as fit
  naturally (const, var with ranges, lists, `list[N] of ui`, fn with return, typed params `fn f(a: agent)`, if/else if,
  for with where, every / after / cancel, while, on events, key events, menus with options and `when`, extend menu,
  talk/reply dialog lines, screens with buttons/texts/panels, HUD `ui.bar`/`ui.text`, text interpolation, kit scripts,
  kit globals, kit slots, `new <kind> ... like ...` records).
- Write the file EARLY (after ~40 lines) and build often; fix every error. A smaller file that builds beats a big one
  that does not. If one construct will not compile after 3 tries, drop it and note it in your report (that note is
  valuable: it is a language gap).
- Report: what the system does for the player, which keys/menus reach it, and every language gap you hit.
"""
JOBS = [
 (218, "economy", "features/economy.uw", "eco", "numpad_1", u"""Company economy: daily wages for every soldier in the
player's party (count party members with the kit's party stack words) paid from the purse every day with `every 1 day`
via company.pay; unpaid wages drop morale and may make men desert (remove members); a ledger kept in lists (last 7 days
income/expense); a weekly report message; town favor field `var town.eco_favor`; `extend menu` of the kit's town menu
(find its kit name) with an option "Company ledger" that opens a `screen` showing the 7-day book, totals, wage per man
and rank; numpad_1 opens the same ledger in a scene."""),
 (219, "contracts", "features/contracts.uw", "con", "numpad_2", u"""Mercenary contracts: a contract board as a new
`menu` reached by `extend menu` of the kit's town menu; three generated offers (bandit hunt: kill N enemies; escort:
survive a battle; garrison: wait N days) using math.random_in_range; accept one, track progress with mission events
(`on mission.agent_killed_or_wounded`) and `every`; a deadline with `after ... as NAME` and `cancel`; rewards via
company.earn + company.add_renown, failure costs renown; numpad_2 in a scene shows the active contract as a message;
a HUD `ui.text` showing the active contract progress."""),
 (220, "battle", "features/battle.uw", "bat", "numpad_3 and the kit control kick", u"""Battle perks for the company:
stamina (`var agent.bat_stamina in 0..100`) drained by sprinting (key.held of a run key, speed_modifier boost) and
regenerated with rates (`per second` inside while); HUD bar for stamina; a battle cry on numpad_3 (allies near the
player get speed/hp effects; cooldown written as code with mission.time); kill streaks with
`on mission.agent_killed_or_wounded` (messages at 3/5/10, renown via company.add_renown); rank-based damage bonus with
`on mission.agent_hit` (game.trigger_result); your own kill counter; morale changes after battles."""),
 (221, "world", "features/world.uw", "wld", "numpad_7", u"""A living world around the company: `every 12 hours`
random events (bandit raid rumours, a merchant asking for guards, a plague in a village, a festival) chosen with
math.random_in_range and shown as messages, some costing or giving gold/morale/renown; fields on towns and villages
(`var town.wld_rumor`, `var village.wld_hardship`) changed by events and read later; faction attitude towards the
company in a list per faction (`for f in faction`); a weekly "word on the roads" summary; numpad_7 in a scene prints
the current rumours."""),
 (222, "training", "features/training.uw", "trn", "numpad_4 and numpad_5", u"""A training ground: numpad_4 in a scene
spawns a course of flags ahead (like examples/alex/features/race.uw, but 5 gates and a time limit using `after`); best
times kept in `list[5]`; a medal (bronze/silver/gold) by time raises company renown/morale; numpad_5 opens a `screen`
with the best times, medals won and a "Reset" button; a HUD `ui.text` timer while a run is active; a second drill
(sprint or archery) if the kit allows."""),
 (223, "camp", "features/camp.uw", "cmp", "numpad_8", u"""The company camp: `extend menu.camp` (the kit's camp menu)
with options: hold a feast (company.pay, morale up), drill the men (`after 1 day`, renown up, morale down a little),
gamble with the men (a dice game `screen` with buttons: bet 10/50/100, roll with math.random_in_range, win/lose gold,
keeps a streak), and hear the men's tales (random flavour messages chosen by number); morale decays `every 1 day` if no
feast in 5 days; numpad_8 in a scene opens the dice screen too."""),
 (224, "story", "features/story.uw", "sty", "numpad_9", u"""A story arc "The Broken Banner": the company meets an old
captain via dialog lines (`talk`/`reply` with conditions; attach to a kit troop such as a tavern keeper; read CORE-v0
"Dialog lines"); three chapters gated by company rank (a `var stage`), each chapter a `menu` with choices
(`option ... when ...`) that change renown/morale/gold and set flags; a `new troop` record (copy a kit troop with
`like`) for the old captain if the layout allows; the final choice gives one of two endings; numpad_9 in a scene shows a
story journal `screen` with the chapter, choices made and the next goal."""),
 (225, "hud", "features/hud.uw", "hud", "numpad_6 and numpad_0", u"""The company's face: HUD parts in missions
(`ui.bar` renown 0..1000 and morale 0..100 with labels, a `ui.text` with rank, day and kills, in corners); numpad_6 opens
a big "Company Sheet" `screen` with panels, the rank as a name (if/else picking a text), bars drawn with panels,
statistics (battles, contracts, earned/spent, days), and buttons to switch pages (stats / ranks table: what each rank
needs and gives); numpad_0 toggles the HUD (a `var shown` used in `visible =`)."""),
]
for n, name, path, p, keys, design in JOBS:
    body = u"""# T-%d: flagship mod - %s

Status: ready
Budget: $0.11
Steps: 220

## Goal

Write one system of the UW flagship mod "Free Company of Calradia" (`examples/company/`): the mod the project shows on
its front page to prove the language can build a real, playable mod. File: `examples/company/%s`.

Design (yours to complete; keep the spirit, change details if the kit forces you):
%s
%s%s
## How to test

`cargo run -q -p uw_cli -- build examples/company --no-install` ends with `done` and no error.

## Done when

- `examples/company/%s` exists, builds with the whole mod, 350+ lines; the report lists keys/menus and language gaps.

## Do not

- Do not edit any other file. Never write into `Module_system 1.171/`. Never invent kit names.

## Stop and report if

- The build fails in `main.uw` or `features/core/` (not your file).
""" % (n, name, path, design, COMMON, RULES.replace(u"{p}", p).replace(u"{keys}", keys), path)
    os.makedirs(os.path.join(ROOT, "docs", "arsiv", "tasks"), exist_ok=True)
    io.open(os.path.join(ROOT, "docs", "arsiv", "tasks", "T-%d.md" % n), "w", encoding="utf-8", newline="\n").write(body)
print("ok")
