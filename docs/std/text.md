# `std.text`

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/text.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`. İndeks: [std.* başvurusu](README.md).

std/text.uw — the two things a piece of text can usefully become before it is shown, written in UW like any library file (no compiler word). Every project may call them (`text.join(a, b)`, `text.fallback(s, "?")`); one nobody calls is left out of the build. Warband's string operations are few — store a string (or a name, a date, …) into a register, clear it, URL-encode it, or test whether it is empty (`text.is_empty`) — so there is no upper/lower case, trim, or "contains / starts with" here: the kit has no operation for them, and two texts cannot be compared at all (only with ""). What is left is joining two pieces, and showing a standby text when the first one is empty.

Kaynak dosya: `crates/uw_core/std/text.uw` · Fonksiyon: 2 · Sınıf: 0 · Değişken: 0

## Fonksiyonlar

### `join`

```uw
fn join(a: text, b: text) -> text
```

Joins `a` and `b` back to back with nothing in between.

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `a` | `text` | — |
| `b` | `text` | — |

**Dönüş:** `text`

### `fallback`

```uw
fn fallback(s: text, other: text) -> text
```

Returns `s` when it is not empty, otherwise `other` (a standby text for empty strings).

**Parametreler**

| Parametre | Tür | Varsayılan |
|---|---|---|
| `s` | `text` | — |
| `other` | `text` | — |

**Dönüş:** `text`
