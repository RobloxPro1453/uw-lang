# std.ui Galeri Modu (`examples/std_ui_galeri`) — U09

**Amaç:** `std.ui` bileşenlerinin tamamını koyu zemin üzerinde, ince bir ızgara ve bilinen koordinatlarda göstermek. Sahibi her sayfanın **tek ekran görüntüsüyle** hizayı onaylar.

**Okuma anahtarı (ekranda da geçer):**
- **Mor artı (+)** = bileşenin **görünür sol-alt köşesi** olması gereken `(x, y)` noktası.
- **Izgara:** her `0.05`'te ince çizgi, her `0.1`'de kalın çizgi. Üst kenardaki sayılar x'leri, sol kenardaki sayılar y'leri gösterir (`x` 0..1 soldan sağa, `y` 0..0.75 aşağıdan yukarı; üst sınır 0.75).
- Her bileşenin üstündeki küçük gri yazı **hangi `std.ui` fonksiyonu** olduğunu ve yazıldığı koordinatı söyler.
- Ekranda Türkçe karakterler fontu bozmasın diye sade ASCII harfler kullanıldı (ı/i, ş/s, ğ/g, ü/u, ç/c).
- Tasarım tablosundaki adlarla kod adları farklı olabilir: `button` → `ui.text_button`, `game_button` → `ui.menu_button`, `slider` → `ui.slider_row`, `tooltip` → `ui.tip`.

## Açmak için

```
uw build examples/std_ui_galeri
```

Warband başlatıcısından `std_ui_galeri` modunu seç, **Yeni Oyun**'a bas. Motorun karakter ekranı / yüz editörü bir kez çıkabilir; hızlıca geç. Ardından **STD.UI GALERI (U09)** menüsü açılır.

Menü açılmazsa ya da bir ekrandan haritaya düşersen: haritada **Kamp → Std.UI galerisi (U09)** aynı menüyü açar.

**Ekran görüntüleri:** `C:\Users\yasink\Desktop\UW_GOREV\deney_ui_ss\galeri\` klasörüne, aşağıdaki adlarla koy (klasör yoksa oluştur). Her sayfanın menüye dönmeden önceki tam ekran görüntüsü yeterli.

## Sıralı adımlar (2 dakika)

1. **Sayfa 1 — Temel bileşenler.** Menüden `1 - Temel bilesenler...` seç. Açılır açılmaz ekran görüntüsü: `sayfa1_temel.png`. Kapatmadan önce hızlıca dene: yazı düğmesi ve menü düğmesine tıkla (alttaki sayaçlar artmalı), onay kutusuna tıkla (1/0 değişmeli), kaydırıcıyı sürükle (değer yazısı ve alttaki kaydirici sayısı değişmeli), sayı kutusuna bir sayı yaz, metin kutusuna yazıp Enter'a bas, `choice` oklarını ve `dropdown` listesini değiştir. Alt üç yeşil satır (Dugmeler / Girisler / Secimler) anında güncellenmeli. `Kapat / Esc` veya **Esc** menüye döndürür.
   - Bakılacak hiza: `ui.title` (0.08, 0.60), `ui.label` (0.08, 0.52), `ui.note` (0.08, 0.44), `ui.text_button` (0.08, 0.36), `ui.menu_button` (0.08, 0.28), `ui.checkbox` (0.08, 0.20); sağ sütun `ui.slider_row` (0.53, 0.60), `ui.number` (0.53, 0.52), `ui.entry` (0.53, 0.44), `ui.choice` (0.53, 0.36), `ui.dropdown` (0.53, 0.28). Her birinin görünür sol-alt köşesi mor artının üstünde mi?

2. **Sayfa 2 — Liste, resim, çubuk, ipucu.** Menüden `2 - Liste, resim, cubuk, ipucu...` seç. Açılır açılmaz ekran görüntüsü: `sayfa2_liste_resim.png`. `list_view` içinde 14 satır var; tekerlekle kaydır ve bir satıra tıkla → alttaki "Secilen satir: N (Satir N)" yazısı değişmeli. Kılıç resminin (`ui.item_image`), portrenin (`ui.portrait`) ve tıklanır portrenin (`ui.portrait_button`) sol-alt köşeleri mor artılarda mı; portre düğmesine tıklayınca "Portre dugmesi tiklama" sayacı artıyor mu? "Uzerine gel: ipucu (ui.tip)" düğmesinin üzerine gelip bekle → ipucu balonu çıkıyor mu? Yeşil çubuk (`ui.bar`, %60 dolu) `(0.40, 0.245)` artısında mı ve yazısı çubuğun hemen üstünde mi? `Kapat / Esc` veya **Esc** menüye döner.

3. **Sayfa 3 — Pencere, sekmeler, onay, HUD.** Menüden `3 - Pencere, sekmeler, onay, HUD...` seç. Açılır açılmaz ekran görüntüsü: `sayfa3_pencere.png` (Duzen sekmesi). Pencere çerçevesi, altın başlık, sağ altta `Kapat` düğmesi ve sekmelerin altındaki altın seçili sekme çizgisi doğru yerde mi? `Duzen` sekmesinde `row 0` (x=0.180), `row 1` (x=0.500) ve `row_x 0/1/2` (0.180 / 0.393 / 0.607) yazıları mor artılarda mı?
   - **Onay sekmesi:** `Onay` sekmesine tıkla, `Onay penceresini ac (ui.confirm)` düğmesine bas. Ekran görüntüsü: `sayfa3_onay.png` (koyu onay katmanı pencerenin üstünde, `Evet` / `Hayir` düğmeleri). `Evet`'e bas → "Son onay cevabi: Evet (1) - onaylandi" yazmalı; istersen bir daha açıp `Hayir`'ı dene → "Hayir (0) - vazgecildi".
   - **Çıkış sekmesi:** `Cikis` sekmesinde `Galeri menusune don (ui.leave_to)` menüye döndürmeli. Sayfayı yeniden açıp `Haritaya don (ui.leave_to_map)` haritaya götürmeli (menüde kalıyorsa not et). Haritadan **Kamp → Std.UI galerisi (U09)** ile menüye dönülür.
   - **HUD kalıbı:** Pencere ekranında sağ alttaki `Kapat`'a veya **Esc**'ye bas → ekran kapanır ve sağ üstte `galeri_hud` HUD paneli belirir ("ui.hud_resume(galeri_hud): HUD geri geldi"). Ekran görüntüsü: `sayfa3_hud.png`. HUD'daki `Pencere sayfasini ac` pencereyi yeniden açar; `Galeri menusune don (ui.leave_to)` menüye döner. Ayrıca ana menüdeki `HUD ekranini ac (galeri_hud)` seçeneği HUD'u doğrudan açar.

4. **Sayfa 4 — Tablo ve dağıtım.** Menüden `4 - Tablo ve dagitim...` seç. Açılır açılmaz ekran görüntüsü: `sayfa4_tablo.png`. Sol üstte tablo: altın başlık satırı `(0.08, 0.60)`, başlığın altında ince altın çizgi `(0.08, 0.588)`, dört satır `(0.08, 0.55)`'ten 0.04 adımla inen iki renkli bant üzerinde (`Kilic / Kalkan / Zirh / At`). Sağ üstte `ui.column` imleciyle inen başlık, etiket ve not; `ui.row` ile iki sütun x'i (0.600, 0.770); `ui.row_x` ile üç sütun x'i (0.600, 0.713, 0.827) mor artılarda mı? Sol altta `ui.grid` ile 3 sütun × 2 satır = 6 kare hücre (0..5 numaralı, soldan sağa, yukarıdan aşağıya); her karenin sol-alt köşesi mor artıda mı? `Kapat / Esc` veya **Esc** menüye döner.

5. **Uzun menü (menu_pages + DEVAMI).** Menüden `Uzun menu demosu (ui.menu_pages + DEVAMI)` seç. 1. sayfa başlığı `sayfa 1 / 2` ve `ui.menu_page_start(0, 14) = 0` göstermeli; 14 örnek seçenek + `DEVAMI` + `Galeri menusune don` = **16** seçenek görünmeli (hepsi eksiksiz). `DEVAMI`'ya bas: 2. sayfa `sayfa 2 / 2` ve `ui.menu_page_start(1, 14) = 14` göstermeli; 4 örnek seçenek + `Onceki sayfa` + `Galeri menusune don` var. `Onceki sayfa` ile geri dön. Ana galeri menüsünün kendisi 7 seçenektir.

## Neyi onaylıyorsun

- **Sayfa 1–4 hizası:** Her bileşenin görünür sol-alt köşesi kendi mor artısının üstünde mi (ekran görüntüsü + gözle).
- **Taşma / üst üste binme / kesik yazı** var mı; varsa hangi bileşen, hangi yöne, yaklaşık kaç ızgara birimi (1 ince kare = 0.05).
- **Etkileşimler:** Sayfa 1'deki tüm alanlar, sayfa 2'de liste kaydırma + satır tıklama + ipucu + portre düğmesi, sayfa 3'te sekmeler + onay Evet/Hayır + `leave_to` / `leave_to_map` + HUD'un geri gelmesi.
- **Menüler:** Hiçbir menü 16'yı geçmiyor, `DEVAMI` 2. sayfaya geçiriyor, `Kapat / Esc` ve `Kamp` dönüşleri çalışıyor.

## Geri bildirim şablonu (kopyala-yapıştır)

```
Sayfa 1 hiza: evet / hayir (kayan: ...)
Sayfa 1 etkilesim: dugmeler ... kutu ... slider ... number ... entry ... choice ... dropdown ...
Sayfa 2 hiza: evet / hayir (kayan: ...)
Sayfa 2 etkilesim: list_view kaydirma ... satir tik ... ipucu ... portre dugmesi ... bar ...
Sayfa 3 hiza: evet / hayir (pencere / sekmeler: ...)
Sayfa 3 etkilesim: sekme ... confirm Evet/Hayir ... leave_to ... leave_to_map ... Kapat/Esc -> HUD ... HUD dugmeleri ...
Sayfa 4 hiza: evet / hayir (tablo ... sutun ... row/row_x ... grid ...)
Uzun menu: 16 secenek ... DEVAMI ... 2. sayfa ...
Ekran goruntuleri: C:\Users\yasink\Desktop\UW_GOREV\deney_ui_ss\galeri\
```

Olumsuzsa kısa not ekle (ör. "Sayfa 2: portre dugmesi artinin 0.02 saginda; Sayfa 3: Hayir deyince menuye dondu").
