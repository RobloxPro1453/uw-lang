# `std.settings`

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/settings.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`. İndeks: [std.* başvurusu](README.md).

std/settings.uw — persistent mod configuration options (ROADMAP K5), written in pure UW (zero compiler words). Backed by a UW `class` over `uwstore`, so every option's value, bounds, step, and default survive save/load automatically.

Kaynak dosya: `crates/uw_core/std/settings.uw` · Fonksiyon: 2 · Sınıf: 1 · Değişken: 0

## Fonksiyonlar

### `make_toggle`

```uw
fn make_toggle(default_on: bool = false) -> ModOption
```

Convenience constructor for a boolean toggle option (0..1, step 1).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `default_on` | `bool` | `false` |

**Dönüş:** `ModOption`

### `make_slider`

```uw
fn make_slider(default_v: number, lo: number, hi: number, inc: number = 1) -> ModOption
```

Convenience constructor for a numeric slider/stepped option.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `default_v` | `number` | — |
| `lo` | `number` | — |
| `hi` | `number` | — |
| `inc` | `number` | `1` |

**Dönüş:** `ModOption`

## Sınıflar

### `ModOption`

```uw
class ModOption max 64
```

A persistent configuration option (up to 64 instances): its current value, default, allowed bounds, and step size.

**Alanlar**

| Alan | Değer | Açıklama |
|---|---|---|
| `value` | `0` | Current option value, persisted across save/load. |
| `default_value` | `0` | Value restored by `reset` and set by `configure` (clamped to the bounds). |
| `min_val` | `0` | Lowest value `set` accepts; smaller values are clamped up to it. |
| `max_val` | `100` | Highest value `set` accepts; larger values are clamped down to it. |
| `step` | `1` | Amount added or subtracted by `increment` / `decrement` (always at least 1). |

**Yöntemler**

#### `configure`

```uw
fn configure(self, default_v: number, lo: number, hi: number, inc: number = 1)
```

Initializes the option's default, current value, clamped [lo, hi] range, and step size.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |
| `default_v` | `number` | — |
| `lo` | `number` | — |
| `hi` | `number` | — |
| `inc` | `number` | `1` |

**Dönüş:** yok (imzada `->` belirtilmemiş)

#### `set`

```uw
fn set(self, v: number)
```

Sets the option's value, clamped to its configured [min_val, max_val] bounds.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |
| `v` | `number` | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)

#### `get`

```uw
fn get(self) -> number
```

Reads the current value of this option.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |

**Dönüş:** `number`

#### `is_enabled`

```uw
fn is_enabled(self) -> bool
```

Boolean view of the option (nonzero = enabled).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |

**Dönüş:** `bool`

#### `toggle`

```uw
fn toggle(self) -> number
```

Flips a 0/1 boolean toggle option and returns the new value (0 or 1).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |

**Dönüş:** `number`

#### `increment`

```uw
fn increment(self) -> number
```

Steps the option up by `step`, clamped to `max_val`, and returns the new value.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |

**Dönüş:** `number`

#### `decrement`

```uw
fn decrement(self) -> number
```

Steps the option down by `step`, clamped to `min_val`, and returns the new value.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |

**Dönüş:** `number`

#### `reset`

```uw
fn reset(self)
```

Restores the option to its configured `default_value`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `self` | — | — |

**Dönüş:** yok (imzada `->` belirtilmemiş)
