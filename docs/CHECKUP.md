# Oyunda Denenecekler (CHECKUP)

> Son düzenleme: **2026-12-18**. Bu sayfa baştan temizlendi: üstte **yalnız şu an gerçekten oynayabileceğin açık testler** adım adım ve tek tek yer alır.
> Önceki tüm sonuçların, eski turların ve teknik derleyici notlarının tamamı **silinmeden en alttaki Bölüm 5 (Arşiv)** kısmına alındı.

**L4 VS Code eklentisi (2026-12-18, tek adım):** `uw install-editor` → VS Code'u yeniden yükle → hatalı bir `.uw` dosyası aç (örneğin `var x = `) → kırmızı çizgi görünüyor mu? Görünmüyorsa `uw` komutunun PATH'te olduğunu ve VS Code ayarı `uw.path`i denetle; göründüyse L4'ün elle VSIX sınavı geçti. **Sonuç:**

## AÇIK KRİTİK DOĞRULAMA — UW Studio Harita Editörü (`v0.3.0` Kök-Neden Onarımı, 2026-12-16)

- **Durum:** Harita Editörü'nde şehir/mekân koymanın çalışmamasının **5 gerçek kök nedeni** bulunup düzeltildi ve testlerle sabitlendi:
  1. Üretilen `features/map_parties.uw`, `map_icons.uw`, `map_scenes.uw`, `map_locations.uw` ve `lib/map_zones.uw` dosyaları `main.uw`'ye `import` edilmediği için `uw build` tarafından tamamen atlanıyordu → artık otomatik `main.uw` import yazımı + açılışta eksik import onarımı (`map_sync_main_imports`) var.
  2. Çekirdek derleyicide `on game.event_party_encounter(enc) when enc == party.<id>` içindeki `enc` parametresi türsüz sayı sanılıp `÷ 1000` (`store_div :enc, 1000`) yapıldığı için özel şehir menüsü oyunda **asla** açılmıyordu → `uw_core` `game_hook_item` + `Hook::param_kind` düzeltildi (`game_event_party_encounter_bound_party_stays_unscaled` testi yeşil).
  3. `uw_patch::record::set_part` `[pf_is_static, pf_always_visible, ...]` bayrak listesinin içindeki virgülleri böldüğü ve `table_records` kısmi `party_flags` struct'ı ürettiği için ikon değiştirmek `E0218` ile reddediliyordu → ikisi de düzeltildi (`save_single_party_icon_part_keeps_inherited_flags` testi yeşil).
  4. Menü arka plan resmi Warband'ın yoksaydığı 4. tuple yuvasına yazılıyordu → gerçek Warband `on enter { game.background_mesh = mesh.<bg> }` (`set_background_mesh`) biçimine alındı; özel BRF ikonları `on game.start { party.<id>.icon = map_icon.<id> }` ile bağlanıyor; `like none` artık geçerli bağımsız parti üretiyor.
  5. Yerleşim ekleme kartı (otomatik odak, Türkçe güvenli otomatik `id` türetme, `Enter`/`Esc`, kanvas hedef pini) ve güvenli yerleşim silme (`map_delete_party_uw`) eklendi.
- **Oyunda doğrulama adımı (~2 dk):** Harita Editörü'nde `N` ile haritaya yeni bir şehir koy → isteğe bağlı ikon/menü ekle → `uw build` → Warband'da **Yeni Oyun** açıp yeni şehrin haritada görünmesini ve tıklanınca menüsünün arka plan görseliyle açılmasını doğrula.
- **Sonuç:**

---

**Harita Editörü yerleşim menüsü (sahibi oyunda, 2026-12-18, `examples/alex` BabaproKöy):** Menü açıldı ama arka plan
resmi yok, altta kırmızı `get_object failed for mesh: mesh_pic_camp`. Yerleşim haritada tarafsız, 0 garnizonlu göründü
(`like town_1` yalnız kaydı kopyalar; krallık/garnizon ayrıca verilmezse beklenen hâl, Studio "Genel" sekmesinde açıkça
söylenmeli). **Kök neden ve düzeltme:** derleyici menünün `mesh_name` yuvasına kayıt kimliğini (`mesh_pic_camp`) yazıyordu;
motor orada BRF kaynak adını (`pic_camp`) arar → `lower/items.rs` artık `mesh_` önekini atıyor (golden `menu_flags`).
Arka planı asıl çizen `on enter { game.background_mesh = mesh.pic_camp }`; eski Studio sürümüyle üretilen
`features/map_locations.uw` bu biçime çevrildi. **Oyunda doğrulandı (sahibi, 2026-12-18):** `uw build examples/alex` →
BabaproKöy'e girildi, kamp resmi göründü, kırmızı yazı çıkmadı, şehir menüsü açıldı. Kalan: tarafsız/0 garnizon metni Studio'da.

**Düzeldi (2026-12-18, Geri Dönüşüm Kutusu; oyunda/Studio'da bir kez dene: bir dosya sil, kutudan geri al):** UW Studio'da dosya/klasör silme artık Geri Dönüşüm Kutusu'na taşıyor; kutu reddederse hiçbir şey silinmiyor.

## Başlamadan Önce — 4 Basit Kural

1. Her testte Warband launcher'ından ilgili modu seçip **Yeni Oyun** aç (aksi açıkça yazmadıkça eski kayıt kullanma).
2. Karakter yaratma / yüz ekranı çıkarsa normaldir (bilinen durum) — hızlıca geç, oyuna gir.
3. Her maddenin altındaki **`Sonuç:`** satırına gördüğünü kendi kelimelerinle yaz ("geçti", "şu hatayı verdi: …", "denemedim" hepsi değerli).
4. Bir testte oyun çökerse veya takılırsa zorlama: ekrandaki yazıyı (ya da ekran görüntüsü klasörünü) yaz, sıradaki teste geç.

---

## BÖLÜM 1 — Şu An Kurulu Modlar (Hemen Launcher'dan Seçip Oynayabilirsin · 7 Test)

> Bu modlar şu an Warband `Modules/` klasöründe **kurulu**. Hiçbir komut çalıştırmadan doğrudan launcher'dan açabilirsin.

### 1) `merchant` — Kervan Diyaloğu Kontrolü ⭐ (~3 dk)

- **Launcher'da seç:** `merchant` (güncel kurulu: 2026-12-15)
- **Ne değişti:** Önceki testte kervanda "Aren toprakları" yazıyordu ve kendi kervanına saldırabiliyordun. İki slot + faction düzeltildi (artık kendi krallığının kervanı).
- **Adım adım yap:**
  1. Yeni Oyun aç (Praven yakınında başlarsın).
  2. Praven şehir menüsüne gir → **"Lonca kervanını yola çıkar"** seçeneğine bas (100 dinar).
  3. Haritada çıkan **Lonca Kervanı**'na tıkla, yanına gidip konuş.
- **Kontrol et ve raporla:**
  - (a) Kervan haritada küçük at arabası/katır simgesiyle çıkıyor ve hedef şehre yürüyor mu?
  - (b) Kervanla konuşunca **"Aren toprakları"** gibi bozuk metin gitti mi, hedef şehir düzgün yazıyor mu?
  - (c) Artık kendi kervanına **saldırma / soygun** seçeneği yok mu?
  - (d) Varış ve geri dönüş mesajları düzgün düşüyor mu?
- **Sonuç:**

---

### 2) `bos_taban_deneme` — Sıfırdan Boş Taban (`base: empty`) Açılış Kontrolü ⭐ (~3 dk)

- **Launcher'da seç:** `bos_taban_deneme` (güncel kurulu: `skills.txt` 42/42 tamamlandıktan sonraki sürüm)
- **Ne değişti:** Önceki testlerde `strings.txt`, `main_menu_background` ve eksik `skills.txt` (37/42) hataları çıkmıştı. Tüm dosya seti Native ile karşılaştırılıp eksikler kapatıldı.
- **Adım adım yap:**
  1. Launcher'dan `bos_taban_deneme` seçip oyunu başlat.
  2. Ana menünün arka planına bak, sonra **Yeni Oyun** aç.
  3. Haritaya geçebilirsen bir lordla konuşmayı ve bir sahneye girmeyi dene.
- **Kontrol et ve raporla:**
  - (a) Ana menü çökmeden ve arka plan görseliyle açıldı mı?
  - (b) Yeni Oyun takılmadan haritaya geçti mi? (Hata verirse ekrandaki tam yazıyı yaz.)
  - (c) Haritada **"bos taban: merhaba"** mesajı çıktı mı ve paran **300 dinar** arttı mı?
  - (d) Lordla konuşma ve sahnede yürüyüş (donuk mu normal mi) çalıştı mı?
- **Sonuç:**

---

### 3) `wait_probe` — Görevde İptal + Haritada 1 Gün Bekleme ⭐ (~4 dk)

- **Launcher'da seç:** `wait_probe` (kurulu)
- **Ne değişti:** Görev içinde çalışan `wait` akışı artık sahneden çıkınca iptal olmalı; haritada `wait 1 day` ise 6 saat erken değil tam 24 saat sonra bitmeli.
- **Adım adım yap:**
  1. Yeni Oyun aç → herhangi bir köy/şehir sokağına (sahneye) gir.
  2. **K** tuşuna bas → ekranda **`UW wait: 1 of 3`** yazısını görür görmez **Tab** ile sahneden çık ve haritada ~10 saniye bekle.
  3. Tekrar sahneye gir, tekrar **K**'ya bas ve bu sefer çıkmadan bekle.
  4. **`UW wait: one day starts at hour …, time of day …`** yazısı çıkınca haritaya dön, kamp kurup 1 gün bekle.
- **Kontrol et ve raporla:**
  - (a) İlk denemede Tab ile çıkınca haritada **`2 of 3`** / **`3 of 3`** çıkmadı mı? (Çıkmamalı = iptal çalıştı.)
  - (b) İkinci denemede **`1 of 3`**, **`2 of 3`**, **`3 of 3`** yaklaşık 2'şer saniye arayla geldi mi?
  - (c) Kampta 1 gün bekleyince çıkan son satırda **`time of day`** başlangıçtaki saatle aynı mı (ör. ikisi de `time of day 6`) ve kaç saat geçti yazdı?
- **Sonuç:**

---

### 4) `alex` — Ekran Yazıları, Sinematik ve Hesap Makinesi Kontrolü (~5 dk)

- **Launcher'da seç:** `alex` (kurulu)
- **Ne değişti:** Dayanıklılık/gizlilik yazılarının envanter ve diyalog açılıp kapanınca hayatta kalması + yazmaç yeniden numaralandırması sonrası hikâye ekranları ve hesap makinesinde metin/sayı bozulması olup olmadığı kontrol edilecek.
- **Adım adım yap:**
  1. Yeni Oyun aç → bir şehir/köy sahnesine gir (sol altta `Stamina` ve sol üstte `Friends/Foes` görünür).
  2. **I** ile Envanter aç, kapa.
  3. Bir NPC ile konuşup diyaloğu kapat (ya da haritada bir lordla konuş, geri dön).
  4. Sahnede **Numpad 3**'e basıp sinematik çekimi başlat, bitmesini bekle.
  5. `alex` içindeki hesap makinesi ve hikâye yazı ekranlarını açıp 1–2 işlem yap.
- **Kontrol et ve raporla:**
  - (a) Envanter aç-kapa sonrası Stamina çubuğu geri gelip doğru değeri gösterdi mi?
  - (b) Diyalog aç-kapa sonrası yazılar üst üste binmeden geri geldi mi?
  - (c) **Numpad 3** sinematiğinde bölüm başlığı göründü mü, çekim bitince çubuklar geri geldi mi?
  - (d) Hikâye ekranlarında ve hesap makinesinde bozuk/kaymış yazı veya yanlış sayı var mı?
- **Sonuç:**

---

### 5) `log_probe` — Gerçek Oyun Hata Günlüğü Yakalama (`A1.4` · ~2 dk)

- **Launcher'da seç:** `log_probe` (kurulu)
- **Ne değişti:** Bu mod bilerek 2 küçük betik hatası üretir; amacımız gerçek Warband `rgl_log.txt` çıktısını yakalayıp `uw log` aracının `.uw` satırını ve `kit trap` notunu doğru gösterip göstermediğini kanıtlamak.
- **Adım adım yap:**
  1. `log_probe` ile **Yeni Oyun** aç, haritaya kadar gir (oyun normal devam eder, sol altta kırmızı SCRIPT ERROR satırları çıkması beklenir).
  2. Oyundan çık.
  3. Terminalde proje klasöründe `uw log examples/log_probe` çalıştır (veya sadece `rgl_log.txt`'deki kırmızı satırları yapıştır).
- **Kontrol et ve raporla:**
  - (a) Oyunda SCRIPT ERROR satırları çıktı mı?
  - (b) `uw log` çıktısında dosya/satır numarası ve `kit trap` notu doğru göründü mü?
- **Sonuç:**

---

### 6) `merchant` — Eski Kayıt Uyumluluğu Testi (`S1 / SAL-E02` · ~5 dk) ⭐

- **Launcher'da seç:** `merchant`
- **Amaç:** Bir moda sonradan yeni değişken + liste eklendiğinde **eski kayıt dosyasının bozulmadan açıldığını** kanıtlamak (en kritik kayıt güvenliği testi).
- **Adım adım yap:**
  1. `merchant` ile **Yeni Oyun** aç, Praven mesajını ("140 dinar") gör, oyunu **`S1 v1`** adıyla kaydet ve oyundan çık.
  2. `examples/merchant/main.uw` dosyasının en sonuna şu iki satırı ekle:
     ```uw
     var ziyaret = 0
     var gunler: list[4]
     ```
  3. Terminalde (veya Studio'da) `uw build examples/merchant` ile tekrar derle.
  4. Warband'ı aç → **`merchant`** → **`S1 v1`** kaydını yükle.
  5. *(Test bitince o iki satırı geri silebilirsin.)*
- **Kontrol et ve raporla:**
  - (a) Derleme hatasız geçti mi? (Hata çıktıysa tam metni yaz.)
  - (b) Eski **`S1 v1`** kaydı çökmeden açıldı mı?
  - (c) Karakter adı, özellikler ve 140 dinar aynen duruyor mu?
  - (d) Ekranda veya `uw log`'da `SCRIPT ERROR` çıktı mı?
- **Sonuç:**

---

### 7) UW Studio — BRF 3B Doku & UV Kontrolü (~2 dk)

- **Uygulama:** Yeni derlenen `studio/src-tauri/target/release/uw-studio.exe`
- **Ne değişti:** Önceki testte bacak dokusunda yanlış/ters UV vardı (`1 - v` + `flipY` çift tersleme bug'ı). Düzeltildi, beyaz temel renk + `RepeatWrapping` + sağ üstte `UV çevir` düğmesi eklendi.
- **Adım adım yap:**
  1. UW Studio'yu aç, bir mod klasörü (ör. L&D veya Native `Resource/`) aç.
  2. **Mod → 3B Model (BRF)** panelini aç; bir at (`horse`), bir zırh ve daha önce bozuk çıkan bacak mesh'ine tıkla.
- **Kontrol et ve raporla:**
  - (a) Mod klasöründeki `.brf` dosyaları otomatik listelendi mi ve `wb_plus_blackjack_item.brf` gibi eski dosyalar hatasız açıldı mı?
  - (b) Bacak / at / zırh dokuları artık doğru oturuyor mu? (Değilse `UV çevir` tuşuna basınca düzeliyor mu?)
- **Sonuç:**

---

## BÖLÜM 2 — Önce Tek Komut `uw build` Gerektiren Hazır Modlar (3 Test)

> Bu 3 modun kodu projede **tamamen hazır**, sadece Warband `Modules/` içine güncel derlemesi yapılmamış (veya eski tarihli).
> Oynamadan önce terminalde şu 3 komutu çalıştır (istersen "bunları kur" de, ben çalıştırayım):
>
> ```powershell
> uw build examples/farewell
> uw build examples/probes/party_ai
> uw build examples/company
> ```

### 8) `farewell` — Baba ile Veda Sahnesi (`D9` Sınavı · ~5 dk) ⭐

- **Launcher'da seç:** `farewell`
- **Adım adım yap:**
  1. Yeni Oyun aç → haritada ilk köye (`village_1` / başlangıç köyü) git.
  2. Köy menüsünde **"Visit your father"** seçeneğine bas.
  3. Sahnede babanın gelişini, kameranın ona dönüşünü ve iki seçenekli konuşma kutusunu izle; sonra **Tab** ile sahneden yarım çıkıp tekrar girmeyi dene; en sonunda sahneyi tamamlayıp kaydet-yükle yap.
- **Kontrol et ve raporla:**
  - (a) Baba çökmeden, doğru yüzle sahnede doğdu mu?
  - (b) Kamera babanın önüne dönüp konuşma kutusunu açtı mı?
  - (c) Sahneyi ortasında Tab ile yarıda bırakınca akış iptal olup sonraki girişte baştan başladı mı?
  - (d) Tamamlayınca av yayı envanterde kaldı mı ve kaydet-yükle sonrası sahne tekrarlamadı mı?
- **Sonuç:**

---

### 9) `party_ai` — Yoldaş Partisi Tek Başına Yürüyor mu? (`L1` Probu · ~4 dk)

- **Launcher'da seç:** `party_ai`
- **Adım adım yap:**
  1. Yeni Oyun aç (Praven yanında başlarsın).
  2. **Kamp** menüsüne gir → kuryeyi/yoldaş partisini gönder.
  3. Haritada kendi karakterini hareket ettirmeden bekle; yoldaş partisi yoldayken bir kez kaydet-yükle yap.
- **Kontrol et ve raporla:**
  - (a) Yoldaş partisi sensiz tek başına hedef şehre yürüdü mü?
  - (b) Hedefe varınca varış mesajı geldi mi ve geri döndü mü?
  - (c) Yoldayken kaydet-yükle yapınca yolculuk bozulmadan devam etti mi?
- **Sonuç:**

---

### 10) `company` — Kamp Talimi & Sözleşme Zamanlı Akış + Kaydet/Yükle (~5 dk)

- **Launcher'da seç:** `company` (güncel derlendikten sonra)
- **Adım adım yap:**
  1. Yeni Oyun aç → şirkette bir kamp talimi veya süreli sözleşme başlat.
  2. Süre dolmadan önce kaydet → oyundan çık → kaydı tekrar yükle → sürenin dolmasını bekle.
  3. Bir kez de yükleme sonrası iptal (talimden vazgeçme / sözleşmeyi iptal etme) dene.
- **Kontrol et ve raporla:**
  - (a) Kaydet-yükle sonrası talim / sözleşme son tarihi doğru zamanda doldu mu (yoksa hiç bitmedi mi veya anında mı bitti)?
  - (b) Yükleme sonrası iptal seçeneği hem yazıyı hem bekleyen zamanlayıcıyı durdurdu mu?
- **Sonuç:**

---

## BÖLÜM 3 — Neden "44 Test" Denmişti? (Şu An Oynayamazsın — Önce Ajan Hazırlayacak)

Eski listede 40'a yakın madde görünmesinin nedeni iki gruptu — bunları üstteki listeye koymadım ki boş yere aramayasın:

1. **Henüz derlenebilir modu olmayan ~15 motor deneyi (`A6` + `S0`):**
   - `S0` (`uw_sim` 18 hesabı karşılaştırması), `s68`/`pos64` yaz-oku, `troop_set_slot 5000` kayıt boyutu, `set_player_troop`, haritada aralık-0 basit tetik & 16×5 FPS yük testi, `start_background_presentation`, `game_get_troop_wage` kanalları, `@…` metin ekle-eski kayıt yükle, `try_for_range 1e5..1e7` donma eşiği, `village` 25. seçenek sınırı, `ti_once` kaydırma.
   - **Plan:** Bunları 15 ayrı küçük mod yapmak yerine, sırası gelince tek bir **`uw_deney_paketi`** modu içinde toplayıp kuracağız; tek oyunda 5 dakikada hepsini bitireceksin.
2. **Önce ajan tarafından kodda düzeltilmesi gereken 3 eski başarısız test:**
   - `override_menu_probe` (`E11`): "the camp menu opened (after Native)" çıktı ama `"Resume travelling."` yazısı değişmedi → önce derleyici/örnek incelenip düzeltilecek.
   - `override_probe`: `game_get_money_text` (`"N UW denars"`) envanterde görünmedi → önce derleyici tarafında incelenecek.
   - `ui_probe`: ekran açılıyor ama yazılar/düğmeler üst üste biniyor ve açılır liste gri → `examples/probes/ui_probe/main.uw` yerleşimi elden geçecek.

---

## BÖLÜM 4 — UW Studio Hataları (Düzeltildi) ve Harita Editörü 2.0 (2026-12-16, v0.4.0)

- **[DÜZELTİLDİ 2026-12-16] Sahte "kaydedilmemiş değişiklik var" uyarısı:** `editor/index.tsx` artık Monaco `alternativeVersionId` + kaydedilmiş taban metin karşılaştırmasıyla çalışıyor (yükleme/CRLF normalizasyonu kirli yapmaz, `Ctrl+Z` ile geri alınca kirli işareti temizlenir); `App.tsx`/`store.tsx` sekme kapatma koruyucusunu yalnız kapatılan sekmeye (`targetPanelId`) daralttı; `tables/index.tsx` geri alınan taslak bug'ı düzeltildi ve Map/Tables çift `dirtyPaths` uyarısı kaldırıldı.
- **[DÜZELTİLDİ 2026-12-16] Harita Editörü — proje partisi koordinatlarının 1000'e bölünmesi:** `studio/src/panels/map/index.tsx` `coordsOf` düzeltildi (dünya birimleri doğrudan okunur; `Lonca Kervanı` artık Praven yanında `(-95, 25)` noktasında) ve `table_records.rs::save_updates_party_coordinates` testiyle sabitlendi.
- **[DÜZELTİLDİ 2026-12-16] Harita Editörü — 25 gizli Native motor kuklası yığılması:** `table_records.rs::native_parties_inner` `{!}` önekli ve `pf_disabled` (`256`) bayraklı sistem partilerini `system: true` olarak işaretliyor (test pinli); haritada varsayılan olarak gizli, isteğe bağlı `Sistem` anahtarıyla açılabilir.
- **[TAMAMLANDI — FAZ 1, 2026-12-16] Harita Editörü 2.0 Mekansal Katmanlar & `std.geo` Köprüsü:**
  - Harita üstünde etkileşimli **Poligon Bölge**, **Daire Bölge** ve **Devriye/Kervan Rotası** çizimi, köşe/yarıçap sürükleme, canlı imleç koordinatı, tam lejant (`Şehir / Kale / Köy / Proje / Bölge`), proje partisinde `Koda Git`, atomik `.uw-studio/map_zones.json` kaydı ve tek tık saf UW `lib/map_zones.uw` (`import std.geo`) üretimi eklendi (`map_zones.rs` `uw_core::parse` + `std_geo.rs` `uw_sim` VM testli).
  - **Sonraki faz (v0.5+):** Native şehre tek tık "Override ile taşı", haritaya sağ tık "Yeni yerleşim ekle", `uw sim` harita ısı haritası ve Three.js 3B WebGL `map.txt` + DDS arazi boyama editörü.

---

## BÖLÜM 5 — Arşiv: Tamamlanan Oyun Sonuçları ve Eski Derleyici Notları (Kayıpsız)

> Daha eski deneylerin tamamı `docs/arsiv/checkup-2026-12.md` içindedir. Aşağıdakiler 2026-12-05 – 2026-12-13 arası buradan alınıp korunan sonuçlardır.

### Tamamlanan / Geçen Oyun Testleri
- **`fn_value` tur 2 (`B3.6 / B-fnv`, 2026-12-13) — GEÇTİ:** Sahne içinde `Q` ile `"target ran, 21 doubled is 42"` satırı **3 kez** çıktı (doğrudan + ham dolaylı + UW dolaylı çağrı). Sahibi: *"evet, ss koydum klasöre"*.
- **`alex` `C-ui` iki ekran yazısı aynı anda (2026-12-13) — GEÇTİ:** Sol altta `Stamina` ve sol üstte `Friends/Foes` aynı anda ve titremeden durdu. Sahibi: *"evet titremeden duruylar guzel"*.
- **`merchant` hızlı tur (2026-12-07 & 2026-12-13) — GEÇTİ:** Praven açılışı + 140 dinar (karakter/yüz ekranı hâlâ çıkıyor — bilinen durum), Lonca defteri + kalıcı `Durum:` satırı, Praven→Suno yağ seferi deftere işlendi, kervan yoldayken kaydet-yükle bozulmadı, lord diyaloğu standart ve sorunsuz, sahnede yürüyüş/zıplama normal.
- **`merchant` kervan 1. ve 2. tur notları (2026-12-13):** 1. turda kervan çıkıyordu ama oyuncu adı görünüyordu ve saldırılabiliyordu; 2. turda oyuncu adı kalktı, "Aren toprakları" ve soygun seçeneği için Tekrar-2 yapıldı (yukarıda Madde 1).
- **`wait_probe` ilk tur (2026-12-07):** Sahnede 2 sn sayma, `K` ile durdurma ve haritada kaydet-yükle çalıştı; `wait 1 day` 6 saat erken bitiyordu, düzeltildi (tekrarı yukarıda Madde 3).
- **3. tur sonucu (2026-12-05):** #1–#7 ve değirmen seçeneği çalıştı; ertelenen `[mikro]` hatalar: (1) eğitim bayrakları yola göre dizilmiyor, (2) `alex` değirmeni haftalık bütçe raporunda görünmüyor, (3) Free Company çavuş ekibi teçhizatı Svadyalı milisle aynı.

### Önceki Başarısız / Kısmi Test Sonuçları (Kod İncelemesi Bekliyor)
- **`override_menu_probe` (`E11`, 2026-12-06):** *"the camp menu opened after native gibi bir şey yazdı kampa basınca, ama yolculuğa devam et yerine dediğin şey yazmadı."*
- **`override_probe` (2026-12-06):** *"hayır normal kendi paramızı yazıyor hâlâ dükkânda da aynı fiyatlar N UW falan yazmıyor."*
- **`bos_taban_deneme` eski turlar (2026-12-13):** Tur 1'de `strings.txt`, Tur 2'de `get_object failed for mesh: main_menu_background`, Tur 3'te eksik `skills.txt` (37/42) hatası çıktı — tamamı kapatıldı (tekrarı yukarıda Madde 2).
- **Eski turlardan açık kalan genel gözlemler (2026-11-29 / 11-30):** (1) Hesap makinesi düğmeleri ara sıra takılıyor; (2) Ekran açıkken Esc duraklatma menüsünü de açıyor; (3) Yoldaşlarla gezilebilen kamp tasarlanacak; (4) Kamp menüsünden dinlenince parti birkaç adım yürüyüp 8 saat dolmadan dönüyor; (5) Ağaç yalnız belli açılardan vuruluyor ve devrilince altı açık; (6) Konuşma/günlük portresi küçük ayarlanamıyor `[makro adayı]`.

### Ertelenen Derleyici / CodeRabbit Teknik Notları (Oyunda Denenecek Bir Şey Yok)
- `uw_check`: `override` veya kopya kayıtta liste eleman sayısı değiştirilemez (`same_shape`, `crates/uw_check/src/lib.rs:316-344`); hata verir, bozmaz.
- `class` kurucusu (2026-12-06): satır değerlerden önce alınıyor (`Camp(label = "yeni", copy = eski.label)` eski tutamaçtan yeni metni görebilir; `max 1` doluyken satır boşaltan değer `none` verebilir).
- `inline fn` gövdesindeki hata, fonksiyonun yazıldığı dosya yerine çağıran dosya adıyla gösteriliyor (satır doğru).
- Kitin `global.current_town` gibi küresel değişkenleri türsüz (`global.current_town.mill` "unknown name" verir; parametreyle `v: party` çalışır — B tür işinde ele alınacak).
- Demet döndüren fonksiyonlarda her yolun demet döndürmesi ve `return (troop, 2)` tür karşılaştırması henüz yok; doğru/yanlış değerin `sum`'a girmesi ve kit konum sonucu bulunamazsa tanımsız kalma açık.

---

<sub>Ajanlar için: yeni deneme biçimi: numaralı başlık (mod adı + tahmini süre) · "Ne değişti" · "Adım adım yap" · "Kontrol et ve raporla" · boş **Sonuç:** satırı. Yalnız tuş ve ekranda görüneni yaz; ajan terimi kullanma; henüz modu kurulmamış deneyleri Bölüm 1'e koyma. Oyun bulgusu önce sınıflanır (`KARARNAMELER.md`): `[mikro]` sınav kodu, `[makro]` dil/derleyici.</sub>
