# Oyunda denenecekler

**Bu sayfa soru sormuyor.** Burada senin oyunda deneyeceğin şeylerin listesi var. Her maddeyi dene, altındaki
**Sonuç:** satırına ne gördüğünü yaz. Bu kadar. Sonuçları bir sonraki oturum okuyup işler.

## Başlamadan önce

1. Warband launcher'ında **alex** modunu seç (29 Kasım gecesi yeniden kuruldu; 2. turun düzeltmeleri içinde).
2. **Yeni oyun** aç. Eski, önemli bir kaydını kullanma: bugünkü derleyicide kaydı bozabilen bilinen bir hata var
   (yol haritasının ilk kod durağı A0'da düzelecek; değirmen de bu hatadan, aşağıda).
3. Karakter yaratma ekranı ve yüz editörü yine çıkacak; bu biliniyor (aşağıda "Henüz düzelmeyenler" 1). Geç ve oyuna gir.
4. Bir tuş oyunun kendi kısayoluyla çakışırsa sonuç satırına "tuş çakıştı" yaz, yeter.
5. Bir madde birden çok soru soruyorsa (a), (b), (c) diye ayrıldı: her birine ayrı cevap yaz. Deneyemediğin alt maddeye
   "denemedim" yazman yeter.

## Denenecekler

Sonuç satırına örneğin şunu yaz: `çalıştı` ya da `çalışmadı: düğmeye basınca hiçbir şey olmadı`.
İstersen ekran görüntüsünün dosya adını da ekle.

**Not — renkler hâlâ düzelmedi:** ekranların arka plan ve yazı renkleri derleyicideki bir hata yüzünden mavimsi/koyu
çıkıyor (aşağıda "Henüz düzelmeyenler" 4). **Renge bakma**; yalnız şekle, konuma ve davranışa bak.

### 1. Kamp menüsüne dönüş — dünya haritasında "Camp" → "Set up a camp here" → "Rest until morning (8 hours)"
Önceki bildirimin: "set up camp here diyip 8 saat bekle diyen seçenekle çadır kurunca ve çıkmak için haritada biyere
dokununca o kamp menusu gelmiyor yani break camp diyemiyoruz adam direkt normal haline donup yuruyo haritada".
Ne değişti: dinlenme durunca (haritaya tıklayınca ya da 8 saat bitince) oyun artık **bizim kamp menümüzü** yeniden açıyor.
Beklenen:
- (a) Dinlenirken haritada partinin simgesi kamp simgesi (geçen tur çalışmıştı; bozulmadı mı).
- (b) Dinlenirken haritada bir yere tıkla: dinlenme durur ve "You pitch your tents beside the road. Nights spent in camp: 1."
  yazan **kamp menüsü** açılır (adam doğrudan yürümeye başlamaz).
- (c) O menüde "Break camp" de: haritaya dönersin, simge normal (adam/atlı), parti yürüyebiliyor.
- (d) 8 saati tıklamadan bekle: bitince yine kamp menüsü açılır.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**
**Sonuç (d):**

Bilgi (soru değil): geçen tur "kamp kurunca bir kamp çadırı kurmuyoruz, sadece bekliyoruz" dedin. Oyunun kendi kampı da
böyle: çadır nesnesi kurmaz, kamp simgesiyle bekletir. Haritada kalıcı bir çadır/kamp yeri istiyorsan bu yeni bir özellik;
partiye istediğin simgeyi verme yolu derleyici hatası yüzünden henüz bozuk ("Henüz düzelmeyenler" 3), o düzelince yazılır.

### 2. Ağaç — teşhis denemesi (sahnede Numpad 7, sonra Numpad 8)
Önceki bildirimin: "hem el ile hem başlangıçtaki kılıç ile vrudum her açıdan ama çalışmadı ağaç normal bir ağaç gibiydi".
Ne değişti: ağaç henüz düzelmedi; nedenini bulmak için ağaca iki mesaj ve karşılaştırma için oyunun kendi kuklası eklendi.
Beklenen (ne görürsen yaz, hepsi bilgi verir):
- (a) Numpad 7: ağaç çıkınca sol altta "Tree ready: 300 hit points." yazıyor mu? (Başka bir sayı yazıyorsa onu yaz.)
- (b) Ağaca kılıçla vur: her vuruşta "Tree hit: … hit points left." yazıyor mu?
- (c) Numpad 8: önünde oyunun eğitimde kullandığı, kırılabilen bir **hedef tahtası** çıkar (oyunun kendi nesnesi). Ona vur: devriliyor mu?
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**

### 3. Sinematikte karakter donması — sahnede Numpad 3
Önceki bildirimin: "sinematik esnasında karakter harkeet ettirilebiliyodu,ve ayrıca sinematik bitince karakter yerinden
kıpırdayamıyodu ... yurume animasyonu var ama yerinde sayıyo".
Ne değişti: geçen tur "dondur" ve "çöz" ters verilmişti (oyunun kendi açıklaması yanıltıcı; oyunun düğün sahnesinden doğrusu
bulundu). Şimdi çekim başlarken dondurur, bitince çözer.
Beklenen:
- (a) Kamera kayarken W/A/S/D'ye basınca karakter **yerinden gitmez** (yürüme hareketi yapsa bile ilerlemez).
- (b) Çekim bitince karakterini normal yürütebiliyorsun: ilerliyor, yerinde saymıyor.
- (c) Kamera ve "oynarken tuş yok sayılır" hâlâ çalışıyor (bozulmadı mı).
- (d) "Chapter I" yazısı: bu tur da beklenmiyor (renk hatası); çıkarsa yaz.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**
**Sonuç (d):**

### 4. Konuşma kutusu portresinin yeri — sahnede Numpad 6
Önceki bildirimin: "yazıların oldugu sağ tarafa taşıyor portre".
Ne değişti: portreye oyunun kendi ekranlarındaki gibi bir boyut verildi ve kutunun soluna, biraz küçültülerek kondu.
Beklenen:
- (a) Borcha'nın yüzü kutunun **solunda**; ad ve söz yazısının üstüne binmiyor.
- (b) Yüz çok küçük ya da çok büyük mü? ("iyi", "küçük", "büyük" yazman yeter.)
- (c) Düğmeler ve dallanma hâlâ çalışıyor (bozulmadı mı).
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**

### 5. At üstünde koşma — at üstünde Alt
Önceki gözlemin: "atın ustunde harekete ederken alt a basınca stamina azalıyo da kosmamasına ragmen".
Ne değişti: koşma artık yalnız yayayken çalışıyor (oyunun "ata binmiş mi" bilgisiyle).
Beklenen:
- (a) At üstünde Alt basılıyken stamina çubuğu **azalmaz**.
- (b) Attan in, yaya Alt basılı yürü: hızlanırsın ve stamina azalır (bozulmadı mı).
**Sonuç (a):**
**Sonuç (b):**

### 6. "You have been seen" — tek adım (kasaba sokağı)
Geçen tur çok katmanlı olduğu için denenemedi; şehirde uyarının artık sürekli çıkmadığını gördün.
Beklenen:
- (a) Praven sokağında 1 dakika dolaş ve biriyle konuş: "You have been seen!" **hiç** çıkmıyor.
**Sonuç (a):**
(Düşmanla savaşta çıkıp çıkmadığı sonra, bir savaşa denk gelirsen tek satırla yazarsın; ayrı deneme açılmayacak.)

### 7. Esc — hangi ekranda duraklatma menüsü açılıyor (Praven sokağında)
Önceki bildirimin: "bi ekrandayken (öneğin hesap makinesi) escye basınca oyunun kendi duraklatma menusu geliyor".
Ne değişti: kod değişmedi. Geçen turdaki değişiklik bu ekranlara dokunmadı; ilk turda "çalıştı" dediğin denemeyle farkı
bulmak için aynı yerde üç ekranı ayrı ayrı soruyoruz. Her birinde ekranı aç, Esc'ye bir kez bas:
- (a) Telefon (Numpad 1): ekran kapandı mı, duraklatma menüsü açıldı mı, ikisi birden mi?
- (b) Hesap makinesi (K): aynı soru.
- (c) Excel (U): aynı soru.
**Sonuç (a):**
**Sonuç (b):**
**Sonuç (c):**

## Henüz düzelmeyenler (tekrar deneme gerekmez)

Hepsi yol haritasında; düzelince burada "tekrar dene" diye yeniden çıkacaklar.

1. Oyun Praven'de başlamıyor; stat/ad ekranı ve yüz editörü yine çıkıyor. Girdiğin ad ve yüz sonra koddakiyle eziliyor.
   **Neden henüz yok:** üç denemede bu iki ekran motorun kendi adımı çıktı; bir deney daha (A2) gerekiyor. Praven için
   bir aday düzeltme var (oyunun "şu anki kasaba" değerini Praven yapmak), o deneyle birlikte denenecek.
2. Karakter ekranında (C) ad yine değiştirilebiliyor (geçen tur da gördün). **Neden:** 1 ile aynı kök; birlikte çözülecek.
3. Haritada partiye **istediğin simgeyi** (ör. şehir simgesi ya da kalıcı bir kamp yeri) koymak. **Neden:** dilde bunun
   yolu var (`party.main_party.icon = map_icon.town`) ama derleyici bugün simge numarasını bozuyor (K-SİMGE). Kamp simgesi
   oyunun kendi kamp durumundan geçtiği için çalışıyor (geçen tur gördün).
4. Ekran renkleri: konuşma kutusunun ve hesap makinesinin arka planı mavimsi, sinematik "Chapter I" yazısı görünmüyor,
   hesap makinesinin görünüşü kötü. **Neden:** derleyici ekran kodundaki `#RRGGBB` rengini bozuyor (K-RENK; senin
   kodun doğru). Düzelince şunlar denenecek: (a) konuşma kutusu koyu gri, (b) hesap makinesi kahverengi-koyu,
   (c) sinematik yazısı beyaz ve görünür.
5. Hesap makinesinin düğmeleri ara sıra takılıyor. **Neden:** henüz bilinmiyor; renk düzelince tek bir denemeyle bakılacak.
6. **Değirmen yok (10.000 altınla da).** **Bu bir derleyici hatası, A0'da düzelecek:** UW değirmen bilgisini köyde
   oyunun **mal fiyatlarını** tuttuğu kutuya yazıyor; o kutu hiç boş olmadığı için oyun "bu köyde değirmen zaten var"
   sanıyor ve seçeneği gizliyor. Senin kodun doğru; para ile ilgisi yok. A0 bitince "tekrar dene" olarak gelecek.
7. **Ağaç vurulamıyor.** **Neden henüz bilinmiyor:** ya ağacın gövdesi kılıç darbesi almıyor (sınav kodunda başka bir
   gövde seçilir) ya da oyun sonradan doğan nesnelere can vermiyor. Deneme 2 hangisi olduğunu gösterecek.

---

<sub>Ajanlar için: 1. tur (13 deneme) ve 2. tur (9 deneme, 444e0b4) sahibinin doldurduğu sayfalar sözcüğü sözcüğüne
`docs/arsiv/checkup-2026-11.md` sonunda; deney gerçekleri `docs/KNOWLEDGE.md` [DENEY 2026-11-29b], [DENEY 2026-11-29c].
Bu tur (3. tur) → ROADMAP: 1 → A8 liste 10 (kamp `$auto_menu`); 2 → A8 "Ağaç vurulamıyor" [belirsiz] + liste 14; 3 → liste 11
(`no_dynamics` 1/0); 4 → liste 12 (portre boyutu); 5 → liste 13 (`agent.horse`); 6 → A5 (gizlilik); 7 → A8 "Esc" [belirsiz].
Henüz düzelmeyenler: 1–2 → A2/A8.7; 3 → K-SİMGE; 4 → K-RENK (+ "Chapter I" [belirsiz]); 5 → A8.6; 6 → K3 (A0); 7 → A8.2.
2. turda geçenler (tekrar sorulmuyor): kamp simgesi (a,b), dik ağaç, sinematik kamera ve tekrar basma, portre yüz/omuz,
bayraklar (a–c), dost selamı (a–d, A8.1 mikro kanıtlandı), kamp dinlenmesi, telefon/hesap makinesi açılıyor, yeni oyun.
Yeni deneme biçimi: numaralı başlık (ne ve hangi tuş) · "Önceki bildirimin" alıntısı · "Ne değişti" · "Beklenen:" alt
maddeler · boş "**Sonuç:**" satırları. Yeni hata biçimi: belirti · nasıl tekrarlanır · tahmin · önem.<br>
**Sınıflama (KARARNAMELER "Oyun bulgusu önce sınıflanır"; kanıt ROADMAP A2–A5, A8):** 1. tur: 1–2 [belirsiz] · 3 [mikro] ·
4 [makro K3; ilk mikro notu eksikti] · 5 [mikro] · 6 [mikro, 2. turda kanıtlandı] · 7 [belirsiz] · 8 (a) [makro K-RENK +
belirsiz] / (b, c) [mikro] · 9 portre [mikro], arka plan [makro K-RENK] · 10 kamp [mikro], "şehir simgesi" yolu [makro
K-SİMGE] · 11 görünüş [makro K-RENK], takılma [belirsiz]. 2. tur: kamp dönüşü [mikro] · no_dynamics [mikro] · portre yeri
[mikro] · atta koşma [mikro] · Esc [belirsiz] · ağaç vurulamıyor [belirsiz]. Listeler: ROADMAP A8 sonu.</sub>
