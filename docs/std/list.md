# `std.list`

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/list.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`. İndeks: [std.* başvurusu](README.md).

std/list.uw — small helpers for a list of numbers, written in UW like any library file (no compiler word). Every project may call them (`list.sum(scores)`, `list.reverse(scores)`); one nobody calls is left out of the build. A list always has at least one element (`var scores: list[1]` is the smallest), so `max` and `min` always have an answer, and the size itself is the list's own `.length` (`scores.length`), not a helper.

Kaynak dosya: `crates/uw_core/std/list.uw` · Fonksiyon: 21 · Sınıf: 0 · Değişken: 0

## Fonksiyonlar

### `sum`

```uw
fn sum(l: list) -> number
```

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |

**Dönüş:** `number`

### `max`

```uw
fn max(l: list) -> number
```

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |

**Dönüş:** `number`

### `min`

```uw
fn min(l: list) -> number
```

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |

**Dönüş:** `number`

### `contains`

```uw
fn contains(l: list, x: number) -> bool
```

_Doc yorumu yok: kaynak dosyada bu öğe için açıklama yorumu yok._

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `x` | `number` | — |

**Dönüş:** `bool`

### `index_of`

```uw
fn index_of(l: list, x: number) -> number
```

The position of the first `x`, or -1 when the list holds no `x`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `x` | `number` | — |

**Dönüş:** `number`

### `reverse`

```uw
fn reverse(l: list)
```

Turns the list around in place: the caller's list holds the same elements backwards afterwards.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `swap`

```uw
fn swap(l: list, i: number, j: number)
```

Exchanges the two slots `i` and `j` in place when both are valid indices.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `i` | `number` | — |
| `j` | `number` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `fill`

```uw
fn fill(l: list, value: number)
```

Sets every element of `l` to `value`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `value` | `number` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `copy`

```uw
fn copy(dst: list, src: list)
```

Copies elements from `src` into `dst` up to the shorter list's length.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `dst` | `list` | — |
| `src` | `list` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `count_eq`

```uw
fn count_eq(l: list, x: number) -> number
```

How many elements of `l` equal `x`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `x` | `number` | — |

**Dönüş:** `number`

### `average`

```uw
fn average(l: list) -> number
```

Arithmetic mean of `l`'s elements (`sum(l) / l.length`).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |

**Dönüş:** `number`

### `sort_asc`

```uw
fn sort_asc(l: list)
```

Sorts `l` in ascending order in place (deterministic selection sort; works for any list size).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `sort_desc`

```uw
fn sort_desc(l: list)
```

Sorts `l` in descending order in place (highest value first).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `shuffle`

```uw
fn shuffle(l: list)
```

Shuffles `l` in place using the Warband engine's random generator (Fisher-Yates).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `shuffle_seeded`

```uw
fn shuffle_seeded(l: list, seed: number) -> number
```

Deterministic Fisher-Yates shuffle using a 12-bit Hull-Dobell LCG (`seed -> next_seed`). Returns the updated seed so callers can chain reproducible shuffles without engine RNG.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `seed` | `number` | — |

**Dönüş:** `number`

### `apply`

```uw
fn apply(l: list, f: fn(number) -> number)
```

Transforms every element of `l` in place by applying `f` to each value.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `f` | `fn(number) -> number` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `count_where`

```uw
fn count_where(l: list, pred: fn(number) -> bool) -> number
```

Counts how many elements of `l` satisfy `pred`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `pred` | `fn(number) -> bool` | — |

**Dönüş:** `number`

### `any_where`

```uw
fn any_where(l: list, pred: fn(number) -> bool) -> bool
```

True when at least one element of `l` satisfies `pred`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `pred` | `fn(number) -> bool` | — |

**Dönüş:** `bool`

### `all_where`

```uw
fn all_where(l: list, pred: fn(number) -> bool) -> bool
```

True when every element of `l` satisfies `pred`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `pred` | `fn(number) -> bool` | — |

**Dönüş:** `bool`

### `find_where`

```uw
fn find_where(l: list, pred: fn(number) -> bool) -> number
```

Index of the first element satisfying `pred`, or -1 when none matches.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `pred` | `fn(number) -> bool` | — |

**Dönüş:** `number`

### `sum_by`

```uw
fn sum_by(l: list, f: fn(number) -> number) -> number
```

Sums `f(v)` across all elements of `l`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `l` | `list` | — |
| `f` | `fn(number) -> number` | — |

**Dönüş:** `number`

## Ek notlar

_Bir bildirimin hemen üstünde yer almayan serbest yorumlar; kaynak sırasıyla ve kaynaktaki satır düzeniyle._

### Satır 190

```text
--- Higher-order list helpers (powered by UW first-class `fn` values, zero compiler words) ---
```
