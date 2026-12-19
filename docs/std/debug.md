# `std.debug`

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/debug.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`. İndeks: [std.* başvurusu](README.md).

std/debug.uw — lightweight in-game diagnostics, counters, and assertions (ROADMAP L8), written in pure UW (zero compiler words). Unused helpers are dropped from the build.

Kaynak dosya: `crates/uw_core/std/debug.uw` · Fonksiyon: 7 · Sınıf: 0 · Değişken: 3

## Fonksiyonlar

### `counter_inc`

```uw
fn counter_inc(slot: number, delta: number = 1) -> number
```

Adds `delta` (default 1) to counter slot `0..15` and returns the updated count.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `slot` | `number` | — |
| `delta` | `number` | `1` |

**Dönüş:** `number`

### `counter_get`

```uw
fn counter_get(slot: number) -> number
```

Reads counter slot `0..15` (returns 0 if out of range).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `slot` | `number` | — |

**Dönüş:** `number`

### `counter_reset`

```uw
fn counter_reset(slot: number)
```

Resets a single counter slot to 0.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `slot` | `number` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `reset_all`

```uw
fn reset_all()
```

Resets all 16 counters and assertion tallies to 0.

**Dönüş:** yok (imzada `->` belirtilmemiş)

### `assert_eq`

```uw
fn assert_eq(actual: number, expected: number, label: text) -> bool
```

Checks `actual == expected`, updates pass/fail tallies, and prints a red message on failure.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `actual` | `number` | — |
| `expected` | `number` | — |
| `label` | `text` | — |

**Dönüş:** `bool`

### `assert_true`

```uw
fn assert_true(cond: bool, label: text) -> bool
```

Checks a boolean condition, updates pass/fail tallies, and prints a red message on failure.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `cond` | `bool` | — |
| `label` | `text` | — |

**Dönüş:** `bool`

### `summary`

```uw
fn summary()
```

Prints the current assertion summary (`passed / failed`) to the in-game message log.

**Dönüş:** yok (imzada `->` belirtilmemiş)

## Değişkenler

| Değişken | Kaynak | Açıklama |
|---|---|---|
| `assert_passed` | `var assert_passed = 0` | Number of passing checks recorded by `assert_eq` / `assert_true` since the last `reset_all`. |
| `assert_failed` | `var assert_failed = 0` | Number of failing checks recorded by `assert_eq` / `assert_true` since the last `reset_all`. |
| `counters` | `var counters: list[16]` | Sixteen general-purpose counter slots (0..15) read and updated by `counter_get`, `counter_inc`, and `counter_reset`. |
