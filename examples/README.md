# Examples

Example mods written in UW. Build one with `uw build examples/<name>` (add `--no-install` to compile without installing into Warband).

- `company/`: **the largest test mod**, Free Company of Calradia: 11 files, every system of a playable mercenary-company mod (see its README).
- `merchant/`: Kalradya: Mürekkep Yolu, a playable three-city merchant route with real inventory cargo, deadlines, reputation and a persistent ledger.
- `alex/`: a custom start in a town, a stamina resource with a HUD bar and an Alt-to-sprint mechanic. Stamina and sprint are ordinary UW code in `features/`.
- `steve/`: the same stamina and sprint features without the custom start flow.
- `praven_start/`: record-oriented example: character creation as in Native, no prologue, start next to a chosen town.
- `menu_demo/`: record-oriented example: changes a menu's text, renames and removes options, and adds a conditional option.
- `log_probe/`: a small mod that is wrong on purpose, so `uw log` can be tested against the script errors it writes to `rgl_log.txt`.
- `probes/`: six tiny single-purpose probes (`hook_probe`, `start_probe`, `wait_probe`, `ui_probe`, `override_probe`, `override_menu_probe`), one behaviour each.
- `sahibindenemesi/`: the owner's own single-file experiment (`babapromod.uw`).
