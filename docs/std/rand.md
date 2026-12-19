# `std.rand`

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/rand.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`. İndeks: [std.* başvurusu](README.md).

std/rand.uw — pure-UW randomness helpers (zero compiler words; auto-discovered from `std/`). Combines the Warband engine's `store_random_in_range` (`math.random_in_range`) with a compact deterministic 12-bit Hull-Dobell LCG (`lcg_next` / `lcg_in_range`) that never overflows fixed-point arithmetic and produces identical sequences across runs and in `uw sim`.

Kaynak dosya: `crates/uw_core/std/rand.uw` · Fonksiyon: 6 · Sınıf: 0 · Değişken: 0

## Fonksiyonlar

### `range`

```uw
fn range(lo: number, hi: number) -> number
```

Random integer in `[lo, hi)` (returns `lo` when `hi <= lo`).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `lo` | `number` | — |
| `hi` | `number` | — |

**Dönüş:** `number`

### `roll`

```uw
fn roll(sides: number) -> number
```

Dice roll `1..=sides` (returns 0 when `sides <= 0`).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `sides` | `number` | — |

**Dönüş:** `number`

### `chance`

```uw
fn chance(percent: number) -> bool
```

True with `percent`% probability (`0..=100`). Values <= 0 are always false; >= 100 always true.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `percent` | `number` | — |

**Dönüş:** `bool`

### `weighted`

```uw
fn weighted(weights: list) -> number
```

Picks an index `0..weights.length` proportional to its positive weight in `weights`. Returns -1 when no element has a positive weight.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `weights` | `list` | — |

**Dönüş:** `number`

### `lcg_next`

```uw
fn lcg_next(seed: number) -> number
```

Advances a deterministic 12-bit LCG seed into `0..4096` (full period 4096: Hull-Dobell parameters `a = 257`, `c = 1021`, `m = 4096` stay safely below 32-bit fixed-point overflow).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `seed` | `number` | — |

**Dönüş:** `number`

### `lcg_in_range`

```uw
fn lcg_in_range(seed: number, lo: number, hi: number) -> number
```

Maps a deterministic seed value `s` into an integer in `[lo, hi)` (returns `lo` when `hi <= lo`).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `seed` | `number` | — |
| `lo` | `number` | — |
| `hi` | `number` | — |

**Dönüş:** `number`
