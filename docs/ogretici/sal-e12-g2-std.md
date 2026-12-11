# Öğretici grup 2 — Kavram 3: std (gömülü UW kütüphanesi)

> Durum etiketi: bu bölümdeki kod **[DOĞRULANDI]** — `examples/probes/tut_g2_e12/std_tut/main.uw`, taban `6db0324`ten derlenen `uw` ile `uw check` (temiz) + `uw build --no-install` (kit derlemesi başarılı, 32 dosya, 2026-12-10) denendi. (Ortak ağaçtaki ilk deneme eşzamanlı şema değişikliğine takıldı; kesin sonuç temiz taban worktree'sindendir.) `ui` işaretlemesi `examples/probes/ui_probe` üzerinden **[KONTROL]**.

## Bu bölümde ne öğreneceksin?

- `import std.<ad>` ile derleyiciye gömülü kütüphane dosyalarını çağırmanı,
- `math`, `list`, `text` yardımcılarının neler olduğunu,
- Çağrılmayan yardımcının derlemeye **girmediğini**,
- Metin çağrısında ara değişken kuralını (gerçek bir derleyici hatasından öğrenildi).

Std, derleyiciye eklenmiş özellik değildir: `crates/uw_core/std/*.uw` içinde **sıradan UW dosyalarıdır**, `uw` ikilisine gömülüdür ve istediğin şeritte olduğu gibi çağrılır. Dilin geniş oyuncuları (sprint, gizlilik vb.) hâlâ senin kodundur; std yalnız genel, her modda işe yarayan küçük işleri toplar.

## Çalışan örnek (tek dosya)

Dosya: `examples/probes/tut_g2_e12/std_tut/main.uw`

```uw
import std.math as m
import std.list
import std.text

var scores: list[3]
var total = 0
var best = 0
var label: text = ""

on game.start {
    scores[0] = 4
    scores[1] = 15
    scores[2] = 9
    total = list.sum(scores)
    best = m.clamp(total, 0, 20)
    let word = text.fallback("", "none")
    label = text.join("Score: ", word)
    display.message("{label}{total} (clamped to {best})")
}
```

Tek komutla dene (repo kökünden):

```
target\debug\uw.exe check examples/probes/tut_g2_e12/std_tut
```

**Beklenen sonuç**

- `check`: `ok: no errors`; `build --no-install`: kit derlemesi geçer (`built 32 files …`) **[DOĞRULANDI]**.
- Hesap: toplam 4+15+9 = 28; `clamp(28, 0, 20)` = 20; boş metin için yedek `"none"` seçilir. Oyunda mesaj **[TASLAK]**: `Score: 28 (clamped to 20)`.

## Parça parça

### İçe aktarma: `import std.<ad>`

- `import std.math` → `math.clamp(…)`; `import std.math as m` → `m.clamp(…)`. Takma ad yalnız adı kısaltır, dosyayı çoğaltmaz.
- Otomatik içe alma yok; hangi dosyayı kullanacaksan satırı sen yazarsın.
- Çağrılmayan işlev derlemeye girmez: `std.math` içinde `min`'i çağırmazsan `min` üretilmez. Kütüphane büyük diye korkma.

### Hangi dosyada ne var?

| Dosya | Yardımcılar | Not |
|---|---|---|
| `std/math.uw` | `min(a, b)`, `max(a, b)`, `clamp(x, lo, hi)` | Sayılar UW sayılarıdır (×1000 işini derleyici yapar). |
| `std/list.uw` | `sum(l)`, `max(l)`, `min(l)`, `contains(l, x)`, `index_of(l, x)` (yoksa −1), `reverse(l)` | Liste her zaman en az 1 elemanlıdır (`list[1]` en küçüğü); boyut yardımcısı yok, listenin kendi `.length` alanı var. `reverse` yerinde çevirir. |
| `std/text.uw` | `join(a, b)`, `fallback(s, other)` | Bilerek yalnız bunlar var: motorun büyük/küçük harf, kırpma, "içeriyor mu" işlemi yok; iki metin de karşılaştırılamaz (yalnız `""` ile). Dürüst sınır, gizli eksik değil. |
| `std/ui.uw` | Ekran parçaları: `panel`, `bar`/`bar_update`/`bar_label`, `text_at`, `button_at`, `show`, `keep_alive`, `table_row`, `checkbox`, `slider_at`, çıpalar (`top_right` vb.) | Ekran örneği bu grupta tekrar edilmez; `examples/probes/ui_probe/main.uw` içindeki `ui.panel(0.05, 0.05, 0.90, 0.65)` satırı **[KONTROL]** ile denendi. Ekrana açma akışı grup 1'in konusudur. |

### Tuzak: metin argümanından sonra çağrı

Bir metin argümanından **sonra** işlev çağrısı yaparsan derleyici durur: çağrı, metinlerin yaşadığı yazmaçları yeniden kullanır ve ilk metni ezer. Önce sonucu ara değişkene çıkar:

```uw
// Hatayı veren yazım (derleyici durdurur)
label = text.join("Score: ", text.fallback("", "none"))

// Doğru yazım (örnekteki gibi)
let word = text.fallback("", "none")
label = text.join("Score: ", word)
```

Bu kural bu öğreticinin ilk derlemesinde gerçekten yakalandı; hata mesajı çözümü de söylüyor.

## Kurallar ve tuzaklar

- **`std` adını kendin kullanamazsın.** Projede `std/` klasörü açmak hatadır; `import std.x` her zaman gömülü dosyayı demektir. Projenin kendi dosyası içe alınan std dosyasıyla aynı adı taşıyorsa (`math.uw` gibi) derleme durur — hangi `math.x` olduğu belirsiz olurdu.
- **Bilinmeyen std dosyası** (`import std.yok`) hatadır; dosya listesi yukarıdaki tablodur.
- Std dosyası da sıradan kütüphane kuralına tabidir: olay dinlemez, yalnız çağrılınca girer.
- `ui` tarafında dürüst sınır: `slider_at` yalnız gösterir, sürüklemeyi okumaz (etkileşimli kaydırıcı kitin `ui.slider`ıdır); liste görünümü bilerek yok — satırları `table_row` ile kendin dizersin, kaydırma sözü verilmez.

## Ayrıca bakınız

- `crates/uw_core/std/math.uw`, `list.uw`, `text.uw`, `ui.uw` — her dosyanın başlığı kendi sınırını söyler.
- `crates/uw_cli/src/core_build.rs` içindeki `std_import` / `std_shadow_error` testleri — kuralların testleri.
- `examples/probes/ui_probe/main.uw` — ekran yardımcılarının galerisi.
