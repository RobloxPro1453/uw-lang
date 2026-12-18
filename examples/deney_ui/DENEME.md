# Arayüz Deneyleri (`examples/deney_ui`)

Tek oturumda (≤10 dakika) arayüzün oyunda henüz kanıtlanmamış yeteneklerini deneme modu.
Tamamı normal UW kodudur (`std/ui.uw` yardımcıları ve ekranlar); derleyiciye kelime eklenmedi.

## Açmak için tek komut

```
uw build examples/deney_ui
```

Sonra Warband launcher'ından `deney_ui` modunu seçip **Yeni Oyun**'a bas.

- Motorun karakter ekranı / yüz editörü bir kez çıkabilir; normaldir, hızlıca geç.
- Ardından **ARAYUZ DENEYLERI** menüsü açılır: her deney bir seçenektir (1–14).
- Menü açılmazsa veya bir ekrandan haritaya düşersen: haritada **Kamp → Arayuz deneyleri (deney listesi)** aynı menüyü açar.
- Her deney ekranının başında deney numarası, **BAK** (neye bakılacak) ve **SONUC** (1 = EVET, 2 = HAYIR) yazar.
- Ekranı kapatmak için sağ alttaki **Kapat / Esc** düğmesi veya **Esc** kullanılır.
- Ekran yazıları oyun fontu bozulmasın diye sade harflerle (ı/ş/ğ yerine i/s/g) yazıldı.

Sonuçları sohbette **`1: evet, 2: hayır, 3: evet…`** diye bildir; olumsuzsa kısa not ekle (ör. "5: hayır, liste açılmadı").

## Deneyler: ne gör → evet / hayır

1. **İki sunum aynı anda (C6.1)**
   Menüde 1'i seçince iki salt-okunur sunum art arda başlar: solda kırmızı **SUNUM A**, sağda yeşil **SUNUM B** paneli. Her panelin altında motorun gözüyle ötekinin aktif görünüp görünmediği (`is_presentation_active = evet/hayir`) de yazar; kapatmak için Esc (ekran 90 sn sonra kendiliğinden de kapanır).
   **Ne gör → evet/hayır:** İki panel (kırmızı A + yeşil B) aynı anda ekranda görünüyor → **evet** / yalnız biri görünüyor → **hayır** (not: hangisi kaldı ve "Motorun gozu" satırı ne dedi).

2. **Liste kutusu (listbox): boyut, seçim, 30 öğede kaydırma**
   Solda 30 satırlık ("Satir 1"…"Satir 30") liste kutusu; sağda seçilen sıra yazar. Tekerlekle aşağı in, bir satıra tıkla.
   **Ne gör → evet/hayır:** Kutu makul boyutta (ekranı kaplamıyor), açılışta "Satir 5" seçili ve 30. satıra inip seçince sağda "Secilen sira: 29 (Satir 30)" yazıyor → **evet** / değilse → **hayır**.

3. **Kaydırılır alan (scrollable) içinde 40 satır**
   Soldaki yeşil çerçeveli alanda "KAYDIR SATIR 1"…"KAYDIR SATIR 40" satırları var. Alanın üzerinde fare tekerleğiyle kaydır.
   **Ne gör → evet/hayır:** Kaydırarak 40. satıra ("KAYDIR SATIR 40") ulaşabiliyorsun → **evet** / ulaşamıyor veya yazılar kesik/taşkın → **hayır**.

4. **Metin girişi ve sayı girişi: girilen değer geri okunuyor mu?**
   Üstte çok satırlı metin kutusu ("Merhaba"), yanında kısa metin kutusu ("Kisa"), altta 1–999 sayı kutusu (42). Metin kutusuna bir şey yaz; kısa kutuya başka bir şey yaz; sayı kutusuna 7 yaz (Enter veya dışarı tıkla).
   **Ne gör → evet/hayır:** Alttaki "Girilen metin / Girilen kisa metin / Girilen sayi" satırları yazdığın değerleri gösteriyor → **evet** / göstermiyor → **hayır**.

5. **Açılır liste (combo)**
   Solda "Acilir liste (combo button)" (Kirmizi, Yesil, Mavi, Sari; açılışta Yesil), sağda "Combo label" (Dusuk, Orta, Yuksek, Cok yuksek; açılışta Dusuk).
   **Ne gör → evet/hayır:** Tıklayınca seçenekler açılıyor ve birini seçince alttaki "Secilen: …" / "Etiket secimi: …" satırı seçtiğini gösteriyor → **evet** / açılmıyor veya seçim yazmıyor → **hayır**.

6. **Kaydırıcı (slider) değeri**
   Yeşil ilerleme çubuğunun üstündeki kaydırıcının topuzunu sürükle (0–100). Altta "Kaydirici degeri: …" yazar.
   **Ne gör → evet/hayır:** Sayı 0–100 arasında değişiyor ve yeşil çubuk onunla birlikte doluyor → **evet** / değişmiyor → **hayır**.

7. **Animasyon: konum, boyut, saydamlık**
   Yeşil kare başta solda, küçük ve opaktır. "Animasyonu oynat"a bir kez bas, kareyi 2 saniye izle ("Geri al" eski haline döndürür).
   **Ne gör → evet/hayır:** Kare yaklaşık 2 saniyede sağa kayıyor, büyüyor ve saydamlaşıyor → **evet** / ani zıplıyor, hiç oynamıyor veya biri olmuyor → **hayır**.

8. **Fare üstüne gelme (enter/leave) ve tıklama**
   Fareyi soldaki yeşil kutuya getir, sonra dışarı çıkar; sonra sağdaki "Buraya tikla" düğmesine tıkla (sağ tık da deneyebilirsin).
   **Ne gör → evet/hayır:** Kutu üzerindeyken yazı "USTUNDE", çıkınca "DISINDA" oluyor (kutu rengi de değişiyor) ve düğmeye her tıklamada "Tiklama sayisi" artıyor → **evet** / biri olmuyor → **hayır** (not: "Son fare basisi" satırı sağ/sol tıkta 0/1 gösteriyor mu).

9. **Resim/mesh overlay ve resimli düğme**
   Solda eğik yeşil kare (mesh) ve yanında kılıç resmi (item mesh); ortada mavi büyük resimli düğme.
   **Ne gör → evet/hayır:** Yeşil eğik kare ile kılıç resmi görünüyor ve mavi resimli düğmeye tıklayınca "Resimli dugmeye tiklama" sayacı artıyor → **evet** / resim yok veya tıklama sayılmıyor → **hayır**.

10. **Yazı boyutu, renk ve saydamlık uçları**
    Alt alta: küçük (0.5x), normal (1.0x), büyük (2.0x) yazı; kırmızı, yeşil, altın renkler; yarı saydam (alfa 128) ve çok saydam (alfa 40) beyaz yazılar.
    **Ne gör → evet/hayır:** Boyutlar belirgin farklı, renkler doğru, alfa 128 yarı saydam ve alfa 40 çok silik ama hâlâ seçilebilir görünüyor → **evet** / birinde sorun var → **hayır**.

11. **Tam ekran sunumdan menüye / haritaya dönüş**
    Önce **Menuye don**'e bas (deney menüsüne dönmeli). Sonra menüden 11'i yeniden aç ve **Haritaya don**'e bas (haritaya dönmeli).
    **Ne gör → evet/hayır:** Menüye dönüş de haritaya dönüş de temiz (siyah/boş ekran, donuk düğme, parçalı arka plan yok) → **evet** / birinde sorun var → **hayır**.

12. **Esc davranışı**
    Bu ekran açıkken klavyeden **Esc**'ye bir kez bas. (Gerekirse önce "Kapat (Esc)" düğmesini dene.)
    **Ne gör → evet/hayır:** Ekran kapanıp deney menüsüne dönüyor; oyunun duraklatma menüsü açılmıyor, oyun donmuyor → **evet** / kapanmıyor, duraklatma açılıyor veya donuyor → **hayır**.

13. **Ek: onay kutusu (checkbox), ipucu (tooltip) ve menü düğmesi (game_button)**
    Soldaki "Onay kutusu"na iki kez tıkla; sağdaki "Uzerine gel (ipucu)" düğmesinin üzerine gelip bekle; altındaki "Menu dugmesi"ne tıkla.
    **Ne gör → evet/hayır:** Onay kutusunun işareti değişiyor ve alttaki değer 1/0 oluyor; ipucu düğmesinin üzerine gelince "Ipucu: bu bir tooltip balonudur" balonu çıkıyor ve "Menu dugmesi"ne tıklayınca sayaç artıyor → **evet** / biri olmuyor → **hayır**.

14. **Ek (en son dene): arka plan sunumu (`start_background`)**
    Menüde 14'ü seçince mor bir **DENEY 14** paneli arka plan sunumu olarak açılır (15 saniye sonra kendiliğinden kapanır; Esc de kapatır). Bu en son denenmemiş özellik olduğu için 14'ü en sona bırak; kapanmazsa oyunu yeniden başlatman yeterli olur.
    **Ne gör → evet/hayır:** Mor DENEY 14 paneli ekranda görünüyor → **evet** / hiç görünmüyor → **hayır** (not: kapanınca menüye mi haritaya mı döndün).

## Cevap şablonu (kopyala-yapıştır)

```
1: evet / hayir
2: evet / hayir
3: evet / hayir
4: evet / hayir
5: evet / hayir
6: evet / hayir
7: evet / hayir
8: evet / hayir
9: evet / hayir
10: evet / hayir
11: evet / hayir
12: evet / hayir
13: evet / hayir
14: evet / hayir
```
