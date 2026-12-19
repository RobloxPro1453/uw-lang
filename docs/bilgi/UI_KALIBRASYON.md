# Arayüz kalibrasyonu — overlay türlerinin gerçek davranışı (U01)

> Durum: **ölçüm** [DENEY 2026-12-19] (sahibi, `examples/deney_ui`, 1920×1080, Warband 1.174).
> Kaynak: sahibinin OLCUM O1–O17 ve deney 1–14 ekran görüntüleri (`C:\Users\yasink\Desktop\UW_GOREV\deney_ui_ss\`, repoda değil).
> Ölçüm yöntemi: her sayfada mor artı = yazılan `(x, y)`, yeşil yazı = `overlay_get_position` ile geri okunan konum.
> Piksel değerleri ekran görüntüsünden ±5 px; birim değerleri bundan hesaplandı. Kesinleşmeyenler "AÇIK" diye işaretli
> ve `U03` deney turunda kapatılacak.

## 1. Ekran koordinatı

| Ölçü | Değer | Kanıt |
|---|---|---|
| x aralığı | 0..1000 birim = ekranın tam genişliği | x=120→231 px, 400→768 px, 680→1306 px: 1,92 px/birim |
| y aralığı | 0..750 birim = ekranın tam yüksekliği, **0 altta** | y=450 → üstten 432 px: (1080−432)/450 = 1,44 px/birim |
| UW birimi | `0..1` × 1000; yani y'nin üst sınırı **0.75** | `std/ui.uw` 3. satır ile aynı |
| En-boy | 16:9 ekranda 1 x birimi 1,92 px, 1 y birimi 1,44 px | Piksel olarak kare bir kutu için `w = h × 0.75` gerekir |

## 2. Overlay türleri

Sütunlar:
- **Kayma (dx):** geri okunan x − yazılan x. Bu tür, yazılan noktayı sol kenar olarak değil, kendi varsayılan genişliğinin ortası gibi ele alıp sola kaydırıyor. Kayma boyuttan bağımsız, sabit. y'de kayma yok.
- **Çapa:** çizimin yazılan (ya da kaydırılmış) noktaya göre nereye oturduğu.
- **Boyut 1:** `size = (1, 1)` iken ekrandaki yaklaşık genişlik/yükseklik (birim).

| Sayfa | Tür (kit işlemi) | Kayma dx | Çapa | Boyut 1 (birim) | Renk | Saydamlık | Not |
|---|---|---|---|---|---|---|---|
| O1 | text (`create_text_overlay`) | 0 | sol-alt (yazının alt çizgisi y'de) | normal yazı | çalışır | çalışır | **Varsayılan yazı rengi siyah.** |
| O2 | button (`create_button_overlay`) | 0 | sol-alt | O1 ile aynı | çalışır | çalışır | Görünüşü düz yazı. |
| O3 | game_button (`create_game_button_overlay`) | **−74** | — | **BOZUK** | ? | ? | `size` 0.5/1/2 ekranı kaplayan dev bir resim yaptı; etiket ekranın üstünde **ters** çıktı. `size` yazılmamalı (AÇIK: boyutsuz ve küçük değerler). |
| O4 | mesh / white_plane (`create_mesh_overlay`) | 0 | **uyuşmuyor** | — | ? | ? | A (s1, yeşil) ve B (s5, kırmızı) **görünmedi**; dönmeli D (15) ve E (15000) de görünmedi. C (s50, mavi, alfa 40) yazılan noktada değil, ekranın sağ üst köşesinde (x ≳ 625, y ≳ 628) yarı saydam bir dikdörtgen çizdi. `ui.panel` aynı mesh ile her sayfada doğru çalışıyor: fark AÇIK (U03: `ui.panel` ile `mesh_at` yan yana, aynı boyut ve renkle). |
| O5 | mesh_with_item (`create_mesh_overlay_with_item_id`) | 0 | eşyanın kendi orijini noktada (kılıç kabzası) | eşya boyunda | boyar | çalışır | Ölçek doğrusal. |
| O6 | image_button (white_plane) | 0 | — | **görünmez** | — | — | Boyut (1,1), (5,3), (12,6) hiçbiri görünmedi. Deney 9'daki "mavi resimli düğme" de görünmedi. AÇIK: gerçek resimli bir mesh ile. |
| O7 | image_button_with_tableau (`troop_note_mesh`) | 0 | sol-alt (resmin kenar boşluğu var) | ~155 × ~280 (çok büyük) | boyar | çalışır | Native gibi 0.35 makul. 2 ekran dışına taşıyor. |
| O8 | checkbox (`create_check_box_overlay`) | 0 | sol-alt | ~18 × ~25 | çalışır | çalışır | Ölçek doğrusal (5 → ~95 birim). |
| O9 | slider (`create_slider_overlay`) | **−125** | sol kenar = geri okunan x; y'nin biraz üstü | ~262 × ~15 | topuz | çalışır | 0.9 Native boyutu ~236 birim. |
| O10 | number_box (`create_number_box_overlay`) | 0 | sol-alt | ~50 × ~25 | **etkisiz** | **etkisiz** | **`size` etkisiz**: 0.5, 1 ve 2 aynı boyutta çizildi. |
| O11 | text_box (`create_text_box_overlay`) | **−144** | sol kenar = geri okunan x | ~285 × ~30 | yazıyı boyar | çalışır | |
| O12 | simple_text_box (`create_simple_text_box_overlay`) | — | — | — | — | — | **OYUNU ÇÖKERTTİ** (sayfa açılınca donup kapandı). Sayfa `size` + `text` + `color` + `alpha` yazıyor. Deney 4'teki kısa kutu çalışmıştı. AÇIK: hangi yazımın çökerttiği. |
| O13 | combo_button (`create_combo_button_overlay`) | **−109** | sol kenar = geri okunan x | ~250 genişlik | yazıyı boyar | çalışır | Gövde her boyutta çok soluk (AÇIK: `alpha = 255` ile). |
| O14 | combo_label (`create_combo_label_overlay`) | **−164** | oklarla birlikte geri okunan x'ten başlar | ~316 genişlik (oklar dahil) | ? | ? | 0.7 Native boyutu düzgün görünüyor. |
| O15 | listbox (`create_listbox_overlay`) | 0 | sol-alt, sağa ve yukarı büyür | ~226 × ~87 | **etkisiz** | **etkisiz** | **Öğeler görünmüyor**: kutu düz siyah. `size` ile `add_item` sırası fark etmiyor. AÇIK: öğe yazısı siyah mı (varsayılan yazı rengi siyah, bkz. O1)? |
| O16 | scrollable (`text.flag.scrollable` + kapsayıcı) | — | — | — | — | — | **OYUNU ÇÖKERTTİ.** Sayfada üç kapsayıcı var: biri `scrollable_at`, biri kapsayıcıya `color` yazıyor, biri `scrollable_style_2`. Deney 3'teki tek kapsayıcı çalışmıştı. AÇIK: hangisi çökertti. |
| O17 | progress (`create_progress_overlay`) | **−125** | slider ile aynı | slider ile aynı | dolgu zaten kırmızı | çalışır | `ui.panel` ile yapılan çubuk (`ui.bar`) yeşil ve doğru. |

**Kayma kuralı:** kayan türlerde sol kenarı X'e koymak için `position.x = X + dx_tür` yazılır.
- slider ve progress: +0.125
- text_box: +0.144
- combo_button: +0.109
- combo_label: +0.164
- game_button: +0.074

## 3. Deney sonuçları (1–14)

| Deney | Sonuç | Kanıt / not |
|---|---|---|
| 1 İki sunum aynı anda | **hayır** | B açılınca A kapanıyor ("Motorun gözü: A aktif değil"). Tek sunum kuralı (C6.1) kesin. |
| 2 Listbox | hayır | Dar, boş, siyah sütun; seçim yazısı çalışıyor (O15 ile aynı sorun). |
| 3 Scrollable (tek kapsayıcı) | evet | 40 satır kayıyor. |
| 4 Metin/sayı girişi | evet | Değerler geri okunuyor. |
| 5 Combo | evet | Seçim çalışıyor; kutular sola kaymış (dx kuralı). |
| 6 Slider | evet | Değer çalışıyor; çubuk yeşil değil (progress kendi rengi). |
| 7 Animasyon | evet | |
| 8 Fare enter/leave + tık | kısmi | Tık sayacı ve sağ/orta tuş çalışıyor; yeşil kutu (white_plane mesh) görünmüyor. |
| 9 Mesh + resimli düğme | kısmi | Kılıç görünüyor; eğik yeşil kare ve resimli düğme görünmüyor (O6). |
| 10 Yazı boyutu/renk/alfa | evet | |
| 11 Sunumdan haritaya | hayır / 11A hayır / **11B evet** | `screen.map()` ve 11A (`duration = 0` + `screen.return()`) ikisi de deney menüsüne döndü. Yalnız geçiş menüsü (Native `auto_return_to_map` yolu) haritaya götürdü. |
| 12 Esc | evet | |
| 13 Checkbox, tooltip, game_button | evet | "Ama kaymış hâlâ": dx kuralı. |
| 14 `start_background` | **hayır** | Hiçbir şey olmadı, donmadı da. |
| 14A Menüden `.start()` | **evet** | Mor panel göründü. |
| 14B Arka plan + üstte normal | **hayır** | Yalnız üstteki normal sunum göründü; arka plan sunumu görünmedi. |

## 4. Kesin kurallar (std.ui ve derleyici bunlara uyar)

1. Aynı anda tek sunum. İkincisi birincisini kapatır.
2. Menüden sunum `.start()` ile açılır. `start_background` hiçbir koşulda görünmedi.
3. Sunumdan haritaya dönüş: `presentation.duration = 0`, ardından `on enter` bloğunda `screen.map()` çağıran bir geçiş menüsüne `jump()`. Sunumun içinden doğrudan `screen.map()` menüye döner.
4. Bir menü en fazla 16 seçenek gösterir; sınır büyük olasılıkla görünen (koşulu tutan) seçenekler içindir, çünkü Native `town` 26 seçenek tanımlar (`docs/KNOWLEDGE.md`).
5. y'nin üst sınırı 0.75.
6. Kayan türler için dx telafisi (§2).
7. Yazının varsayılan rengi siyah; koyu zeminde renk mutlaka yazılır.
8. `game_button`'a `size` yazılmaz.
9. `number_box` ve `listbox` için `size`, `color` ve `alpha` etkisizdir.
10. simple_text_box ve scrollable kapsayıcıda çökme nedeni bulunana kadar yalnız deneyde çalışan yazım kullanılır (deney 3 ve 4).

## 5. AÇIK sorular → U03 deney turu

1. O4 white_plane mesh: neden `ui.panel` görünüyor da `mesh_at` görünmüyor; C neden sağ üstte çıktı.
2. O12 çökmesi: `size`, `text`, `color` ve `alpha` her biri ayrı sayfada.
3. O16 çökmesi: `scrollable_at` ikinci kez, kapsayıcıya `color`, `scrollable_style_2`; her biri ayrı sayfada.
4. game_button: boyutsuz, ayrıca 0.05 ve 0.1.
5. listbox öğe yazısı: `color` öğe yazısını mı boyuyor; açık renk zemin üstünde öğeler görünüyor mu.
6. combo_button soluk gövde: `alpha = 255`.
7. image_button: gerçek resimli bir kit mesh'i ile (white_plane değil).
8. (kapandı: 11A menüye döndü.)
9. Menü sınırı: `when false` koşullu seçenekler 16'ya sayılıyor mu; `extend menu` ile Native menüye eklenenler aynı sınıra takılıyor mu.
10. y = 0.75 köşe işaretleri: üst kenar gerçekten 0.75 mi (ekran oranı 4:3 ve 21:9'da da sahibi denerse).
