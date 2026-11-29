# E1-10: Battle (mission templates) and save-game / slots / data structures

Evidence only; every line was read in the repo on 2026-11-29. Mods = `warband-opensource-mods/mods/`.

## Part A: Battle

### (a) What exists
- Record schema for a template: `kit-meta/records/mission_templates.toml:6-42` (id, flags `mtf_*`, mission_type,
  description, spawn_records, triggers). Kit shape: `Module_system 1.171/module_mission_templates.py:14-33`
  (id, flags, type, text, list of entry-point tuples, list of triggers).
- The compiler touches templates in exactly one way: appending triggers to the field-5 list of EXISTING templates
  (`crates/uw_cli/src/core_build.rs:24-25` TEMPLATE_TRIGGERS_FIELD, `:370-405` `Action::AppendTriggers`).
- `on mission.<event>` = kit `ti_on_*` event; `every N seconds` = interval head `"{n}, 0, 0"`
  (`core_build.rs:370-374`); example `examples/alex/features/killfeed.uw:4`.
- Target set = every non-`multiplayer_` template (`player_templates`, `core_build.rs:215-232`; `MULTIPLAYER_PREFIX` `:33`);
  CORE-v0.md:262-264 says the same.
- Agent/team ops are reachable as generated easy ops: `grep -c '"agent_' kit-meta/easy/ops.json` = 253 and
  `'"team_'` = 58 (counts matching LINES, a rough proxy for ops).
- `for a in agent where ...` -> `try_for_agents` (CORE-v0.md:122-126). Agent fields = agent slots
  (`var agent.stamina`, `examples/alex/slots.lock` `[agent]`).
- One `ti_on_agent_spawn` trigger per mission template writes agent field start values (CORE-v0.md:261).

### (b) Docs vs code
- `docs/bilgi/maden/battle-triggers.md` is a mod survey, not a statement about UW. Its "For UW" bullets (`on key <action>`,
  `on hit(...) -> damage`, `server/client` tag, `once`) are wishes: no `server`/`client` qualifier is parsed anywhere
  (multiplayer is just excluded, `core_build.rs:33`).
- Its engine facts agree with the kit's own header comment (trigger = 5 fields); not re-verified in game.
- `docs/ROADMAP.md:292` H6 "Görev şablonu tanımı UW'de: giriş noktaları, takımlar, görev tetikleri" is OPEN.
  CORE-v0.md has no mission_template definition section (only the jump target, :175,182).

### (c) Wrong / half
1. `MissionTarget::Named(Vec<String>)` exists (`crates/uw_core/src/lib.rs:63-66`) and the CLI consumes it
   (`core_build.rs:381-386`), but NOTHING constructs it: all producers use `WithPlayer`
   (`lower/mod.rs:1088`, `:1977`; `lower/time.rs:188,194`). The modder cannot target one template today. Dead path.
2. `new mission_template x like y {...}` is refused by design: `crates/uw_check/src/lib.rs:2143-2147` keeps `mission_template`
   in OWN_WORD (never a record copy) and `:2910` says "not copied yet". So no new template: no entry points, no teams
   (`mtef_team_*`), no spawn records, no per-template flags, no mission type.
3. `kit-meta/records/mission_templates.toml` types `spawn_records` and `triggers` as `raw`: even an override could only paste
   Python-ish text, with no structured entry-point / team / equipment fields.
4. Dispatch is global: one `on mission.x` goes to ALL single-player templates (arena, tutorial, camps too). The mod idiom is the
   opposite: triggers inside specific templates, e.g. `mods/01-anno-domini-1257/module_mission_templates.py:5430-5445`
   (`home_visit`: own `ti_before_mission_start` + `ti_inventory_key_pressed` triggers).
5. No UW word for "the current mission template" found (grep `mission_template` in docs/dil/CORE-v0.md hits only :175,182).
   ROADMAP.md:93 (A4.2, "only in one mission_template") is open.
6. The records toml itself notes the flag quirk: header says low 12 bits are flags but `mtf_synch_inventory` = 0x10000
   (toml comment lines 10-14).

### (d) v1 needs (battle)
- N1. Produce `MissionTarget::Named` from the language (e.g. `in mission_template.x { on ... }` or a `when` on the template);
  the CLI half is already done.
- N2. A structured `mission_template` definition: entry-point tuples `(entry-no, mtef_* flags, af_*, aif_*, count, items <= 8)`,
  teams, flags, type, triggers. Shape proven in mods: `mods/01-anno-domini-1257/module_mission_templates.py:7930-7942`
  (arena melee: `mtef_visitor_source|mtef_team_0/1`, `af_override_all`, `aif_start_alarmed`, item lists), `:5430-5445`
  (`mtef_scene_source`), `:8005,8073` (`mtf_commit_casualties`). Item limit 8 is from nmc process_mission_tmps.py:28
  (as quoted in battle-triggers.md, not re-read here).
- N3. Entry numbers should be named and checked against the scene's entry points (ties to the scenes theme).
- N4. Decide what dispatchers do in `multiplayer_*` (today: excluded) and for `mtf_synch_inventory`.

## Part B: Save / slots / data

### (a) What exists
- Lock files in a project: `slots.lock`, `variables.lock`, `quick_strings.lock`. In `examples/alex/`: 41, 1300 and 790 lines
  (`wc -l`). There is NO `triggers.lock` (grep of lock names in `crates/**/*.rs`: `slots.lock` at `core_build.rs:23`;
  the other two at `crates/uw_cli/src/build.rs:216`).
- `slots.lock` (`crates/uw_core/src/slots.rs`): TOML, per kind `field = slot`; only grows; a new field gets the next number above
  the kit's `slot_<kind>_*` and every locked number (`lower/mod.rs:540-548`); a removed field keeps its line and warns
  (`slots.rs:1-5`); parse rejects two fields with one number (`slots.rs:30-45`). Tests: `crates/uw_core/tests/slots_lock.rs:41,53,64,74`
  (first build; reorder/add never move; removed keeps number; kit using a locked slot is an error).
- `variables.lock`/`quick_strings.lock` (`build.rs:213-239`, `crates/uw_kitrun/src/lib.rs:56-89`): the kit's global-variable and
  quick-string lists are seeded from the previous build and only appended. Tests `uw_kitrun/src/lib.rs:521,529`.
- Appended records: `[new_<table>]` in slots.lock (alex slots.lock:9-16: `new_scene_props`, `new_troops`); numbered per table
  (`lower/mod.rs:610-617`, `APPENDED_LOCK` `:3841`). A record gone from source is rebuilt as a hidden placeholder troop
  `tf_hero|tf_inactive` (`core_build.rs:278-300`); for other tables it is a build error.
- Lists: `var cells: list[64]`, `var troop.notes: list[8]`, `list[n] of kind` (CORE-v0.md:127-134). Feature lists live in consecutive
  slots of the kit's FIRST troop (`list_holder`, `lower/mod.rs:815-824`); object lists in the object's own slots. Lock keeps
  `name = base` and `name_end` (`list_block`, `lower/mod.rs:556-596`). Size 1..4096 (`:775`). Out-of-range read gives 0, write dropped.
  Growth only into free slots, else compile error "give the bigger list a new name"
  (test `crates/uw_core/tests/lists.rs:108-119`). A bubble sort in UW compiles (`lists.rs:85`).
- Text variable = hidden troop whose NAME is the value (`lower/mod.rs:590-606`; KNOWLEDGE.md:24).

### (b) Docs vs code
- CORE-v0.md:127-134 (lists) matches the code: base/_end lock lines, 4096 cap, grow rule, error text all verified.
- `docs/KNOWLEDGE.md:23`: global variable order is a save contract [kit-proven]; whether quick strings are saved is still marked
  [DENEY] (unproven). The code treats both alike. Honest.
- `docs/bilgi/maden/data-modeling.md` engine facts (slots and globals are saved; locals and registers are not; unwritten slot is 0;
  no bounds check; slot space limits silent) are all [MOD] evidence, never game-tested here.
- `slots.rs:1-5` header says the lock is "every object field"; the file also holds list blocks and `new_*` records. Code is ahead of
  its comment.

### (c) Wrong / half / unprotected
1. No test and no recorded experiment shows that a save from an older build loads. All tests prove NUMBER stability only
   (slots_lock.rs, lists.rs, kitrun). docs/KNOWLEDGE.md lines 8,23,24 are the only save mentions found.
2. Trigger order is not locked. Whether the engine saves per-template trigger state is unknown (mission triggers are module data,
   likely not saved [unverified]); game-wide `simple_triggers` (the generated game-clock one is appended, `core_build.rs:270-277`)
   may keep timers by index in the save [unverified]. Exposure is small because dispatchers are single generated triggers
   (CORE-v0.md:249-253), but position relative to Native's list is not locked.
3. A `new` record of a non-troop table that disappears from source is a hard error (`core_build.rs:296-300`): safe but forces dead code
   to stay; only troops get a placeholder.
4. Global/quick-string lists only append; behavior when the kit seed changes in the middle is `merge_variables`
   (`uw_kitrun/src/lib.rs:74`); there is no test with a changed seed in the middle.
5. Troops added by old-syntax record files vs hidden troops appended by `[new_troops]`: the lock numbers only UW's own appended
   records, no lock relates the two orders.
6. Lists are fixed-size numbers (or object ids via `of kind`). No dict/map, no resize, no struct elements. The 4096 cap is a compile
   limit; the engine's real slot-space limit is unverified (data-modeling.md: "motor aralığı doğrulamaz").
7. Every feature list shares ONE troop's slot space (the kit's first troop); collisions with Native scripts are avoided only by
   numbering above the kit's `slot_troop_*` constants (`lower/mod.rs:540-543`).
8. Native ships `temp_array_a/b/c` hidden troops (`Module_system 1.171/module_troops.py:1789`, `tf_hero|tf_inactive`); UW does not use
   them (it uses the first troop).

### Real-mod evidence
- Hidden storage troops (`tf_hero|tf_inactive`): `mods/01-anno-domini-1257/module_troops.py:49367-49373`;
  `mods/06-the-last-days/ModuleSystem/module_troops.py:3119-3122`; warehouse hero `mods/04-medieval-conquests/src/module_troops.py:8820`.
- Array in the kit's dummy troop: `mods/01-anno-domini-1257/module_scripts.py:106,20142,20438` (`troop_set_slot, "trp_temp_array_a", i, v`);
  `:312,324` `trp_random_town_sequence` as a shuffled index table.
- Dynamic array through a party: `mods/06-the-last-days/ModuleSystem/module_scripts_common_warp.py:44-52` (comment: parties are the
  only way to allocate memory; slot 0 = length); `:33-36,67` free/leak notes.
- Custom templates with entry points and teams: see Part A (c)4 and (d)N2 (mods 01 lines 5430, 7930, 8005, 8073).
- More patterns (stride arrays, parties as heap, names as strings): `docs/bilgi/maden/data-modeling.md` table rows 4, 14-17, 20.

### (d) v1 needs (save / data)
- S1. One real "old save loads" experiment (build, save, add a feature + list + field, rebuild, load) recorded in CHECKUP; until then
  "saves keep working" means number stability only.
- S2. Decide triggers: lock the simple-trigger positions or prove in game that they are not part of saves.
- S3. Dynamic/growable data: a resizable list or map needs heap = hidden records or parties (mod proof above). Options: fixed-capacity
  hash over a list block (compiler-only, no new engine word), or an allocator over `[new_*]` records (today fixed count only).
- S4. Struct-like data (stride) is plain UW over lists and already possible; add one library-style exam using it.
- S5. Fix the slots.rs header; document list blocks and `new_*` in the lock description.
