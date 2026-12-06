# E1-03 Events / triggers / hooks / time (evidence only, file:line verified in code)

Paths relative to repo root. mod.rs = crates/uw_core/src/lower/mod.rs; time.rs = crates/uw_core/src/lower/time.rs.

## (a) What exists

Event forms (dispatch: mod.rs:1857 `on_item`):
- `on mission.<ev> (x: kind)? (when ..)? {}` -> mission trigger `ti_on_<ev>` or `ti_<ev>`, any constant the kit has (mod.rs:1931); excludes `ti_on_presentation_*`. Bound name = `store_trigger_param_1`; `when` goes into the trigger CONDITION block, body in body block, each re-reads params (mod.rs:1948-1976). `game.trigger_result` answers events (doc mod.rs:1919). Target always `WithPlayer`.
- `on scene_prop.<name>.<ev>(p: kind)` -> trigger in the scene prop record's own list, `ti_on_scene_prop_<ev>` (mod.rs:1989-2030). `when` just opens the body (no condition block). `on mission.scene_prop_*` is an error (mod.rs:1868).
- `on key.pressed(k)` / `on key.released(k)` (mod.rs:1881, 2293+): not an engine event; polled per frame in the mission dispatcher; released keeps a `$uw_<feat>_key<n>` global for the previous state (mod.rs:2316-2328).
- `on menu.<kit menu>.enter` -> ops appended to the kit menu's enter field (mod.rs:2033-2065). Only existing kit menus.
- `on game.start` -> ops appended to `game_start` (mod.rs:1896-1912, 1160). Needs `atlas.is_hook("game_start")`; this is the ONLY use of the hook list in the compiler (grep `is_hook`: single hit mod.rs:1898).
- `screen` handlers -> `ti_on_presentation_<ev>` (mod.rs:1482-1548), presentations only.
- `every D {}` (mod.rs:2153), `after D (as N) {}` stmt (2172), `cancel N` stmt (2464), `while` (continuous_item 2092).
- Agent init: auto `ti_on_agent_spawn` trigger (mod.rs:1079-1090).

Dispatchers (time.rs:1-14, 124-197):
- Game clock: ONE simple trigger interval 1.0 (hour) -> `script_uw_game_clock`, reads `store_current_hours` once (time.rs:131-143).
- Mission frame: ONE mission trigger interval 0 -> `script_uw_mission_frame` + ONE `ti_before_mission_start` setting `$uw_frame_last=-1` (time.rs:184-195). Frame ms from `store_mission_timer_c_msec`, clamped to 1000 ms (time.rs:35-37, 150-158); saved `$uw_clock_ms` advances only if some block reads it (time.rs:161).
- Inserted into every non-multiplayer template: `player_templates` filters the multiplayer prefix (crates/uw_cli/src/core_build.rs:217-233, 380-405). `MissionTarget::Named` exists (lib.rs:63-67, core_build.rs:381) but nothing in lower/ constructs it (grep).
- `every`: due global `$uw_<feat>_every<k>`, 0 = unscheduled, phases spread across equal cadences, next = now+period, no catch-up (time.rs:77-111). `after`: statement computes due = now+ticks, `val_max 1` (0 = idle); dispatcher runs body when `due>0 && now>=due`, zeroing it first (time.rs:112-117; mod.rs:2208-2212). Re-running the statement overwrites the due time = restart. `cancel N` = `assign $uw_<feat>_after_<N>, 0` (mod.rs:2464-2468), same feature only; names unique per feature (mod.rs:2183-2191). `after` inside `while` is an error (mod.rs:2173-2178). Game durations need whole hours (mod.rs:2234-2243).
- `let` locals across `after`/`every`: NOT visible. `detached_block` swaps `self.locals` for empty (mod.rs:2139-2150). Feature `var` globals are visible. The body runs in the dispatcher script's locals, so nothing is carried except globals.

ti_* reachability: header_triggers.py has 46 `^ti_` constants (grep count). Reachable via `on mission.<name>`: any constant matching `ti_on_<name>` or `ti_<name>`, EXCEPT `ti_on_presentation_*` (screen only) and `ti_on_scene_prop_*` (scene_prop form). Not guarded: `ti_on_init_item`, `ti_on_weapon_attack`, `ti_on_init_map_icon`, `ti_on_init_scene_prop`, `ti_on_party_encounter`, `ti_simulate_battle`, `ti_on_switch_to_map` also resolve as `on mission.<x>` (no filter in mod.rs:1931-1934) and would be placed into mission templates, where item/map-icon/map triggers never fire. Not tested in game.

game_* hooks: kit-meta/hooks.toml has 49 sections; module_scripts.py has 51 `("game_` lines. The compiler can write exactly one: `on game.start`. No syntax to write/override `game_get_troop_wage`, `game_event_battle_end`, `game_get_party_speed_multiplier`, etc. `Lowered.overrides` exists (lib.rs:180) and is only iterated for ops (mod.rs:254); no producer found in lower/. Return channels (trigger_result/s0/reg0) are catalogued in hooks.toml (e.g. game_event_simulate_battle -> trigger_result, hooks.toml ~:40) but unused by the compiler.

## (b) Docs vs code
- CORE-v0.md:85 "run every frame in every mission that has the player" and 5.1 "every mission template that has the player agent": code = every template not named multiplayer_* (core_build.rs:224); no group check on the player.
- CORE-v0 line 96 (after not allowed in while) and 84 (`on game.start` after Native steps): match code.
- time.rs line 4 has a stray "§3)" fragment (cosmetic).
- Docs do not say the mission clock does not advance on the world map (see c1).

## (c) Wrong / half
1. `$uw_clock_ms` advances only inside `script_uw_mission_frame` (time.rs:162): `after 5 seconds` armed on the map does not elapse until a mission runs. Undocumented.
2. `when` of a mission event is copied into the condition block with the param read (mod.rs:1948-1976); no check that `when` has no side effects.
3. Ordering across files: events/frames append in compile order (import chain); no explicit ordering API, not tested.
4. Map side: only the hourly dispatcher; `every 30 minutes` is a compile error (mod.rs:2234-2243). No world-map per-frame facility; simple trigger interval is pinned to 1.0 (time.rs:140).
5. Item triggers, map-icon triggers, party/dialog hooks: no `on` form; unknown event names fall to "is not lowered yet" (mod.rs:1888-1892). No dialog events.
6. `on game.start` is the only game hook; all `game_event_*`, `game_get_*` (pricing, wages, notes, strings, console) are unwritable.
7. Mission events in all non-multiplayer templates, no per-context targeting.

## (d) Ground for `wait` and conditional systems
Reusable now:
- Persisted timer state in globals (after-due globals, `$uw_clock_ms` saved) and a per-frame dispatcher with try_begin isolation per block (time.rs:165-169): substrate for a state machine. `wait 2 seconds` = save step index in a global, arm an `after`, resume at that step.
- `detached_block` (mod.rs:2139) is the existing "code that runs later from the dispatcher" mechanism; a wait-split would cut a fn body at each `wait` into detached blocks.
- `key_item` already stores previous state in a global (same pattern as a "waiting for X" step).
- Conditional listener: `when` on `on mission.*` and `continuous_ops` condition/otherwise (mod.rs:2111-2130) already evaluate a condition per dispatch; a context flag is just a global read in `when`.
Blocks:
- Locals: `let` does not survive `after` (mod.rs:2139-2150); a coroutine must spill locals to per-coroutine globals. No slot allocator per invocation exists.
- Re-entrancy: one global per `after` name, so starting twice while pending overwrites (restart); no multi-instance (e.g. one wait per agent) without agent slots or lists.
- Clock split: mission timer resets per scene (`$uw_frame_last=-1` at start, time.rs:190-194); a wait spanning scene change or the map needs the game-hour clock fallback.
- No hook for "mission end" in the design to cancel mission-clock waits.
- Context-limited listeners cost a flag check on every event or frame; per-template targeting (`MissionTarget::Named`) has no producer.
- `after` is forbidden inside `while`; a wait inside a loop would need loop state in globals.

## Real-mod patterns for sequenced / timed logic
1. State global + mission timer: `$g_round_ended` gate and `store_mission_timer_a` minus `$g_round_finish_time` >= period (ornek-modlar/1257AD/module_mission_templates.py:3772-3790); same in catplomacy (ornek-modlar/catplomacy/module_mission_templates.py:2164-2180).
2. Stage counter with mission cookie + timer reset: stage 0 and 1 each wait for timer >= 10 and few enemies, add reinforcements, `reset_mission_timer_a`, `increment_mission_cookie` (ornek-modlar/1257AD/process_mission_tmps.py:82-83; same Diplado/source/process_mission_tmps.py:82-83). A hand-written `wait 10 seconds` sequence.
3. Kit `ti_once` triggers with delayed first check: victory check requires mission timer >= 10 (Module_system 1.171/module_mission_templates.py:691-704); defeat check (:708-717).
4. World-map phase state machine: `$g_battle_preparation_phase` tested and advanced 2 -> 3 (warband-opensource-mods/mods/01-anno-domini-1257/module_simple_triggers.py:5591, 5627).
5. One-shot at start: `0, 0, ti_once` welcome message / banner draw (ornek-modlar/Persistent-Kingdoms/module_mission_templates.py:714, 1046).
Common idiom: phase int global + timestamp global + a trigger testing both; this is exactly what a `wait` would generate.
