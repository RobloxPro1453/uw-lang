# `std.ui`

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/ui.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`. İndeks: [std.* başvurusu](README.md).

std/ui.uw — the standard UI helpers, written in UW like any feature file (no compiler word). Every project gets them; a helper nobody calls is left out of the build. A project file `features/ui.uw` replaces this one. Screen units: x 0..1 across, y 0..0.75 up.

Kaynak dosya: `crates/uw_core/std/ui.uw` · Fonksiyon: 45 · Sınıf: 0 · Değişken: 0

## Fonksiyonlar

### `panel`

```uw
fn panel(x1, y1, x2, y2): ui
```

A plain rectangle from corner (x1, y1) to corner (x2, y2), white until you colour it (`p.color = #202020`). It is the kit's white plane mesh, which covers 1/50 of a screen unit at size 1 (the size Native's HUD uses).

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

Anchor positions (`lower/ui.rs` `ui_position`): `w`/`h` are the part's size in screen units, the margin is 0.02 (20 of 1000) from every edge. A position is written as a pair, so unpack the anchor first: `let (x, y) = ui.top_right(w, h)` then `p.position = (x, y)`.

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

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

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

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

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

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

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

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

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

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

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

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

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

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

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

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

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

A bar's label, 0.004 (4 units) above the bar (`lower/ui.rs` `LABEL_GAP`), empty until you set its text: `lbl.text = "Stamina: {player.stamina}"` in `on load`, and again in `on run` while the value changes — the HUD label's per-frame refresh, written where the label is used.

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

A text overlay at `(x, y)` (`lower/ui.rs` `text_part`, load half); colour, alpha, size and display are ordinary overlay words on the returned part (`t.color = #FFFFFF`, `t.size = (1.5, 1.5)` for `150%`), and a label with values is refreshed as `t.text = "…"` where it is used, in `on run`.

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

A button overlay at `(x, y)`: the kit's `ui.button` placed. (The `ui.button name { … }` HUD item is not lowered by the compiler; this is the screen spelling of it.)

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

One row of a table at `(x, y)`: three text parts, the second column `w1` screen units right of the first and the third `w2` right of the second (the third runs on as far as its text does). A header row is just a row (`ui.table_row(x, y, w1, w2, "Name", "Count", "Note")`); data rows are a loop that steps `y` down per row — 0.033 is the roster screen's step, 0.05 the ranking screen's. Returns the three parts (`let (name, count, note) = ui.table_row(…)`) so a caller that refreshes a row keeps them, exactly as the ranking screen keeps its row texts in a `list of ui`. Pass `""` for a column a row does not use. Nothing scrolls: the caller creates as many rows as fit, which is the same honesty as the loops this replaces. The columns are made with `ui.text` and a position, not `text_at`: a script call between columns would reuse the string register holding the next column's text (and the compiler refuses to read it after such a call), while the kit's overlay creation is inline, so each text parameter is still alive when it is used.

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

A tick box at `(x, y)` with its label text just right of it: the kit's own check-box overlay (`create_check_box_overlay` with `mesh.checkbox_off`/`mesh.checkbox_on`, the pair the kit's admin panel uses), its label 0.023 right of the box (the kit puts the box at 7 and its label at 30 of 1000). `checked` sets the starting tick (`overlay_set_val` 1 or 0). Returns the box only — the label is load-time text, created in place — so the caller keeps the box to compare in `on event_state_change(o) { if o == box { … } }`, where the changed value arrives as `trigger.param_2` (the widget gallery's pattern). Colour, alpha and display stay ordinary overlay words on the box.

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

A slider's display half at `(x, y)`: a track `w` screen units wide and 0.01 high with a knob 0.01 wide and 0.02 high sitting on it at `value01` of the way along (the fraction is clamped to 0..1 by `math.clamp`, so the knob never leaves the track). Both parts are `panel`s, coloured by the caller (`track.color = #000000`, `knob.color = #FFFFFF`); returns `(track, knob)` like `bar` returns its pair. To move the knob later, set its position again: its left edge is `x + value01 * (w - 0.01)`. This is display only — it never reads a drag. It is named `slider_at`, not `slider`, because the kit's interactive slider overlay already answers to `ui.slider(min, max)` (its changed value arrives as `trigger.param_2`, like the tick box above); a settings screen that wants dragging uses that one, and one whose −/+ buttons step a value uses this track with `button_at` keys beside it.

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

A table header at `(x, y)`: a `table_row` whose three texts are coloured `color` (the header gold of the ranking screen, `#E8D9A0`, is the caller's to pass). Returns the three parts like `table_row`.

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

One settings row with a tick box: the label at `(x, y)`, the box in the control column at `x + w` (compare `checkbox`, whose label sits right of its box — here every row's control aligns instead). `checked` sets the starting tick; returns the box, whose changed value arrives as `trigger.param_2`.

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

One settings row with a slider: the label at `(x, y)`, a `slider_at` track `slider_w` wide in the control column at `x + w`, its knob at `value01` of the way along. Returns `(track, knob)` like `slider_at`; colour both yourself, and move the knob later with `slider_move` below.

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

One settings row with a stepper: the label at `(x, y)`, then in the control column a `"-"` button at `x + w`, the value text 0.03 right of it and a `"+"` button 0.09 right of the column (the gaps the slider-and-`+` screen already used; a value longer than about six figures reaches the plus button, so keep the formatted value short). The two glyphs are part of the row, not parameters: a call carrying the label, the value and both glyphs as texts would pass four texts at once, over the compiler's five-text limit once the value's own interpolation counts. Returns `(value, minus, plus)`: keep the value text to refresh it (`v.text = "{level}"` in the button handler) and compare the buttons in `on event_state_change(o)`.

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

One settings row with an action button: the label at `(x, y)`, a `button_at` in the control column at `x + w`. Returns the button, to compare in `on event_state_change(o)` like any other button.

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

A mesh overlay at `(x, y)`: the kit's `ui.mesh(m)` placed. For a plain coloured rectangle use `panel` instead (it sizes the white plane for you); this keeps the mesh's own size.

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

An image button at `(x, y)`: `normal` mesh unpressed, `pressed` mesh down (the kit's `create_image_button_overlay`). Colour/highlight stay direct words (`o.color = …`, `o.hilight_color = …`); compare it in `on event_state_change(o)` like any button.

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

The kit's interactive slider at `(x, y)`, bounds `min`..`max`: it drags, and its changed value arrives as `trigger.param_2` (like the tick box). Named `interactive_slider_at` because `slider_at` above is the display-only track/knob pair. Redraw its bounds any time with `o.boundaries(min, max)`.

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

A progress overlay at `(x, y)`, bounds `min`..`max`: set `o.val` to fill it (0..`max` in the widget gallery). It shows only — it never reports a drag.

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

A combo button at `(x, y)`: pairs with `combo_label_at`. Add its entries with `o.add_item("…")` (the kit's `overlay_add_item`, made for combo boxes); the chosen index arrives as `trigger.param_2`.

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

A combo label at `(x, y)`: the label half of a combo. Same `add_item` entries and `trigger.param_2` index as `combo_button_at`; the two are usually placed side by side and read in one handler.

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

A text entry box at `(x, y)`: the kit's `create_text_box_overlay`. Seed it with `o.text = "…"` and call `o.obtain_focus()` to take the keyboard; the typed text arrives as `trigger.text`.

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

A simple text entry box at `(x, y)`: the kit's `create_simple_text_box_overlay`, the plainer of the two entry boxes. Same seeding (`o.text = "…"`) and `trigger.text` arrival as `text_box_at`.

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

A number entry box at `(x, y)` bounded `min`..`max`: seed it with `o.val`, and the entered number arrives as `trigger.param_2`.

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

A list box at `(x, y)`: the kit's raw `create_listbox_overlay`, created exactly as Native creates it (string `" "`, flags 0 — the widget gallery's shape). Add rows with `o.add_item("…")`, size it with `o.size = (w, h)`, and the chosen row index arrives as `trigger.param_2`. This is only the placed primitive: a scrolling `list_view` component is SAL-D09's decision, not claimed here.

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

A game button at `(x, y)`: the kit's menu-styled `create_game_button_overlay` with `label`. The kit's optional text-flags third argument is left to the direct word (`ui.game_button(label, flags)`, see the widget gallery); compare the part in `on event_state_change(o)` like any button.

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

An in-game button at `(x, y)`: the kit's `create_in_game_button_overlay` with `label` (the button the widget gallery closes with). Same optional-flags note as `game_button_at`.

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

A mesh showing an item at `(x, y)`: the kit's `create_mesh_overlay_with_item_id(it)`. Size it with `o.size` like any mesh part.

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

A tableau-material mesh at `(x, y)`: the kit's `create_mesh_overlay_with_tableau_material(m, material, value)` — `value` is handed to the tableau material (a troop for a portrait material). Pass `m` as `-1` for no backing mesh, as the portrait screens do.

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

An image button drawn by a tableau material at `(x, y)`: the kit's `create_image_button_overlay_with_tableau_material(m, material, value)` (one mesh only — the kit gives this creation no pressed-state mesh; `-1` lets the kit make its default, as above).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `m` | — | — |
| `material` | — | — |
| `value` | — | — |
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

### `scrollable_at`

```uw
fn scrollable_at(x, y, w, h): ui
```

A scrollable text area at `(x, y)` of size `(w, h)` screen units: the kit's scrollable text part (`ui.text` with `text.flag.scrollable`) with `size` and `area_size` set to the same `(w, h)`, the widget gallery's container. To fill it: name it with `game.container_overlay = area`, create the child parts at container-relative positions, then reset `game.container_overlay = none`. Children can also be re-homed later with the direct word `child.container_overlay = area`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |
| `w` | — | — |
| `h` | — | — |

**Dönüş:** `ui`

### `list_view`

```uw
fn list_view(x, y): ui
```

SAL-D09 — `list_view`: the kit's list box as a choice component, on the only Native screen that proves it — the battle order panel (`Module_system 1.171/module_presentations.py`). The helpers above deliberately had no list view (wave 9): "no built screen proves their size or selection value yet". The battle panel proves both, four times over (`$g_presentation_obj_battle_10` .. `_13`, lines 10224-10335): created as `(create_listbox_overlay, …, "str_space", 0)`, rows added with `overlay_add_item`, sized `(600, 600)`, placed, alpha `0x60`, and given the current choice with `overlay_set_val`. Its event branch (lines 11103-11140) reads the pick back as `:value` — 0 is the first row added, 3 the fourth. `kit-meta/anlam/islemler/ops-02.json` rates `create_listbox_overlay` high-confidence with exactly these three parameters (the header's one-parameter doc omits the string and flags every Native call passes), and the widget gallery (`examples/probes/ui_probe`, G2.4) spells the same creation in UW and kit-builds it clean.

What is proven, and what this helper does with it: `list_view` is the creation half of that sequence — the list box created with a space string and flags 0 (the gallery's shape), sized `(0.6, 0.6)` and placed at `(x, y)`. The size is the battle panel's `(600, 600)` for every one of its boxes, two-row and four-row alike: a scale pair like a text part's, not the box's width and height in screen units (no Native line sets a row height or a box extent, so none is claimed here; `o.size = (…)` after the call stays a direct word if a screen wants another scale). The rest of the sequence is the caller's, in Native's order: `lv.add_item("…")` per row, then `lv.val = chosen` (0-based, in add order), and the pick arrives in `on event_state_change(o)` as `trigger.param_2` when `o == lv` — the battle panel's `:value`. Colour it yourself; the battle panel's alpha is `0x60`, i.e. `lv.alpha = 96` for its look.

What this is not: a scrolling list. Long lists in the mods are a scrollable text region (`scrollable_at` above, SAL-C06) with hand-kept rows — a different widget with its own container rules. `list_view` claims only the short fixed-choice box Native itself uses, and `listbox_at` (SAL-C06) remains the plain placed primitive under it.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | — | — |
| `y` | — | — |

**Dönüş:** `ui`

## Ek notlar

_Bir bildirimin hemen üstünde yer almayan serbest yorumlar; kaynak sırasıyla ve kaynaktaki satır düzeniyle._

### Satır 129

```text
Screen components built only from the parts above (`panel`) and the kit's own overlay makers (`ui.text`,
`ui.check_box`): `table_row` (one row of a table), `checkbox` (a tick box with its label) and
`slider_at` (a track and knob showing a fraction). There is deliberately no list view here: the kit
does have a list-box overlay and a scrollable text part, but no built screen proves their size or
selection value yet, and a standard helper must not claim scrolling it cannot show — a caller who
needs rows loops `table_row` (the roster/ranking pattern) and keeps the row count on the screen
himself. There is also no settings row: a settings line is a `checkbox` or `slider_at` plus a
`button_at` written where it is used, and a helper returning those three parts would fix the spacing
callers actually tune per screen.
```

### Satır 197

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

### Satır 294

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
