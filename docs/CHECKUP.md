# Oyunda denenecekler

**Bu sayfa soru sormuyor.** Burada senin oyunda deneyeceğin şeylerin listesi var. Her maddeyi dene, altındaki
**Sonuç:** satırına ne gördüğünü yaz. Bu kadar. Sonuçları bir sonraki oturum okuyup işler.

## Başlamadan önce

1. Warband launcher'ında **alex** modunu seç (29 Kasım gecesi 4. kez kuruldu).
2. **Yeni oyun** aç. Eski, önemli bir kaydını kullanma: bugünkü derleyicide kaydı bozabilen bilinen bir hata var
   (yol haritasının ilk kod durağı A0'da düzelecek; değirmen de bu hatadan, aşağıda).
3. Karakter yaratma ekranı ve yüz editörü yine çıkacak; bu biliniyor (aşağıda "Henüz düzelmeyenler" 1). Geç ve oyuna gir.
4. Bir tuş oyunun kendi kısayoluyla çakışırsa sonuç satırına "tuş çakıştı" yaz, yeter.
5. Bir madde birden çok soru soruyorsa (a), (b) diye ayrıldı: her birine ayrı cevap yaz. Deneyemediğine "denemedim" yaz.

## Denenecekler

Sonuç satırına örneğin şunu yaz: `çalıştı` ya da `çalışmadı: düğmeye basınca hiçbir şey olmadı`.
İstersen ekran görüntüsünün dosya adını da ekle.

**Not:** konuşma kutusunun ve hesap makinesinin arka plan rengi hâlâ bozuk ("Henüz düzelmeyenler" 4). Onlarda renge bakma.

### 1. Sinematik yazısı — sahnede Numpad 3
Önceki bildirimin: "bi hata gormedim ama tek hata yazı çıkmadı hala".
Ne değişti: "Chapter I - The Road to Praven" yazısı artık ekranın üstünde, dost/düşman sayısı ve stamina çubuğuyla aynı
yöntemle gösteriliyor (o yazıların rengi doğru çıkıyor).
Beklenen:
- (a) Numpad 3'e bas: kamera kayarken ekranın **üst ortasında**, beyaz ve biraz büyük "Chapter I - The Road to Praven" yazısı görünür.
- (b) Kamera normal hâline dönünce yazı kaybolur.
**Sonuç (a):**
**Sonuç (b):**

### 2. Gizlilik durum yazısı — önce Praven sokağı, sonra bir savaş
Senin isteğin: "ust orta kısımda hafif buyuk yazıyla kırmızı "exposed", turuncu "searching", sarı "cautious", mavi "hidden" yazsın".
Ne değişti: bu dört yazı eklendi. Ne zaman hangisi çıkar:
kırmızı EXPOSED = bir düşman seni şu an görüyor · turuncu SEARCHING = düşman seni gözden kaybedeli 5 saniyeden az oldu ·
sarı CAUTIOUS = yakında (ayaktayken 50 m, çömelikken 16 m içinde) bir düşman var ama seni görmüyor · mavi HIDDEN = hiçbiri.
Beklenen:
- (a) Praven sokağında ekranın üst ortasında sürekli mavi **HIDDEN** yazar (kasabalılar düşman değil).
- (b) Bir savaşta (haydutlar ya da düşman lord) düşmana açıkta yaklaşınca yazı kırmızı **EXPOSED** olur.
- (c) Bir duvarın ya da evin arkasına saklanınca önce turuncu **SEARCHING**, 5 saniye sonra sarı **CAUTIOUS** ya da mavi **HIDDEN** olur.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**
Bilgi (soru değil): düşmanın seni bu yazıdan önce görüp ok atması oyunun kendi yapay zekâsı; bu yazı bizim kendi
"görüldün mü" hesabımız, oyunun askerlerinin gözünü değiştirmiyor. Askerlerin görmesini değiştirmek ayrı bir iş.

### 3. Ağaç vuruş sayısı — sahnede Numpad 7, ağaca kılıçla vur
Önceki bildirimin: "300 ready dedi ama ilk vruduğumda yine 300 kaldı dedi sonra azaldı".
Ne değişti: mesaj artık vuruşun gücünü düşüp kalanı yazıyor.
Beklenen:
- (a) İlk vuruşta "Tree hit for 25: 275 hit points left." gibi bir mesaj çıkar (sayılar vuruşa göre değişir; önemli olan
  ilk vuruşta kalanın 300'den az olması).
- (b) Can bitince ağaç devrilir ve "Timber! +5 wood (5 in all)." yazar.
**Sonuç (a):**
**Sonuç (b):**
Bilgi: ağaca yalnız belli açılardan vurulabiliyor, çünkü bu ağaç modelinde yalnız gövde vuruş alıyor (Numpad 8'deki hedef
her yönden alıyor). Devrilince altının açık görünmesi de modelin kendisinden; ikisi sonraki turlarda.

### 4. Konuşma kutusu — sahnede Numpad 6
Önceki bildirimin: "çokkucuk kaldı yuz" ve "konusma kısmı taşıyor panelden".
Ne değişti: yüz büyütüldü; uzun ilk cümle iki satıra bölündü.
Beklenen:
- (a) Borcha'nın yüzü kutunun solunda, rahat görülecek büyüklükte; yazıların üstüne binmiyor.
- (b) İlk cümle iki satır: "You look like someone who could use a guide." / "Praven is dangerous at night." ve ikisi de kutunun içinde.
**Sonuç (a):**
**Sonuç (b):**

### 5. Kamp menüsünün yazısı — dünya haritasında "Camp" → "Set up a camp here"
Önceki bildirimin: "night spent diyo ve night değil saat olması lazım".
Ne değişti: yazı artık "Rests taken in this camp: 0" (kaç kez dinlendiğini sayıyor).
Beklenen:
- (a) Menüde "Rests taken in this camp: 0" yazar; bir kez dinlenip menüye dönünce 1 olur.
**Sonuç (a):**

## Henüz düzelmeyenler (tekrar deneme gerekmez)

Hepsi yol haritasında; düzelince burada "tekrar dene" diye yeniden çıkacaklar.

1. Oyun Praven'de başlamıyor; stat/ad ekranı ve yüz editörü yine çıkıyor. Girdiğin ad ve yüz sonra koddakiyle eziliyor.
   **Neden henüz yok:** üç denemede bu iki ekran oyun motorunun kendi adımı çıktı; bir deney daha (A2) gerekiyor.
2. Karakter ekranında (C) ad yine değiştirilebiliyor. **Neden:** 1 ile aynı kök; birlikte çözülecek.
3. Haritada partiye **istediğin simgeyi** (ör. şehir simgesi) koymak. **Neden: derleyici hatası** — dilde yolu var ama
   derleyici bugün simge numarasını bozuyor. Kamp simgesi başka yoldan geçtiği için çalışıyor.
4. Konuşma kutusu ve hesap makinesinin arka planı mavimsi; hesap makinesi kötü görünüyor. **Neden: derleyici hatası** —
   ekran kodundaki renk sayısını bozuyor (senin kodun doğru). Düzelince "tekrar dene" gelecek.
5. Hesap makinesinin düğmeleri ara sıra takılıyor. **Neden:** henüz bilinmiyor; renk düzelince bakılacak.
6. **Değirmen yok (10.000 altınla da).** **Neden: derleyici hatası, A0'da düzelecek** — değirmen bilgisi köyde oyunun mal
   fiyatlarını tuttuğu yere yazılıyor; orası hiç boş olmadığı için oyun "değirmen zaten var" sanıyor. Para ile ilgisi yok.
7. **Ekran açıkken Esc oyunun duraklatma menüsünü de açıyor** (telefon, hesap makinesi, Excel; sen de "eskiden de öyleydi"
   dedin). **Neden:** derleyici hatası değil; oyun motoru Esc'yi bu yöntemle yakalasak da kendi menüsünü açıyor. Başka
   modların bunu nasıl çözdüğüne bakılacak; çözüm yoksa "oyunun sınırı" diye yazılacak.
8. **Yoldaşlarla gezilebilen kamp** (senin asıl kamp isteğin). **Neden:** yeni bir sınav; önce oyunun kendi kamp sahnesi ve
   yoldaşları sahneye koyma yolu tasarlanacak, sonra yazılacak.
9. Kamp menüsünden yeniden dinlenince parti haritada tıkladığın yere birkaç adım yürüyor. **Neden:** henüz bilinmiyor
   (tıkladığın yer partinin hedefi olarak kalıyor olabilir).
10. Ağaç yalnız belli açılardan vuruluyor ve devrilince altı açık görünüyor. **Neden:** seçtiğimiz ağaç modelinin
    kendisi; başka bir model ya da devrilince oyunun kendi devrik ağacına geçmek denenecek.

---

<sub>Ajanlar için: 1.–3. turların sahibince doldurulmuş sayfaları sözcüğü sözcüğüne `docs/arsiv/checkup-2026-11.md` sonunda;
deney gerçekleri `docs/KNOWLEDGE.md` [DENEY 2026-11-29b/c/d]. Bu tur (4. tur) → ROADMAP A8 liste: 1 → 17; 2 → 19; 3 → 16;
4 → 18; 5 → 15. Henüz düzelmeyenler: 1–2 → A2/A8.7; 3 → K-SİMGE; 4 → K-RENK; 5 → A8.6; 6 → K3 (A0); 7 → A8 "Esc = motor
davranışı"; 8–9 → A8 "Sınav istekleri"; 10 → A8 ağaç maddesi. 3. turda geçenler (tekrar sorulmuyor): kamp menüsüne dönüş
(a–d), sinematikte donma ve sonra yürüme, atta koşma yok, şehirde gizlilik uyarısı yok, ağaçta "Tree ready" ve vuruş algısı,
Numpad 8 hedefi. Biçim: numaralı başlık (ne ve hangi tuş) · "Önceki bildirimin" alıntısı · "Ne değişti" · "Beklenen:" alt
maddeler · boş "**Sonuç:**" satırları. **Yalnız tuş ve ekranda görüneni yaz; ajan terimi kullanma (sahibinin 3. tur
uyarısı); deneme mümkünse tek adım.** Yeni hata biçimi: belirti · nasıl tekrarlanır · tahmin · önem.<br>
**Sınıflama (KARARNAMELER "Oyun bulgusu önce sınıflanır"; kanıt ROADMAP A2–A5, A8):** 1. tur: 1–2 [belirsiz] · 3 [mikro] ·
4 [makro K3] · 5 [mikro] · 6 [mikro, kanıtlandı] · 7 [mikro, 3. turda çözüldü: açı/gövde] · 8 (a) [belirsiz] / (b, c) [mikro,
kanıtlandı] · 9 portre [mikro], arka plan [makro K-RENK] · 10 kamp [mikro], "şehir simgesi" yolu [makro K-SİMGE] ·
11 görünüş [makro K-RENK], takılma [belirsiz]. 2. tur: kamp dönüşü [mikro, kanıtlandı] · no_dynamics [mikro, kanıtlandı] ·
portre [mikro] · atta koşma [mikro, kanıtlandı] · Esc [motor davranışı, 3. tur] · ağaç [mikro]. 3. tur: kamp yazısı [mikro] ·
vuruş mesajı [mikro] + K-OLAY-PARAM [kolaylık] · "Chapter I" [belirsiz] · portre/taşma [mikro] · gizlilik yazısı [sınav isteği] ·
gezilebilen kamp [yeni sınav] · dinlenmede yürüme [belirsiz].</sub>
