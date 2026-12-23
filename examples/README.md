# Examples

Example mods in the classic syntax (`{ }`, `fn`; see [guide-classic.md](../docs/guide-classic.md)). For the language of today look at [`pieces/`](../pieces/README.md) and the [guide](../docs/guide.md). Build one with `uw build examples/<name>` (add `--no-install` to compile without installing into Warband), or just look at it with `uw check examples/<name>`.

[`tryout/`](tryout/tryout.uw) is in the language of today: one page in the camp menu that tries in the real game what no simulator can answer. `uw add <this repo>/examples/tryout` in a mod of your own.

The release package ships `company/`, `merchant/`, `alex/`, `steve/`, `menu_demo/` and `praven_start/`; the rest are development examples and probes.

## Mods

- `company/`: **the flagship test mod**, Free Company of Calradia: a playable mercenary-company mod with its company core, money, contracts, battle perks, world events, training ground, camp, story and screens in `features/` (see its README).
- `merchant/`: Kalradya: Mürekkep Yolu, a playable three-city merchant route with real inventory cargo, deadlines, reputation and a persistent ledger.
- `alex/`: a custom start in Praven's streets (no character creation, no prologue), a stamina resource with a HUD bar, Alt-to-sprint and more, as ordinary UW code in `features/` imported from `main.uw`.
- `steve/`: the same stamina and sprint features without the custom start flow.
- `praven_start/`: record-oriented single-file example: character creation as in Native, no prologue, start next to a chosen town.
- `menu_demo/`: record-oriented example: after character creation it changes a menu's text, renames and removes options, and adds a conditional option.
- `pilot/`: the pilot skeleton (N1): the first story slice as a small chained project (`main.uw` imports its story chain).
- `c8_dip/`: ROADMAP C8 diplomacy slice: a playable shell for the notice queue, the alliance offer on the same queue, and the diplomacy override scripts.
- `farewell/`: the farewell exam (ROADMAP D9): visit your father in his village - a camera move, a talk box with two choices, and his hunting bow as the parting gift (`features/vn.uw` + `features/farewell.uw`).
- `parite_1/`: ROADMAP O0.2 parity slice 1: a Diplomacy representative-system kit-build test (deny-terms queue, alliance, diplomacy overrides, drunk-placate dialog system).
- `parite_4/`: K04 parity example 4, **Kalradya Divanı** (The Divan of Calradia): a pure-UW diplomacy layer in `features/` (20/40/60/80-day treaty ladder, war fatigue, border incidents, hourly royal-letter queue, envoy missions on a two-day flow, tribute both ways, mourning and condolences, daily kingdom AI with a `std.settings` toggle, town/camp menus and dialogs; see its README). Covered by `crates/uw_cli/tests/parity_suite.rs`: layout and locks, `uw check`, lowering/ops checks, a `uw_sim` VM behaviour probe, and an optional `#[ignore]` full kit build.
- `scene_new_j5/`: a new scene record bound to its scene file (ROADMAP J5).
- `log_probe/`: a small mod that is wrong on purpose **at runtime**, so `uw log` can be tested against the script errors it writes to `rgl_log.txt` (`uw check` passes; the errors appear in game).
- `sahibindenemesi/`: the owner's own single-file experiment (`babapromod.uw`).

## Probes (`probes/`)

Single-purpose probes, one behaviour each. All of them pass `uw check` except the two intentional non-builders listed right after.

- `char_party_i9/`: character + party creation probe (I9).
- `empty_base_c11/`: a nothing-written `base: empty` project (SAL-C11).
- `empty_named_sets/`: named sets on an empty base (SAL-C17).
- `empty_new_g2/`: one from-scratch `new` record written the supported way (SAL-C16).
- `fn_value/`: does the engine accept a script number held in a variable as the `call_script` operand? (B3.6 in-game experiment; known raw-op warnings are the probe showing its work.)
- `hook_probe/`: engine hooks the 1.174 engine looks for by name, which the 1.171 kit does not have.
- `override_probe/`: Native scripts changed by their name.
- `override_menu_probe/`: a Native menu and its options changed by their names.
- `party_ai/`: can UW dispatch a companion party that walks the map on its own? (flagship L1)
- `scale_3sys_e08/`: three real systems in one project (scale test, SAL-E08).
- `start_probe/`: steve's creation-free start + the C start hook.
- `tut_g1_e11/`: tutorial group 1: menu + dialog + when + wait in one small mod.
- `tut_g2_e12/`: tutorial group 2 container (no `.uw` files itself): `assets_tut/`, `class_tut/`, `override_tut/`, `std_tut/`.
- `ui_probe/`: presentation widget gallery showing every Warband UI overlay kind in plain UW.
- `wait_probe/`: a flow that waits inside a loop, can be stopped, and goes on on the map.

### Does NOT build on purpose (not regressions)

A blanket `uw check examples/**` sweep fails on exactly these two; their golden tests pin the expected errors:

- `probes/empty_new_g1/`: from-scratch `new` records without `like <record>` - the designed syntax is rejected today on purpose (SAL-C15).
- `probes/fn_value_syntax/`: the designed function-value (`by`) syntax - not implemented yet, waits for the B-fnv in-game experiment (B3.6).
