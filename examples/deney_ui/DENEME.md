# Arayüz Deneyleri (`examples/deney_ui`)

Tek oturumda (≤10 dakika) arayüzün oyunda henüz kanıtlanmamış yeteneklerini deneme modu.
Tamamı normal UW kodudur (`std/ui.uw` yardımcıları ve ekranlar); derleyiciye kelime eklenmedi.

## Açmak için tek komut

```
uw build examples/deney_ui
```

Sonra Warband launcher'ından `deney_ui` modunu seçip **Yeni Oyun**'a bas.

- Motorun karakter ekranı / yüz editörü bir kez çıkabilir; normaldir, hızlıca geç.
- Ardından **ARAYUZ DENEYLERI** menüsü açılır: her deney bir seçenektir (1–13, 11A/11B = 15 deney + DEVAMI = 16 seçenek). **14, 14A, 14B, OLCUM ve Haritaya don** için listedeki **DEVAMI** seçeneğine gir. Motor bir menüde en fazla 16 seçenek gösteriyor.
- Menü açılmazsa veya bir ekrandan haritaya düşersen: haritada **Kamp → Arayuz deneyleri (deney listesi)** aynı menüyü açar.
- Her deney ekranının başında deney numarası, **BAK** (neye bakılacak) ve **SONUC** (1 = EVET, 2 = HAYIR) yazar.
- Ekranı kapatmak için sağ alttaki **Kapat / Esc** düğmesi veya **Esc** kullanılır.
- Ekran yazıları oyun fontu bozulmasın diye sade harflerle (ı/ş/ğ yerine i/s/g) yazıldı.

Sonuçları sohbette **`1: evet, 2: hayır, 3: evet…`** diye bildir; olumsuzsa kısa not ekle (ör. "5: hayır, liste açılmadı").

## Deneyler: ne gör → evet / hayır

1. **İki sunum aynı anda (C6.1)**
   Menüde 1'i seçince iki salt-okunur sunum art arda başlar: solda kırmızı **SUNUM A**, sağda yeşil **SUNUM B** paneli. Her panelin altında motorun gözüyle ötekinin aktif görünüp görünmediği (`is_presentation_active = evet/hayir`) de yazar; kapatmak için Esc (ekran 90 sn sonra kendiliğinden de kapanır).
   **Ne gör → evet/hayır:** İki panel (kırmızı A + yeşil B) aynı anda ekranda görünüyor → **evet** / yalnız biri görünüyor → **hayır** (not: hangisi kaldı ve "Motorun gozu" satırı ne dedi).

2. **Liste (std.ui `list_view` + `list_row`): boyut, seçim, 30 öğede kaydırma**
   Solda 30 satırlık ("Satir 1"…"Satir 30") kaydırılır liste; sağda seçilen sıra yazar. Tekerlekle aşağı in, bir satıra tıkla.
   **Ne gör → evet/hayır:** Liste makul boyutta (ekranı kaplamıyor) ve 30. satıra inip tıklayınca sağda "Secilen sira: 29 (Satir 30)" yazıyor → **evet** / değilse → **hayır**.

3. **Kaydırılır liste (std.ui `list_view`): 40 satır**
   Soldaki yeşil çerçeveli alanda "KAYDIR SATIR 1"…"KAYDIR SATIR 40" satırları var. Alanın üzerinde fare tekerleğiyle kaydır.
   **Ne gör → evet/hayır:** Kaydırarak 40. satıra ("KAYDIR SATIR 40") ulaşabiliyorsun → **evet** / ulaşamıyor veya yazılar kesik/taşkın → **hayır**.

4. **Metin girişi ve sayı girişi: girilen değer geri okunuyor mu?**
   Üstte çok satırlı metin kutusu ("Merhaba"), yanında kısa metin kutusu ("Kisa"), altta 1–999 sayı kutusu (42). Metin kutusuna bir şey yaz; kısa kutuya başka bir şey yaz; sayı kutusuna 7 yaz (Enter veya dışarı tıkla).
   **Ne gör → evet/hayır:** Alttaki "Girilen metin / Girilen kisa metin / Girilen sayi" satırları yazdığın değerleri gösteriyor → **evet** / göstermiyor → **hayır**.

5. **Açılır liste (combo)**
   Solda "Acilir liste (combo button)" (Kirmizi, Yesil, Mavi, Sari; açılışta Yesil), sağda "Combo label" (Dusuk, Orta, Yuksek, Cok yuksek; açılışta Dusuk).
   **Ne gör → evet/hayır:** Tıklayınca seçenekler açılıyor ve birini seçince alttaki "Secilen: …" / "Etiket secimi: …" satırı seçtiğini gösteriyor → **evet** / açılmıyor veya seçim yazmıyor → **hayır**.

6. **Kaydırıcı (slider) değeri**
   Yeşil ilerleme çubuğunun üstündeki kaydırıcının topuzunu sürükle (0–100). Kaydırıcının sağındaki değer yazısı canlı sayıyı gösterir (`std.ui slider_row` + `slider_live`).
   **Ne gör → evet/hayır:** Sağdaki sayı 0–100 arasında değişiyor ve yeşil çubuk onunla birlikte doluyor → **evet** / değişmiyor → **hayır**.

7. **Animasyon: konum, boyut, saydamlık**
   Yeşil kare başta solda, küçük ve opaktır. "Animasyonu oynat"a bir kez bas, kareyi 2 saniye izle ("Geri al" eski haline döndürür).
   **Ne gör → evet/hayır:** Kare yaklaşık 2 saniyede sağa kayıyor, büyüyor ve saydamlaşıyor → **evet** / ani zıplıyor, hiç oynamıyor veya biri olmuyor → **hayır**.

8. **Fare üstüne gelme (enter/leave) ve tıklama**
   Fareyi soldaki resimli kutuya (`mesh.pic_camp`) getir, sonra dışarı çıkar; sonra sağdaki "Buraya tikla" düğmesine tıkla (sağ tık da deneyebilirsin).
   **Ne gör → evet/hayır:** Kutu üzerindeyken yazı "USTUNDE", çıkınca "DISINDA" oluyor (kutu rengi de değişiyor) ve düğmeye her tıklamada "Tiklama sayisi" artıyor → **evet** / biri olmuyor → **hayır** (not: "Son fare basisi" satırı sağ/sol tıkta 0/1 gösteriyor mu).

9. **Resim/mesh overlay ve resimli düğme**
   Solda eğik yeşil kare (`ui.panel`) ve yanında kılıç resmi (item mesh); ortada `mesh.pic_camp` resimli düğme.
   **Ne gör → evet/hayır:** Yeşil eğik kare ile kılıç resmi görünüyor ve resimli düğmeye tıklayınca "Resimli dugmeye tiklama" sayacı artıyor → **evet** / resim yok veya tıklama sayılmıyor → **hayır**.

10. **Yazı boyutu, renk ve saydamlık uçları**
    Alt alta: küçük (0.5x), normal (1.0x), büyük (2.0x) yazı; kırmızı, yeşil, altın renkler; yarı saydam (alfa 128) ve çok saydam (alfa 40) beyaz yazılar.
    **Ne gör → evet/hayır:** Boyutlar belirgin farklı, renkler doğru, alfa 128 yarı saydam ve alfa 40 çok silik ama hâlâ seçilebilir görünüyor → **evet** / birinde sorun var → **hayır**.

11. **Tam ekran sunumdan menüye / haritaya dönüş**
    Önce **Menuye don**'e bas (deney menüsüne dönmeli). Sonra menüden 11'i yeniden aç ve **Haritaya don (leave_to_map)**'e bas (haritaya dönmeli).
    **Ne gör → evet/hayır:** Menüye dönüş de haritaya dönüş de temiz (siyah/boş ekran, donuk düğme, parçalı arka plan yok) → **evet** / birinde sorun var → **hayır**.

12. **Esc davranışı**
    Bu ekran açıkken klavyeden **Esc**'ye bir kez bas. (Gerekirse önce "Kapat (Esc)" düğmesini dene.)
    **Ne gör → evet/hayır:** Ekran kapanıp deney menüsüne dönüyor; oyunun duraklatma menüsü açılmıyor, oyun donmuyor → **evet** / kapanmıyor, duraklatma açılıyor veya donuyor → **hayır**.

13. **Ek: onay kutusu (checkbox), ipucu (tooltip) ve menü düğmesi (`menu_button`)**
    Soldaki "Onay kutusu"na iki kez tıkla; sağdaki "Uzerine gel (ipucu)" düğmesinin üzerine gelip bekle; altındaki "Menu dugmesi"ne tıkla.
    **Ne gör → evet/hayır:** Onay kutusunun işareti değişiyor ve alttaki değer 1/0 oluyor; ipucu düğmesinin üzerine gelince "Ipucu: bu bir tooltip balonudur" balonu çıkıyor ve "Menu dugmesi"ne tıklayınca sayaç artıyor → **evet** / biri olmuyor → **hayır**.

14. **Ek (en son dene): arka plan sunumu (`start_background`)**
    Menüde 14'ü seçince mor bir **DENEY 14** paneli arka plan sunumu olarak açılır (15 saniye sonra kendiliğinden kapanır; Esc de kapatır). Bu en son denenmemiş özellik olduğu için 14'ü en sona bırak; kapanmazsa oyunu yeniden başlatman yeterli olur.
    **Ne gör → evet/hayır:** Mor DENEY 14 paneli ekranda görünüyor → **evet** / hiç görünmüyor → **hayır** (not: kapanınca menüye mi haritaya mı döndün).

## Cevap şablonu (kopyala-yapıştır)

```
1: hayir (sunum b deki yazılar taşıyor btw)
2: evet / hayir
3: evet
4: evet 
5: evet 
6: evet (cubuk yesil değil btw)
7: evet
8: evet / hayir (kısmi, mouse tıklama şeyi iyi çalışıyro ama yeşil kutu yoktu o yzuden bilemiyorum gerçekten içinde dışında dermiydi)
9: evet / hayir (kısmi, eğik kılıç gozukuyor ama kutu filan yok rotada renkli kutular tıklamayla alakalı bişey olmadı) 
10: evet 
11: hayir (haritaya dön diyince yine menuye donduk yani haritaya donmedşk)
12: evet
13: evet 
14: hayir
```

## Deney 11 alternatifleri — haritaya dönüş (evet / hayır)

11A. **Haritaya dönüş A — önce `duration = 0`, sonra `screen.return()`**
   Native'in emeklilik sunumunun iptal yolu budur (`prsnt_retirement`: önce `presentation_set_duration 0`, sonra `change_screen_return`).
   Menüden **11A**'yı aç, önce **Menuye don**'e bas; sonra 11A'yı yeniden açıp **Haritaya don (screen.return)**'e bas.
   **Ne gör → evet/hayır:** Haritaya dönüyor (menüye değil) → **evet** / menüye dönüyor veya boş ekran → **hayır**.

11B. **Haritaya dönüş B — geçiş menüsü (`auto_return_to_map`)**
   Native `auto_return_to_map` menüsü girildiğinde `change_screen_map` çağırır (`module_game_menus.py:13913-13919`); sunum `jump_to_menu` ile oraya geçer.
   Menüden **11B**'yi aç, **Haritaya don (gecis menusu)**'ne bas.
   **Ne gör → evet/hayır:** Haritaya dönüyor (menüye değil) → **evet** / menüde kalıyor veya boş ekran → **hayır**.

## Deney 14 alternatifleri — menüden sunum / arka plan (evet / hayır)

14A. **Normal sunum (`.start()`) ile mor panel**
   Menüden **14A**'yı aç. Native menüden sunum açarken hep `start_presentation` kullanır (`module_game_menus.py:566,3283,3503,13045`).
   **Ne gör → evet/hayır:** Mor **DENEY 14A** paneli ekranda görünüyor → **evet** / görünmüyor → **hayır**.

14B. **Arka plan sunumu (`start_background`, menüye girerken) + üste normal sunum**
   Menüden **14B**'yi aç: mor arka panel menünün `on enter` bloğunda `start_background` ile açılır; sonra **Normal sunumu uste ac**'a bas.
   **Ne gör → evet/hayır:** Menüdeyken veya üstteki normal sunum açıkken solda mor **14B ARKA** paneli görünüyor → **evet** / hiç görünmüyor → **hayır** (not: hangi anda göründü).

## OLCUM — overlay ölçüm sayfaları

Amaç: her overlay türünün konulduğu (x,y) noktasını ve motorun geri okuduğu konumu görmek.
**DEVAMI → OLCUM** seçeneğini aç; O1–O9 ilk menüde, O10–O17 **DEVAMI: O10 - O17** içinde. Sayfaları sırayla gez.
**Her sayfanın ekran görüntüsünü al, sohbete yapıştır.** Sayfa 60 saniye sonra kendiliğinden kapanır; **Kapat / Esc** veya **Esc** de menüye döndürür.

Her sayfada:
- Mor ince **artı** = parçanın konulduğu (x,y) noktası.
- Yeşil yazı = motorun geri okuduğu konum (`overlay_get_position`; x,y 0..1000 ekran birimi).
- Kitte `overlay_get_size` olmadığı için boyut geri okunamaz; yeşil yazıdaki `s...` yalnız yazılan boyut değeridir.
- A/B/C sütunları: A varsayılan; B `color = #FF3030` (renk); C `alpha = 96` (saydamlık) dener.

Sayfa listesi (menüdeki sırayla):
- **O1 text** (`create_text_overlay`) — boyut 0.5 / 1 / 2
- **O2 button** (`create_button_overlay`) — boyut 0.5 / 1 / 2
- **O3 game_button** (`create_game_button_overlay`) — boyut 0.5 / 1 / 2
- **O4 mesh / white_plane** (`create_mesh_overlay`) — boyut 1 / 5 / 50; ayrıca dönme 15 ve 15000
- **O5 mesh_with_item** (`create_mesh_overlay_with_item_id`) — boyut 0.5 / 1 / 2
- **O6 image_button** (`create_image_button_overlay`) — boyut (1,1) / (5,3) / (12,6)
- **O7 image_button_with_tableau** (`troop_note_mesh`, `troop.npc1`) — boyut 0.35 / 1 / 2
- **O8 checkbox** (`create_check_box_overlay`) — boyut 1 / 2 / 5
- **O9 slider** (`create_slider_overlay`) — boyut 0.5 / (0.9,1.0 Native) / 2
- **O10 number_box** (`create_number_box_overlay`) — boyut 0.5 / 1 / 2
- **O11 text_box** (`create_text_box_overlay`) — boyut 0.5 / 1 / 2
- **O12 simple_text_box** (`create_simple_text_box_overlay`) — boyut 0.5 / 1 / 2
- **O13 combo_button** (`create_combo_button_overlay`) — boyut 0.4 / 0.8 Native / 2
- **O14 combo_label** (`create_combo_label_overlay`) — boyut 0.4 / 0.7 Native / 1.4
- **O15 listbox** (`create_listbox_overlay`) — A: önce `size` sonra `add_item` (0.3); B/C: önce `add_item` sonra `size` (0.6 / 1.0)
- **O16 scrollable alan** (`text.flag.scrollable` / `scrollable_style_2`) — A `scrollable_at` 0.18×0.10; B boyut 0.85 + alan 0.36×0.13; C stil-2 boyut 1.0 + alan 0.22×0.18
- **O17 progress / bar** (`create_progress_overlay` + yeşil `ui.panel` çubuğu) — boyut 0.5 / 1 / 2

Ölçüm notları (ekran görüntüsüne bakıp sohbete kısa yaz):
- Ölçülen parça tam artının üstüne mi oturuyor, yoksa kayıyor mu (hangi yöne, yaklaşık kaç birim)?
- O4'te 15 ve 15000 dönüşü: dönme mı, bozulma mı, hiç dönmüyor mu?
- O15'te listbox iki sırada da aynı mı; satırlar görünüyor mu, kutu boyutu değişiyor mu?
- Renk (B) ve saydamlık (C) parçayı etkiliyor mu?

## OLCUM / alternatifler cevap şablonu (kopyala-yapıştır)

```
11A: evet / hayir
11B: evet / hayir
14A: evet / hayir
14B: evet / hayir
OLCUM: (O1..O17 ekran goruntulerini sohbete yapistir; her biri icin kisa not)
```
