# Oyunda denenecekler

**Bu sayfa soru sormuyor.** Burada senin oyunda deneyeceğin şeylerin listesi var. Her maddeyi dene, altındaki
**Sonuç:** satırına ne gördüğünü yaz. Bu kadar. Sonuçları bir sonraki oturum okuyup işler.

## Başlamadan önce

1. Warband launcher'ında **alex** modunu seç (29 Kasım gecesi 5. kez kuruldu).
2. **Yeni oyun** aç. Eski, önemli bir kaydını kullanma: bugünkü derleyicide kaydı bozabilen bilinen bir hata var
   (yol haritasının ilk kod durağı A0'da düzelecek; değirmen de bu hatadan, aşağıda).
3. Karakter yaratma ekranı ve yüz editörü yine çıkacak; bu biliniyor (aşağıda "Henüz düzelmeyenler" 1). Geç ve oyuna gir.
4. Bir tuş oyunun kendi kısayoluyla çakışırsa sonuç satırına "tuş çakıştı" yaz, yeter.
5. Bir madde birden çok soru soruyorsa (a), (b) diye ayrıldı: her birine ayrı cevap yaz. Deneyemediğine "denemedim" yaz.

## Denenecekler

Sonuç satırına örneğin şunu yaz: `çalıştı` ya da `çalışmadı: düğmeye basınca hiçbir şey olmadı`.
İstersen ekran görüntüsünün dosya adını da ekle.

### 1. Sinematik sırasında ekran temiz — sahnede Numpad 3
Önceki bildirimin: "hala hidden ve stamina barı filan var yani bir sinematik gibi olmuyor ve koşmaya çalışınca stamina azalıyo".
Ne değişti: kamera kayarken ekrandaki stamina çubuğu, dost/düşman sayısı ve gizlilik yazısı gizleniyor; Alt ile koşma kapalı.
Beklenen:
- (a) Kamera kayarken ekranda yalnız "Chapter I - The Road to Praven" yazısı var; stamina çubuğu ve dost/düşman sayısı yok.
- (b) Kamera kayarken Alt'a basılı tut: stamina azalmıyor.
- (c) Kamera normale dönünce stamina çubuğu ve dost/düşman sayısı geri geliyor.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**

### 2. Gizlilik yazısının sırası — önce Praven sokağı, sonra bir savaş
Önceki bildirimin: "şehirde dolanırken niye hidden desin ki" ve "adam beni gormus expose olmusum niye hidden diyo ki adam
once arar beni biraz sonra ben tamamen gizliysem cautious olur ... ancak uzun uzun sure sonra hidden der".
Ne değişti: yazı yalnız sahnede düşman varken çıkıyor. Sıra artık senin dediğin gibi: kırmızı EXPOSED (görüyor) → seni
kaybedince 10 saniye turuncu SEARCHING → sonra 40. saniyeye kadar sarı CAUTIOUS → ancak ondan sonra mavi HIDDEN.
Beklenen:
- (a) Praven sokağında üst ortada **hiçbir** gizlilik yazısı yok.
- (b) Savaşta düşman seni görünce kırmızı EXPOSED.
- (c) Saklanınca: önce turuncu SEARCHING (yaklaşık 10 sn), sonra sarı CAUTIOUS (yaklaşık 30 sn daha), en sonda mavi HIDDEN.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**

### 3. Konuşma kutusunda yüz büyüklüğü — sahnede Numpad 6
Önceki bildirimin: "hala çok kucuk".
Ne değişti: yüz oyunun kendi ekranlarındaki büyüklüğe yakın büyütüldü; yazılar ve düğmeler biraz sağa kaydı.
Beklenen:
- (a) Yüz rahatça görülüyor ("iyi", "hâlâ küçük" ya da "büyük" yaz).
- (b) Yüz, ad ve konuşma yazısının üstüne binmiyor; yazılar ve iki düğme kutunun içinde.
**Sonuç (a):**
**Sonuç (b):**

### 4. Ağaç mesajında eksi sayı — sahnede Numpad 7, ağacı kesene kadar vur
Önceki bildirimin: "en son hitten sonra - ye duşuyo canı ama devriliyo".
Ne değişti: kalan can mesajda 0'ın altına inmiyor.
Beklenen:
- (a) Son vuruşta "… 0 hit points left." yazar (eksi sayı yok), ağaç devrilir, "Timber! +5 wood" yazar.
**Sonuç (a):**

## Derleyici düzeltmesi gelince denenecekler (şimdi deneme)

Başka bir oturum şu an iki derleyici hatasını (renk ve harita simgesi) düzeltiyor. Bu sayfanın en üstüne "derleyici
düzeltmesi kuruldu" diye bir not eklenince bu üç maddeyi dene; o not yoksa atla.

### 5. Ekran renkleri
- (a) Numpad 6 konuşma kutusunun arka planı **koyu gri** (mavimsi değil).
- (b) K hesap makinesinin arka planı **koyu kahverengi** (mavimsi değil).
**Sonuç (a):**
**Sonuç (b):**

### 6. Sinematik yazısının eski yolu
- (a) Numpad 3'te "Chapter I" yazısı bu turda zaten çıkıyor olmalı (1. madde); renk düzeltmesinden sonra da çıkıyor ve beyaz mı?
**Sonuç (a):**

### 7. Haritada şehir simgesi — senin ölçün: "istersek oraya şehir simgesi bile koyabilmeliyiz"
Dünya haritasında "Camp" menüsünü aç. İki yeni deneme seçeneği var:
- (a) "Test: show my party as a town on the map" seç: haritada senin partin **şehir simgesiyle** görünür.
- (b) Haritada biraz yürü: simge şehir olarak kalıyor mu?
- (c) "Camp" → "Test: show my party normally again": simge yine adam/atlı olur.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**

## Henüz düzelmeyenler (tekrar deneme gerekmez)

Hepsi yol haritasında; düzelince burada "tekrar dene" diye yeniden çıkacaklar.

1. Oyun Praven'de başlamıyor; stat/ad ekranı ve yüz editörü yine çıkıyor. Girdiğin ad ve yüz sonra koddakiyle eziliyor.
   **Neden henüz yok:** üç denemede bu iki ekran oyun motorunun kendi adımı çıktı; bir deney daha (A2) gerekiyor.
2. Karakter ekranında (C) ad yine değiştirilebiliyor. **Neden:** 1 ile aynı kök; birlikte çözülecek.
3. Haritada partiye istediğin simgeyi koymak ve ekran renkleri: **derleyici hatası**, şu an düzeltiliyor (yukarıda 5–7).
4. Hesap makinesinin düğmeleri ara sıra takılıyor. **Neden:** henüz bilinmiyor; renk düzelince bakılacak.
5. **Değirmen yok (10.000 altınla da).** **Neden: derleyici hatası, A0'da düzelecek** — değirmen bilgisi köyde oyunun mal
   fiyatlarını tuttuğu yere yazılıyor; orası hiç boş olmadığı için oyun "değirmen zaten var" sanıyor. Para ile ilgisi yok.
6. **Ekran açıkken Esc oyunun duraklatma menüsünü de açıyor.** **Neden:** derleyici hatası değil; oyun motoru Esc'yi bu
   yöntemle yakalasak da kendi menüsünü açıyor. Başka modların çözümüne bakılacak; yoksa "oyunun sınırı" diye yazılacak.
7. **Yoldaşlarla gezilebilen kamp** (senin asıl kamp isteğin). **Neden:** yeni bir sınav; önce tasarlanacak, sonra yazılacak.
8. Kamp menüsünden yeniden dinlenince parti tıkladığın yere birkaç adım yürüyor; ayrıca dinlenme 8 saat dolmadan (yaklaşık
   1 saatte) menüye dönüyor. **Neden:** henüz bilinmiyor; oyunun kendi benzer seçeneği de aynı yöntemi kullanıyor, onunla
   karşılaştırılacak.
9. Ağaç yalnız belli açılardan vuruluyor ve devrilince altı açık görünüyor. **Neden:** seçtiğimiz ağaç modelinin kendisi;
   başka model ya da devrilince oyunun kendi devrik ağacına geçmek denenecek.
10. **Senin iki dil sorun** (4. tur): **"Özellik yalnız belli yerlerde çalışabiliyor mu?"** — Dilin planında var ("şu
    görev sahnesindeyken çalış" diye yazmak), ama derleyiciye henüz girmedi; yol haritasında C durağı. Bugün yalnız kodun
    içinde "hangi sahnedeyim" diye bakılabiliyor (gizlilik yazısı bu turda "düşman yoksa gösterme" ile çözüldü).
    **"Kendi görev sahnemi (ör. zindandan kaçış) kurup kullanabilir miyim?"** — Dilin planında var (yeni görev türü ve yeni
    sahne tanımlamak), derleyiciye henüz girmedi. Girdiğinde ilk sınavı tam senin örneğin olacak: gardiyanlardan
    saklanarak zindandan kaçış.

---

<sub>Ajanlar için: 1.–4. turların sahibince doldurulmuş sayfaları sözcüğü sözcüğüne `docs/arsiv/checkup-2026-11.md` sonunda;
deney gerçekleri `docs/KNOWLEDGE.md` [DENEY 2026-11-29b/c/d/e]. Bu tur (5. tur) → ROADMAP A8 liste: 1 → 20; 2 → 21; 3 → 23;
4 → 22; 5–6 → K-RENK (derleyici oturumu); 7 → 24 + K-SİMGE. "Derleyici düzeltmesi kuruldu" notunu derleyici oturumu ekler;
not yoksa 5–7 atlanır. Henüz düzelmeyenler: 1–2 → A2/A8.7; 3 → K-RENK/K-SİMGE; 4 → A8.6; 5 → K3 (A0); 6 → A8 "Esc = motor
davranışı"; 7–8 → A8 "Sınav istekleri" ve "Kamp dinlenmesi 8 saat"; 9 → A8 ağaç; 10 → A8 "Sahibinin dil soruları" (C, §12.1).
4. turda geçenler (tekrar sorulmuyor): HUD "Chapter I" görünüyor ve kayboluyor, gizlilik yazısı savaşta, vuruş hasarı,
ağaç devrilme, satır bölme, kamp sayacı. Biçim: numaralı başlık (ne ve hangi tuş) · "Önceki bildirimin" alıntısı · "Ne
değişti" · "Beklenen:" alt maddeler · boş "**Sonuç:**" satırları. **Yalnız tuş ve ekranda görüneni yaz; ajan terimi kullanma;
deneme mümkünse tek adım.** Yeni hata biçimi: belirti · nasıl tekrarlanır · tahmin · önem.<br>
**Sınıflama (KARARNAMELER "Oyun bulgusu önce sınıflanır"; kanıt ROADMAP A2–A5, A8):** 1.–3. tur önceki sayfada (arşiv).
4. tur: sinematikte HUD/koşma [mikro] · gizlilik sırası ve şehirde gösterme [mikro] · "özellik belli yerde" [makro: C, planlı] ·
"kendi görev sahnem" [makro: §12.1 `new mission_template`/`new scene`, planlı] · eksi can [mikro] · portre küçük [mikro] ·
dinlenme erken dönüyor [belirsiz].</sub>
