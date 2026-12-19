# `std.ui`

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/ui.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`. İndeks: [std.* başvurusu](README.md).

std/ui.uw — the standard UI helpers, written in UW like any feature file (no compiler word). Every project gets them; a helper nobody calls is left out of the build. A project file `features/ui.uw` replaces this one. Screen units: x 0..1 across, y 0..0.75 up.
Coordinate contract (STD_UI_TASARIM §1): in every placement helper `(x, y)` is the bottom-left corner of the visible part. The engine shifts some overlay kinds left by a fixed dx; those helpers add the kind's `ui_dx_*` compensation to x below, so the caller never writes an engine quirk. y never shifts. Widths are in screen units: the width forms divide by the kind's `ui_w1_*` (its measured width at size 1) and write `size`. The numbers are the 16:9 measurements of docs/bilgi/UI_KALIBRASYON.md (2026-12-19; 4:3 and 21:9 await U03). Every text helper writes the light default `text_color` unless its own doc says otherwise (the engine's default text colour is black, invisible on a dark panel, O1).
U04 behaviour changes on the existing `*_at` helpers: interactive_slider_at and progress_at write `x + 0.125` (`ui_dx_slider`), text_box_at `x + 0.144` (`ui_dx_text_box`), combo_button_at `x + 0.109` (`ui_dx_combo_button`), combo_label_at `x + 0.164` (`ui_dx_combo_label`), game_button_at `x + 0.074` (`ui_dx_game_button`); text_at, button_at and text_box_at also set the light default text colour. in_game_button_at, simple_text_box_at, number_box_at, listbox_at, mesh_at, image_button_at and scrollable_at keep dx 0 (measured at (x, y) or not shifted).

Kaynak dosya: `crates/uw_core/std/ui.uw` · Fonksiyon: 84 · Sınıf: 0 · Değişken: 35

## Fonksiyonlar

### `panel`

```uw
fn panel(x1, y1, x2, y2): ui
```

A plain rectangle from corner (x1, y1) to corner (x2, y2), white until you colour it (`p.color = #202020`). It is the kit's white plane mesh, which covers 1/50 of a screen unit at size 1 (the size Native's HUD uses). The mesh draws at the written position (no dx compensation).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x1` | — | — |
| `y1` | — | — |
| `x2` | — | — |
| `y2` | — | — |

**Dönüş:** `ui`

### `bottom_left`

```uw
fn bottom_left(w: number, h: number) -> (number, number)
```

The helpers below are the HUD numbers of `lower/ui.rs` (screen 1000x750, margin 20, white plane 1/50, label gap 4) divided by 1000 (`1`, `0.75`, `0.02`, `50`, `0.004`), written as ordinary screen code for a `screen`'s `on load` / `on run`. The declarative `ui.bar … { … }` / `ui.text … { … }` items still lower in the compiler (one hidden presentation, `prsnt_uw_hud`); these are the same creation and placement.

Anchor positions (`lower/ui.rs` `ui_position`): `w`/`h` are the part's size in screen units, the margin is 0.02 (20 of 1000) from every edge. A position is written as a pair, so unpack the anchor first: `let (x, y) = ui.top_right(w, h)` then `p.position = (x, y)`. Bottom-left anchor inside the 0.02 margin: `(0.02, 0.02)`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `w` | `number` | — |
| `h` | `number` | — |

**Dönüş:** `(number, number)`

### `bottom_center`

```uw
fn bottom_center(w: number, h: number) -> (number, number)
```

Bottom-centre anchor: horizontally centred, 0.02 above the bottom edge.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `w` | `number` | — |
| `h` | `number` | — |

**Dönüş:** `(number, number)`

### `bottom_right`

```uw
fn bottom_right(w: number, h: number) -> (number, number)
```

Bottom-right anchor: 0.02 from the right and bottom edges.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `w` | `number` | — |
| `h` | `number` | — |

**Dönüş:** `(number, number)`

### `center_left`

```uw
fn center_left(w: number, h: number) -> (number, number)
```

Left-centre anchor: 0.02 from the left edge, vertically centred.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `w` | `number` | — |
| `h` | `number` | — |

**Dönüş:** `(number, number)`

### `center`

```uw
fn center(w: number, h: number) -> (number, number)
```

Screen-centre anchor: the part centred both ways.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `w` | `number` | — |
| `h` | `number` | — |

**Dönüş:** `(number, number)`

### `center_right`

```uw
fn center_right(w: number, h: number) -> (number, number)
```

Right-centre anchor: 0.02 from the right edge, vertically centred.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `w` | `number` | — |
| `h` | `number` | — |

**Dönüş:** `(number, number)`

### `top_left`

```uw
fn top_left(w: number, h: number) -> (number, number)
```

Top-left anchor: 0.02 from the left and top edges.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `w` | `number` | — |
| `h` | `number` | — |

**Dönüş:** `(number, number)`

### `top_center`

```uw
fn top_center(w: number, h: number) -> (number, number)
```

Top-centre anchor: horizontally centred, 0.02 below the top edge.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `w` | `number` | — |
| `h` | `number` | — |

**Dönüş:** `(number, number)`

### `top_right`

```uw
fn top_right(w: number, h: number) -> (number, number)
```

Top-right anchor: 0.02 from the right and top edges.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `w` | `number` | — |
| `h` | `number` | — |

**Dönüş:** `(number, number)`

### `bar`

```uw
fn bar(x, y, w, h, color, background, alpha) -> (ui, ui)
```

A bar at `(x, y)` of size `(w, h)` screen units (`lower/ui.rs` `bar`, load half): a background rectangle at half the `alpha` (0..255) and a fill rectangle on top in `color`. Returns `(background, fill)`; call `bar_update` on the fill every frame (`on run`). Colour the label yourself: `bar_label` below, or `text_at`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |
| `h` | — | — |
| `color` | — | — |
| `background` | — | — |
| `alpha` | — | — |

**Dönüş:** `(ui, ui)`

### `bar_update`

```uw
fn bar_update(fill: ui, value: number, max: number, w: number, h: number)
```

The fill's width for `value` of `max` (`lower/ui.rs` `bar_run`): `value` × width ÷ `max`, clamped to the bar (`w * 50 + 0.001` is the compiler's `w * PLANE_SCALE + 1`); a `max` of 0 shows an empty bar.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `fill` | `ui` | — |
| `value` | `number` | — |
| `max` | `number` | — |
| `w` | `number` | — |
| `h` | `number` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `bar_label`

```uw
fn bar_label(x, y, h): ui
```

A bar's label, 0.004 (4 units) above the bar (`lower/ui.rs` `LABEL_GAP`), empty until you set its text: `lbl.text = "Stamina: {player.stamina}"` in `on load`, and again in `on run` while the value changes — the HUD label's per-frame refresh, written where the label is used. The label is a text overlay at `(x, y + h + 0.004)` (dx 0) and starts in the light default `text_color`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `h` | — | — |

**Dönüş:** `ui`

### `text_at`

```uw
fn text_at(label: text, x, y): ui
```

A text overlay at `(x, y)` (`lower/ui.rs` `text_part`, load half), the visible bottom-left corner; the text overlay has no engine dx, so the position is written unchanged. Starts in the light default `text_color` (`#FFFFFF`); colour, alpha, size and display stay ordinary overlay words on the returned part (`t.color = #E8D9A0`, `t.size = (1.5, 1.5)` for `150%`), and a label with values is refreshed as `t.text = "…"` where it is used, in `on run`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `label` | `text` | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `button_at`

```uw
fn button_at(label: text, x, y): ui
```

A button overlay at `(x, y)`, the visible bottom-left corner; the button overlay has no engine dx, so the position is written unchanged. Starts in the light default `text_color`. (The `ui.button name { … }` HUD item is not lowered by the compiler; this is the screen spelling of it.)

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `label` | `text` | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `show`

```uw
fn show(p: ui, on: bool)
```

Show (`true`) or hide (`false`) one overlay (`lower/ui.rs` `visibility`, which does every overlay of a part every frame; here the caller names each part: `ui.show(bg, on)`, `ui.show(fill, on)`).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `p` | `ui` | — |
| `on` | `bool` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `keep_alive`

```uw
fn keep_alive(p: presentation)
```

Keep a screen that must stay up (a HUD screen) up: call it every frame from the feature that owns the screen — `every frame { ui.keep_alive(hud) }` — and it starts the screen again whenever the screen is not up (another full-screen window wiping it, the engine closing it). The engine shows ONE presentation at a time, and `game.is_presentation_active(...)` only ever answers for the one id it is given, so deferring to everything else cannot be written inside this helper: while another screen must win, guard the call where it is made — `if not game.is_presentation_active(calc) { ui.keep_alive(hud) }`. The compiler's own HUD (`prsnt_uw_hud`, `lower/ui.rs`) needs no such call: the mission dispatcher restarts it every frame and defers to every user screen in the build and every Native presentation in the atlas, because the compiler knows that whole list and a feature file does not.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `p` | `presentation` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `table_row`

```uw
fn table_row(x, y, w1, w2, c1: text, c2: text, c3: text) -> (ui, ui, ui)
```

One row of a table at `(x, y)`: three text parts, the second column `w1` screen units right of the first and the third `w2` right of the second (the third runs on as far as its text does). All three start in the light default `text_color`; colour them again after the call when a row wants another colour (`table_header` does). A header row is just a row (`ui.table_row(x, y, w1, w2, "Name", "Count", "Note")`); data rows are a loop that steps `y` down per row — 0.033 is the roster screen's step, 0.05 the ranking screen's. Returns the three parts (`let (name, count, note) = ui.table_row(…)`) so a caller that refreshes a row keeps them, exactly as the ranking screen keeps its row texts in a `list of ui`. Pass `""` for a column a row does not use. Nothing scrolls: the caller creates as many rows as fit, which is the same honesty as the loops this replaces. The columns are made with `ui.text` and a position (dx 0), not `text_at`: a script call between columns would reuse the string register holding the next column's text (and the compiler refuses to read it after such a call), while the kit's overlay creation is inline, so each text parameter is still alive when it is used.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w1` | — | — |
| `w2` | — | — |
| `c1` | `text` | — |
| `c2` | `text` | — |
| `c3` | `text` | — |

**Dönüş:** `(ui, ui, ui)`

### `checkbox`

```uw
fn checkbox(x, y, label: text, checked: bool): ui
```

A tick box at `(x, y)` with its label text just right of it: the kit's own check-box overlay (`create_check_box_overlay` with `mesh.checkbox_off`/`mesh.checkbox_on`, the pair the kit's admin panel uses), its label 0.023 right of the box (the box is `ui_w1_checkbox` = 0.018 wide at size 1 plus a 0.005 gap; the kit puts the box at 7 and its label at 30 of 1000). The check box draws at `(x, y)` (dx 0) and its label starts in the light default `text_color`. `checked` sets the starting tick (`overlay_set_val` 1 or 0). Returns the box only — the label is load-time text, created in place — so the caller keeps the box to compare in `on event_state_change(o) { if o == box { … } }`, where the changed value arrives as `trigger.param_2` (the widget gallery's pattern). Colour, alpha and display stay ordinary overlay words on the box.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `label` | `text` | — |
| `checked` | `bool` | — |

**Dönüş:** `ui`

### `slider_at`

```uw
fn slider_at(x, y, w, value01) -> (ui, ui)
```

A slider's display half at `(x, y)`: a track `w` screen units wide and 0.01 high with a knob 0.01 wide and 0.02 high sitting on it at `value01` of the way along (the fraction is clamped to 0..1 by `math.clamp`, so the knob never leaves the track). Both parts are `panel`s (meshes, dx 0: the track's visible left edge is exactly `x`), coloured by the caller (`track.color = #000000`, `knob.color = #FFFFFF`); returns `(track, knob)` like `bar` returns its pair. To move the knob later, set its position again: its left edge is `x + value01 * (w - 0.01)`. This is display only — it never reads a drag. It is named `slider_at`, not `slider`, because the kit's interactive slider overlay already answers to `ui.slider(min, max)` (its changed value arrives as `trigger.param_2`, like the tick box above; the kit slider's dx compensation is in `interactive_slider_at` and `slider_w` below); a settings screen that wants dragging uses that one, and one whose −/+ buttons step a value uses this track with `button_at` keys beside it.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |
| `value01` | — | — |

**Dönüş:** `(ui, ui)`

### `table_header`

```uw
fn table_header(x, y, w1, w2, color, h1: text, h2: text, h3: text) -> (ui, ui, ui)
```

A table header at `(x, y)`: a `table_row` whose three texts are then coloured `color` (the header gold of the ranking screen, `#E8D9A0`, is the caller's to pass), replacing the default `text_color`. Returns the three parts like `table_row`; positions have dx 0.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w1` | — | — |
| `w2` | — | — |
| `color` | — | — |
| `h1` | `text` | — |
| `h2` | `text` | — |
| `h3` | `text` | — |

**Dönüş:** `(ui, ui, ui)`

### `table_rule`

```uw
fn table_rule(x, y, w): ui
```

The rule under a header: a panel `w` wide and 0.004 high at `(x, y)` — put it just below the header row (the header's `y` minus about 0.01) and colour it yourself (`rule.color = #E8D9A0`).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |

**Dönüş:** `ui`

### `table_band`

```uw
fn table_band(x, y, w, step): ui
```

A zebra band behind one data row: a panel `w` wide at `(x, y)`, `step` high (the same step the row loop steps `y` down by), less a 0.007 gap so bands never touch. Create it before the row's `table_row` so it sits behind the texts, and colour it yourself — alternating two shades per row is the caller's `if`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |
| `step` | — | — |

**Dönüş:** `ui`

### `settings_toggle`

```uw
fn settings_toggle(x, y, w, label: text, checked: bool): ui
```

One settings row with a tick box: the label at `(x, y)` (light default `text_color`), the box in the control column at `x + w` (compare `checkbox`, whose label sits right of its box — here every row's control aligns instead). Both are drawn at the written positions (dx 0). `checked` sets the starting tick; returns the box, whose changed value arrives as `trigger.param_2`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |
| `label` | `text` | — |
| `checked` | `bool` | — |

**Dönüş:** `ui`

### `settings_slider`

```uw
fn settings_slider(x, y, w, label: text, slider_w, value01) -> (ui, ui)
```

One settings row with a slider: the label at `(x, y)` (light default `text_color`), a `slider_at` track `slider_w` wide in the control column at `x + w`, its knob at `value01` of the way along. Returns `(track, knob)` like `slider_at`; colour both yourself, and move the knob later with `slider_move` below.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |
| `label` | `text` | — |
| `slider_w` | — | — |
| `value01` | — | — |

**Dönüş:** `(ui, ui)`

### `slider_move`

```uw
fn slider_move(knob: ui, x, y, w, value01)
```

Move a `slider_at`/`settings_slider` knob to `value01` of its track: the left edge is `x + value01 * (w - 0.01)` at `y - 0.005`, the same placement `slider_at` creates — so a −/+ button stepping a level is `level += 10` then `ui.slider_move(knob, x, y, w, level / 100)` in the handler.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `knob` | `ui` | — |
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |
| `value01` | — | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `settings_stepper`

```uw
fn settings_stepper(x, y, w, label: text, value: text) -> (ui, ui, ui)
```

One settings row with a stepper: the label at `(x, y)`, then in the control column a `"-"` button at `x + w`, the value text 0.03 right of it and a `"+"` button 0.09 right of the column (the gaps the slider-and-`+` screen already used; a value longer than about six figures reaches the plus button, so keep the formatted value short). The label, value and both buttons start in the light default `text_color`; the button overlays have dx 0. The two glyphs are part of the row, not parameters: a call carrying the label, the value and both glyphs as texts would pass four texts at once, over the compiler's five-text limit once the value's own interpolation counts. Returns `(value, minus, plus)`: keep the value text to refresh it (`v.text = "{level}"` in the button handler) and compare the buttons in `on event_state_change(o)`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |
| `label` | `text` | — |
| `value` | `text` | — |

**Dönüş:** `(ui, ui, ui)`

### `settings_action`

```uw
fn settings_action(x, y, w, label: text, action: text): ui
```

One settings row with an action button: the label at `(x, y)` (light default `text_color`), a `button_at` in the control column at `x + w` (also `text_color`, dx 0). Returns the button, to compare in `on event_state_change(o)` like any other button.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |
| `label` | `text` | — |
| `action` | `text` | — |

**Dönüş:** `ui`

### `mesh_at`

```uw
fn mesh_at(m, x, y): ui
```

A mesh overlay at `(x, y)`: the kit's `ui.mesh(m)` placed. The mesh overlay draws at the written position (dx 0). For a plain coloured rectangle use `panel` instead (it sizes the white plane for you); this keeps the mesh's own size.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `m` | — | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `image_button_at`

```uw
fn image_button_at(normal, pressed, x, y): ui
```

An image button at `(x, y)`: `normal` mesh unpressed, `pressed` mesh down (the kit's `create_image_button_overlay`), drawn at the written position (dx 0). Colour/highlight stay direct words (`o.color = …`, `o.hilight_color = …`); compare it in `on event_state_change(o)` like any button.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `normal` | — | — |
| `pressed` | — | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `interactive_slider_at`

```uw
fn interactive_slider_at(min, max, x, y): ui
```

The kit's interactive slider at `(x, y)`, bounds `min`..`max`: it drags, and its changed value arrives as `trigger.param_2` (like the tick box). The engine shifts `create_slider_overlay` left by 0.125 (O9), so this helper writes `position = (x + ui_dx_slider, y)`: `(x, y)` is the visible left edge; y does not shift. For a width in screen units use `slider_w` below. Named `interactive_slider_at` because `slider_at` above is the display-only track/knob pair. Redraw its bounds any time with `o.boundaries(min, max)`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `min` | — | — |
| `max` | — | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `progress_at`

```uw
fn progress_at(min, max, x, y): ui
```

A progress overlay at `(x, y)`, bounds `min`..`max`: set `o.val` to fill it (0..`max` in the widget gallery). The engine shifts `create_progress_overlay` left by 0.125 (O17, the slider's dx), so this helper writes `position = (x + ui_dx_slider, y)`: `(x, y)` is the visible left edge; y does not shift. It shows only — it never reports a drag.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `min` | — | — |
| `max` | — | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `combo_button_at`

```uw
fn combo_button_at(x, y): ui
```

A combo button (dropdown) at `(x, y)`: pairs with `combo_label_at`. The engine shifts `create_combo_button_overlay` left by 0.109 (O13), so this helper writes `position = (x + ui_dx_combo_button, y)`; y does not shift. Starts in the light default `text_color` (O13: colour paints the text). Add its entries with `o.add_item("…")` (the kit's `overlay_add_item`, made for combo boxes); the chosen index arrives as `trigger.param_2`. For a width in screen units use `combo_w` below.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `combo_label_at`

```uw
fn combo_label_at(x, y): ui
```

A combo label (the choice spinner with arrows) at `(x, y)`: the label half of a combo. The engine shifts `create_combo_label_overlay` left by 0.164 (O14), so this helper writes `position = (x + ui_dx_combo_label, y)`; y does not shift. Its colour and alpha behaviour is still unmeasured (O14), so std.ui sets no colour/alpha here. Same `add_item` entries and `trigger.param_2` index as `combo_button_at`; the two are usually placed side by side and read in one handler.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `text_box_at`

```uw
fn text_box_at(x, y): ui
```

A text entry box at `(x, y)`: the kit's `create_text_box_overlay`. The engine shifts `create_text_box_overlay` left by 0.144 (O11), so this helper writes `position = (x + ui_dx_text_box, y)`; y does not shift. Starts in the light default `text_color` (O11: colour paints the text). Seed it with `o.text = "…"` and call `o.obtain_focus()` to take the keyboard; the typed text arrives as `trigger.text`. For a width in screen units use `text_box_w` below.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `simple_text_box_at`

```uw
fn simple_text_box_at(x, y): ui
```

A simple text entry box at `(x, y)`: the kit's `create_simple_text_box_overlay`, the plainer of the two entry boxes. Measured at the written coordinate (no dx compensation; O1 text dx 0). Seed it with `o.text = "…"` and read `trigger.text` like `text_box_at`. Its colour is left at the engine default: the O12 crash (size + text + colour + alpha) is still open in UI_KALIBRASYON §5, so std.ui makes no colour/alpha promise on this box yet.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `number_box_at`

```uw
fn number_box_at(min, max, x, y): ui
```

A number entry box at `(x, y)` bounded `min`..`max`: seed it with `o.val`, and the entered number arrives as `trigger.param_2`. The box draws at the written position (dx 0). `size`, `color` and `alpha` are ineffective on number_box in Warband 1.174 (O10), so std.ui does not write them and does not promise them.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `min` | — | — |
| `max` | — | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `listbox_at`

```uw
fn listbox_at(x, y): ui
```

A list box at `(x, y)`: the kit's raw `create_listbox_overlay`, created exactly as Native creates it (string `" "`, flags 0 — the widget gallery's shape). The box draws at the written position (dx 0). Add rows with `o.add_item("…")`, and the chosen row index arrives as `trigger.param_2`. `size`, `color` and `alpha` are ineffective on listbox in Warband 1.174 (O15), so std.ui does not write them and does not promise them; `listbox_wh` below records an intended size without claiming a visible effect. This is only the placed primitive: for a visible scrolling list with clickable rows use the `list_view` component at the end of this file (a scrollable text container, not a listbox).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `game_button_at`

```uw
fn game_button_at(label: text, x, y): ui
```

A game button (menu-styled `create_game_button_overlay`) at `(x, y)` with `label`. The engine shifts `create_game_button_overlay` left by 0.074 (O3), so this helper writes `position = (x + ui_dx_game_button, y)`; y does not shift. std.ui deliberately writes no `size`: sizes 0.5, 1 and 2 made a screen-filling image and a reversed label (O3), so the button keeps its natural size. Colour is unmeasured on this overlay (O3), so no colour is written here. The kit's optional text-flags third argument is left to the direct word (`ui.game_button(label, flags)`, see the widget gallery); compare the part in `on event_state_change(o)` like any button.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `label` | `text` | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `in_game_button_at`

```uw
fn in_game_button_at(label: text, x, y): ui
```

An in-game button at `(x, y)`: the kit's `create_in_game_button_overlay` with `label` (the button the widget gallery closes with), drawn at the written position (dx 0; no shift was measured for this kind). No `size` or colour is written (same O3 caution as `game_button_at`). Same optional-flags note as `game_button_at`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `label` | `text` | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `mesh_with_item_at`

```uw
fn mesh_with_item_at(it: item, x, y): ui
```

A mesh showing an item at `(x, y)`: the kit's `create_mesh_overlay_with_item_id(it)`, drawn at the written position (dx 0). Size it with `o.size` like any mesh part.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `it` | `item` | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `mesh_tableau_at`

```uw
fn mesh_tableau_at(m, material, value, x, y): ui
```

A tableau-material mesh at `(x, y)`: the kit's `create_mesh_overlay_with_tableau_material(m, material, value)` — `value` is handed to the tableau material (a troop for a portrait material), drawn at the written position (dx 0). Pass `m` as `-1` for no backing mesh, as the portrait screens do.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `m` | — | — |
| `material` | — | — |
| `value` | — | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `image_button_tableau_at`

```uw
fn image_button_tableau_at(m, material, value, x, y): ui
```

An image button drawn by a tableau material at `(x, y)`: the kit's `create_image_button_overlay_with_tableau_material(m, material, value)` (one mesh only — the kit gives this creation no pressed-state mesh; `-1` lets the kit make its default, as above), drawn at the written position (dx 0).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `m` | — | — |
| `material` | — | — |
| `value` | — | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `slider_w`

```uw
fn slider_w(x, y, w): ui
```

An interactive slider `w` screen units wide at visible left edge `(x, y)`, bounds 0..100: the kit's `create_slider_overlay` (drags; changed value arrives as `trigger.param_2`). The engine dx is compensated (`position.x = x + ui_dx_slider`; y does not shift) and the width is divided by `ui_w1_slider` (width at size 1): `o.size = (w / ui_w1_slider, 1)`, keeping the default height. For another range redraw bounds with `o.boundaries(min, max)`; use `interactive_slider_at(min, max, x, y)` to set them at creation.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |

**Dönüş:** `ui`

### `text_box_w`

```uw
fn text_box_w(x, y, w): ui
```

A text entry box `w` screen units wide at visible left edge `(x, y)`: the kit's `create_text_box_overlay`. The engine dx is compensated (`position.x = x + ui_dx_text_box`; y does not shift), the width is divided by `ui_w1_text_box`: `o.size = (w / ui_w1_text_box, 1)` (default height kept), and the box starts in the light default `text_color` (O11). Same `o.text` / `o.obtain_focus()` / `trigger.text` as `text_box_at`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |

**Dönüş:** `ui`

### `combo_w`

```uw
fn combo_w(x, y, w): ui
```

A combo button (dropdown) `w` screen units wide at visible left edge `(x, y)`: the kit's `create_combo_button_overlay`. The engine dx is compensated (`position.x = x + ui_dx_combo_button`; y does not shift), the width is divided by `ui_w1_combo_button`: `o.size = (w / ui_w1_combo_button, 1)` (default height kept), and it starts in the light default `text_color` (O13). Add entries with `add_item` and read the chosen index as `trigger.param_2` like `combo_button_at`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |

**Dönüş:** `ui`

### `listbox_wh`

```uw
fn listbox_wh(x, y, w, h): ui
```

A list box at `(x, y)` with intended size `w` by `h` screen units: the kit's `create_listbox_overlay` with `o.size = (w / ui_w1_listbox, h / ui_h1_listbox)`. Honest limit: Warband 1.174 ignores listbox `size`, `color` and `alpha` (O15), so the visible box stays at its default ~0.226 × 0.087 units; the size is written for the records/simulator and for a future engine that honours it, not promised as a visible width and height. Do not pass colour/alpha expecting an effect. Creation, `add_item`, `val` and `trigger.param_2` are the same as `listbox_at`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |
| `h` | — | — |

**Dönüş:** `ui`

### `checkbox_s`

```uw
fn checkbox_s(x, y, h): ui
```

A check box scaled to height `h` screen units at `(x, y)`: the kit's `create_check_box_overlay` with scale `h / ui_h1_checkbox` on both axes (`o.size = (s, s)`; at size 1 the measured box is about 0.018 × 0.025, O8), starting unchecked (`val` 0). Position has dx 0. It returns the box only; put a label beside it with `text_at`/`bar_label` (the label's offset at size 1 is 0.023, see `checkbox`), colour the box if wanted (O8 colour works), and read the changed value as `trigger.param_2`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `h` | — | — |

**Dönüş:** `ui`

### `scrollable_at`

```uw
fn scrollable_at(x, y, w, h): ui
```

A scrollable text area at `(x, y)` of size `(w, h)` screen units: the kit's scrollable text part (`ui.text` with `text.flag.scrollable`) with `size` and `area_size` set to the same `(w, h)`, the widget gallery's container. Position is written as `(x, y)` (text dx 0; the O16 container crash cause is still open in UI_KALIBRASYON §5). To fill it: name it with `game.container_overlay = area`, create the child parts at container-relative positions, then reset `game.container_overlay = none`. Children can also be re-homed later with the direct word `child.container_overlay = area`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |
| `h` | — | — |

**Dönüş:** `ui`

### `column`

```uw
fn column(c: list, x: number, y_top: number, w: number, step: number = 0.04)
```

One row of a vertical column: places `(x, y_top)` as the first row of cursor `c` with width `w` and row step `step` (default 0.04, the value of `row_h`); start every screen's column with this. The cursor is a caller-declared `list[8] of number` (see the section note above).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `x` | `number` | — |
| `y_top` | `number` | — |
| `w` | `number` | — |
| `step` | `number` | `0.04` |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `advance`

```uw
fn advance(c: list)
```

Moves cursor `c` one row down (`c[1] -= c[3]`) and warns when the next row would sit below the screen (`c[1] < 0.02`): the overflow check of STD_UI_TASARIM §4 writes a visible `display.message` warning (the only warning channel std.ui has today).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `row`

```uw
fn row(c: list, out: list, n: number) -> number
```

Splits the current row's width `c[2]` into `n` equal columns and writes each column's left x into `out[i]` (`i = 0..n-1`; `out` is a caller-declared number list of at least `n` entries). Returns the column width; `n <= 0` leaves `out` untouched and returns 0. Column `i`'s x is `c[0] + i * width`, which `row_x` also computes without an output list.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `out` | `list` | — |
| `n` | `number` | — |

**Dönüş:** `number`

### `row_x`

```uw
fn row_x(c: list, index: number, n: number) -> number
```

Left x of column `index` of `n` equal columns in cursor `c`: `c[0] + index * (c[2] / n)`; returns `c[0]` when `n <= 0`. Companion of `row` when the caller does not need the list.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `index` | `number` | — |
| `n` | `number` | — |

**Dönüş:** `number`

### `grid`

```uw
fn grid(index: number, x: number, y_top: number, cols: number, cell_w: number, cell_h: number, spacing: number = 0.01) -> (number, number)
```

Bottom-left `(x, y)` of cell `index` in a top-left grid whose first cell starts at `(x, y_top)` with `cols` columns, cells `cell_w` by `cell_h` and `spacing` (default 0.01) between them. Cells fill row by row left to right, then downward: col = `index % cols`, row = floor of `index / cols`; cell 0's bottom-left is `(x, y_top - cell_h)`. Returns `(x, y_top)` when `cols <= 0`. For inventory and icon grids (STD_UI_TASARIM §4).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `index` | `number` | — |
| `x` | `number` | — |
| `y_top` | `number` | — |
| `cols` | `number` | — |
| `cell_w` | `number` | — |
| `cell_h` | `number` | — |
| `spacing` | `number` | `0.01` |

**Dönüş:** `(number, number)`

### `label`

```uw
fn label(c: list, text: text) -> ui
```

A body-text label in cursor `c`: a `ui.text` overlay at `(c[0], c[1])` in the light default `text_color`, scaled to `(text_size, text_size)`, then the cursor advances one row. Colour, alpha and size stay ordinary overlay words on the returned part.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `text` | `text` | — |

**Dönüş:** `ui`

### `title`

```uw
fn title(c: list, text: text) -> ui
```

A heading in cursor `c`: a `ui.text` overlay at `(c[0], c[1])` in `title_color` (gold) at `(title_size, title_size)`, then the cursor advances one row. Use for the screen/window title and section headings.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `text` | `text` | — |

**Dönüş:** `ui`

### `note`

```uw
fn note(c: list, text: text) -> ui
```

A small note in cursor `c`: a `ui.text` overlay at `(c[0], c[1])` in `note_color` at `(note_size, note_size)`, then the cursor advances one row. For hints, captions and help text.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `text` | `text` | — |

**Dönüş:** `ui`

### `text_button`

```uw
fn text_button(c: list, text: text) -> ui
```

A plain text button in cursor `c`: `ui.button(text)` at `(c[0], c[1])`, dx 0, in the light default `text_color`, then the cursor advances one row. Returns the button; compare it in `on event_state_change(o)` (`ui.button` stays the kit's direct overlay word). This is the "button" row of STD_UI_TASARIM §3, renamed to avoid shadowing the kit word.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `text` | `text` | — |

**Dönüş:** `ui`

### `menu_button`

```uw
fn menu_button(c: list, label_text: text) -> ui
```

A menu-styled game button in cursor `c`: the kit's `ui.game_button(label)` at visible `(c[0], c[1])` with the engine dx compensated (`x + ui_dx_game_button`), no `size` written (O3), then the cursor advances one row. Returns the button for `on event_state_change(o)`. This is the "game_button" row of STD_UI_TASARIM §3, renamed so the kit word `ui.game_button` and its optional text flags stay directly callable; `game_button_at` remains the placed form.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `label_text` | `text` | — |

**Dönüş:** `ui`

### `slider_row`

```uw
fn slider_row(c: list, value: number, min: number = 0, max: number = 100) -> (ui, ui)
```

An interactive slider with its live value text in cursor `c`: the kit's slider bounds `min..max` (defaults 0..100) at `(c[0], c[1])`, engine dx compensated (`x + ui_dx_slider`) and width `c[2] - value_w - gap` divided by `ui_w1_slider`, seeded with `value`; a value text sits `gap` to the right of the track in `text_color`. Returns `(slider, value_text)`. In `on event_state_change(o)` compare `o == slider`, then refresh the text with `ui.slider_value(value_text, trigger.param_2)` or `ui.slider_live(value_text)`. The kit word `ui.slider(min, max)` stays directly callable (hence the `slider_row` name).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `value` | `number` | — |
| `min` | `number` | `0` |
| `max` | `number` | `100` |

**Dönüş:** `(ui, ui)`

### `slider_value`

```uw
fn slider_value(t: ui, value: number)
```

Refreshes a `slider_row` value text with an explicit `value`: `t.text = "{value}"`. Call it from `on event_state_change(o)` after reading the slider's new value.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `t` | `ui` | — |
| `value` | `number` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `slider_live`

```uw
fn slider_live(t: ui)
```

Refreshes a `slider_row` value text straight from the widget event: sets `t.text` to the slider's changed value (`trigger.param_2`). Call it in `on event_state_change(o)` when the slider was the changed widget.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `t` | `ui` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `number`

```uw
fn number(c: list, value: number, min: number = 0, max: number = 100) -> ui
```

A number entry box in cursor `c`: the kit's `number_box` bounded `min..max`, at `(c[0], c[1])` (dx 0), seeded with `value`; then the cursor advances one row. No `size`, `color` or `alpha` is written (ineffective on number_box, O10). The entered number arrives as `trigger.param_2`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `value` | `number` | — |
| `min` | `number` | `0` |
| `max` | `number` | `100` |

**Dönüş:** `ui`

### `entry`

```uw
fn entry(c: list, initial: text) -> ui
```

A text entry box in cursor `c`: the kit's `create_text_box_overlay` `c[2]` screen units wide, engine dx compensated (`x + ui_dx_text_box`), its width divided by `ui_w1_text_box`, seeded with `initial` and starting in the light default `text_color` (O11); then the cursor advances one row. The typed text arrives as `trigger.text`; use `o.obtain_focus()` to take the keyboard. Created inline (not through `text_box_w`) so the `initial` text parameter is still alive in its register when `.text` is written.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `initial` | `text` | — |

**Dönüş:** `ui`

### `choice`

```uw
fn choice(c: list, selected: number) -> ui
```

A choice spinner in cursor `c`: the kit's `combo_label` (arrows included) at visible `(c[0], c[1])`, engine dx compensated (`x + ui_dx_combo_label`), seeded with the selected entry `selected` (0-based); then the cursor advances one row. Add the choices with `o.add_item("…")`; the chosen index arrives as `trigger.param_2`. Native's settings rows use this compact left/right choice; no colour is written (O14 unmeasured).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `selected` | `number` | — |

**Dönüş:** `ui`

### `dropdown`

```uw
fn dropdown(c: list, selected: number) -> ui
```

A dropdown in cursor `c`: the kit's `combo_button` `c[2]` screen units wide at visible `(c[0], c[1])`, engine dx compensated (`x + ui_dx_combo_button`), width divided by `ui_w1_combo_button`, in the light default `text_color` (O13), seeded with `selected`; then the cursor advances one row. Add entries with `o.add_item("…")`; the chosen index arrives as `trigger.param_2`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `selected` | `number` | — |

**Dönüş:** `ui`

### `list_view`

```uw
fn list_view(x: number, y: number, w: number = 0.30, h: number = 0.30) -> ui
```

A scrolling list view at `(x, y)` with intended size `w` by `h` (defaults 0.30 by 0.30, so the older two-argument `list_view(x, y)` call still lowers): the kit's scrollable text part (`ui.text("", text.flag.scrollable)`, `scrollable_at`) with `size` and `area_size` set to `(w, h)` — NOT the list box, whose items are invisible in Warband 1.174 (O15). Fill it with clickable rows through `list_row(area, index, label)`, which attaches each row inside the container in the order it scrolls. Returns the container overlay; keep it to reset `game.container_overlay` or to re-home children.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |
| `y` | `number` | — |
| `w` | `number` | `0.30` |
| `h` | `number` | `0.30` |

**Dönüş:** `ui`

### `list_row`

```uw
fn list_row(area: ui, index: number, label: text) -> ui
```

One clickable row `index` (0-based) of a `list_view` container `area`: attaches a plain button overlay with `label` inside the container at container-relative `(0.015, 0.02 + index * row_h)` in `text_color`, then restores `game.container_overlay = none`. Returns the button; compare each row's button in `on event_state_change(o)` (the row index is the caller's own order). The scrollable container moves its children as it scrolls.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `area` | `ui` | — |
| `index` | `number` | — |
| `label` | `text` | — |

**Dönüş:** `ui`

### `item_image`

```uw
fn item_image(it: item, x: number, y: number, scale: number = 1) -> ui
```

An item image at `(x, y)`: the kit's `create_mesh_overlay_with_item_id(it)` (O5), scaled to `(scale, scale)` screen units (default 1), drawn at the written position (dx 0). Use it for inventory icons; pair with `tooltip(image, "…")` for a hover name.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `it` | `item` | — |
| `x` | `number` | — |
| `y` | `number` | — |
| `scale` | `number` | `1` |

**Dönüş:** `ui`

### `portrait`

```uw
fn portrait(who: troop, x: number, y: number, scale: number = 0.35) -> ui
```

A portrait at `(x, y)`: the kit's tableau mesh with `tableau_material.troop_note_mesh` for `who`, no backing mesh (`-1`), scaled to `(scale, scale)` with the measured safe default 0.35 (O7), drawn at the written position (dx 0). For the clickable portrait use `portrait_button(who, x, y, scale)`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `who` | `troop` | — |
| `x` | `number` | — |
| `y` | `number` | — |
| `scale` | `number` | `0.35` |

**Dönüş:** `ui`

### `portrait_button`

```uw
fn portrait_button(who: troop, x: number, y: number, scale: number = 0.35) -> ui
```

A clickable portrait button at `(x, y)`: the kit's `create_image_button_overlay_with_tableau_material` with `troop_note_mesh` for `who` (one mesh, kit default via `-1`), scaled to `(scale, scale)` with the 0.35 default (O7), drawn at the written position (dx 0). Compare it in `on event_state_change(o)`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `who` | `troop` | — |
| `x` | `number` | — |
| `y` | `number` | — |
| `scale` | `number` | `0.35` |

**Dönüş:** `ui`

### `tip`

```uw
fn tip(part: ui, text: text) -> ui
```

Attaches `text` as the hover tooltip of any overlay `part` (deney 13: `o.tooltip = "…"` works in game) and returns `part`, so it wraps a component call: `tip = ui.tip(ui.item_image(item.practice_sword, 0.2, 0.3), "Practice Sword")`. The component is named `tip` because the compiler refuses a std function named `tooltip` on `ui` (the kit already has the `ui.tooltip` operation); the direct property spelling `part.tooltip = "…"` stays available.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `part` | `ui` | — |
| `text` | `text` | — |

**Dönüş:** `ui`

### `window`

```uw
fn window(title_text: text, x: number = 0.15, y: number = 0.10, w: number = 0.70, h: number = 0.55) -> (ui, ui, ui)
```

A dark framed window (STD_UI_TASARIM §3): a dark `panel_color` rectangle at `(x, y)` of size `w` by `h` (defaults 0.15, 0.10, 0.70, 0.55), alpha `panel_alpha`, a gold `title_color` heading `title` at `(x + 0.02, y + h - 0.045)` scaled `(title_size, title_size)`, and the button `"Kapat"` at the bottom right `(x + w - 0.07, y + 0.015)` in `text_color` (dx 0). Returns `(frame, title_text, close_button)` and remembers the close button for `closed(o)`: in `on event_state_change(o)` write `if ui.closed(o) { presentation.duration = 0 }`; in `on run` write `if ui.window_escape() { presentation.duration = 0 }` for the Esc key. One window per presentation (components draw inside the returned frame at explicit coordinates or with a cursor started below the heading).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `title_text` | `text` | — |
| `x` | `number` | `0.15` |
| `y` | `number` | `0.10` |
| `w` | `number` | `0.70` |
| `h` | `number` | `0.55` |

**Dönüş:** `(ui, ui, ui)`

### `closed`

```uw
fn closed(o: ui) -> bool
```

True when overlay `o` (the widget named by `on event_state_change(o)`) is the close button of the most recent `window`; the window idiom is `if ui.closed(o) { presentation.duration = 0 }`. Compares against the close button remembered by `window`; call it only after building the window on that screen.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `o` | `ui` | — |

**Dönüş:** `bool`

### `window_escape`

```uw
fn window_escape() -> bool
```

True while the Esc key is held/clicked on this frame: call it from a screen's `on run` to close a `window` or `confirm` screen — `if ui.window_escape() { presentation.duration = 0 }`. (A component function cannot add an `on run` handler to your screen itself.)

**Dönüş:** `bool`

### `tabs`

```uw
fn tabs(c: list, selected: number, l0: text, l1: text, l2: text) -> ui
```

A row of up to three menu-styled game-button tabs in cursor `c`, attached at `(c[0], c[1])` across width `c[2]` with the game-button dx compensated, then the cursor advances one row. Pass the tab labels as `l0..l2` and `""` for unused slots (one to three tabs; three text parameters keep the call inside the compiler's text-register budget); `selected` (0-based) gets a gold `title_color` underline panel (`tab_highlight_w` wide, `tab_underline` high just below the row). The buttons are remembered for `tab_clicked(o)`; the returned part is the underline panel. In `on event_state_change(o)` read the clicked tab index with `let tab = ui.tab_clicked(o)` (0..2, or -1 for anything else) and rebuild the screen for the new tab (set the tab variable and close/reopen the screen, or change the content in place).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `c` | `list` | — |
| `selected` | `number` | — |
| `l0` | `text` | — |
| `l1` | `text` | — |
| `l2` | `text` | — |

**Dönüş:** `ui`

### `tab_clicked`

```uw
fn tab_clicked(o: ui) -> number
```

The tab index (0..2) of overlay `o` created by the most recent `tabs`, or -1 when `o` is not one of its tab buttons. Use in `on event_state_change(o)`: `let idx = ui.tab_clicked(o)`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `o` | `ui` | — |

**Dönüş:** `number`

### `confirm`

```uw
fn confirm(text: text, x: number = 0.30, y: number = 0.22, w: number = 0.40, h: number = 0.16) -> ui
```

A confirmation prompt drawn as a top layer inside the current presentation (single presentation rule: never a second screen): a dark `panel_color` panel at `(x, y)` of size `w` by `h` (defaults 0.30, 0.22, 0.40, 0.16), alpha `panel_alpha`, the message `text` at `(x + 0.02, y + h - 0.05)` in `text_color`, the button `"Evet"` at `(x + 0.04, y + 0.02)` and `"Hayir"` at `(x + w - 0.12, y + 0.02)` (dx 0), both in `text_color`. Returns the backdrop panel and remembers the two buttons for `confirm_answer(o)`: in `on event_state_change(o)` write `let answer = ui.confirm_answer(o)` — 1 for Evet, 0 for Hayir, -1 for any other widget — then run the confirmed action. Call it after the screen's own parts so it draws on top; close with `presentation.duration = 0` after answering.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `text` | `text` | — |
| `x` | `number` | `0.30` |
| `y` | `number` | `0.22` |
| `w` | `number` | `0.40` |
| `h` | `number` | `0.16` |

**Dönüş:** `ui`

### `confirm_answer`

```uw
fn confirm_answer(o: ui) -> number
```

The answer of the most recent `confirm` for overlay `o`: 1 when `o` is its "Evet" button, 0 when it is its "Hayir" button, -1 for every other widget. Use in `on event_state_change(o)`: `let answer = ui.confirm_answer(o)`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `o` | `ui` | — |

**Dönüş:** `number`

### `leave_to`

```uw
fn leave_to(next: menu)
```

Leaves a screen for a game menu `next`: closes the current presentation (`presentation.duration = 0`) and jumps to `next` (`next.jump()`, the kit's `jump_to_menu`, as a normal option consequence does). Call it from a screen's handler; the screen closes and the menu opens. For the map use `leave_to_map(transition_menu)` with the transition menu pattern; for a plain menu write `ui.leave_to(my_menu)`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `next` | `menu` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `leave_to_map`

```uw
fn leave_to_map(transition_menu: menu)
```

Leaves a screen for the campaign map through the standard transition-menu pattern (11B, UI_KALIBRASYON §3): closes the current presentation and jumps to `transition_menu`, an ordinary UW menu whose `on enter` calls `screen.map()` — in a mod, declare `menu uw_std_to_map { text = "..." on enter { screen.map() } }` (or paste the same menu in a feature) and call `ui.leave_to_map(uw_std_to_map)`. `screen.map()` directly inside a screen does not reach the map (11A); the jump to a menu that changes screen on enter does. The menu takes `next` as a parameter because a top-level menu declared in std/ui.uw would enter every build even when unused (only std functions are dropped when uncalled).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `transition_menu` | `menu` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `hud_resume`

```uw
fn hud_resume(hud: presentation)
```

Rebuilds a persistent HUD screen after a full-screen screen closes: call it from the feature that owns the HUD when its screen closes (e.g. right after `presentation.duration = 0` in the screen's close handler, or guarded in `every frame`), passing the HUD screen's `presentation` handle. If the HUD is not the active presentation it starts it again (`hud.start()`), rebuilding its `on load` overlays; if it is already up nothing happens. (The compiler no longer builds a hidden `prsnt_uw_hud`: each screen is its own presentation, so the HUD is named by the caller, like `keep_alive(hud)`.)

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `hud` | `presentation` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `menu_pages`

```uw
fn menu_pages(total: number, per_page: number = 14) -> number
```

Number of pages needed for `total` menu entries at `per_page` entries per page (default 14, leaving two of the engine's 16 visible options for "DEVAMI" and a back/close option): at least 1; `math.ceil(total / per_page)`. A menu shows at most 16 options (KNOWLEDGE; compiler warns in L17), so long menus split pages and link them with a `DEVAMI` option jumping to the next page's menu, as the example in docs/std/ui.md shows.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `total` | `number` | — |
| `per_page` | `number` | `14` |

**Dönüş:** `number`

### `menu_page_start`

```uw
fn menu_page_start(page: number, per_page: number = 14) -> number
```

First entry index (0-based) shown on `page` (0-based) when each page holds `per_page` entries (default 14): `page * per_page`, with negative pages clamped to page 0. Pairs with `menu_pages(total, per_page)` for "page N of M" titles and paged option conditions.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `page` | `number` | — |
| `per_page` | `number` | `14` |

**Dönüş:** `number`

## Değişkenler

| Değişken | Kaynak | Açıklama |
|---|---|---|
| `screen_w` | `const screen_w = 1` | Screen width in screen units: x runs 0..screen_w. |
| `screen_h` | `const screen_h = 0.75` | Screen height in screen units: y runs 0..screen_h and 0 is the bottom edge. |
| `px_aspect` | `const px_aspect = 0.75` | Pixel aspect on the 16:9 measurement screen: a square on screen satisfies `w = h * px_aspect`. |
| `text_color` | `const text_color = #FFFFFF` | Default text colour written by the text helpers: light, so labels read on dark panels (O1). |
| `ui_dx_slider` | `const ui_dx_slider = 0.125` | Engine dx of create_slider_overlay and create_progress_overlay: compensated left edge is x + this. |
| `ui_dx_text_box` | `const ui_dx_text_box = 0.144` | Engine dx of create_text_box_overlay. |
| `ui_dx_combo_button` | `const ui_dx_combo_button = 0.109` | Engine dx of create_combo_button_overlay. |
| `ui_dx_combo_label` | `const ui_dx_combo_label = 0.164` | Engine dx of create_combo_label_overlay. |
| `ui_dx_game_button` | `const ui_dx_game_button = 0.074` | Engine dx of create_game_button_overlay. |
| `ui_w1_slider` | `const ui_w1_slider = 0.262` | Width of a slider at size = 1, in screen units. |
| `ui_w1_text_box` | `const ui_w1_text_box = 0.285` | Width of a text box at size = 1, in screen units. |
| `ui_w1_combo_button` | `const ui_w1_combo_button = 0.25` | Width of a combo button at size = 1, in screen units. |
| `ui_w1_combo_label` | `const ui_w1_combo_label = 0.316` | Width of a combo label at size = 1, in screen units (arrows included). |
| `ui_w1_checkbox` | `const ui_w1_checkbox = 0.018` | Width of a check box at size = 1, in screen units (O8, ~18 units). |
| `ui_h1_checkbox` | `const ui_h1_checkbox = 0.025` | Height of a check box at size = 1, in screen units (O8, ~25 units). |
| `ui_w1_listbox` | `const ui_w1_listbox = 0.226` | Width of a list box at size = 1, in screen units. |
| `ui_h1_listbox` | `const ui_h1_listbox = 0.087` | Height of a list box at size = 1, in screen units. |
| `row_h` | `const row_h = 0.04` | Height of one row in screen units: the default step of a column cursor and the pitch of list rows and grid cells. |
| `gap` | `const gap = 0.01` | Default horizontal gap between parts in screen units (slider track and value, grid cells). |
| `text_size` | `const text_size = 1` | Default text scale of `label` and the other text helpers. |
| `title_size` | `const title_size = 1.25` | Text scale of `title`: a heading is slightly larger than body text. |
| `note_size` | `const note_size = 0.85` | Text scale of `note`: small secondary text. |
| `title_color` | `const title_color = #E8D9A0` | Colour of `title` and the selected-tab underline: the gold Native headers use. |
| `note_color` | `const note_color = #B8B0A0` | Colour of `note`: muted light grey that still reads on the dark panel. |
| `panel_color` | `const panel_color = #141923` | Dark backdrop colour of `window` and `confirm` panels (Native-style charcoal). |
| `panel_alpha` | `const panel_alpha = 235` | Alpha (0..255) of the `window` and `confirm` backdrop: mostly opaque, faintly see-through. |
| `value_w` | `const value_w = 0.07` | Width reserved at the right of a `slider_row` for its live value text, in screen units. |
| `tab_underline` | `const tab_underline = 0.004` | Height of the selected-tab underline drawn by `tabs`, in screen units. |
| `tab_highlight_w` | `const tab_highlight_w = 0.06` | Width of the highlight panel drawn under the active tab, in screen units. |
| `window_close` | `var window_close: ui` | Close button of the most recent `window`, compared by `closed(o)`. Zero until a window is built. |
| `tab_0` | `var tab_0: ui` | First tab button created by the most recent `tabs`, compared by `tab_clicked(o)`. |
| `tab_1` | `var tab_1: ui` | Second tab button created by the most recent `tabs`, compared by `tab_clicked(o)`. |
| `tab_2` | `var tab_2: ui` | Third tab button created by the most recent `tabs`, compared by `tab_clicked(o)`. |
| `confirm_yes` | `var confirm_yes: ui` | "Yes" button of the most recent `confirm`, compared by `confirm_answer(o)`. |
| `confirm_no` | `var confirm_no: ui` | "No" button of the most recent `confirm`, compared by `confirm_answer(o)`. |

## Ek notlar

_Bir bildirimin hemen üstünde yer almayan serbest yorumlar; kaynak sırasıyla ve kaynaktaki satır düzeniyle._

### Satır 29

```text
Calibration constants: the single source of the measured overlay shifts and size-1 widths
(UI_KALIBRASYON §2, measured 2026-12-19 with Warband 1.174). Tools and the simulator read them from here.
```

### Satır 200

```text
Screen components built only from the parts above (`panel`) and the kit's own overlay makers (`ui.text`,
`ui.check_box`): `table_row` (one row of a table), `checkbox` (a tick box with its label) and
`slider_at` (a track and knob showing a fraction). The raw `listbox_at`/`listbox_wh` overlays stay as
placed primitives (their items are invisible in Warband 1.174, O15); the `list_view` component in the
U05 section at the end of this file is a scrollable text container with clickable `list_row` children,
not a listbox. Settings rows are `settings_toggle`, `settings_slider`, `settings_stepper` and
`settings_action` below; the U05 section adds `label`, `title`, `note`, `slider_row`, `number`, `entry`, `choice`, `dropdown`.
```

### Satır 274

```text
SAL-D10 — the table and settings rows completed on the primitives above (`table_row`, `checkbox`,
`slider_at`, `panel`, `button_at` and the kit's inline overlay makers). A table is still rows the
caller loops with `table_row` (no helper here claims scrolling or a list box it cannot prove), and a
settings screen is still label-left rows: `w` is the label column's width, so every control lands in
one aligned column at `x + w` however long the labels are. Each row returns the part the caller must
compare in `on event_state_change(o)` (or refresh in `on run`), exactly like `checkbox` returns its
box. Labels and button texts are created inline (`ui.text` / `ui.button`), never through a script
call, for the string-register reason `table_row` documents.
```

### Satır 382

```text
SAL-C06 — the full presentation overlay list: a placed helper for every kit overlay creation op, on
the `text_at`/`button_at` pattern above. Every kit name used here is the easy name of
`kit-meta/easy/ops.json` (rule `ui.*`, `presentation.*`, `game.*`); nothing is invented. Merge note:
SAL-D09 and SAL-D10 also append to this file — this section stays distinct and append-only, and the
integrator concatenates the three sections at EOF (golden `script_origins` line numbers then shift,
so the goldens are re-blessed at integration, not here).

Creation ops and their placed helper (already placed above: `panel` = `create_mesh_overlay` on the
white plane, `text_at` = `create_text_overlay`, `button_at` = `create_button_overlay`, `checkbox` =
`create_check_box_overlay`, `slider_at` = the display-only track/knob pair):
  create_mesh_overlay                       -> mesh_at
  create_image_button_overlay               -> image_button_at
  create_slider_overlay                     -> interactive_slider_at (the kit slider that drags;
                                               `slider_at` above never reads a drag, by design)
  create_progress_overlay                   -> progress_at
  create_combo_button_overlay               -> combo_button_at
  create_combo_label_overlay                -> combo_label_at
  create_text_box_overlay                   -> text_box_at        (entry: typed text, `trigger.text`)
  create_simple_text_box_overlay            -> simple_text_box_at (entry: typed text, `trigger.text`)
  create_number_box_overlay                 -> number_box_at      (entry: a number in bounds)
  create_listbox_overlay                    -> listbox_at         (raw list box; items by `add_item`)
  create_game_button_overlay                -> game_button_at
  create_in_game_button_overlay             -> in_game_button_at
  create_mesh_overlay_with_item_id          -> mesh_with_item_at
  create_mesh_overlay_with_tableau_material -> mesh_tableau_at
  create_image_button_overlay_with_tableau_material -> image_button_tableau_at
The scrollable part is no creation op: `ui.text("", text.flag.scrollable)` plus `size`/`area_size`
(see `scrollable_at`); children created while `game.container_overlay` names it attach inside it.
The width forms (`slider_w`, `text_box_w`, `combo_w`, `listbox_wh`, `checkbox_s`) are below the
`*_at` helpers.

The rest of the overlay/presentation group needs no helper: they are direct words on the returned
part, like `color`/`alpha`/`show` above — `text`, `size`, `position` (also read back), `val`,
`display`, `hilight_color`, `hilight_alpha`, `boundaries(min, max)`, `area_size`, `mesh_rotation`,
`material`, `additional_render_height`, `tooltip`, `container_overlay`, and the methods
`add_item(label)`, `obtain_focus()` (text boxes), `animate_to_color/alpha/highlight_color/
highlight_alpha/size/position(ms, …)`; plus `presentation.start/start_background/duration`,
`game.is_presentation_active(...)` (see `keep_alive`) and `ui.show_object_details(0|1)`. A changed
widget value arrives in `on event_state_change(o)` as `trigger.param_2` (typed text as
`trigger.text`). What this section deliberately does not build: a `list_view` component (SAL-D09
decides its semantics) and the tableau *drawing* ops (`cursor.*`), which are not overlay creations.
```

### Satır 664

```text
U05 — components, layout and screen patterns (STD_UI_TASARIM §3–§5).

Naming note: three component names of the design table would collide with the kit's own easy
overlay words (`ui.button`, `ui.game_button`, `ui.slider`) and hide the direct engine words
inside `ui.` (a std function named `button` shadows `ui.button` for every project). The text
button component is therefore `text_button`, the game-button component `menu_button`, and the
slider-with-value component `slider_row`; the kit words stay directly callable.

Cursor layout (§4): UW tuples cannot be passed to functions or returned as a mutable value,
and a `class` cursor would allocate saved-game slots in every project that ever loads std.ui.
The cursor is therefore an ordinary caller-declared `list[8] of number`: declare it in a screen
(`let c: list[8] of number`) and start it with `ui.column(c, x, y_top, w)`. Each component call
takes the cursor, places itself at `(c[0], c[1])`, and calls `ui.advance(c)` to move one row
down (`c[1] -= c[3]`). Overflow below `y = 0.02` prints a warning through `display.message`
(`std.debug` has no `warn` helper yet). Layout fields: 0 = x, 1 = current row y, 2 = width,
3 = row step.
```

### Satır 1184

```text
--- Example: a short copy of Native's settings screen with std.ui ---

Native's options screen: a dark window with a gold title and a bottom-right "Kapat" button,
Esc to close, tabs across the top, label-left rows and controls in one column. Declare the
state the handlers share (`settings_tab`, `volume`, `sound_on` ...) at feature level; the
screen rebuilds itself when a tab changes, and the slider value text is refreshed live.

screen settings {
    on load {
        let c: list[8] of number          // the layout cursor (list[8] of number)
        let (frame, head, close) = ui.window("Ayarlar")
        ui.column(c, 0.20, 0.56, 0.58)     // x, first row y, width; rows step row_h (0.04) down
        let tab_mark = ui.tabs(c, settings_tab, "Oyun", "Video", "Ses")
        if settings_tab == 0 {             // Oyun
            ui.title(c, "Oyun ayarları")
            ui.label(c, "Zorluk")
            difficulty_spinner = ui.choice(c, difficulty)
            difficulty_spinner.add_item("Kolay")
            difficulty_spinner.add_item("Normal")
            difficulty_spinner.add_item("Zor")
            ui.label(c, "Savaş büyüklüğü")
            battle_size_box = ui.number(c, battle_size, 20, 300)
            ui.label(c, "Oyuncu adı")
            name_box = ui.entry(c, player_name)
        }
        if settings_tab == 1 {             // Video
            ui.title(c, "Görüntü")
            ui.label(c, "Parlaklık")
            let (bright_slider, bright_text) = ui.slider_row(c, brightness)
            ui.note(c, "Değişiklikler uygulanırken yeniden çizilir.")
        }
        if settings_tab == 2 {             // Ses
            ui.title(c, "Ses")
            sound_box = ui.checkbox(c[0], c[1], "Ses açık", sound_on)
            ui.advance(c)
            ui.label(c, "Müzik sesi")
            let (volume_slider, volume_text) = ui.slider_row(c, volume)
            music_hint = ui.tip(volume_text, "Müzik ses seviyesi (0-100)")
        }
        let apply = ui.text_button(c, "Uygula")
        let reset = ui.menu_button(c, "Sıfırla")
    }
    on event_state_change(o) {
        if ui.closed(o) {
            presentation.duration = 0
        }
        let tab = ui.tab_clicked(o)
        if tab >= 0 {
            settings_tab = tab
            presentation.duration = 0
            settings.start()               // rebuild the screen for the new tab
        }
        if o == volume_slider {
            volume = trigger.param_2
            ui.slider_live(volume_text)    // live value text beside the track
        }
        if o == sound_box {
            sound_on = trigger.param_2
        }
    }
    on run {
        if ui.window_escape() {            // Esc closes the window, like "Kapat"
            presentation.duration = 0
        }
    }
}

Menu pattern (≤16 options per menu; page long lists with "DEVAMI"):

let pages = ui.menu_pages(30)              // 30 entries / 14 per page = 3 pages
menu uw_std_to_map {                       // ordinary UW transition menu for leave_to_map
    text = "Haritaya dönülüyor."
    on enter { screen.map() }
}
menu long_page_1 {
    text = "Seçenekler (1 / {pages})"
    option a "Seçenek 1" { display.message("1") }
    // ... up to 14 entries ...
    option more "DEVAMI" { long_page_2.jump() }
}
menu long_page_2 {
    text = "Seçenekler (2 / {pages})"
    // ... the next 14 entries (the last page has the remainder) ...
    option back "Geri" { long_page_1.jump() }
}
From a screen: ui.leave_to_map(uw_std_to_map) to reach the map through that transition menu,
ui.leave_to(my_menu) to open any other menu, and ui.hud_resume(hud) after closing a
full-screen screen so the persistent HUD screen is restarted.
```
