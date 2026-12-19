# `std.time`

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/time.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`. İndeks: [std.* başvurusu](README.md).

std/time.uw — the game's clocks, written in UW like any library file (no compiler word). Every project may call them (`time.now_hours()`, `time.hours_left(deadline)`); one nobody calls is left out of the build. Everything here is only the kit's own time operations (`store_current_hours`, `store_time_of_day`, `store_current_day`, the mission timers) plus plain arithmetic on the values they return: no threshold is invented (there is deliberately no `is_night` — sunset is the modder's own `is_between_hours(20, 6)`), and no clock is kept here, so a value means the same wherever it is read.

Kaynak dosya: `crates/uw_core/std/time.uw` · Fonksiyon: 21 · Sınıf: 1 · Değişken: 0

## Fonksiyonlar

### `now_hours`

```uw
fn now_hours() -> number
```

The game's hour clock right now, in total hours: the raw `store_current_hours` counter, raised to `store_time_of_day` while the raw counter is still behind at the start of a new game (which begins at 6 in the morning with the counter reading 0). This is the same clock `wait`/`after` in the language measure. Keep one as a mark (`let start = time.now_hours()`) and ask `hours_since` / `hours_left` / `has_passed` about it later.

**Dönüş:** `number`

### `hour_of_day`

```uw
fn hour_of_day() -> number
```

The hour inside the current day, 0..24 (`store_time_of_day`): 18.5 is half past six in the evening. This is an hour of the day, NOT a day number: "7" here is 07:00 in the morning, never "day 7".

**Dönüş:** `number`

### `current_day`

```uw
fn current_day() -> number
```

The game's own day counter (`store_current_day`): a count of whole days, not hours - the number Warband shows as "You are at day ..." and Native adds 30 to for a 30-day contract. `hour_of_day()` is the hour within one day (0..24), never a day number.

**Dönüş:** `number`

### `hours_since`

```uw
fn hours_since(mark: number) -> number
```

Hours from `mark` (a `now_hours` taken earlier) until now; negative while `mark` is still ahead.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `mark` | `number` | — |

**Dönüş:** `number`

### `hours_left`

```uw
fn hours_left(deadline: number) -> number
```

Hours from now until `deadline` (a `now_hours`); negative once the deadline has passed.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `deadline` | `number` | — |

**Dönüş:** `number`

### `has_passed`

```uw
fn has_passed(deadline: number) -> bool
```

Whether `deadline` (a `now_hours`) has been reached.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `deadline` | `number` | — |

**Dönüş:** `bool`

### `hours_until_hour`

```uw
fn hours_until_hour(target: number) -> number
```

Hours from now until the clock next reaches `target` (an hour of the day, 0..24; 24 is the day's end): 0 when it is that hour already, a full turn less a moment when `target` has just gone by.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `target` | `number` | — |

**Dönüş:** `number`

### `is_between_hours`

```uw
fn is_between_hours(start: number, end: number) -> bool
```

Whether the hour of the day is in `start`..`end` (start included, end not). When `end` is the smaller the span wraps midnight (`is_between_hours(20, 6)` is the night hours); `start == end` is empty, never true — a whole day is `start < end` with the ends a day apart, which the hours of a day cannot say.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `start` | `number` | — |
| `end` | `number` | — |

**Dönüş:** `bool`

### `mission_ms`

```uw
fn mission_ms() -> number
```

Milliseconds on mission timer A: since the mission began, or since `reset_mission_timer`.

**Dönüş:** `number`

### `mission_seconds`

```uw
fn mission_seconds() -> number
```

Whole seconds on mission timer A (the kit's seconds form of the same watch as `mission_ms`).

**Dönüş:** `number`

### `reset_mission_timer`

```uw
fn reset_mission_timer()
```

Start timer A again from zero.

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `mission_passed_ms`

```uw
fn mission_passed_ms(limit: number) -> bool
```

Whether timer A has counted at least `limit` milliseconds.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `limit` | `number` | — |

**Dönüş:** `bool`

### `mission_b_ms`

```uw
fn mission_b_ms() -> number
```

Milliseconds on mission timer B, the second watch (same counting as `mission_ms`, its own zero).

**Dönüş:** `number`

### `reset_mission_timer_b`

```uw
fn reset_mission_timer_b()
```

Start timer B again from zero.

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `mission_b_seconds`

```uw
fn mission_b_seconds() -> number
```

Whole seconds on mission timer B.

**Dönüş:** `number`

### `mission_b_passed_ms`

```uw
fn mission_b_passed_ms(limit: number) -> bool
```

Whether timer B has counted at least `limit` milliseconds.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `limit` | `number` | — |

**Dönüş:** `bool`

### `deadline_hours`

```uw
fn deadline_hours(hours: number) -> number
```

A future `now_hours` mark `hours` from right now (use with `has_passed` / `hours_left`).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `hours` | `number` | — |

**Dönüş:** `number`

### `deadline_days`

```uw
fn deadline_days(days: number) -> number
```

A future `now_hours` mark `days` (24-hour spans) from right now.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `days` | `number` | — |

**Dönüş:** `number`

### `progress`

```uw
fn progress(start: number, deadline: number) -> number
```

Clamped 0..1 progress from `start` toward `deadline` on the game hour clock. Returns 1 when `deadline <= start` or the deadline has already passed, and 0 before `start`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `start` | `number` | — |
| `deadline` | `number` | — |

**Dönüş:** `number`

### `cooldown_ready`

```uw
fn cooldown_ready(last_mark: number, span_hours: number) -> bool
```

Stateless cooldown check on the game hour clock: true when at least `span_hours` have elapsed since `last_mark` (a `now_hours()` snapshot).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `last_mark` | `number` | — |
| `span_hours` | `number` | — |

**Dönüş:** `bool`

### `cooldown`

```uw
fn cooldown(hours: number) -> Timer
```

Allocates a `Timer` and immediately arms it for `hours` game hours (ROADMAP K3). Returns `none` if all 32 `Timer` slots are currently occupied.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `hours` | `number` | — |

**Dönüş:** `Timer`

## Sınıflar

### `Timer`

```uw
class Timer max 32
```

Persistent multi-instance game-hour timer (ROADMAP K3, pure UW class over uwstore). Survives save/load automatically; up to 32 concurrent timers can live at once.

**Alanlar**

| Alan | Değer | Açıklama |
|---|---|---|
| `start_hour` | `0` | `now_hours()` snapshot taken when the timer was last started. |
| `duration_hours` | `0` | Length of the timer's run in game hours (`start_days` stores days * 24). |
| `active` | `0` | 1 while the timer is running, 0 after `stop` or before the first start. |

**Yöntemler**

#### `start_hours`

```uw
fn start_hours(self, hours: number)
```

Starts (or restarts) the timer for `hours` game hours from right now.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |
| `hours` | `number` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

#### `start_days`

```uw
fn start_days(self, days: number)
```

Starts (or restarts) the timer for `days` game days (24-hour spans) from right now.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |
| `days` | `number` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

#### `stop`

```uw
fn stop(self)
```

Stops the timer without freeing its slot.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

#### `elapsed_hours`

```uw
fn elapsed_hours(self) -> number
```

Hours elapsed since `start_hours`/`start_days`, or 0 when stopped.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |

**Dönüş:** `number`

#### `remaining_hours`

```uw
fn remaining_hours(self) -> number
```

Hours remaining until the timer finishes (0 once done or stopped).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |

**Dönüş:** `number`

#### `is_done`

```uw
fn is_done(self) -> bool
```

True once an active timer has reached or passed its target duration.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |

**Dönüş:** `bool`

## Ek notlar

_Bir bildirimin hemen üstünde yer almayan serbest yorumlar; kaynak sırasıyla ve kaynaktaki satır düzeniyle._

### Satır 80

```text
The mission stopwatches. Timers A and B are the kit's two (`store_mission_timer_a_msec` /
`store_mission_timer_b_msec`, and their seconds forms): each counts from the mission's start or its last
reset, and resetting one starts it again. Timer C is never used here — the compiler keeps its own frame
clock on it, so a helper resetting C would stop every `every frame` block in the mod. A and B are two
independent watches, but only one pair each: two features driving timer A drive the same watch.
```
