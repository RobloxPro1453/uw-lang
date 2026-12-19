# std.ui tam tasarımı (U02)

> Durum: **onaylı tasarım** (Claude, 2026-12-19). Kanıt: `docs/bilgi/UI_KALIBRASYON.md` (U01 ölçümü), `docs/bilgi/UI_ENVANTER.md`.
> Yapım görevleri U03–U10 (`UW_GOREV_BANKASI.md`). Bu belge onların tek kaynağıdır.

## 0. İlkeler

- std.ui sıradan UW kodudur (`crates/uw_core/std/ui.uw`). Derleyiciye arayüz kelimesi eklenmez (Perspektif Anayasası).
- Derleyicinin işi yalnız **uyarı**: kanıtlı tuzaklar (§6). Arayüz davranışı kütüphanede yaşar.
- **Tek ölçü kaynağı:** kalibrasyon sabitleri yalnız `std/ui.uw`'de durur. `uw_sim` ve Studio onları oradan üretilen JSON ile okur (§7).
- Modcu motor işlemine her zaman inebilir. Doğrudan kelimeler (`ui.text`, `o.size` …) aynen kalır, std.ui onları sarmalar.
- Maksimum kapsam: Native'in 54 sunumunda kullanılan her bileşen ve düzen kalıbı std.ui ile kurulabilir olur. Ölçü: Native'in kayıt/ayar/parti/karakter ekranları std.ui ile birebir yeniden yazılabilir mi.

## 1. Koordinat sözleşmesi

- `x` 0..1 soldan sağa, `y` 0..0.75 aşağıdan yukarı (UI_KALIBRASYON §1).
- **Her std.ui yerleştirme fonksiyonunda `(x, y)` = görünen parçanın sol-alt köşesi.** Türden türe değişen kayma (dx) kütüphanede telafi edilir. Modcu hiçbir türün tuhaflığını bilmez.
- Genişlikler ekran birimiyle verilir (`w = 0.25` = ekranın dörtte biri). Kütüphane bunu türün "boyut 1 genişliği"ne bölüp `size` yazar.
- `ui.screen_w = 1`, `ui.screen_h = 0.75`, `ui.px_aspect = 0.75` (piksel olarak kare kutu: `w = h × ui.px_aspect`). Bu oran 16:9 içindir; 4:3 ve 21:9 U03'te doğrulanır. O zamana dek belgede "16:9 ölçümü" diye yazar.

## 2. Katman 1 — kalibre yerleştirme

```
// std/ui.uw (kalibrasyon bölümü; değerler UI_KALIBRASYON §2'den, DENEY 2026-12-19)
let ui_dx_slider = 0.125        // create_slider_overlay / create_progress_overlay
let ui_dx_text_box = 0.144
let ui_dx_combo_button = 0.109
let ui_dx_combo_label = 0.164
let ui_dx_game_button = 0.074
let ui_w1_slider = 0.262        // genişlik, size = 1
let ui_w1_text_box = 0.285
let ui_w1_combo_button = 0.25
let ui_w1_combo_label = 0.316
let ui_w1_checkbox = 0.018
let ui_w1_listbox = 0.226
let ui_h1_listbox = 0.087
```

- Mevcut her `*_at` fonksiyonu telafili olur: örneğin `slider_at` artık `position = (x + ui_dx_slider, y)` yazar. Bu davranış değişikliğidir; örnek modlar U10'da taşınır ve CHANGELOG'a yazılır.
- Yeni genişlikli biçimler: `slider_w(x, y, w)`, `text_box_w(x, y, w)`, `combo_w(x, y, w)`, `listbox_wh(x, y, w, h)`, `checkbox_s(x, y, h)`.
- `size` yazımı türe göre süzülür:
  - `game_button`'a hiç yazılmaz.
  - `number_box` ve `listbox` için `size`, `color` ve `alpha` etkisiz olduğu için std.ui bunları vaat etmez; belge yorumunda yazar.
- **Yazı rengi:** her std.ui yazı fonksiyonu varsayılan olarak `ui.text_color` (açık renk) yazar. Motorun varsayılanı siyahtır, koyu zeminde görünmez (O1).

## 3. Katman 2 — bileşenler

| Bileşen | Fonksiyon | Kurulum | Olay |
|---|---|---|---|
| Etiket / başlık / küçük not | `label`, `title`, `note` | text, renk + boyut ön ayarı | — |
| Yazı düğmesi | `button` | button overlay | `event_state_change` |
| Menü düğmesi | `game_button` | `size` yok | aynı |
| Onay kutusu + etiket | `checkbox` | checkbox + label, satır yüksekliğine ölçek | değer 0/1 |
| Kaydırıcı + değer yazısı | `slider` | slider + sağda canlı değer | değer |
| Sayı girişi | `number` | number_box (sabit boy) | değer |
| Metin girişi | `entry` | text_box (genişlikli) | `trigger.text` |
| Seçim listesi | `choice` | combo_label (Native ayarları gibi) | sıra |
| Açılır seçim | `dropdown` | combo_button | sıra |
| Liste | `list_view` | **scrollable kapsayıcı + tıklanır satırlar** (listbox değil; öğeleri görünmüyor) | seçilen satır |
| İlerleme çubuğu | `bar` | `ui.panel` iki katman (yeşil, kanıtlı) | — |
| Resim | `item_image`, `portrait` | mesh_with_item, tableau 0.35 | tıklanabilir sürüm |
| İpucu | `tooltip` | kanıtlı (deney 13) | — |
| Çerçeve | `window(title)` | koyu panel + başlık + sağ altta "Kapat" + Esc | `ui.closed(o)` |
| Sekmeler | `tabs(labels)` | game_button sırası, seçili vurgu; sekme değişince ekran yeniden kurulur | sekme sırası |
| Onay penceresi | `confirm(text)` | aynı sunum içinde üst katman (tek sunum kuralı) | evet/hayır |
| Tablo | `table_header`, `table_row`, `table_rule`, `table_band` (var olanlar) | telafili hizalama | — |

Her bileşen tek yerden ölçeklenir (`ui.row_h`, `ui.gap`, `ui.text_size` sabitleri). Modcu bir sabiti değiştirince bütün ekranlar uyumlu değişir.

## 4. Katman 2 — düzen

UW'nin olağan değişkenleriyle bir "imleç" (sınıf ya da demet):
- `let c = ui.column(x, y_top, w)`: her bileşen çağrısı `c` alır, kendini koyar, imleci bir satır aşağı indirir.
- `ui.row(c, n)`: satırı n eşit sütuna böler, sütun x'lerini döndürür.
- `ui.grid(x, y_top, cols, cell_w, cell_h)`: envanter ve ızgara ekranları için.
- Taşma: sütun ekranın altına (y < 0.02) inerse std.ui `debug.warn` yazar. `uw_sim` aynı denetimi derleme zamanında yapar (U07).

## 5. Katman 3 — ekran kalıpları

- **Tek sunum:** her mod için en fazla bir sürekli HUD. Derleyicinin `ui.bar …` / `ui.text …` bildirimli HUD'u aynı tek sunumu (`prsnt_uw_hud`) kullanır. Tam ekran bir ekran açılınca HUD kapanır, ekran kapanınca `ui.hud_resume()` yeniden kurar.
- **Menüden ekran:** `ekran.start()` (14A kanıtı). `start_background` std.ui'de yok.
- **Ekrandan haritaya:** `ui.leave_to_map()` = `presentation.duration = 0` + std'nin tek geçiş menüsüne (`uw_std_to_map`, `on enter { screen.map() }`) `jump()` (11B kanıtı). Geçiş menüsü std'de sıradan UW menüsüdür, derleyici kelimesi değildir.
- **Ekrandan menüye:** `ui.leave_to(menu)`.
- **Uzun menü:** 16 seçenek sınırı için `menu_pages` kalıbı belgede örnekli. Derleyici uyarır (L17).

## 6. Derleyici uyarıları (U06)

| Uyarı | Koşul |
|---|---|
| `game_button`'a `size` | ters ve dev çizim (O3) |
| `number_box` / `listbox`'a `size`, `color` ya da `alpha` | etkisiz (O10, O15) |
| `image_button` + `mesh.white_plane` | görünmez (O6) |
| simple_text_box ve scrollable kapsayıcı çökme kalıbı | U03'te bulunan kesin kalıp; bulunana dek uyarı yok, belge notu var |
| Değişmez y > 0.75 ya da x > 1 | ekran dışı |
| `start_background` | zaten var, metni "hiç görünmedi (deney 14/14B)" olarak güncellenir |
| Menü > 16 seçenek | L17 |

## 7. Tek kaynak: sim ve Studio

- `tools/gen_editor_assets.py`, `std/ui.uw`'deki `ui_dx_*`, `ui_w1_*` ve `ui_h1_*` sabitlerini okuyup `crates/uw_sim/data/ui_calibration.json` ve `studio/src/generated/uiCalibration.json` üretir (`--check` bayatlığı yakalar).
- `uw_sim` (U07): her overlay için görünen dikdörtgeni hesaplar. Ekran dışı, üst üste binen ve yazısı siyah-üstü-koyu olan parçaları bulup `uw sim --ui` ile raporlar.
- Studio (U08): ekran önizleme ve sürükle-bırak yerleştirme aynı tabloyla çizer, `.uw`'ye cerrahi yazar.

## 8. Doğrulama

- Her std.ui fonksiyonuna derleyici golden'ı (`crates/uw_core/tests/golden/std_ui_*`).
- `examples/std_ui_galeri` (U09): her bileşen, ızgara üzerinde bilinen noktalarda. Sahibi tek ekran görüntüsüyle hizayı onaylar.
- Örnek modlar (alex, merchant, company, deney_ui) U10'da yeni std.ui'ye taşınır. Sahibinin gördüğü "kaymış düğme" sorunları kapanır.
