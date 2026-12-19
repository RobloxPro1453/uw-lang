# `std.math`

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/math.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`. İndeks: [std.* başvurusu](README.md).

std/math.uw — small number helpers, written in UW like any library file (no compiler word). Every project may call them (`math.clamp(x, 0, 100)`, or after `import std.math as m`, `m.clamp(…)`); one nobody calls is left out of the build.

Kaynak dosya: `crates/uw_core/std/math.uw` · Fonksiyon: 11 · Sınıf: 0 · Değişken: 0

## Fonksiyonlar

### `min`

```uw
fn min(a: number, b: number) -> number
```

The smaller of two numbers.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `a` | `number` | — |
| `b` | `number` | — |

**Dönüş:** `number`

### `max`

```uw
fn max(a: number, b: number) -> number
```

The larger of two numbers.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `a` | `number` | — |
| `b` | `number` | — |

**Dönüş:** `number`

### `clamp`

```uw
fn clamp(x: number, lo: number, hi: number) -> number
```

`x` kept between `lo` and `hi`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |
| `lo` | `number` | — |
| `hi` | `number` | — |

**Dönüş:** `number`

### `abs`

```uw
fn abs(x: number) -> number
```

The absolute value of `x`: `x` itself when it is not below zero, its mirror when it is.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |

**Dönüş:** `number`

### `sign`

```uw
fn sign(x: number) -> number
```

Which side of zero `x` is on: -1 below zero, 0 at zero, 1 above it.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |

**Dönüş:** `number`

### `floor`

```uw
fn floor(x: number) -> number
```

The greatest whole number at or below `x` (`math.floor(2.7)` is 2, `math.floor(-1.5)` is -2). Cutting the fraction off (`x % 1` is that fraction) lands on the whole number toward zero, so a negative `x` with a fraction left over sits one whole lower than the cut.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |

**Dönüş:** `number`

### `ceil`

```uw
fn ceil(x: number) -> number
```

The smallest whole number at or above `x` (`math.ceil(2.7)` is 3, `math.ceil(-1.5)` is -1): the mirror of `floor`, so a fractional `x` always goes up to the next whole.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |

**Dönüş:** `number`

### `round`

```uw
fn round(x: number) -> number
```

The whole number nearest `x`; a half goes up (`math.round(2.5)` is 3, `math.round(-1.5)` is -1).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |

**Dönüş:** `number`

### `lerp`

```uw
fn lerp(a: number, b: number, t: number) -> number
```

The point `t` of the way from `a` to `b`: `t` of 0 is `a`, 1 is `b`, 0.5 the middle. A `t` outside 0..1 goes past the ends on purpose — clamp it first (`math.clamp(t, 0, 1)`) to stay inside.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `a` | `number` | — |
| `b` | `number` | — |
| `t` | `number` | — |

**Dönüş:** `number`

### `inverse_lerp`

```uw
fn inverse_lerp(a: number, b: number, x: number) -> number
```

The `t` that `lerp(a, b, t)` would need to land on `x`: where `x` falls between `a` and `b` as a fraction (0 at `a`, 1 at `b`, outside 0..1 past the ends — clamp it to stay inside). When `a` and `b` are the same there is no "between", and the answer is 0.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `a` | `number` | — |
| `b` | `number` | — |
| `x` | `number` | — |

**Dönüş:** `number`

### `wrap`

```uw
fn wrap(x: number, lo: number, hi: number) -> number
```

`x` kept inside `lo..hi` by looping: at or past `hi` it comes back from `lo`, below `lo` it comes back from `hi` (`math.wrap(12, 0, 10)` is 2, `math.wrap(-1, 0, 10)` is 9). `hi` itself wraps to `lo`, so the result is always `lo <= result < hi`; an empty or backwards range (`hi <= lo`) has nothing to loop through and answers `lo`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |
| `lo` | `number` | — |
| `hi` | `number` | — |

**Dönüş:** `number`

## Ek notlar

_Bir bildirimin hemen üstünde yer almayan serbest yorumlar; kaynak sırasıyla ve kaynaktaki satır düzeniyle._

### Satır 109

```text
Square roots and powers are not repeated here: they are the kit's own `math.sqrt` / `math.pow`
operations, already there for every project under the same `math.` name.
```
