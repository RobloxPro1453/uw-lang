# `std.curve`

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/curve.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`. İndeks: [std.* başvurusu](README.md).

std/curve.uw — pure-UW interpolation, remapping and easing curves (zero compiler words; auto-discovered from `std/`). Every function is pure arithmetic over UW numbers.

Kaynak dosya: `crates/uw_core/std/curve.uw` · Fonksiyon: 9 · Sınıf: 0 · Değişken: 0

## Fonksiyonlar

### `in_range`

```uw
fn in_range(x: number, lo: number, hi: number) -> bool
```

True when `lo <= x <= hi`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |
| `lo` | `number` | — |
| `hi` | `number` | — |

**Dönüş:** `bool`

### `remap`

```uw
fn remap(x: number, in_lo: number, in_hi: number, out_lo: number, out_hi: number) -> number
```

Maps `x` linearly from `[in_lo, in_hi]` to `[out_lo, out_hi]` (returns `out_lo` if `in_lo == in_hi`).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |
| `in_lo` | `number` | — |
| `in_hi` | `number` | — |
| `out_lo` | `number` | — |
| `out_hi` | `number` | — |

**Dönüş:** `number`

### `remap_clamped`

```uw
fn remap_clamped(x: number, in_lo: number, in_hi: number, out_lo: number, out_hi: number) -> number
```

Maps `x` from `[in_lo, in_hi]` to `[out_lo, out_hi]`, clamping `t` to `0..1`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |
| `in_lo` | `number` | — |
| `in_hi` | `number` | — |
| `out_lo` | `number` | — |
| `out_hi` | `number` | — |

**Dönüş:** `number`

### `smoothstep`

```uw
fn smoothstep(edge0: number, edge1: number, x: number) -> number
```

Smooth Hermite interpolation (`3t^2 - 2t^3`) between `edge0` and `edge1`, clamped to `0..1`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `edge0` | `number` | — |
| `edge1` | `number` | — |
| `x` | `number` | — |

**Dönüş:** `number`

### `ease_in`

```uw
fn ease_in(t: number) -> number
```

Quadratic ease-in curve (`t^2`), clamped to `0..1`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `t` | `number` | — |

**Dönüş:** `number`

### `ease_out`

```uw
fn ease_out(t: number) -> number
```

Quadratic ease-out curve (`1 - (1 - t)^2`), clamped to `0..1`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `t` | `number` | — |

**Dönüş:** `number`

### `ease_in_out`

```uw
fn ease_in_out(t: number) -> number
```

Quadratic ease-in-out curve, clamped to `0..1`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `t` | `number` | — |

**Dönüş:** `number`

### `approach`

```uw
fn approach(current: number, target: number, step: number) -> number
```

Moves `current` toward `target` by at most `step` (positive) without overshooting.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `current` | `number` | — |
| `target` | `number` | — |
| `step` | `number` | — |

**Dönüş:** `number`

### `percent`

```uw
fn percent(part: number, whole: number) -> number
```

Safe percentage `(part * 100) / whole` (returns 0 when `whole == 0`).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `part` | `number` | — |
| `whole` | `number` | — |

**Dönüş:** `number`
