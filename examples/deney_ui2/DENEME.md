# Arayüz Deneyleri 2 (`examples/deney_ui2`) — U03

`docs/bilgi/UI_KALIBRASYON.md` §5'teki açık soruları kapatacak 2 dakikalık deney modu.
Her soru ayrı bir sayfadır; çökme şüphelileri (son 7 seçenek) tek tek ayrı sayfadadır ve menüde en sonda durur.
Her sayfada mor **artı** yazılan (x, y) noktasını, yeşil yazı motorun geri okuduğu konumu gösterir.

## Açmak için

```
uw build examples/deney_ui2
```

Warband başlatıcısından `deney_ui2` modunu seç, **Yeni Oyun**'a bas. Karakter ekranı / yüz editörü bir kez çıkarsa hızlıca geç; **ARAYUZ DENEYLERI 2** menüsü açılır.
Menü açılmazsa veya bir ekrandan haritaya düşersen: haritada **Kamp → Arayuz deneyleri 2 (tur 2)** aynı menüyü açar.
Her ekran **Kapat / Esc** düğmesi veya **Esc** ile kapanır; normal sayfalar 3 dakika, riskli sayfalar 90 saniye sonra kendiliğinden kapanır.
Ekran yazıları sade harflerle yazıldı; başlıklardaki **ÇÖKEBİLİR, en son dene** uyarısına dikkat et.

**Ekran görüntüleri:** `C:\Users\yasink\Desktop\UW_GOREV\deney_ui_ss\tur2\` klasörüne, sayfa adıyla kaydet (ör. `Q1.png`, `Q4.png`, `O12b_size.png`). Klasör yoksa oluştur.

## Sıralı adımlar (2 dakika)

1. **Q1 (O4)** — Aç, bak: A yeşil panel görünüyor mu? B (aynı boyut, `mesh_at`) görünüyor mu? C yazılan noktada mı, ekranın sağ üstünde mi? Görüntü: `Q1.png`. Kapat.
2. **Q4 (game_button)** — Üç düğmeye sırayla tıkla: A boyutsuz, B `size 0.05`, C `size 0.1`. Her biri normal/küçük/dev/ters mi, tıklama altta yazıyor mu? Görüntü: `Q4.png`. Kapat.
3. **Q5 (listbox)** — Üç kutu: A koyu zeminde varsayılan, B açık sarı zemin üzerinde varsayılan, C koyu zeminde `color=#FF3030`. Öğe yazıları hangilerinde görünüyor? C'de yazı kırmızı mı? Görüntü: `Q5.png`. Kapat.
4. **Q6 (combo_button)** — Soldaki A varsayılan, sağdaki B `alpha=255`. B'nin gövdesi belirgin mi? İkisine tıkla, seçim altta yazıyor mu? Görüntü: `Q6.png`. Kapat.
5. **Q7 (image_button)** — Gerçek resimli kit mesh'i (`mesh.pic_camp`) üç boyutta: 0.10×0.10, 0.20×0.15, 0.35×0.25. Görünüyorlar mı, tıklayınca sayaç artıyor mu? Görüntü: `Q7.png`. Kapat.
6. **Q8 (11A doğrulama, kapanan madde)** — Düğmeye bir kez bas: ekran kapanıp yine bu menüye mi dönüyor (haritaya değil)? Sonucu yaz.
7. **Q9 (menü sınırı 16)** — Ekran görüntüsü: `Q9.png`.
   - **9A:** "Kosullu menuyu ac" düğmesine bas. Menüde 20 seçenek tanımlı: 8 görünür + 8 `when false` + 4 görünür. Kaç seçenek görüyorsun? **12** ise gizli koşullu seçenekler sayılmıyor; **8** ise sayılıyor. Görüntü: `Q9A.png`. Görünen bir seçeneğe tıkla (Q9 sayfasına döner).
   - **9B:** "Native camp_action (extend 14) ac" düğmesine bas. Bu Native menüye `extend menu` ile 14 seçenek eklendi. Kaç tane **DENEY EK** görüyorsun, en büyük numara kaç? Native seçenekler (ör. "Back to camp menu") duruyor mu? Görüntü: `Q9B.png`. Bir EK seçeneğine tıkla (Q9 sayfasına döner), sonra Kapat.
8. **Q10 (y = 0.75 köşe işaretleri)** — Dört köşedeki mor artılar ve üst kenardaki çizgi ekranın tam kenarında mı? Görüntü: `Q10.png`. Ekran oranın 16:9 değilse (4:3 veya 21:9) aynı sayfayı orada da açıp üst kenarın hâlâ 0.75 mi olduğunu yaz. Kapat.
9. **SON 7 RİSKLİ SAYFA — sırayla, tek tek, en sonda:** Her birini aç, 5 saniye bekle. **Çökme olursa hangi sayfada olduğunu not et**, oyunu yeniden başlat (Yeni Oyun → menü) ve kalanlara devam et. Çökmediyse görüntüsünü al ve Kapat.
   - O12a `text`: yalnız `.text` (deney 4'te çalışan yazım) → `O12a_text.png`
   - O12b `size`: `.text` + `.size` 0.5 / 1.0 / 2.0 → `O12b_size.png`
   - O12c `color`: `.text` + `.color = #FF3030` → `O12c_color.png`
   - O12d `alpha`: `.text` + `.alpha = 96` → `O12d_alpha.png`
   - O16a ikinci `scrollable_at`: iki kapsayıcı, ikisi de `scrollable_at` → `O16a_second.png`
   - O16b kapsayıcıya `color`: tek `scrollable_at` + `.color = #FF3030` → `O16b_color.png`
   - O16c `scrollable_style_2`: tek kapsayıcı, `text.flag.scrollable_style_2` → `O16c_style2.png`

> Q9A test menüsü ve 9B'de genişletilen Native menü, sınırın kendisini ölçmek için bilerek 16'yı geçer; diğer bütün menüler 16 ve altındadır.

## Kopyala-yapıştır cevap şablonu

```
Q1 (O4 panel/mesh):
Q4 (game_button: A / B 0.05 / C 0.1):
Q5 (listbox: A / B acik zemin / C color):
Q6 (combo_button alpha=255):
Q7 (image_button gercek mesh):
Q8 (11A hala menuye donuyor mu):
Q9A (kosullu menude kac secenek goruyorsun: 12 mi 8 mi):
Q9B (kac DENEY EK, en buyuk no, Native secenekler duruyor mu):
Q10 (y=0.75; ekran orani):
COKME (hangi sayfada, sirayla):
O12a text: / O12b size: / O12c color: / O12d alpha:
O16a ikinci scrollable_at: / O16b color: / O16c style_2:
Ekran goruntuleri: C:\Users\yasink\Desktop\UW_GOREV\deney_ui_ss\tur2\
```
