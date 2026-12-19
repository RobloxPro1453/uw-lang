# UW standart kütüphanesi (`std.*`) başvurusu

> Üretilmiştir: elle düzenlemeyin. Kaynak: `crates/uw_core/std/*.uw` doc yorumları.
> Yeniden üret: `python tools/gen_std_docs.py`; güncellik denetimi: `python tools/gen_std_docs.py --check`.

Bu sayfalar `crates/uw_core/std/*.uw` dosyalarındaki doc yorumlarından üretilir. Açıklama metinleri kaynaktaki doc yorumlarından birebir alınır (kaynak diliyle); başlıklar, tablo etiketleri ve üretim notları Türkçedir. Bir öğenin kaynakta doc yorumu yoksa sayfada **Doc yorumu yok** diye açıkça işaretlenir, üreteç de uyarı basar.

| Modül | Kaynak | Fonksiyon | Sınıf | Değişken | Doc yorumu eksik | Özet |
|---|---|---|---|---|---|---|
| [`std.curve`](curve.md) | `crates/uw_core/std/curve.uw` | 9 | 0 | 0 | 0 | pure-UW interpolation, remapping and easing curves (zero compiler words; auto-discovered from `std/`). |
| [`std.debug`](debug.md) | `crates/uw_core/std/debug.uw` | 7 | 0 | 3 | 0 | lightweight in-game diagnostics, counters, and assertions (ROADMAP L8), written in pure UW (zero compiler words). |
| [`std.geo`](geo.md) | `crates/uw_core/std/geo.uw` | 9 | 0 | 0 | 0 | 2D spatial geometry helpers written in pure UW (no compiler keywords). |
| [`std.list`](list.md) | `crates/uw_core/std/list.uw` | 21 | 0 | 0 | 0 | small helpers for a list of numbers, written in UW like any library file (no compiler word). |
| [`std.math`](math.md) | `crates/uw_core/std/math.uw` | 11 | 0 | 0 | 0 | small number helpers, written in UW like any library file (no compiler word). |
| [`std.rand`](rand.md) | `crates/uw_core/std/rand.uw` | 6 | 0 | 0 | 0 | pure-UW randomness helpers (zero compiler words; auto-discovered from `std/`). |
| [`std.settings`](settings.md) | `crates/uw_core/std/settings.uw` | 2 | 1 | 0 | 0 | persistent mod configuration options (ROADMAP K5), written in pure UW (zero compiler words). |
| [`std.text`](text.md) | `crates/uw_core/std/text.uw` | 2 | 0 | 0 | 0 | the two things a piece of text can usefully become before it is shown, written in UW like any library file (no compiler word). |
| [`std.time`](time.md) | `crates/uw_core/std/time.uw` | 21 | 1 | 0 | 0 | the game's clocks, written in UW like any library file (no compiler word). |
| [`std.ui`](ui.md) | `crates/uw_core/std/ui.uw` | 84 | 0 | 35 | 0 | the standard UI helpers, written in UW like any feature file (no compiler word). |
