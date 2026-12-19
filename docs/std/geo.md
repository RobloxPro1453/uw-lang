# `std.geo`

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/geo.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`. İndeks: [std.* başvurusu](README.md).

std/geo.uw — 2D spatial geometry helpers written in pure UW (no compiler keywords). Every project may call them (`import std.geo`, then `geo.point_in_poly(...)`, `geo.in_circle(...)`, `geo.nearest_waypoint(...)`); unused functions are dropped at build time.

Kaynak dosya: `crates/uw_core/std/geo.uw` · Fonksiyon: 9 · Sınıf: 0 · Değişken: 0

## Fonksiyonlar

### `dist_sq`

```uw
fn dist_sq(x1: number, y1: number, x2: number, y2: number) -> number
```

Squared Euclidean distance between `(x1, y1)` and `(x2, y2)`. Comparing squared distances avoids square-root cost in hot loops.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x1` | `number` | — |
| `y1` | `number` | — |
| `x2` | `number` | — |
| `y2` | `number` | — |

**Dönüş:** `number`

### `in_circle`

```uw
fn in_circle(x: number, y: number, cx: number, cy: number, radius: number) -> bool
```

True when `(x, y)` lies inside or on the circle centered at `(cx, cy)` with `radius`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |
| `y` | `number` | — |
| `cx` | `number` | — |
| `cy` | `number` | — |
| `radius` | `number` | — |

**Dönüş:** `bool`

### `in_rect`

```uw
fn in_rect(x: number, y: number, min_x: number, min_y: number, max_x: number, max_y: number) -> bool
```

True when `(x, y)` lies inside or on the axis-aligned rectangle `[min_x..max_x] x [min_y..max_y]`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |
| `y` | `number` | — |
| `min_x` | `number` | — |
| `min_y` | `number` | — |
| `max_x` | `number` | — |
| `max_y` | `number` | — |

**Dönüş:** `bool`

### `point_in_poly`

```uw
fn point_in_poly(x: number, y: number, xs: list, ys: list, count: number) -> bool
```

True when `(x, y)` lies inside the simple polygon defined by parallel coordinate lists `(xs[0..count], ys[0..count])`, using the even-odd ray-casting test (works for both convex and concave polygons). Returns `false` for fewer than 3 vertices.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |
| `y` | `number` | — |
| `xs` | `list` | — |
| `ys` | `list` | — |
| `count` | `number` | — |

**Dönüş:** `bool`

### `poly_centroid_x`

```uw
fn poly_centroid_x(xs: list, count: number) -> number
```

Arithmetic mean of `xs[0..count]` (polygon vertex centroid X). Returns 0 when `count <= 0`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `xs` | `list` | — |
| `count` | `number` | — |

**Dönüş:** `number`

### `poly_centroid_y`

```uw
fn poly_centroid_y(ys: list, count: number) -> number
```

Arithmetic mean of `ys[0..count]` (polygon vertex centroid Y). Returns 0 when `count <= 0`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `ys` | `list` | — |
| `count` | `number` | — |

**Dönüş:** `number`

### `point_segment_dist_sq`

```uw
fn point_segment_dist_sq(px: number, py: number, ax: number, ay: number, bx: number, by: number) -> number
```

Squared distance from point `(px, py)` to the line segment `(ax, ay) -> (bx, by)`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `px` | `number` | — |
| `py` | `number` | — |
| `ax` | `number` | — |
| `ay` | `number` | — |
| `bx` | `number` | — |
| `by` | `number` | — |

**Dönüş:** `number`

### `nearest_waypoint`

```uw
fn nearest_waypoint(x: number, y: number, xs: list, ys: list, count: number) -> number
```

Index (`0..count-1`) of the waypoint in `(xs, ys)` closest to `(x, y)`, or `-1` when empty.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `x` | `number` | — |
| `y` | `number` | — |
| `xs` | `list` | — |
| `ys` | `list` | — |
| `count` | `number` | — |

**Dönüş:** `number`

### `next_waypoint`

```uw
fn next_waypoint(idx: number, count: number, looping: bool) -> number
```

Next waypoint index after `idx` in a route of `count` points: wraps to 0 when `looping` is true, otherwise clamps to `count - 1`. Returns `-1` when `count <= 0`.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `idx` | `number` | — |
| `count` | `number` | — |
| `looping` | `bool` | — |

**Dönüş:** `number`
