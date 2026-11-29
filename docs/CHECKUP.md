# Oyunda denenecekler

**Bu sayfa soru sormuyor.** Burada senin oyunda deneyeceğin şeylerin listesi var. Her maddeyi dene, altındaki
**Sonuç:** satırına ne gördüğünü yaz. Bu kadar. Sonuçları bir sonraki oturum okuyup işler.

## Başlamadan önce

1. Warband launcher'ında **alex** modunu seç (29 Kasım akşamı yeniden kuruldu; içinde 8 düzeltme var).
2. **Yeni oyun** aç. Eski, önemli bir kaydını kullanma: bugünkü derleyicide kaydı bozabilen bilinen bir hata var
   (yol haritasının ilk kod durağı A0'da düzelecek).
3. Karakter yaratma ekranı ve yüz editörü yine çıkacak; bu biliniyor (aşağıda "Henüz düzelmeyenler" 1). Geç ve oyuna gir.
4. Bir tuş oyunun kendi kısayoluyla çakışırsa sonuç satırına "tuş çakıştı" yaz, yeter.
5. Bir madde birden çok soru soruyorsa (a), (b), (c) diye ayrıldı: her birine ayrı cevap yaz.

## Denenecekler

Sonuç satırına örneğin şunu yaz: `çalıştı` ya da `çalışmadı: düğmeye basınca hiçbir şey olmadı`.
İstersen ekran görüntüsünün dosya adını da ekle.

**Not — renkler bu turda düzelmedi:** ekranların arka plan ve yazı renkleri derleyicideki bir hata yüzünden
mavimsi/koyu çıkıyor (aşağıda "Henüz düzelmeyenler" 4). Bu turdaki denemelerde **renge bakma**; yalnız şekle, konuma ve
davranışa bak.

### 1. Kamp simgesi — dünya haritasında "Camp" menüsü → "Set up a camp here" → "Rest until morning (8 hours)"
Önceki bildirimin: "Kamp kuruluyor ama haritadaki simge kampa dönmüyor. (bunu uw dosyalarında yapabilmeliyiz sorun kampa
donmeemsi değil endişem bunun dilde karşılığı olmaması, yani istersek oraya şehir simgesi bile koyabilmeliyiz)".
Ne değişti: kamp artık oyunun kendi "kampta" durumunu açıyor; simgeyi oyunun kendisi kampa çeviriyor.
Beklenen:
- (a) Dinlenme sürerken haritada senin partinin simgesi **çadır/kamp** simgesine döner (atlı ya da yaya adam simgesi değil).
- (b) 8 saat bitince simge kendiliğinden eski hâline (adam ya da atlı) döner.
- (c) "Set up a camp here" → "Break camp" dersen haritada simge normal kalır, kamp simgesi takılı kalmaz.
- (d) Tekrar kampa girince "Nights spent in camp: 1" yazar (sayı bozulmadı mı).
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**
**Sonuç (d):**

### 2. Ağaç kesme — sahnede (kasaba sokağı ya da savaş) Numpad 7
Önceki bildirimin: "Ağaç devrik doğuyor, can çubuğu yok, kesilemiyor."
Ne değişti: devrik ağaç modeli yerine ayakta bir ağaç modeli; ağaç artık oyunun "yıkılabilir, hareket edebilir" nesnesi.
Beklenen:
- (a) 3 m önünde **dik duran** bir ağaç çıkar (yerde yatan kütük değil).
- (b) Ağaca bakınca ya da vurunca bir **can çubuğu** görünür.
- (c) Kılıçla vurdukça can azalır; bitince ağaç yana devrilir (iki saniyede) ve "Timber! +5 wood (5 in all)." yazar.
- (d) İkinci bir ağaç dikip kesince "(10 in all)" yazar.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**
**Sonuç (d):**

### 3. Sinematik — sahnede Numpad 3
Önceki bildirimin: "Sinematik: yazı çıkmıyor; tuşa tekrar basınca baştan başlıyor; kamera hareketinde karakter kontrol
edilebiliyor."
Ne değişti: oynarken tuş artık yok sayılıyor; çekim boyunca karakter oyunun "ara sahne" ayarıyla donduruluyor.
"Chapter I" yazısı bu turda düzelmedi (renk hatası; aşağıda "Henüz düzelmeyenler" 4), ona bakma.
Beklenen:
- (a) Kamera arkandan 4 m yukarı çıkar ve 6 saniye ileri kayar, sonra normal kameraya döner.
- (b) Kamera kayarken Numpad 3'e tekrar basarsan **hiçbir şey olmaz**: çekim yarıda kesilip baştan başlamaz.
- (c) Kamera kayarken W/A/S/D'ye basınca karakterin **yürümez**. (Fareyle bakış yönü değişiyor mu, onu da yaz.)
- (d) Çekim bitince karakterini yine normal yürütebiliyorsun (donmuş kalmadı).
- (e) Çekim bittikten sonra Numpad 3 çekimi yeniden başlatır.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**
**Sonuç (d):**
**Sonuç (e):**

### 4. Konuşma kutusu portresi — sahnede Numpad 6
Önceki bildirimin: "Konuşma kutusu: portre yüz yerine tüm gövde, konumu kaymış, arka plan mavimsi."
Ne değişti: portre için oyunun kendi ekranlarında kullandığı **yüz/omuz portresi** seçildi. Arka plan rengi bu turda
düzelmedi (renk hatası).
Beklenen:
- (a) Sol altta Borcha'nın **yüzü ve omuzları** görünür (tüm gövde değil).
- (b) Portre kutunun içinde mi, taşıyor ya da kayık mı? Nerede durduğunu kısaca yaz (ör. "kutunun solunda, biraz aşağıda").
- (c) Ad, söz ve iki düğme ("Lead the way." / "I can manage alone.") hâlâ çalışıyor; "Wait, come back!" başa döndürüyor.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**

### 5. Yarış bayrakları — sahnede Numpad 4
Önceki bildirimin: "Yarış bayrakları yere oturmuyor, oyuncunun boyu yüksekliğinde duruyor."
Ne değişti: her bayrak dikilmeden önce yere indiriliyor.
Beklenen:
- (a) Önünde 30 m arayla 3 bayrak çıkar ve direkleri **yere değer** (havada asılı değil).
- (b) Eğimli bir yerde (tepe, yokuş) denersen bayraklar yine toprağa oturur.
- (c) Bayrakların yanından sırayla geçince yarış süren gösterilir; Numpad 5 en iyi beş süreyi sırayla gösterir (bozulmadı mı).
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**

### 6. Değirmen — bir köyün menüsünde
Önceki bildirimin: "Köy menüsünde 'Build a mill' görünmüyor."
Ne değişti: değirmen artık **300 dinar** (Alex 300 dinarla başlıyor; eskiden değirmen 500 istiyordu).
Beklenen:
- (a) Köy menüsünün sonunda "Build a mill here (300 denars)" seçeneği görünür (en az 300 dinarın varken).
- (b) Seçince "Your mill turns by the river…" yazar ve altının 300 azalır.
- (c) Aynı köye tekrar girince seçenek **yoktur** (o köyde değirmen zaten var).
- (d) Bir gün geçince "Your 1 mill(s) paid 20 denars." yazar ve 20 dinar gelir.
- (e) Kaydet, çık, yükle: o köyde seçenek yine yok, günlük 20 dinar sürüyor.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**
**Sonuç (d):**
**Sonuç (e):**

### 7. "You have been seen" uyarısı — kasabada ve savaşta
Önceki bildirimin: "'You have been seen' uyarısı her yerde çıkıyor (şehirde, konuşurken de)."
Ne değişti: artık yalnız sana **düşman** takımdakiler seni görebilir; kasabalılar, muhafızlar, kendi askerlerin sayılmaz.
Beklenen:
- (a) Barışık bir kasabanın sokağında dolaşırken ve biriyle konuşurken uyarı **çıkmaz**.
- (b) Haydutlarla ya da düşman bir lordla savaşta, düşman 25 m içinde ve seni görebiliyorsa "You have been seen!" çıkar.
- (c) Aynı savaşta çömelirsen (oyunun kendi çömelme tuşu) düşman seni ancak 8 m'den görür: daha yakına sokulabilirsin.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**

### 8. Dost selamı — ilişkin 10'dan yüksek bir lordla konuş (deney)
Önceki bildirimin: "Dost selamı doğru lordda çıkıyor ama yanlış cümleyi söylüyor (evlilik/ziyafet satırı)."
Ne değişti (deney): selamdan sonra konuşma artık oyunun "Anything else?" adımına gidiyor. Tahminimiz: lord senin selamını
söylüyor, sonra oyun **ikinci cümle** olarak kendi haber/ziyafet yorumunu ekliyordu. Bu deney bunu doğrular.
Beklenen:
- (a) Lord önce "Ah, <adın>, my friend! It is good to see you." der.
- (b) Bir tıkladıktan sonra lord "Anything else?" der ve senin seçeneklerin gelir; evlilik/ziyafet cümlesi **gelmez**.
- (c) Eğer evlilik/ziyafet cümlesi yine geliyorsa: (a)'daki "my friend" cümlesini hiç gördün mü, yoksa doğrudan o mu geldi? Yaz.
- (d) İlişkin düşük bir lord oyunun normal selamını verir.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**
**Sonuç (d):**

### 9. Bozulmadı mı — kısa kontroller (her biri ≤1 dk)
Bu değişikliklerden etkilenebilecek, daha önce çalışan şeyler:
- (a) Kamp mantığı: "Rest until morning" 8 saat ilerletiyor, saldırıya açık dinlenme sürüyor.
- (b) Ekran X/Esc: herhangi bir ekran açıkken Esc yalnız ekranı kapatıyor.
- (c) Telefon (Numpad 1) ve hesap makinesi (K) açılıyor (renklerine bakma).
- (d) Başlangıçta yeni oyun açılıyor ve hata mesajı çıkmıyor (yeni altın sayacı dosyan da derlemeye girdi).
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**
**Sonuç (d):**

## Henüz düzelmeyenler (tekrar deneme gerekmez)

Hepsi yol haritasında; düzelince burada "tekrar dene" diye yeniden çıkacaklar.

1. Oyun Praven'de başlamıyor; stat/ad ekranı ve yüz editörü yine çıkıyor. Girdiğin ad ve yüz sonra koddakiyle eziliyor.
   **Neden henüz yok:** üç denemede bu iki ekran motorun kendi adımı çıktı; bir deney daha (A2) gerekiyor. Praven için
   bir aday düzeltme var (oyunun "şu anki kasaba" değerini Praven yapmak), o deneyle birlikte denenecek.
2. Karakter ekranında (C) ad yine değiştirilebiliyor. **Neden:** 1 ile aynı kök; birlikte çözülecek.
3. Haritada partiye **istediğin simgeyi** (ör. şehir simgesi) koymak. **Neden:** dilde bunun yolu var
   (`party.main_party.icon = map_icon.town`) ama derleyici bugün simge numarasını bozuyor (K-SİMGE). Kamp simgesi bu yoldan
   değil, oyunun kendi kamp durumundan geçtiği için bu turda çalışmalı (deneme 1).
4. Ekran renkleri: konuşma kutusunun ve hesap makinesinin arka planı mavimsi, sinematik "Chapter I" yazısı görünmüyor,
   hesap makinesinin görünüşü kötü. **Neden:** derleyici ekran kodundaki `#RRGGBB` rengini bozuyor (K-RENK; senin
   kodun doğru). Düzelince şunlar denenecek: (a) konuşma kutusu koyu gri, (b) hesap makinesi kahverengi-koyu,
   (c) sinematik yazısı beyaz ve görünür.
5. Hesap makinesinin düğmeleri ara sıra takılıyor. **Neden:** henüz bilinmiyor; renk düzelince tek bir denemeyle bakılacak
   (hangi tuş, kaç hızlı tık, takılınca Esc çalışıyor mu).

---

<sub>Ajanlar için: 29 Kasım öğleden sonraki 13 denemenin sonucu (8 çalıştı, 4 kısmen, 1 çalışmadı) işlendi; sahibinin
doldurduğu sayfa sözcüğü sözcüğüne `docs/arsiv/checkup-2026-11.md` sonunda, deney gerçekleri `docs/KNOWLEDGE.md`
[DENEY 2026-11-29b] ve "Oyun bulgularının sınıflanması". Eski bildirim numarası → bu sayfa: 10 → deneme 1 (+ düzelmeyen 3);
7 → 2; 8 → 3 (+ düzelmeyen 4c); 9 → 4 (+ düzelmeyen 4a); 3 → 5; 4 → 6; 5 → 7; 6 → 8; 1–2 → düzelmeyen 1–2; 11 → düzelmeyen 4b, 5.
ROADMAP sahipleri: 1–2 → A2/A8.7; 3 → A3; 4 → A4; 5 → A5; 6 → A8.1; 7 → A8.2; 8 → A8.3; 9 → A8.4; 10 → A8.5; 11 → A8.6;
K-RENK/K-SİMGE → A8 sonu "Dil/derleyici işleri". Bu turun düzeltmeleri: ROADMAP A8 "Sınav düzeltme listesi" 1–8
(`examples/alex/features/{camp,tree,cinema,story,race,mill,stealth,friend}.uw`), sahibinin onayıyla 2026-11-29.
Yeni deneme biçimi: numaralı başlık (ne ve hangi tuş) · "Beklenen:" · boş "**Sonuç:**" satırı (alt maddeler ayrı).
Yeni hata biçimi: belirti · nasıl tekrarlanır · tahmin · önem.<br>
**Sınıflama (2026-11-29, KARARNAMELER "Oyun bulgusu önce sınıflanır"; kanıt ROADMAP A2–A5, A8):** 1–2 [belirsiz] ·
3 [mikro] · 4 [mikro] · 5 [mikro] · 6 [belirsiz, büyük olasılıkla mikro; K2 bu satırda çürüdü] · 7 [mikro] · 8 (a) [makro K-RENK] /
(b, c) [mikro] · 9 portre [mikro], arka plan [makro K-RENK] · 10 kamp [mikro], "şehir simgesi" yolu [makro K-SİMGE] ·
11 görünüş [makro K-RENK], takılma [belirsiz]. Listeler: ROADMAP A8 sonu.</sub>
