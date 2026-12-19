# Studio acımasız eleştirisi (estetik + işlev)

> Durum: **bulgu** (Claude, 2026-12-19). Yöntem: Studio `npm run dev:mock` ile tarayıcıda, `examples/company` ve gerçek
> arka uç dökümüyle (`dump_mock_fixtures`) açıldı; her panel 1280×774'te görüntülendi. Sahibinin hükmü: "bilgi kusmuğu".
> Bu belge tasarım sisteminin (`TASARIM_SISTEMI.md`) ve G08 yeniden giydirme görevlerinin girdisidir.

## Hüküm

Studio özellik bakımından dolu ama **editör değil, hata ayıklama ekranı gibi** görünüyor. Her panel bildiği her şeyi aynı
anda, aynı ağırlıkta, geliştirici diliyle söylüyor. Olgun araçlar (VS Code, Godot, Unity, Morgh) tersini yapar: bir
ekranda tek bir ana iş, ayrıntı istenince açılır, iç bilgi hiç görünmez.

## Her yerde tekrar eden 12 sorun

1. **Hiyerarşi yok.** Başlık, ana içerik, ayrıntı, uyarı, iç not aynı boyda ve aynı yoğunlukta. Göz nereye bakacağını
   bilmiyor. Tablo Editörü tek ekranda 12 bölge gösteriyor (3 araç satırı, 4 sütun, 3 alt bölme, durum satırı, konsol).
2. **Geliştirici dili arayüzde.** Kullanıcı şunları görüyor: `S28 ortak`, `S09`, `CHECKUP`, `taslak`, `kit satırı
   doğrulandı`, `native.lock`, `module_troops.py:13`, `header_troops.py:267-273`, `tipli ilişki üretilemez (!)`,
   `decompile çıktısı boş`, `{!}banner_background_color_array`. İç görev numarası ve kit dosya satırı arayüze çıkmaz.
3. **Arayüzün içinde paragraf.** "Kilit & kayıt etkisi" bölmesi, Karakter Stüdyosu başlığı, Hikâye sağ paneli, Ekran
   Önizleme ipucu: dörder satırlık açıklamalar. Açıklama ipucu (tooltip) ya da yardım bağlantısıdır, ekranda durmaz.
4. **Yazı karmaşası.** Etiketler yer yer eş aralıklı (monospace) yazıyla ("Terfi ebeveyni"), değerler bazen orantılı.
   En az 6 farklı yazı boyu. Kalınlık rastgele.
5. **Düğme enflasyonu.** Tablo Editörü'nde aynı anda 14 düğme, Oyun Ayarları'nda 9 süzgeç çipi ve 6 düğme, Hikâye
   Atölyesi'nde 9 düğme ve her satır kartında 5 düğme. Seçenek arttıkça karar yavaşlar (Hick).
6. **Uyarı turuncusu her yerde.** Turuncu ve kırmızı, bilgi için de kullanılıyor ("Atlas bağlı" yeşil, "Native'den
   ödünç" turuncu bant, uyarı listeleri). Alarm yorgunluğu: gerçek hata görünmez oluyor.
7. **Birincil eylem belirsiz.** Mavi "asıl düğme" panelden panele farklı yerde (Harita sağ üst, Oyun Ayarları sağ alt,
   Tablo Editörü'nde yok). "Kaydet" ikincil düğmelerle aynı görünüyor.
8. **Konsol varsayılan açık** ve ekranın beşte birini kaplıyor. İçinde iç mesajlar var.
9. **Sekme şeridi taşıyor.** 10 panel sekmesi, ikonsuz, hepsi aynı; sağda "›3" taşma.
10. **Çiğ hata.** Varlıklar ve Ekran Önizleme paneli `Cannot read properties of null (reading 'length')` ile duruyor,
    Oyun Ayarları `reading 'root'`. Kullanıcı JavaScript hatası görmez; ne olduğunu ve ne yapacağını görür.
11. **Boş durumlar ölü.** "Henüz okunmadı.", "Soldan bir diyalog durumu seçin.", "Eşleşen diyalog durumu yok." Yön yok,
    eylem yok, görsel yok.
12. **Etkinlik çubuğu bulmaca.** 12 ikon; göz = Ekran Önizleme, sürgüler = Oyun Ayarları, şekiller = Varlıklar.
    Bir kısmı hem burada hem "Diğer Araçlar"da, Çeviri yalnız orada. İsimler İngilizce/Türkçe karışık
    (Watch, Flow, Forge, Atlas).

## Panel panel

| Panel | Estetik | İşlev |
|---|---|---|
| **Başlangıç** | En temiz ekran. Logo bulanık; "Son projeler" boşken koca boşluk; araç listesi düz metin. | Proje açıkken "Kontrol Et / Derle" minicik. Son projeler kalıcı değil (her açılışta boş). |
| **Kod** | VS Code'a yakın, iyi. Dil sunucusu hata bandı sarı ve iri. | Sorunsuz. |
| **Tablo Editörü** | **En kötü.** 3 satır araç çubuğu, 4 sütun, 3 alt bölme. Her alanın altında kit dosya satırı. Sağ rayda eş aralıklı başlıklar ve "(!)". Liste satırında 3 satır bilgi + dosya yolu. | **Kimlik alanı seçili kaydı değil temel kaydı gösteriyor** (`bat_blooded` seçili, Kimlik `swadian_recruit`). Terfi seçicisinde `trp_` önekli değer "bulunamadı" diyor. 1076 Native birlik içinde projenin 4 birliği kayboluyor; varsayılan "yalnız benimkiler" olmalı. |
| **Karakter Stüdyosu** | Başlıkta paragraf. 3B alan model yokken bile ekranın yarısı boş ızgara. | Liste `{!}` artık Native birliklerle başlıyor; fraksiyona göre grup yok; arama tek yol. |
| **Hikâye Atölyesi** | İki katman sekme + düğme. Her satır kartında 5 düğme. Koşul satırı ham kod. Sol listede her satırda "0 UW · 1 Native". | İyi fikir (satırlar sırayla, oyuncu/NPC rozetleri) ama okunmuyor. Sağ panel boşken kısayol paragrafı. |
| **Harita Atölyesi** | En olgun görünen panel. Üst çubuk 15 öğe ("F5", "F6" metin düğme). Turuncu bant ve alt şerit aynı tam yolu iki kez yazıyor. Sol araç ikonları etiketsiz. | Mini harita, katmanlar, renk açıklaması iyi. "Projeme kopyala" doğru yerde. |
| **Oyun Ayarları** | G/R/D harf rozetlerinin anlamı belirsiz. 9 çip. Alt şeritte 10 ayrı bilgi. Sağ panelde `kit_line`, "taslak". | "339 doğrulanmamış kayıt · 152 kit satırı doğrulanmış" kullanıcı için anlamsız. Değişenler ve Uygula akışı iyi. |
| **Ekran Önizleme** | Tuval küçük ve neredeyse boş: panel parçaları çizilmiyor, yalnız bir yazı. Renk açıklaması anlamsız. | Liste satırında `(0.4, 0.036) · konum satırı yok`. Sürükleme ipucu altta küçük. |
| **3B Model** | Boş durum düzgün. | Projedeki BRF'leri listelemiyor; tek yol "diskten dosya seç". |
| **Varlıklar** | Çöküyor. | — |
| **Çalıştır** | İki sütun dengeli değil: sağdaki log paneli kocaman ve boş. | "Oyunu başlat" kapalı; neden kırmızı satırda ama düzeltme düğmesi yok. |
| **Diğer Araçlar çekmecesi** | 13 araç gizli bir listede. | Bilgi mimarisi dağınık: neyin ana araç, neyin ileri araç olduğu belli değil. |

## Düzeltme ilkeleri (tasarım sistemine girer)

1. Bir ekran = bir ana iş. Ayrıntı sağ panelde, istenince.
2. Arayüzde iç dil yok: görev numarası, kit dosya satırı, iç terim yalnız "Geliştirici ayrıntısı" açılınca.
3. Açıklama paragrafı yok: ipucu ya da tek satır.
4. Tek yazı ölçeği (11 / 12 / 13 / 15 / 18), etiketler orantılı yazı; eş aralıklı yalnız kod ve kimlik.
5. Görünür düğme sınırı: araç çubuğunda en fazla 5; gerisi "⋯" menüsünde.
6. Renk yalnız anlam için: kırmızı = engelleyen hata, turuncu = gerçek uyarı, mavi = birincil eylem. Bilgi gri.
7. Her panelde tek birincil düğme, hep aynı yerde.
8. Konsol kapalı başlar; hata olunca rozet.
9. Hata ekranı: ne oldu (insan dili), ne yapmalı (düğme), ayrıntı (katlanır).
10. Boş durum: ikon + tek cümle + birincil eylem.
11. Etkinlik çubuğu en fazla 7 ana atölye, adlarıyla ipucu; geri kalanı komut paletinde.
12. Proje kayıtları varsayılan; Native "tümü" süzgecinde.
