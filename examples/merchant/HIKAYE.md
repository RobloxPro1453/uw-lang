# KALRADYA: MÜREKKEP YOLU — Hikâye ve Senaryo İncili

**Mod:** `examples/merchant` (Amiral Gemisi — Tüccarlık Modu)
**Belge türü:** Tam hikâye / senaryo tasarımı. Bu dosya bir kod dosyası değildir;
oyundaki görevlerin, sinematiklerin, karakterlerin ve mekanik bağlantılarının
nasıl tasarlandığını tek yerden anlatır. Kod `features/*.uw` içinde ayrıca yazılır.
**Durum:** Tasarım. Aşağıda **[MEVCUT]** işaretliler bugün modda zaten çalışan
mekaniklerdir; **[TASARIM]** işaretliler bu belgenin uygulanacak iş listesidir.

Okuma sırası önerisi: önce §1 (tek cümle), §3 (gerçek — spoiler), §11 (görevler).
Geliştirirken §15 (uygulama planı) ve §16 (dürüst sınırlar) yol gösterir.

---

## 1. Tek cümlede hikâye

> Praven'de 140 dinarla hayata başlayan Aren, teslim ettiği her mühürlü yükün
> içinde, yedi yıl önce kaybolan ustasının yazdığı tek bir itiraf mektubunun
> üç parçaya bölünmüş hâlini taşıdığını fark eder — ve mektup açığa çıkarsa
> üç şehrin tuttuğu barışın, herkesin birbirini rehin aldığı bir defter
> yalanına dayandığını herkes görecektir.

**Tür:** Ekonomik noir. Bir "zengin tüccar oldum" masalı değil; bir muhasebe
gizemi. Kılıçlar var ama silah, hesap defteridir: kimin kime ne borçlu olduğu,
mührün bozulup bozulmadığı, ödemenin sefer anında mı dönüşte mi kilitlendiği —
bunlar bu dünyada kaderi belirler.

**Merkez fikir (modu jenerik olmaktan ayıran şey):** Üç şehir birbirleriyle
savaşmıyor çünkü birbirlerine borçlular. Barışı sağlayan şey iyi niyet değil,
aynı yalanı üç ayrı defterde tutan üç şehrin, yalanı tek başına ortaya
çıkarırsa kendini de yakacak olmasıdır. Aren mektubu taşıyan ulak olarak bu
sistemin hem kurbanı hem ortağıdır. Oyuncu ne yaparsa yapsın — malı satmak,
geç kalmak, mührü kırmak, kervanı kendi başına yollamak — hikâye bunu
yoksaymaz; **sandbox hareketleri hikâyenin ta kendisidir.**

**Tema:** Borç nedir? Mühür güven midir, korku mu? Bir şehir, gerçeği
saklayarak kaç kişiyi hayatta tutabilir — ve saklanan gerçek kimin adını
kirletir?

---

## 2. Dünya durumu (hikâye başlamadan önce)

### 2.1 Yedi yıl önce: Gümrük Kışı

Yedi yıl önce Praven (Swadian), Suno (Rhodok) ve Tihr (Nord) arasında yol
vergisi yüzünden savaşın eşiğine gelinir. Üç şehrin lordları gümrükleri
artırır, kervanlar durur, Tihr limanında ekmek kuyrukları başlar. O kış,
Praven Loncasının defterdarı **Usta Lucan Severin** üç şehir arasında sessiz
bir anlaşma kurar: **Mühürlü Halka Rota.**

Sistem şöyle çalışır:

- Praven'den Suno'ya yağ, Suno'dan Tihr'e yün, Tihr'den Praven'e bira gider.
  Mallar gerçektir; görünüşte sıradan bir lonca devriyesi yapılır.
- Ama asıl taşınan şey, her yükün mührünün altındaki **defter sayfaları ve
  borç senetleridir.** Her şehir, bir sonraki şehre görünmez bir borç yazar.
  Şehirler birbirine borçlu kaldığı sürece hiçbiri savaşı göze alamaz;
  çünkü savaş, defterin şarta bağlandığı gümrük gelirlerini de yakar.
- Gerçek anlaşmanın metni tek bir mektuba yazılır, üç parçaya bölünür ve üç
  yükün içine gizlenir. Üç şehir de kendi parçasını saklar. Hiçbiri tek
  başına mektubu tamamlayamaz; tamamlarsa kendini de yakar. **Barış, üç
  suç ortağının birbirini rehin tutmasıdır.**

### 2.2 O kışın bedeli: Tolin

Anlaşmayı rayında tutmak için ulaklar gerekir. O yıl çalışan genç ulaklardan
biri **Tolin**'dir — Aren'in çocukluk arkadaşı ve ilk koşu arkadaşı. Kışın
en sert gününde, Suno yolunda mühür geç ve hasarlı ulaşır. Lucan, gecikmeyi
kendi değiştirme turuna (mektubu böldüğü geceye) bağlamamak için deftere
*"Tolin geç kaldı, mührü kendi gevşetti"* diye yazar. Tolin bir daha o
rotaya çıkamaz; adı lonca kayıtlarında **tembel ve güvenilmez ulak** olarak
kalır. Birkaç ay sonra sınır yolunda ölü bulunur. Sebebi hiç araştırılmaz;
defter kapanmıştır.

Mektubun üçüncü parçasında Lucan bunu itiraf eder. Hikâyenin kalbi budur:
**Gerçek ortaya çıkarsa Tolin'in adı temize çıkar — ama üç şehrin barışı da
sarsılabilir.** Aren her seferinde bu ikilemi biraz daha sırtında taşır.

### 2.3 Bugün

Yedi yıl geçti. Lucan gizemli biçimde ortadan kayboldu; yerine defterdar
**Veyra Hallan** geçti. Veyra sistemi aynen sürdürüyor; onun için bu bir
suç değil, **kırılgan bir barışın bakım işidir.** Aren, Praven'e geri dönmüş,
140 dinar avansla (lonca defterinde adına borç yazılarak) işe başlamış
sıradan bir gençtir. Oyunun ilk cümlesi bu borçtur: para cepte ama defterde
eksi olarak durur — tıpkı Tolin gibi, Aren de lonca gözünde koşucu çocuktur,
tüccar değil.

> **[MEVCUT bağlantı]** `main.uw`: Aren 140 dinar ve temel eşyalarla Praven
> (`party.town_6`) yakınında başlar. Bu belge o 140 dinarı hikâyede
> **"koşucu avansı"** olarak yeniden tanımlar: cepte para, defterde borç.

---

## 3. Büyük gizem ve GERÇEK (spoiler — geliştirme ekibi için)

### 3.1 Üç parça, üç şehir

| Parça | Yük | Varış şehri | Saklayan | Parçanın içeriği |
|---|---|---|---|---|
| 1 | Yağ testisi (döşeme altındaki boşluk) | Suno | **Miren Kaat** | Mektubun başı: anlaşmanın nasıl kurulduğu, kimin ne imzaladığı |
| 2 | Yün balyası (balyanın tam ortası, düğüm deseninde) | Tihr | **Kael Dar** | Ortası: borçların hangi defterlere nasıl yazıldığı, sahte sayfalar |
| 3 | Bira fıçısı (fıçı tabanının altı) | Praven | **Veyra Hallan** | Sonu: Tolin'e atılan iftira, Lucan'ın imzası, "adıma borçlu koşucu yazın" emri |

Hiçbir parça tek başına suçlama değildir; üçü birleşince itiraf olur.
Parçalar bugün üç alıcının kasasında, malların yanında duran **mühürlü
kâğıtlar** olarak saklanır — alıcılar malları satar ama kâğıtlar kalır,
çünkü hiçbiri ne olduğunu tam bilmeden "kâğıtları sakla" emrini almıştır.

### 3.2 Neden Aren? (Çapraz ters köşe)

Aren rastgele seçilmiş bir kahraman değildir. Lucan'ın yedi yıl önceki
emriyle deftere *"koşucu borcu: Aren"* diye yazılmıştır. Lonca hukukuna
göre adına borç yazılan koşucu, aynı rotayı ancak kendi isteğiyle
devredemez; rotayı ancak **tamamlayarak, ödeyerek veya mührü kırarak**
temize çıkarır. Yani Aren oyuna "seçilerek" değil, **borçlandırılarak**
girmiştir. Veyra bunu bilir; Aren'in defterde adı olduğu için rotadan
kaçamayacağını da bilir.

Bu, oyuncunun sandbox özgürlüğünü hikâyeyle barıştırır: Aren rotayı
bırakıp paralı askerliğe de gidebilir, kervan kurup kendi ticaretine de
dalabilir — ama defterdeki borç ve Tolin'in lekeli adı, dünyada bir yerde
tozu dumana katmayı bekler. Hikâye oyuncuyu zorla kovalamaz; **dünya,
oyuncu ilgilenmezse bile kendi saatini işletir** (§12).

### 3.3 Kim ne saklıyor? (bilgi haritası)

| Kim | Parça 1'i | Parça 2'yi | Parça 3'ü | Tolin'i | Aren'in borcunu |
|---|---|---|---|---|---|
| Aren (başlangıç) | ✗ | ✗ | ✗ | yalnız adını hatırlar | sanır ki normal avans |
| Miren (Suno) | ⚠ varlığını seziyor | ✗ | ✗ | duymuş | ✗ |
| Kael (Tihr) | ✗ | ⚠ düğümleri tanıyor | ✗ | "o çocuk" diye hatırlar | ✗ |
| Veyra (Praven) | ✓ bilir | ✓ bilir | ✓ kasasında | ✓ biliyor, susturuyor | ✓ bilir, kullanıyor |
| Sera (Mührü Kırık) | ✓ yıllardır arıyor | ✓ arıyor | ✓ arıyor | ✓ ağabeyi/kardaşı sayar, temizlemek ister | ✓ Aren'i yıllardır izliyor |
| Joren (Kervan Kâtibi) | ✗ | ✗ | ✗ | ✓ aynı yıl koşmuştur | ✗ (sonradan öğrenir) |

✓ = net bilir, ⚠ = seziyor/yarısını biliyor, ✗ = bilmiyor.

### 3.4 Veyra suçlu mu? (Hayır — ve evet)

Veyra mektubu yazmadı; Lucan'ın ortağıydı. Sistemi o kurdu demeyiz, ama
**sürdüren odur.** Onun felsefesi nettir: *"Gerçek, üç şehirde kışa mal
olur. Yalan, bir çocuğun adında kalır. Ben hesabı yaptım."* Oyuncu ona
inanıp sistemi korursa barış sürer; Tolin lekeli kalır. Oyuncu gerçeği
açığa çıkarırsa Tolin temize çıkar; üç şehirde gümrük paniği, lordlar
arası restleşme ve fiyat dalgalanması başlar. **Doğru cevap yoktur;
bedeller vardır ve oyuncu hangisini ödeyeceğini seçer.**

### 3.5 Sera kim? (ikinci ters köşe)

"Mührü Kırık Sera", Tihr limanında mühür kırıp içerik değiştiren, kaçakçılar
ve hırsızlar arasında yaşayan bir kadındır. Aren onu rakip sanır; oysa
Sera, Lucan'ın ilk çırağı ve **Tolin'in ablasıdır.** Yedi yıldır üç parçayı
toplamaya çalışır — mektubu yakmak için değil, **provası yapılmış bir
ifşayı** üç şehrin meydanına aynı anda bırakmak için. Çünkü tek parça
ifşa, onu yalancı çıkarır; üç parça, üç şehri aynı anda konuşmaya zorlar.
Sera Aren'i düşman değil **son ulak** olarak görür: Aren aynı rotayı
koştuğu için parçaları fark edip toplayabilecek tek çocuktur.

---

## 4. Aren (oyuncu karakteri)

- **Görünür kimlik [MEVCUT]:** Pravenli genç tüccar adayı, 140 dinar avans,
  kılıç ve balta tutmayı biliyor ama tüccarlık yeni. `main.uw`'deki başlangıç
  nitelikleri (STR 2 / AGI 3 / INT 3 / CHA 3 bonus, trade 3) hikâyede şöyle
  okunur: kuvvetli değil, **kurnaz ve konuşkan** — bir koşucunun hayatta
  kalma seti.
- **Gizli geçmiş:** 17 yaşında Tolin'le aynı kış koşmuştur. Suno yolunda
  pusuya yakın bir yerde Tolin'in dönüşünü beklemiş, gelmeyince tek başına
  dönmüştür. Bu anı bastırmıştır; hikâye ilerledikçe Suno yolundaki belirli
  bir köprü/kavşak sahnesinde (§10 SC-07) parça parça geri gelir.
- **Kişilik boşluğu (tasarım ilkesi):** Aren'in ahlakı oyuncunundur.
  Diyalog seçenekleri üç ton sunar: **dürüst koşucu** ("Söz verdim"),
  **fırsatçı** ("Fiyatı neyse"), **suskun** ("Önce göreyim"). Sistem tonu
  saymaz; sonuçlarını sayar (mühür durumu, geç teslimat, kervan kararı).
- **Yay:** "Borçlu çocuktan defterin yazarına". Hikâyenin sonunda Aren
  yalnız zengin olmaz; **defteri kim tutacak** sorusunun cevabı olur.

---

## 5. Karakterler

Her karakter için: görünen rol / gizli gerçek / ne istiyor / neyden korkuyor /
sahnedeki konumu / mekanik ilişkisi.

### 5.1 Veyra Hallan — Praven Defterdarı (ana karşıt güç, kötü değil)

- **Rol:** Lonca defterinin, mühürlü seferlerin ve Aren'in borcunun sahibi.
  Praven'de lonca menüsünü açan ses.
- **Gizlisi:** Sistemin kurucu ortağı; mektubun 3. parçası kasasındadır.
  Lucan'ın kayboluşunun ardında onun parmağı olduğu ima edilir ama kanıt
  sunulmaz — iyi bir senaryo kesin gerçeği oyuncuya bırakır.
- **İstiyor:** Barışın sürmesi; Aren'in parçaları fark etmeden ömür
  boyu koşması.
- **Korkuyor:** Mektubun tamamının bir arada okunması.
- **Sahne konumu:** Praven lonca kapısında, defter masasının arkasında
  oturur; Aren'e hep **yukarıdan** konuşur (mekân bunu sağlar: merdivenli
  bir giriş ya da yükseltilmiş kürsü).
- **Mekanik:** `merchant_reputation` eşiği 45 ("Lonca Ortağı") geçilince
  onu özel görüşmeye çağırır. Ona güven = sistemin devamı sonu; ona
  meydan okuma = ifşa sonu yolu.
- **Sesi:** Az konuşur, her cümlesi hesapla biter. Örnek: *"Üç şehir de
  o kış açlıktan ucuz kurtuldu, Aren. Defterin bir sayfası lekeli; öteki
  sayfalar dolu. Hangisine bakacaksın, karar senin — ama hepsine
  bakamazsın, çünkü hepsine bakmak demek üç şehrin de defterini kapatmak
  demek."*

### 5.2 Miren Kaat — Suno'da yağ alıcısı (1. parça bekçisi)

- **Rol:** Yağ testisini alan tüccar dul; Suno'nun pahalı (%120) fiyatının
  insan yüzü.
- **Gizlisi:** Testinin dibindeki boşluğu hissedip açmış, kâğıdı saklamış
  ama okumamıştır — okuma yazması yoktur, kâğıt onun için "emanet
  mühürdür". Okuyup okumadığı belirsiz bırakılır; oyuncuya anlatırken
  gözleri kaçar.
- **İstiyor:** Oğlunun Praven'e arzuhalini; kasasında duran kâğıdın
  başına bela açmamasını.
- **Korkuyor:** Kâğıdın bir vergi borcu senedi olması.
- **Sahne konumu:** Suno pazarında, yağ kazanlarının yanında ayakta;
  Aren testi uzattığında hep **mührüne bakarak** teslim alır. Bu jest
  ikinci turda değişir: mührü artık okşamaz, **bekler** — oyuncunun
  mührü kırmasını.
- **Mekanik:** Suno %120 fiyat [MEVCUT `town_percent`]. Mührü sağlam
  teslim = gizli ek ödeme + itibar; mührü kırılmış teslim = ilk turda
  indirim, ikinci turda soru.

### 5.3 Kael Dar — Tihr'de yün ve bira alıcısı (2. parça bekçisi)

- **Rol:** Tihr liman amiri; yün balyasını alır, bira fıçısını Praven'e
  yollar. Nord soğukkanlılığıyla Rhodok hesabının karışımı.
- **Gizlisi:** Balyanın düğümlerinin Lucan'ın özel düğüm deseni olduğunu
  tanır; balyayı açıp içindeki kâğıdı bulmuştur. Ne yazdığını çözememiş
  ama saklamıştır: *"Balyanın içinde para saklayan adam, balyayı
  hırsıza vermez. Demek ki balya değil, kâğıt değerli."*
- **İstiyor:** Liman işçilerinin kışlık yakacak fonunun kapanmasını.
- **Korkuyor:** Kâğıdın liman işçilerinin ücretinden çalındığının kanıtı
  olması (o da öyle sanır).
- **Sahne konumu:** Tihr iskelesinde fıçıların üstüne oturur, Aren'i
  yukarıdan değil **denizin tarafından** seyreder. İkinci turda ilk
  kez ayağa kalkar — bu, ona saygı gösterisidir; senaryo bunu yazar.
- **Mekanik:** Tihr %90 fiyat [MEVCUT]. Kael'e hikâye parçası sorulabilir
  (tiyatro seçeneği: "Balyanın düğümünü kim attı?").

### 5.4 Mührü Kırık Sera — Tihr'de kaçakçı (ikinci ana karakter)

- **Rol:** Sahnenin gölgesi. Tavernada, iskelede, bazen yolda görünür.
  Aren'in mühür kırma kararlarının aynası.
- **Gizlisi:** Lucan'ın ilk çırağı, Tolin'in ablası. Yedi yıldır parçaları
  topluyor. Aren'i koruyor ama kendini belli etmeden: yolu temizler,
  pusu haberlerini fısıldar.
- **İstiyor:** Üç parçayı aynı anda üç şehre bırakmak; ağabeyinin adını
  temize çıkarmak.
- **Korkuyor:** Aren'in Veyra'ya satılması.
- **Sahne konumu:** Hep **kapı eşiğinde** veya Aren'in görüş alanının
  sınırında durur; asla masa başına oturmaz — ona ait olmayan bir
  dünyanın kenarında duran kadındır. Oyuncu ona yaklaşmak zorunda kalır.
- **Mekanik:** Aren mührü en az bir kez kırdıysa Sera oyuncuya "artık
  sendensin" der ve gece teslimatları, ucuz mal yolları açılır. Aren
  hiç kırmadıysa Sera onu **korkak** sayar ve son perdeye geç gelir
  (eğer hâlâ gelirse). Mekanik karşılık: yeni değişken `sera_trust`.
- **Sesi:** Yüksek ama sakin; dalga geçmez, hesap sorar. Örnek: *"Mühür
  sağlam kaldı diye temiz değilsin, Aren. Mühür sağlam kaldıysa taşıdığın
  şeyle hiç karşılaşmadın demektir."*

### 5.5 Joren — Kervan Kâtibi (hikâyenin gözü)

- **Rol [MEVCUT troop]:** `caravan_leader` kaydının sahne adı. Lonca
  kervanını süren, varışları haber veren adam.
- **Gizlisi:** Tolin'le aynı yıl koşmuş genç ulaktır; şimdi kâtiptir.
  Veyra'nın defterde Tolin'i nasıl lekelediğini görmüş, susmuştur.
  Aren'in her kervan başarısı ona kendi suskunluğunu hatırlatır.
- **İstiyor:** Bir kez doğru konuşabilmek.
- **Mekanik rol:** Kervan varış haberleri [MEVCUT `caravan_arrived` /
  `caravan_home`] hikâyede Joren'in raporlarına dönüşür:
  - kervan normal dönerse: sıradan rapor;
  - kervan 2. turda dönerse: raporun arasına bir cümle eklenir
    (*"Yolda bir kadın selam verdi. Mühürlü bir şey taşımadığını
    söyledi. Yalan söylemediğini nereden biliyorsun ha?"*);
  - kervan boş sandıkla dönerse (SC-10): hikâye kırılır.

### 5.6 Marnid — yoldaş koşucu **[TASARIM — isteğe bağlı]**

- **Rol:** Praven tavernasından kiralanabilen yoldaş. Hikâyede zorunlu
  değildir; alınırsa Aren'in vicdanı olur. (ON_RAPOR'daki "ilk iş
  insanla yapılır" ilkesinin hikâye karşılığı.)
- **Mekanik:** Sabahları HUD durumunda günün ipucunu söyler; yolda
  Aren'in mühürle ilgili kararlarına tek satırlık tepki verir; alınmazsa
  aynı satırlar defterin kenar yazısına dönüşür. Hikâye hiçbir zaman
  bir yoldaşa kilitlenmez.

### 5.7 Tolin (ölü — ama en canlı karakter)

- Hiçbir sahnede görünmez; ama her mühürde, her geç teslimatta, her
  "geç kaldın" cümlesinde vardır. Defterin yazma biçimi bile Tolin
  hakkındadır: Lucan geç teslimatı **hep Tolin örneğiyle** anlatırdı.
  Oyuncu üçüncü tura geldiğinde şunu anlar: *"Yedi gün içinde var"
  kuralı [MEVCUT `ROUTE_DAYS=7`] Tolin'in yedi günü yüzünden yedi
  gündür.* Mühür süresi bir anıt taşıdır.

### 5.8 Üç şehrin lordları (arka plandaki basınç)

- Yüz yüze sahneleri yoktur; mektupları ve elçileriyle basınç kurarlar.
  İfşa sonunda her biri kendi parçasının yakılmasını ya da saklanmasını
  ister. Bu, finalde oyuncuya **tek bir doğru değil, üç şehirden üç
  ayrı teklif** gelmesini sağlar (§14).

---

## 6. Mekânlar ve harita anlatısı

| Mekân | Anlatı işlevi | Ana sahne |
|---|---|---|
| **Praven** (`town_6`) | Borcun başladığı yer; Veyra'nın masasası; Aren'in evi | Lonca kapısı, pazar girişi, arka sokak (açılış) |
| **Suno** (`town_4`) | Pahalı şehir (%120); 1. parça ve ilk anı kırılması | Yağ kazanları pazarı, köprü (anı sahnesi) |
| **Tihr** (`town_2`) | Ucuz şehir (%90); liman, Sera'nın ve Kael'in dünyası | İskele, fıçılar, taverna eşiği |
| **Praven→Suno yolu** | Puslu, köprülü; Tolin'in kaybolduğu hat | Harita karşılaşması (SC-07) |
| **Suno→Tihr yolu** | En uzun hat; kervanın sınavı | Harita karşılaşması, haydut olayı |
| **Tihr→Praven yolu** | Eve dönüş; Aren'in her turda biraz değiştiği hat | Akşam üstü karşılaşma |

Harita sinematikleri §9'daki "harita tablosu" tekniğiyle yapılır:
oyuncunun partisi durdurulur, karşı taraf yaklaştırılır; kamera
kuş bakışıdır çünkü motor kamerası oyuncunundur ve harita, en dürüst
"geniş açı"yı verir.

---

## 7. Warband'la yapılabilir "sinematik" dili

Gerçek bir kesme kamera (cutscene camera) yoktur ve bu belgede
**uydurulmaz.** Warband'ın dürüst araçları şunlardır; her sinematik
bunlardan biriyle tanımlanır:

1. **Kart Sinematiği (presentation ekranı).** Tam ekran metin kartları:
   siyah zemin, beyaz/sepya yazı. Açılış ve perde geçişleri için.
   Motor sınırı: fade yoktur, geçiş kesme ile olur — kesme de bir
   sinema dilidir, korkulmaz.
2. **Sahne Tablosu (mission scene).** Oyuncu şehre/tavernaya sahne
   geçişiyle girer [MEVCUT: açılışta `town_6_center`]. NPC'ler
   sahnenin kritik noktalarında durur; oyuncu onlara yürüyerek
   yaklaşır; diyalog orada başlar. "Açı", oyuncunun kapıdan girişi ve
   NPC'nin konumudur: kapıdan geniş açı, masa başı omuz üstü açı,
   iskelenin deniz tarafı profili.
3. **Harita Tablosu (world-map encounter).** Parti haritada durdurulur;
   karşı parti/partiler sahneye yerleştirilir; karşılaşma menüsü metni
   sahneyi anlatır. Geniş açı buradadır; müzik yoktur, sessizlik vardır.
4. **Yakın Plan (dialog portresi).** Warband yakın planı diyalog
   penceresidir. Önemli cümleler burada verilir; uzun metinler
   diyalogda değil mektup/kartta tutulur (okunabilirlik).
5. **Eşya Yakın Çekimi (envanter/menü).** Mühür, testi, balya, fıçı:
   oyuncu yükü envanterinde taşır **[MEVCUT]**. "Mührü incele / kır"
   kararları menüden verilir; kamera eşyadadır çünkü seçim eşyadadır.
6. **HUD Cümlesi [MEVCUT].** Ekran üstü durum yazısı (`merchant_status`)
   ve defterdeki kalıcı durum satırı. Hikâye cümleleri buradan
   söylenir; günlük satırı (displays) hikâye için kullanılmaz —
   oyuncu onu kaçırırsa hikâyeyi de kaçırır, bu yüzden önemli cümle
   **deftere yazılır ve kalır.**

> Bu altı teknik, film kamerası değil **tiyatro sahnesidir**: oyuncular
> durur, oyuncu yürür, ışık gün saatidir. Sinematik kalite, konum ve
> metinden gelir; sahne değişimi ve sessizlikten.

---

## 8. Hikâye yapısı — üç halka, üç perde

Oyun tek bir üç-seferlik rota halkasını [MEVCUT `ROUTE_COUNT=3`,
`merchant_cycles`] tekrarlar. Hikâye bu tekrarı **bilerek** kullanır:
aynı yol ikinci kez koşulduğunda anlama değişir.

### Perde 0 — Prolog: "Boş Defter" (yeni oyun, ilk 10 dakika)

Kartlar (§10 SC-01) → Praven arka sokağında uyanış **[MEVCUT açılış]** →
lonca defteri menüsü ilk kez açılır → ilk mühürlü sefer (yağ) önerilir.
Oyuncu hikâyeyi *ticaret yaparken* öğrenir; hiçbir zorunlu ders sahnesi
yoktur.

### Perde 1 — İlk Halka: "Koşucu" (1. tur: 3 sefer)

Rütbe: Yeni Başlayan → Yol Kâtibi **[MEVCUT `merchant_rank`]**.
Olaylar: üç teslimat düz ilerler. Anormallikler küçük ve inkâr edilebilir:

- Suno'da Miren testi ilk kez mührüne bakarak alır (oyuncu fark
  etmeyebilir).
- Tihr'de Kael balyanın düğümlerine bakar, tebessüm eder.
- Praven dönüşünde Veyra, Aren'e adıyla ilk kez hitap eder ve defterde
  **Tolin'in adını** bir kez anar — fark ettirmeden.

Oyuncu bu perdede yalnız para kazanmayı öğrenir. Hikâye fısıldar.

### Perde 2 — İkinci Halka: "Mühür" (2. tur; itibar ≥ 20 "Pazar Simsarı")

Aynı üç sefer, ama alıcılar değişmiştir:

- Miren, Aren'i **ikinci kez görmenin** rahatlığıyla karşılar ve
  mührün artık kokusunu almadığını söyler ("çam kokusu giderdi").
  Ardından şunu sorar: *"Testi bu sefer de mi o ağır geldi sana?"*
- Kael ayağa kalkar. Balyanın düğümünü gösterir: *"Bu düğümü yapan
  adam yedi yıldır ölü mü sanıyordum."*
- Sera ilk kez görünür (Tihr iskele/tableau): mühür kırıp kırmadığını
  sorar. Oyuncu kırdıysa kapı açılır; kırmadıysa Sera onu sınar ve
  gider — ama giderken Aren'in yükünün yerini fısıldar.
- Joren'in kervan raporlarına ilk kaçak cümle girer.

Zorunlu bilgi yoktur; oyuncu isterse mührü her an kırabilir ve
hikâyenin kilidini **oyunun ortasında, yolda, kendi iradesiyle** açar
(§11 M7). Bu, modun en vurucu tasarımıdır: sır, oyuncunun elindedir ve
oyuncu onu ne zaman açacağını *kendisi* seçer.

### Perde 3 — Üçüncü Halka: "Defter" (3. tur; itibar ≥ 45 "Lonca Ortağı")

- Veyra Aren'i özel görüşmeye çağırır. Sistemi açıklar (kısmen) ve
  teklif sunar: "Üçüncü parçayı sana veriyorum; taşıma, saklama,
  deftere yazma. Borcun silinir." — Oyuncu parçayı zaten taşımaya
  devam ediyorsa bu, farkındalığın itirafıdır.
- Suno köprüsünde anı sahnesi (SC-07): Aren, Tolin'i beklediği geceyi
  hatırlar. Oyuncu isterse bu sahne hiç yaşanmaz — anı, oyuncu köprüye
  o turda girmemişse defter kenar yazısına dönüşür.
- Kervan boş sandıkla döner (SC-10): Lonca kervanı, hiç yüklenmemiş bir
  sandıkla geri gelir; içinde mühürsüz, imzasız bir kâğıt vardır:
  Lucan'ın el yazısının bir kelimesi — **"Aren"**.
- Final davetleri: itibar ≥ 75 ("Kalradya'nın Tacı") ise üç şehirden
  de elçiler Aren'i çağırır. Değilse Veyra'nın ve Sera'nın daveti
  yarışır.

### Epilog — Serbest oyun (her son için ayrı dünya durumu, §14)

Hikâye bitince oyun bitmez. Sandbox sürer; dünya seçiminizin
sonucuyla yaşamaya devam eder: fiyatlar, kervan sayısı, lonca
menülerinin varlığı, şehirlerin Aren'e tavrı değişir.

---

## 9. Sinematikler (sahne sahne)

Her kart için: tetik / araç (§7) / açı / kim nerede / metin özü / çıkış.
Metinler örnek yazıdır; uygulanırken kısaltılabilir ama ton korunur.

### SC-01 — Açılış kartları **[TASARIM]**
- **Tetik:** Yeni oyun başlangıcı. **Araç:** Kart sinematiği.
- **Açı:** Tam ekran. 5 kart, kesme geçişi.
- **Metin:**
  1. *"Kalradya'da her şeyin bir fiyatı vardır. Mührün bile."*
  2. *"Yedi yıl önce üç şehir, gümrük vergisi yüzünden kışa girdi."*
  3. *"Defterdar Lucan Severin bir rota kurdu. Rota hâlâ çalışıyor."*
  4. *"Ulacı Tolin o kış, deftere geç yazıldı."*
  5. *"Şimdi defterde yeni bir ad var: Aren. Borcu: genç."*
- **Çıkış:** Praven arka sokağı sahnesine kesme.
- **Not:** Kartlar `screen` presentation ile yapılır; metin
  `merchant_status` üzerinden beslenir, yeni arayüz dili gerektirmez.

### SC-02 — Uyanış: Praven arka sokağı **[MEVCUT açılış genişletmesi]**
- **Tetik:** `on game.start` sonrası. **Araç:** Sahne tablosu.
- **Açı:** Geniş — oyuncu sokakta, lonca kapısı karşıda.
- **Kim nerede:** Aren arka sokakta (mevcut `relocate_near_party(town_6)`).
  Veyra görünmez; lonca kapısının üstündeki tabela ve defter menüsü
  onun yerine koyulur. İkinci turda aynı sokakta bir kadın figürü
  (Sera) uzaktan görülür — ilk turda yoktur; bu fark kasıtlıdır.
- **Çıkış:** Oyuncu lonca defteri menüsünü [MEVCUT `merchant_ledger`]
  açar.

### SC-03 — Birinci teslimat: Suno pazarı (yağ) **[TASARIM]**
- **Tetik:** Suno'ya ilk varış, yükü teslim anı. **Araç:** Sahne tablosu
  + yakın plan.
- **Açı:** Geniş pazar → Miren'in yanına yürüyünce yakın plan.
- **Kim nerede:** Miren yağ kazanlarının yanında, Aren karşısında.
  Testi Aren uzatır; Miren mühre bakar (1. turda onaylarcasına,
  2. turda bekleyerek), kazandan koklar.
- **Önemli satır:** *"Mühür sağlam. Ödemenin tamamını yazacağım.
  …Testi hiç ağır bulmadın mı, koşucu?"*
- **Mekanik karşılık:** Teslimat `settle_route` ile aynı anda çözülür
  [MEVCUT]; Miren'in sorusu HUD durumunda kalıcı kalır, oyuncu sonra
  defterden okuyabilir.

### SC-04 — Yün balyası: Tihr iskelesi **[TASARIM]**
- **Tetik:** Tihr'e ilk varış. **Araç:** Sahne tablosu.
- **Açı:** İskele geniş açısı; Kael fıçı üstünde, deniz arkada.
  Aren yaklaşır → profil yakın planı.
- **Kim nerede:** Kael oturur (1. tur), kalır (2. tur), balyanın
  düğümünü Aren'in gözü önünde çözer (3. tur — "bak, bu düğüm para
  düğümü değildir").
- **Önemli satır (3. tur):** *"Bu düğümü atan adam, balyaya para
  koymuş olmalı. Adamı yedi yıldır arıyorum. Balyayı değil."*

### SC-05 — Bira dönüşü: Praven kapısı (Veyra'nın sınavı) **[TASARIM]**
- **Tetik:** İlk halkanın bira tesliminde. **Araç:** Sahne tablosu.
- **Açı:** Lonca kapısı omuz üstü — masa Aren ile Veyra arasında.
- **Kim nerede:** Veyra masa arkasında oturur; Aren ayakta.
- **Önemli satır:** *"Tolin de senin gibi koşardı. Defter geç yazdı
  onu. Sen deftere geç yazılmak ister misin?"* — Veyra bunu tehdit
  gibi değil, **ders** gibi söyler; bu ürkütücüdir.
- **Mekanik:** Bu diyalogdan sonra `merchant_route_line` (routa
  hatırlatması) ilk kez Tolin'in adını anar [MEVCUT ayrı satır
  tasarımının hikâye kullanımı].

### SC-06 — Kervan varışı (defalarca, her seferinde biraz farklı) **[MEVCUT genişletmesi]**
- **Tetik:** `caravan_arrived` / `caravan_home` [MEVCUT].
- **Araç:** HUD cümlesi + defter satırı (§7.6). Kamera yoktur; cümle
  kameradır.
- **Varyasyonlar:** 1. tur sıradan rapor; 2. tur Joren'in kaçak
  cümlesi; 3. turda kervan **boş sandık** getirir (SC-10'a bağlanır).

### SC-07 — Köprü anısı: Suno yolu (harita tablosu) **[TASARIM]**
- **Tetik:** Oyuncu 2. turda Suno yolunda ilerlerken (ya da köprüye
  yakın konumda). **Araç:** Harita tablosu + kart.
- **Açı:** Kuş bakışı harita; parti köprüde durur.
- **Kim nerede:** Aren partisi köprüde; karşıda kimse yok. Kart:
  *"Burada bekledin. Geceydi. Tolin gelmedi. Defter 'geç' yazdı.
  Sen hiç sormadın: geç kalan kimdi?"*
- **Çıkış:** Oyuncu yola devam eder veya geri döner. Sahne oyuncuyu
  hiçbir yere ışınlamaz.
- **Mekanik:** `tolin_memory` sayacı artar; 2 anı birikirse finalde
  Aren'in Veyra'ya soracağı soru açılır ("Geç kalan kimdi, Veyra?").

### SC-08 — Sera ile ilk temas: Tihr taverna eşiği **[TASARIM]**
- **Tetik:** 2. turda Tihr'e varış + mühür durumu kontrolü.
- **Araç:** Sahne tablosu (taverna girişi).
- **Açı:** Omuz üstü — Sera eşikte, Aren kapıda. Sera masaya oturmaz.
- **Diyalog özü:** Sera yükü sorar, mührün kokusunu alır, tebessüm
  eder: *"Kırmamışsın. Demek hâlâ koşucusun. Kırdığında bana gel;
  kapı hep o eşik."*
- **Mekanik:** Oyuncu daha önce mührü kırdıysa Sera bunu bilir ve
  elindeki üç şehir haritasını gösterir (yeni görev zinciri açılır).
  Kırmadıysa Sera Aren'in kervanının yolunu temizler (küçük bonus:
  bir sonraki kervan seferinde %10 olasılıkla haydut karşılaşması
  atlanır) — hikâye oyuncuyu cezalandırmaz, **kaydeder.**

### SC-09 — Veyra'nın özel görüşmesi (3. perde kapısı) **[TASARIM]**
- **Tetik:** İtibar ≥ 45 + 2. halka tamam. **Araç:** Sahne tablosu
  (lonca odası / masa).
- **Açı:** İki omuz üstü karşılıklı; kamera masanın üstündedir,
  defter ortada. Aren'in eli defterin üstüne ilk kez koyulur —
  sahne tablosu bunu oyuncunun yürüyüşüyle verir, oyuncu masaya
  yaklaştığında diyalog başlar.
- **Diyalog özü:** Veyra sistemi açıklar, parçaların varlığını kabul
  eder, teklifini sunar. Son cümle: *"Borcun silinir. Tolin'in adı
  olduğu gibi kalır. Üç şehir de uyur. Seç."*
- **Mekanik:** Bu sahne `ending` değişkenini hazırlayan dört yolu
  açar (§14). Sahne bitmeden oyuncu masayı terk edemez hissi
  verilmez; oyuncu yürüyüp gidebilir — gitmek de bir cevaptır ve
  Veyra koridorda bir kez daha seslenir: *"Defter bekler, Aren."*

### SC-10 — Boş sandık (kervanın hediyesi) **[TASARIM]**
- **Tetik:** 3. turda kervan dönüşü. **Araç:** HUD + defter + eşya
  yakın çekimi.
- **Olay:** Kervan, seferde hiç yüklenmemiş mühürsüz bir sandıkla
  döner. Joren'in raporu: *"Sandık yolda bize verildi. Kim verdiğini
  görmedik. İçinde kâğıt vardı. Üstünde tek kelime."*
- **Oyuncu kararı:** Kâğıdı alır (envantere "imzasız kâğıt" girer) ya
  da sandığı lonca deposuna iade eder (Veyra'ya sadakat puanı).
- **Mekanik:** Eşya kontrolüyle ilerleyen zincir; hikâye eşyası satılırsa
  kâğıt Sera'nın eline "kaçak yolla" geçer ve son perde ucuzlar
  (para kazanılır, itibar düşer).

### SC-11 — Mührü kırma anı (oyuncunun sinematiği) **[TASARIM]**
- **Tetik:** Oyuncu, yükü taşırken lonca defteri menüsünden
  "Mührü kır" seçeneğini seçer.
- **Araç:** Kart + eşya yakın çekimi. **Açı:** Kart üstünde mühür
  görseli yerine metin: *"Mühür kırıldı."* — bilinçli olarak
  gösterişsizdir; çünkü bu sahnenin sahibi kamerası değil,
  **oyuncunun kararıdır.**
- **Konuma göre değişen metin:**
  - Şehir içinde kırıldıysa: Veyra'nın adamları bunu bilir;
    `veyra_trust` düşer, ama şehirde tanık olmadığı için kovuşturma
    olmaz. Veyra bunu Aren'e ileride söyler (sahnedeki güç bu
    bilgide saklıdır).
  - Yolda kırıldıysa: Sera bunu duyar (ya da duymuş gibi davranır);
    `sera_trust` yükselir.
- **Çıkış:** Parça metni kartta okunur; oyuncu parçayı saklar, teslim
  eder ya da satar.

### SC-12 — Final sahneleri (sonlara göre dört kurulum) **[TASARIM]**

Her final aynı şehirde, farklı kurulumla oynanır (ayrıntı §14):

- **Sürdür:** Praven lonca masası; Aren artık masanın arkasındadır
  (oyuncu, Veyra'nın eski konumuna geçer — sahne tablosu bunu
  sandalyeyle anlatır). Yeni koşuculara defter açılır.
- **İfşa et:** Üç şehirde aynı gün okuma. Praven pazarı kalabalık
  tablosu; Aren ortada değil, kalabalığın kenarındadır. Mektup
  okunurken kamera değil **kalabalığın sessizliği** anlatır.
- **Sat:** Tihr iskelesi; sandık el değiştirir. Kael uzaktan bakar,
  müdahale etmez. Aren'in cebi dolar, adı lonca defterinde kararır.
- **Yak:** Praven arka sokağı; Aren geceleyin fıçıları yakar. Kimse
  görmez. Ertesi sabah defter eskisi gibi açılır ama Aren artık
  koşucu değildir.

---

## 10. Ana görevler (misyonlar)

Her görev için: nerede / kimle / hedef / mekanik / ödül / sapma dalları.
Görevler oyuncuyu ışınlamaz; hepsi mevcut rota ve menü akışının üstünde
yaşanır **[MEVCUT]** ve hikâye katmanı **[TASARIM]** olarak eklenir.

### M0 — "Boş Defter" (prolog görevi)
- **Nerede/kimle:** Praven, lonca defteri menüsü — Veyra'nın sesi yok,
  yalnız defter metni.
- **Hedef:** İlk mühürlü yağ seferini almak (Praven → Suno).
- **Mekanik:** `accept_route()` [MEVCUT], şehir yüzdesi ve günlük
  fiyat dalgalanması ile fiyat.
- **Hikâye notu:** Defterin ilk sayfasında Aren'in adı **borçlu** olarak
  yazar; oyuncu bunu fark ederse küçük bir defter seçeneği açılır:
  *"Bu borç nedir?"* — Veyra cevap vermez, yalnız *"Koş, ödersin"*
  yazar. Oyuncu fark etmezse hikâye onu cezalandırmaz; borç yine
  defterdedir ve finalde karşısına çıkar.

### M1 — "Yağ Testisi" (1. sefer)
- **Hedef:** Praven → Suno, 7 gün **[MEVCUT `ROUTE_DAYS=7`]**.
- **Varyantlar:**
  - *Vaktinde, mühür sağlam:* Tam ücret + Miren'in sorusu (SC-03).
  - *Geç teslimat:* Ücretin dörtte üçü [MEVCUT `settle_route` geç
    kolu]; Veyra bunu Aren'e Tolin örneğiyle anlatır (SC-05). Oyuncu
    ilk kez "geç" kelimesinin bedelini hisseder.
  - *Yük satılırsa:* `replace_lost_cargo()` [MEVCUT] devreye girer;
    hikâyede alıcı, Aren'in yükü kime sattığına göre değişen küçük bir
    sahnedir (Suno'da yağ tüccarına satarsa Miren bunu duyar, SC-03
    değişir).

### M2 — "Yün Balyası" (2. sefer)
- **Hedef:** Suno → Tihr (en uzun hat).
- **Özel olay:** Yolda balya beklenenden ağırdır; menüde yeni seçenek:
  *"Balyanın ağırlığını sor"* — cevap: düğümler. Oyuncu düğümü
  çözerse parça 2 erken açılır (erken ifşa kolu, §11 SC-11).
- **Mekanik:** Balya `item.wool` [MEVCUT]; düğüm hikâyesi defter
  satırına işlenir, envanter ağırlığı değişmez (motor dürüstlüğü).

### M3 — "Bira Fıçısı" (3. sefer, halka kapanışı)
- **Hedef:** Tihr → Praven; ilk halka biter [MEVCUT `merchant_cycles`].
- **Hikâye:** Praven'de Veyra Aren'i adıyla anar, Tolin'i ilk kez
  söyler (SC-05). İtibar eşiği "Yol Kâtibi" görünürlüğü [MEVCUT rank].
- **Sapma:** Oyuncu bu seferi hiç almazsa halka kapanmaz; Veyra
  bir süre sonra Aren'e hatırlatma yazar ("Halka açık kaldı").
  Hikâye oyuncunun peşinden koşmaz ama **defter açık kalır** ve
  bir süre sonra şehir fiyatları Aren'in yokluğuna göre hareket eder
  (§12).

### M4 — "Kervanı Kendin Değil, Adamın Yürüsün" (kervan kararı)
- **Tetik:** `caravan` sistemi [MEVCUT: ücret, seferde kilitlenen
  ödeme, dönüşte deftere yazma].
- **Hedef:** Oyuncu ilk kez Yükü kendisinin mi taşıyacağına, lonca
  kervanını mı yollayacağına karar verir.
- **Hikâye karşılığı:** Kervan = Aren'in **güveninin** ölçüsü.
  Kervanı yollamak, Aren'in yolda olmadığını Veyra'ya ve kendine
  kanıtlama çabasıdır. Joren'in raporları bunu kişiselleştirir.
- **Sapma dalları:** Kervan yoldayken Aren aynı hatta yürürse Joren
  bunu fark eder ve raporuna yazar ("Koşucu, kendi kervanıyla yarıştı").

### M5 — "Kayıp Yük" (satma / düşürme dalı)
- **Tetik:** Yük satılırsa ya da oyuncu yükü kaybederse.
- **Mekanik:** `replace_lost_cargo()` [MEVCUT] — çıkış şehrine dönüş
  ve ikinci alım bedeli.
- **Hikâye:** Alıcı kimdi sorusu. Yükü Tisra'da bir tüccara sattıysa
  alıcı Sera'nın adamıdır; ilk halka içinde Sera'nın adı anılmaz
  ama fiyat "fazla cömerttir". Oyuncu ikinci tura geldiğinde alıcının
  kim olduğunu öğrenir (SC-08).

### M6 — "Geç Kalan Mühür" (gecikme dalı)
- **Tetik:** 7 gün dolması [MEVCUT `merchant_late` bayrağı].
- **Hikâye:** Solan mühür = Tolin'in hikâyesinin Aren'in üstüne
  yazılması. Veyra Aren'e *"Tolin de böyle solardı"* der. Oyuncu
  bunu ilk kez duyarsa yeni seçenek açılır: *"Tolin kimdi?"*
  Veyra cevap vermez; Joren verir (eğer oyuncu kervan çıkarmışsa).
  Vermezse cevap 2. tura kalır.
- **Mekanik:** Geç kolunda ücret %75 [MEVCUT]; itibar +3 yerine +10
  **[MEVCUT farkı hikâyeleştirir: "geç ama sözünde duran" itibarı]**.
  Bu ayrım birebir mevcut kodda zaten vardır; hikâye onu açıklar:
  lonca, gecikeni değil, **sözünü tutmayanı** affetmez.

### M7 — "Mührü Kır" (anahtar karar, her an)
- **Nerede:** Lonca defteri menüsünden, yük taşırken, herhangi bir
  şehirde veya yolda.
- **Mekanik:** Yeni menü seçeneği; konum kontrolü şehri/yolu ayırt
  eder. Mühür kırılınca yük `unsealed` hikâye durumuna girer;
  teslimatta alıcı tepkisi değişir.
- **Sonuçlar:** Parça metni okunur (ek: §17). Oyuncu parçayı
  saklayabilir, Veyra'ya götürebilir, Sera'ya götürebilir ya da
  satabilir. Her biri ayrı değişkene işlenir (`frag_held_suno` vb.).
- **Tasarım ilkesi:** Bu seçenek hiçbir zaman **zorunlu** değildir.
  Oyuncu bütün oyunu mühür kırmadan oynayabilir; hikâye o zaman
  Veyra'nın masasından öğrenilir (SC-09). İki yol da tam hikâyedir.

### M8 — "İkinci Koşu" (2. tur teslimatları)
- **Hedef:** Aynı üç sefer, değişen alıcı tepkileri (§8 Perde 2,
  SC-03/04 varyasyonları).
- **Mekanik:** `merchant_cycles >= 1` kapısı [MEVCUT sayaç].
  Fiyatlar ikinci turda hafif yükselir [MEVCUT `merchant_cycles`
  çarpanı] — hikâyede bu, "lonca Aren'e güvendikçe daha değerli
  yük veriyor" demektir; senaryo aynı sayıyı hem ekonomi hem
  karakter olarak kullanır.

### M9 — "Eşikteki Kadın" (Sera)
- **Nerede:** Tihr (taverna eşiği / iskele).
- **Hedef:** Sera ile tanışma; ona güvenme ya da güvenmeme kararı
  (diyalogda net seçenekler, puansız — sonuçlar puanla değil
  **davranışla** ölçülür: mühür kırdın mı, yük sattın mı, kervanı
  kaç kez yolladın).
- **Ödül:** Sera'nın haritası (üç şehrin kapalı kapıları: hangi alıcı
  hangi parça hakkında ne biliyor). Harita, HUD'ın altında kalıcı
  bir defter satırı olarak durur.

### M10 — "Defterdarla Yüzleşme" (Veyra, SC-09)
- **Kapı:** İtibar ≥ 45 + 2 halka.
- **Hedef:** Veyra'nın teklifini dinlemek; kabul, ret ya da erteleme.
- **Dallar:** Kabul = Sürdür sonuna gidiş güçlenir; ret = İfşa/Sat
  yolları açılır; erteleme = Veyra baskıyı artırır (fiyatlar Aren'in
  aleyhine küçük bir adım kayar; hikâye bu kaymayı defter satırıyla
  bildirir).

### M11 — "Boş Sandık" (SC-10)
- **Hedef:** Kervanın getirdiği sandığın kararını vermek.
- **Mekanik:** Kâğıt eşyası; almak/saklamak/iade etmek üç ayrı
  defter satırı ve üç ayrı güven değeri doğurur.

### M12 — "Üç Parçayı Birleştir" (sentez)
- **Kapı:** En az iki parça oyuncuda ya da oyuncu parçaların yerlerini
  biliyor (Sera'nın haritası + en az bir teslimat tanıklığı).
- **Olay:** Aren parçaları zihninde birleştirir — oyuncu envanterinde
  toplamak zorunda değildir; bilmek yeterlidir. Bu, hikâyenin
  sandbox'a verdiği en büyük tavizdir: **bilgi, yükten ağırdır ve
  onu kimse sizden çalamaz, satamazsınız da** (satmak isterseniz
  alıcı Sera'dır ve bölüm M9'un güvenine bakar).
- **Çıkış:** Dört son daveti (§14).

---

## 13. Sandbox özgürlükleri ve hikâyenin tepkileri

Bu, savaşılacak değil yönetilecek bir gerçektir: oyuncu paralı
asker olabilir, savaşlara katılabilir, kervan kurabilir (ileride),
malları serbestçe alıp satabilir, şehirlere küf edebilir, hikâyeyi
büsbütün unutabilir. Hikâye tasarımı bunu engellemez; **kaydeder ve
ücretlendirir:**

| Oyuncu davranışı | Hikâyenin tepkisi | Mekanik karşılık |
|---|---|---|
| Seferi geç teslim et | Veyra Tolin'i anar; söz tutma itibarı düşük artar | [MEVCUT geç kolu +3 itibar] |
| Yükü sat | Alıcı hikâyeye girer; ikinci turda hesabı sorulur | [MEVCUT `replace_lost_cargo`] |
| Yükü düşür / yolda bırak | Kervanı savunmasız kalır; Joren bunu raporuna yazar | kervan seferi riski |
| Mührü kır (şehirde) | Veyra bunu bilir, söylemez; finalde koz olarak kullanır | `veyra_trust` düşer |
| Mührü kır (yolda) | Sera bunu duyar; kapı açılır | `sera_trust` yükselir |
| Rotayı hiç koşma | Halka açık kalır; Veyra hatırlatır; fiyatlar Aren'in yokluğuna göre kayar | defter satırı + küçük fiyat etkisi |
| Kervanı hep yolla | Joren Aren'den çok şeyi üstlenir; Aren "masa tüccarı" olur; hikâye Veyra'nın ağzından bunu öder: "Yol adamı değil, hesap adamı oldun" | kervan raporları |
| Şehirden şehre savaşarak git | Aren'e "kılıçlı koşucu" denilmeye başlanır; alıcılar mührü önce kontrol eder | lonca dışı itibar dili |
| Hikâyeyi tamamen unut | Dünya kendi saatinde ilerler; üç şehir sessizce birbirine borç yazmaya devam eder; Aren farkında olmadan sistemi besler | serbest mod; hikâye kapanışları oyuncusuz da "çalışır" ama Tolin lekeli kalır |

**Kural:** Hikâye asla oyuncuyu aptal yerine koymaz. Bilgi, HUD ve
deftere **kalıcı** yazılır; oyuncu kaçırdığı cümleyi defterden
okuyabilir. Hikâye kaçıran oyuncu cezalandırılmaz; yalnız daha az
anlamla oynar. Bu, modun dürüstlüğüdür.

---

## 14. Sonlar

Dört son; hepsi aynı soruya farklı cevap: **Defteri kim tutacak?**
Sonlar birbirini dışlar; seçim, §12 ve §13'teki davranışların
birikimine bağlıdır ve oyuncuya **sayılarla değil hikâyeyle**
bildirilir (Veyra'nın, Sera'nın ve alıcıların son tur tepkileri).

### S-A: Sürdür — "Yeni Defterdar"
- **Tetik:** M10'da Veyra'nın teklifini kabul + hiçbir parçayı
  satmama + mühür kırma sayısının düşük olması.
- **Final sahnesi (SC-12a):** Praven lonca masası; Aren masanın
  arkasında. Veyra çekilir. Yeni koşucu çocuklara halka anlatılır.
- **Dünya sonucu:** Barış sürer. Lonca menüleri kalır; kervan
  sistemi Aren'in adıyla büyür (kervan sayısı artar — ileride
  çoklu kervan); fiyat dalgalanması aynen sürer. Tolin'in adı
  defterde lekeli kalır ve Aren her yeni koşucuya *"geç kalma"*
  demekten kendini alamaz. En karanlık değil, en **istikrarlı**
  sondur; oyuncu bunu seçtiğini bilir.
- **Rütbe karşılığı:** "Kalradya'nın Tacı" [MEVCUT rank adı] artık
  tehdit değil unvandır.

### S-B: İfşa et — "Üç Şehir Aynı Gün"
- **Tetik:** Üç parçanın bilgisi birleştiğinde (M12) ifşa kararı
  + Veyra'nın teklifini reddetme + itibar ≥ 75.
- **Final sahnesi (SC-12b):** Üç şehirde aynı gün mektup ilan edilir.
  Praven pazarında Aren kalabalığın kenarındadır. Okunan metin
  Aren'in sesi değil, üç alıcının (Miren, Kael, Veyra) kendi
  şehirlerinde okumasıyla yapılır — çünkü herkes kendi parçasını
  kendi sesiyle okur (kimin suçlu olduğunu şehirler birbirine
  gösterir; Aren tetikçidir, cellat değil).
- **Dünya sonucu:** Tolin temize çıkar; ailesine tazminat/özür
  hattı açılır (Sera Aren'e teşekkürlerde bulunmaz, yalnız elini
  sıkar — bu, iki karakter için de en büyük yakınlıktır).
  Gümrük paniği üç şehirde fiyatları bir süre sarsar (büyük
  dalgalanma dönemi), sonra serbest ticaret düzeni kurulur:
  lonca mühürleri kalkar, şehir fiyat farkları seyrelir,
  kervanlar mühürsüz gider. Aren en zengin değil, en **özgür**
  koşucudur; borcu silinmiştir.

### S-C: Sat — "Mürekkep Zenginliği"
- **Tetik:** Parçaları Sera'ya (ya da onun alıcısına) okutma/satma
  kararı; Veyra'nın teklifini reddetme.
- **Final sahnesi (SC-12c):** Tihr iskelesi gece; sandık el değiştirir;
  Kael uzaktan bakar.
- **Dünya sonucu:** Aren en hızlı zenginleşir. Şehirler parçaları
  tek tek öğrenir; hiçbiri bütünü göremez — her şehir kendi
  suçunu gizlemek için Aren'e şantaj/ödeme hattı açar (küçük
  düzenli gelirler, bedeli ömürlük suskunluktur). Tolin'in adı
  yalnız Sera'nın fısıltısında temize çıkar, defterde lekeli
  kalır. Aren'in adı defterde artık "koşucu" değil, **satıcı**dır.
- **Mekanik:** Sermayeye büyük tek seferlik giriş; lonca itibarı
  kalıcı düşer (rank geriler); kervanlar serbest ama lonca
  koruması kalkar (haydut riski artar).

### S-D: Yak — "Boş Defter"
- **Tetik:** M12'de üç parçayı da (ya da taşıdığı parçayı) yakma
  kararı; Veyra'nın teklifini ne kabul ne reddetme — kaçınma.
- **Final sahnesi (SC-12d):** Praven arka sokağı gece; Aren fıçı ve
  kâğıtları yakan ateşe bakar. Sabah kimse bilmez.
- **Dünya sonucu:** Hiçbir şey değişmez. Lonca sürer, Aren borcunu
  ödeyerek sıradan bir tüccar olur — **en insani son**, çünkü
  Aren yalnız kendini kurtarır. Tolin lekeli kalır; Aren bunu
  bilir, hep bilecek. Defterin son sayfası boş kalır; oyuncu
  oynamaya devam ettikçe o sayfa boş kalır. Hikâye bunu
  **trajedi** olarak yazmaz; "bir adam, bir gece, bir ateş" diye
  yazar.

### Serbest epilog (bütün sonlar ortak)
Hangi son seçilirse seçilsin oyun sürer: ticaret, kervanlar,
fiyatlar ve şehirler yeni durumlarıyla yaşamaya devam eder.
Aren'in rütbe adı (Yeni Başlayan → Kalradya'nın Tacı) sonun
aydınlattığı son cümleye dönüşür: tacın sahibi, defteri kimin
tuttuğunu bilen kişidir.

---

## 15. Uygulama planı (UW tarafı) ve değişken haritası

**İlke:** Yeni dil yapısı icat edilmez; hikâye, mevcut `features/`
deseninin üstünde yeni bir modül olarak yazılır (Perspektif
Anayasası: mekanikler moda özeldir, dile değil).

### 15.1 Mevcut değişkenler ve hikâye karşılıkları

| Değişken [MEVCUT] | Hikâye anlamı |
|---|---|
| `merchant_step`, `merchant_cycles` | Halka ve perde sayacı (Perde = halka +1) |
| `merchant_active`, `merchant_days`, `merchant_late` | Seferin durumu; "solan mühür" |
| `merchant_reputation`, `merchant_rank()` | Rütbe kapıları (5 / 20 / 45 / 75) |
| `merchant_income`, `merchant_expenses` | Defterin görünür gerçekleri |
| `merchant_deliveries`, `merchant_late_deliveries` | Aren'in sicili (Veyra'nın dili) |
| `merchant_caravan_trips` | Joren'in raporlarının kaynağı |
| `merchant_day_count`, `price_drift()` | Fiyat iklimi; hikâye ipucu günü bunun üstüne bina edilmez (21 günlük döngü — bkz. §16) |
| `merchant_status`, `merchant_route_line` | Hikâye cümlelerinin kalıcı adresleri |

### 15.2 Önerilen yeni değişkenler **[TASARIM]**

Aynı `var` diliyle, `features/story.uw` içinde:

```uw
var story_chapter = 0          // 0 prolog, 1-3 halkalar
var seal_broken_any = 0        // Aren hic muhrü kirdi mi?
var seal_broken_in_town = 0    // sehirde kirildi mi? (veya)
var seal_broken_on_road = 0    // yolda kirildi mi?
var frag_knows_suno = 0        // parca 1 bilgisi
var frag_knows_tihr = 0        // parca 2 bilgisi
var frag_knows_praven = 0      // parca 3 bilgisi
var frag_held = 0              // elinde kâğıt var mi? (0/1/2/4 bitmask)
var sera_trust = 0             // 0-100, davranistan beslenir
var veyra_trust = 0            // 0-100
var tolin_memory = 0           // 0-2 (SC-07 ve final sorusu)
var sandik_decision = 0        // 0 yok, 1 aldi, 2 iade
var ending_id = 0              // 0 yok, 1 surdur, 2 ifsa, 3 sat, 4 yak
var story_day_count = 0        // hikâye takvimi (fiyat formülünden bağımsız)
```

Mühür kırma seçeneği mevcut lonca defteri menüsüne eklenir
(`merchant_ledger` içine yeni bir `option`, yük taşırken görünür);
konum ayrımı `global.current_town` ile yapılır **[MEVCUT desen]**.
Görev kapıları `every 1 day` tick'inde ve teslimat anında kontrol
edilir **[MEVCUT desen]**.

### 15.3 Uygulama adımları (sıralı)

1. **Adım H1:** Prolog kartları + açılış sokak genişletmesi (SC-01/02);
   defterdeki borç satırı. *Test: yeni oyunda akış.*
2. **Adım H2:** Birinci halka alıcı tepkileri (SC-03/04/05);
   geç teslimat Veyra cümlesi (M6).
3. **Adım H3:** Mührü kır seçeneği + parça metinleri (SC-11, §17).
4. **Adım H4:** İkinci halka varyasyonları + Sera SC-08 + Joren
   rapor varyasyonları (SC-06).
5. **Adım H5:** Köprü anısı (SC-07) + `tolin_memory`.
6. **Adım H6:** Veyra görüşmesi (SC-09 / M10) + boş sandık (SC-10 / M11).
7. **Adım H7:** Dört final (SC-12) + epilog dünya durumları.
8. **Adım H8:** Serbest oyun tepkileri tablosunun (§13) rutin
   kontrolleri: kaç halka, kaç geç, kaç mühür kırma.

Her adım: derleme + mevcut testler yeşil; hikâye adımları oyunda
**sahibi denemesi (CHECKUP)** ile doğrulanır. Derleme yeşili,
hikâyenin çalıştığı anlamına gelmez — karakterlerin yerinde durması,
diyalogların akması, menülerin görünmesi oyunda görülür.

---

## 16. Dürüst sınırlar: motor ne yapamaz?

Bu belge hiçbir yerde yapılamayacak şeyi yapılmış gibi yazmaz:

| İstek | Gerçek | Belgedeki çözüm |
|---|---|---|
| Film gibi kesme kamera, zoom, yavaş çekim | Warband'da kamera oyuncunundur; kesme yoktur | §7 tiyatro dili: sahne tablosu + kart + harita tablosu |
| NPC'lerin duygulu animasyonu, konuşurken hareket | NPC'ler durur; konuşma diyalog penceresindedir | Konum ve metin duyguyu taşır; jest, sahne kurulumuyla (Kael'in ayağa kalkması gibi) verilir |
| Sera'yı oyuncunun peşinden koşturan sahneler | NPC'ler sahneye ışınlanamaz; ancak sahne yüklenirken yerleştirilir | Sera eşikte durur; oyuncu yaklaşır. "Kapı" motifi bu sınırdan doğmuştur |
| Üç parça metninin üç şehrin lordlarına okutulması (video) | Diyalog penceresi ve kart metni vardır; video yoktur | Her şehir kendi parçasını kendi kart/diyalog kanalıyla okur (SC-12b) |
| Fiyat dalgalanmasının "o gün" ipucu vermesi | Mevcut formül 21 günlük döngüdedir (`(day*37)%21-10`) [MEVCUT]; tek güne bağlanamaz | Hikâye takvimi ayrı sayaçla (`story_day_count`) tutulur; fiyat iklimi atmosfer olarak kalır |
| Aren'in geçmişini flashback filmiyle göstermek | Flashback, kart metni ve harita tablosuyla anlatılır | SC-07 kartı |
| Çoklu kervan / ev-ofis / harita masası | ON_RAPOR'daki uzun dönem hedefler; bugünkü dilim değildir | Bu belge mevcut tek-kervan ve lonca menüsü üstünde durur; sonlar (§14) o hedeflere "sonuç" olarak bağlanır, bugünün işiymiş gibi yazılmaz |
| Ekonomi simülasyonunun şehirlere gerçek savaş çıkarması | Motor bunu taşımaz; fiyatlar formülle hareket eder | İfşa sonunda "paniği" fiyat dalgalanmasıyla temsil ederiz; savaş senaryosu yazmayız |

---

## 17. Ek: Lucan'ın mektubu (üç parça, eksiksiz metin)

Parçalar kısa yazılmıştır; çünkü kâğıt küçük, mühür altı dardır ve
okunabilirlik hikâyenin şartıdır. Brackets içindeki satırlar
**[MEVCUT olmayan, TASARIM]** metin önerisidir; uygulanırken
üzerinden geçilir.

**Parça 1 — Yağ testisinin dibi (Suno'ya giden):**
> *"Ben, Lucan Severin, Praven loncasının defterdarı. Yedi yıl önce,
> üç şehir gümrüğe sarılmak üzereyken, bu mektubu yazdım. Anlaşma
> şudur: Praven Suno'ya, Suno Tihr'e, Tihr Praven'e her yıl üç mühürlü
> sefer gönderecek. Mallar gerçekten gidecek. Borçlar görünmez
> kalacak. Şehirler birbirine borçlu oldukça, hiçbiri kılıç
> çekemeyecek. Bunu üç şehrin lordları da biliyor. Bilmeyen var:
> ulaklar."*

**Parça 2 — Yün balyasının ortası (Tihr'e giden):**
> *"Borçlar nasıl yazıldı: yağın bedeli Suno'nun gümrüğünden,
> yünün bedeli Tihr'in iskelesinden, biranın bedeli Praven'in
> pazarından sessizce eksiltildi. Eksilenler deftere 'yol masrafı'
> diye geçti. Kimseye sorulmadı. Üç şehir de eksileni kendi
> kasasında gördü ve ses çıkarmadı, çünkü çıkarırsa kendi
> eksilttiği de görünecekti. Barış budur: herkesin eli cebinde,
> herkesin gözü başkasının cebinde."*

**Parça 3 — Bira fıçısının tabanı (Praven'e dönen):**
> *"Mührün gecikmesi benim suçumdu. O gece mektubu böldüm, yeni
> mühürler bastım, sabahı ettim. Ulacım Tolin geç kaldı diye
> deftere yaz ben; oysa geç kalan bendim. Adı lekeli kaldı.
> Bu satırla onu temize çıkarıyorum, ama üç şehrin defteri de
> kapanırsa bilin ki kapanan yalnız benim adım değildir.
> — Lucan. Borcu olan koşucunun adı: Aren. Onu bu rotaya yazın;
> ancak koşarak borcunu ödeyebilir. Ya da mührü kırarak."*

Son cümle özellikle önemlidir: Lucan, Aren'e **iki çıkış** bırakır —
koşarak ödemek ya da mührü kırmak. Oyunun dört sonu (§14) bu iki
çıkışın ve suskunluğun varyasyonlarıdır.

---

## 18. Senarist notu (kapanış)

Bu hikâyenin vurucu olmasının tek sebebi var: **oyuncu hikâyeyi
izlemez, deftere yazar.** Her geç teslimat, her satılan yük, her
kırılan mühür, her yollanan kervan Aren'in adının yanına bir satır
düşer ve Veyra, Sera, Miren, Kael, Joren bu satırları okur. Oyuncu
"hikâyeyi kaçırdım" demez; oyuncu kendi defterini okur.

Warband bir sandbox'tur; bu belge onu film setine çevirmez. Bunun
yerine şehrin kapısını, pazarın ortasını, iskelenin ucunu **sahne**
yapar ve karakterleri orada, hak ettikleri yerde durdurur. Kamera
oyuncunundur; bu yüzden en iyi açı, Aren'in nereye baktığıdır.

Hikâye bittiğinde — hangi son seçilirse seçilsin — oyuncu şunu
anlar: bu modda asıl mal, yağ da yün de bira da değildir. Asıl mal,
**kimin sözünün mühürlü olduğudur.** Ve o söz, oyuncunun attığı
imzadır.

---

## Ek A — Zaman çizelgesi (geliştirici özeti)

| Zaman | Olay |
|---|---|
| Yedi yıl önce, kış başı | Gümrük krizi; üç şehir savaş eşiğinde |
| Aynı kış | Lucan halka rotayı kurar; mektubu üç parçaya böler |
| Aynı kış, bir gece | Lucan mektubu böler, mühürleri yeniden basar; Tolin geç kalır |
| Aynı kış | Tolin deftere "geç, güvenilmez" yazılır |
| Birkaç ay sonra | Tolin sınır yolunda ölü bulunur; soruşturma yok |
| Sonraki yıllar | Veyra defterdar olur; sistem sürer; Sera parçaları arar |
| Lucan'ın kayboluşu | Zamanı bilinçli belirsiz bırakılır (senaryo kararı) |
| Oyun başlangıcı | Aren Praven'e döner; 140 dinar avans = koşucu borcu |
| Oyun içi | Halka 1 → 2 → 3; mühür kırma kararı; final |

## Ek B — Bu belgeden üretilecek iş maddeleri (kaba liste)

1. Prolog kartları ve Praven açılış tablosu (SC-01/02).
2. Defterdeki borç satırı ve "Bu borç nedir?" seçeneği (M0).
3. Alıcı sahneleri varyasyonları: Miren / Kael / Veyra (SC-03/04/05),
   halka sayacına bağlı.
4. Geç teslimatın Tolin anması (M6) ve rütbe kapılarının (§15.1)
   sahne tetikleri.
5. Mührü kır seçeneği ve parça metinleri (§17, SC-11).
6. Joren rapor varyasyonları ve boş sandık zinciri (SC-06/10, M11).
7. Sera tanışması ve güven sistemi (SC-08, M9).
8. Köprü anısı ve `tolin_memory` (SC-07).
9. Veyra görüşmesi ve teklif sahnesi (SC-09, M10).
10. Dört final ve epilog dünya durumları (§14, SC-12).
11. Serbest oyun tepki tablosunun rutine bağlanması (§13).

*Kod işi değildir; hikâye tasarımıdır. Uygulama, `features/story.uw`
olarak ve mevcut desenle ayrıca yapılır; her adım sahibi
denemesi (CHECKUP) olmadan "bitti" sayılmaz.*
