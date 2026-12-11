# SAL-D07 — J0 deney kartı: mesh yükleme sırası ve adlandırma (2026-12-10, taban `6db0324`)

## Hüküm: kart hazır, deney koşulmadı

Bu şerit yalnız sahibinin oyun partisi için deney **hazırlığıdır** (plan §7, SAL-D07;
`docs/bilgi/v1-yuzde50-saldiri-plani.md:142`). Prob ve test dosyaları bu şeritte
**yazılmadı** — aşağıda entegratörün CHECKUP'a birleştireceği sahip kartı ve
önündeki hazırlık şartnamesi var. Hiçbir madde oyunda denenmiş sayılmaz; sonuç
gelince hüküm `docs/KNOWLEDGE.md`'ye `[DENEY]` olarak işlenir.

## Kanıt incelemesi (bu şeritte arandı)

| Kaynak | Bulgu | Etiket |
|---|---|---|
| `docs/ROADMAP.md:914-915` (J0/J-D1) | İstenen deney: "elle `.brf` + `.dds` + `module.ini` `[resources]` ile Warband'ın Native'e eklenen bir mesh/doku/ses'i yükleme sırası ve adlandırma kuralı (kit klasörüne yazılmaz; staging'de)". Risk satırları `:941-942`: eşya kimliği `.brf` sırasına bağlı olabilir; kit `module_meshes`'in `.brf` adlarını sabit sırayla ister → `mesh` kimliği "listeye sona eklenir" olabilir. | [TASARIM] |
| Yerel Native `module.ini` (salt okuma, bu şeritte ölçüldü) | Bölüm başlığı **yok**: dosya düz anahtar satırlarından oluşur; `[resources]` bölümü bulunmadı. ROADMAP'teki "`[resources]`" ifadesi gerçek biçim değildir. Aktif `load_resource = …` satırı **214** adet (ilk `test`, son `ccoop_extra_ui_meshes`); `load_mod_resource` aktif satırı **0** (yalnız satır 111'deki yorumda geçer: "You can also use load_mod_resource … from module directory"). `use_case_insensitive_mesh_searches = 0` (satır 7), `scan_module_textures = 1` / `scan_module_sounds = 0` (satır 104-105). | [yerel okuma] |
| Yerel kurulum klasörleri (salt okuma) | `CommonRes/` altında 219 `.brf`; Native `Resource/` ve `Textures/` klasörlerinde yalnız `Readme.txt`. Yani Native'in 214 satırı oyun kökündeki ortak kaynaklara işaret eder; modun **kendi** `.brf`'ini hangi satır türünün bulacağı doğrulanmadı — J0'ın sorusu tam budur. | [yerel okuma] |
| UW ile derlenmiş modlar (salt okuma) | `Modules/alex/module.ini`, Native ile **bayt bayt aynı** (10.933 bayt); `load_mod_resource` satırı yok. Derleyici bugün kendi `.brf`'ini kaydeden satır üretmiyor. | [yerel okuma] |
| `crates/uw_cli/src/assets.rs` + `build_project.rs:151` | Varlık taraması ve `assets/` kopyalama var (J-lite); kopya hedefi `<out>/assets` — `Resource/`'e yerleştirme ve ini satırı üretimi (J6) yok. J0 bu yüzden hazır UW derlemesine **bağlanamaz**; elle hazırlanmış staging paketleriyle koşulur. | [KOD] |
| `docs/CHECKUP.md:192-197` (BRF görsel kontrolü) | Mevcut kart Studio görüntüleyicisindeki mesh/doku görünümü ve `1−v` doku yönünü sorar. **Farklı soru**: bu kart oyun motorunun yükleme sırası/adlandırmasını sorar. Birleştirilirken ikisi ayrı başlık kalır. | [KART] |
| `docs/KNOWLEDGE.md`, `docs/CHECKUP.md` — `load_resource\|load_mod_resource\|use_case_insensitive\|J-D1` araması | Yükleme sırası/adlandırma için `[DENEY]` kaydı ve koşulmuş Sonuç satırı **yok**. | yokluk |

## Tasarım ilkesi: her soru tek bakış

- Her madde oyunda **≤2 dakika**: hazır paketi seç → yeni oyun → `I` envanter →
  tek eşyanın modeline bak. Karakter yaratma ekranı yok (prob `start_probe`
  tabanlı kurulur; yaratmasız başlangıç oyunda kanıtlı, `docs/BILGI_DIZINI.md:55`).
- Paketler arası fark **yalnız** klasör değişimi: mod klasörünün tamamı
  hazır paketle değiştirilir (kopyala-yapıştır). Sahibi `.ini` ya da `.brf`
  **düzenlemez**, kayıt dosyasına dokunmaz.
- Her pakette `.txt` kayıtları ve eşyalar **aynı**; değişen tek şey belirtilen
  satır/dosya. Böylece "hangi renk/şekil göründü" tek nedene bağlanır.
- Renk tek başına ayırt edici değil: şekil de farklı (kırmızı = uzun ince,
  mavi = kısa kalın). Gözlem "hangi renk" değil "hangi model" olarak yazılır.
- Oyun bir pakette çökerse sahibi aynı paketi üç kez denemez: paketin adını ve
  son görünen ekranı Sonuç satırına yazar; `uw log` okuması entegratöründür.

## Hazırlık şartnamesi (entegratör, parti öncesi; bu şeritte yapılmadı)

Prob: `examples/probes/mesh_probe` (yeni şerit; `start_probe` tabanlı, başlangıçta
5 test eşyasını envantere veren tek dosyalık prob). Eşya → mesh adı eşlemesi:

| Eşya adı | Mesh adı (kayıtta) | BRF içi gerçek ad / fark |
|---|---|---|
| Deneme A | `q1_kilic` | aynı, kırmızı uzun |
| Deneme B | `deneme_kilic` | iki dosyada da bu ad: `a_mavi.brf`'de mavi kısa, `z_kirmizi.brf`'de kırmızı uzun |
| Deneme C | `tek_kilic` | tek dosyada iki kayıt, ikisi de bu ad: önce kırmızı uzun, sonra mavi kısa |
| Deneme D | `harf_kilic` | BRF içi ad `Harf_KILIC` (harfler farklı) |
| Deneme E | `doku_kilic` | malzemesi `Deneme_DOKU` dokusunu ister |

Paketler (hepsi `Modules/mesh_probe/` klasörünün tamamı; fark yalnız listedeki):

| Paket | Fark | Hangi madde |
|---|---|---|
| P1 | `load_mod_resource = deneme_a` satırı; `Resource/deneme_a.brf` | 1a |
| P2 | P1 ile aynı dosyalar; satır `load_resource = deneme_a` | 1b |
| P3 | P1 dosyaları; satır **yok** | 2 |
| P4a | İki dosya da `load_mod_resource` ile, önce `a_mavi`, sonra `z_kirmizi` | 3a, 7 |
| P4b | P4a ile aynı dosyalar; satır sırası ters (`z_kirmizi` önce) | 3b |
| P5 | Tek `Resource/tek.brf`, içinde aynı adlı iki kayıt | 4 |
| P6 | `Harf_KILIC` adlı mesh; ini'de `use_case_insensitive_mesh_searches = 0` | 5a |
| P7 | P6 ile aynı; değer `1` | 5b |
| P8 | `Deneme_DOKU` doku adı; `Textures/deneme_doku.dds` (kırmızı düz) var | 6a |
| P9 | P8 ile aynı; `.dds` dosyası **yok** | 6b |

Dosya adları bilinçli seçildi: `a_mavi` < `z_kirmizi` (alfabetik). Madde 3'te
renk sırayla **değişirse** sıra ini satırlarından gelir; değişmeyip hep mavi
çıkarsa alfabetik/ilki-dosya kuralı, hep kırmızı çıkarsa son-dosya kuralı
adaydır. Ayrım tablosu aşağıda.

## Sahip kartı — entegratör CHECKUP'a burayı birleştirir (2026-12-10, oyunda henüz denenmedi)

### J0 — Mesh yükleme sırası ve adlandırma: hangi model görünüyor

**Ne değişti:** Kendi yaptığımız küçük test modellerinin oyun tarafından hangi
sırayla ve hangi adla yüklendiği doğrulanacak. Her denemede hazır paket klasörü
seçilir; oyunda yeni oyun açıp `I` ile envantere bakılır, ilgili eşyanın modeli
(renk + şekil) sorulur. Eşyalar: **Deneme A** (kırmızı uzun kılıç), **Deneme B**
(pakete göre kırmızı uzun ya da mavi kısa), **Deneme C**, **Deneme D**,
**Deneme E**. Paket değişimi oyun kapalıyken klasör kopyalamaktır; dosya
düzenlemesi gerekmez. Oyun çökerse paketin adını ve son gördüğün ekranı yaz,
başka pakete geç.

1. **Hangi satır gerekli:** (a) P1 paketinde Deneme A'nın modeli görünüyor mu?
   (b) P2 paketinde de görünüyor mu? Sonuç:
2. **Satır hiç yoksa:** P3 paketinde Deneme A görünüyor mu? Sonuç:
3. **Aynı ad iki dosyada:** (a) P4a paketinde Deneme B hangi model (kırmızı uzun
   mu, mavi kısa mı)? (b) P4b paketinde hangi model? Sonuç:
4. **Aynı ad tek dosyada iki kez:** P5 paketinde Deneme C hangi model? Sonuç:
5. **Harf büyüklüğü:** (a) P6 paketinde Deneme D görünüyor mu? (b) P7 paketinde
   görünüyor mu? Sonuç:
6. **Doku adı:** (a) P8 paketinde Deneme E kırmızı kaplı mı görünüyor?
   (b) P9 paketinde modeli yine görünüyor mu, rengi ne? Sonuç:
7. **Kaydet/yükle:** P4a paketinde oyunu kaydet. Paketi P4b ile değiştir,
   kaydı yükle. (a) Deneme B'nin modeli aynı kaldı mı? (b) Oyun sorunsuz
   açıldı mı? Sonuç:

**Beklenen:** 1 ve 2, hangi satırın gerekli olduğunu; 3 ve 4, aynı adlı modelin
nereden geldiğini gösterir. Model hiç görünmüyorsa "görünmüyor" yazmak da
cevaptır. Hiçbir satır çıkmazsa ya da oyun açılışta durursa paketin adını yaz.

- **Sonuç:**

## Yorum tablosu (entegratör; sonuç gelince [DENEY] hükmüne çevrilir)

| Madde | Gözlem | Hüküm ve sonucu |
|---|---|---|
| 1a görünür, 1b görünmez | `load_mod_resource` mod klasörünü bulur, `load_resource` bulmaz | J6 ini'ye `load_mod_resource` yazar; `load_resource` kullanılmaz |
| 1a ve 1b görünür | İki satır türü de mod dosyasını buluyor | J6 yine `load_mod_resource` yazar (ortak kaynak çakışması riski yok); 1b bulunması ayrıca belgelenir |
| 1a görünmez | Mod satırı tek başına yetmiyor (doku/diğer kayıt eksik olabilir) | Deney durur; önce P1 paketi düzeltilir, sıfırdan başlanır |
| 2 görünür | `.brf` klasörde durması yetiyor, satır gerekmiyor | J1 satır üretimi şart değil; yine de aynı sonuç için satır yazılması güvenli yedek |
| 2 görünmez | Satır zorunlu | J1 her `.brf` için satır üretmek zorunda; satırsız dosya uyarısı J1 kuralı olur |
| 3a mavi, 3b kırmızı | İlk satır kazanır | Sıra = ini satır sırası; `assets.lock` sıra bilgisini korur |
| 3a kırmızı, 3b mavi | Son satır kazanır | Sonraki dosya ezer; mod, Native modelini aynı adla **ezebilir** (özellik olarak belgelenir) |
| 3'te renk değişmez | Sıra satırdan gelmiyor (alfabetik dosya adı ya da motor içi kayıt kuralı) | İkinci tur: dosya adları ters çevrilir (K6); o zamana dek sıra iddiası kurulmaz |
| 4 kırmızı / mavi | Tek dosya içindeki tekrar, ilk/son kayıt kuralı | `brf_names` çakışmayı derleme hatası yapar (J1 kuralı); hangi kayıt kazanırsa o belgelenir |
| 5a görünmez, 5b görünür | Adlar harf duyarlı; bayrak `1` duyarsız yapıyor | J1 küçük harf zorlaması **gerekli** (ya da ini bayrağı `1` yazılır — karar entegratörde) |
| 5a görünür | Bayrak `0` iken bile harf farkı tolere ediliyor | Küçük harf kuralı yine J1'de kalır (ucuz güvence), ama "harf kırar" iddiası kurulmaz |
| 6a kırmızı kaplı, 6b model var renksiz | Doku adı harf duyarsız eşleşti; doku yokluğu mesh'i gizlemiyor | J1/J2: eksik `.dds` hata değil uyarı; mesh ve doku adları ayrı doğrulanır |
| 6a kaplanmamış | Doku adı harf duyarlı ya da `Textures/` taraması bu adı bulmadı | Doku adı bire bir yazılmalı; [DENEY] ile dosyalanır |
| 7 model değişti | Yükleme sırası kayıtta saklanan eşya/mesh bağını oynatıyor | **Kayıt uyumu riski**: `assets.lock` sırası kilitler, paket sırası değişirse eski kayıt uyarısı şart (ROADMAP `:941`) |
| 7 oyun açılmadı | Aynı ad çakışması yüklemede çökertiyor | Veri kaybı sınıfı: bu madde ilerlenmez, `uw log` ile kök neden aranır |

## Açık maddeler (K)

- **K1 — Prob ve paketler yok:** `mesh_probe` ve P1–P9 paketleri yazılmadı.
  Hazırlık, `assets.rs` testlerindeki kendi BRF yazıcısı kalıbıyla yapılmalı
  (`crates/uw_cli/src/assets.rs:330-406`); fixture'lar küçük ve kendi üretimimiz
  olur, TaleWorlds dosyası kopyalanmaz (ROADMAP `:943`). Tuşlar (`I`) prob yazılınca
  kesinleşecek; maddeler amaçlanan tasarıma göre (CHECKUP parti-prob emsali,
  `docs/CHECKUP.md:199-201`).
- **K2 — Dosya adı harf büyüklüğü denenemez:** Windows dosya sistemi harfe
  duyarsız; `Deneme_A.brf` ile `deneme_a.brf` aynı dosyadır. Madde 5 yalnız
  **iç ad** büyüklüğünü ve ini bayrağını sorar; dosya adı kuralı J1'de küçük
  harf olarak sabitlenir, oyun kanıtı aranmaz.
- **K3 — Ses/müzik kapsam dışı:** ROADMAP J0 metni "mesh/doku/ses" der, bu kart
  yalnız mesh/doku sorar. Ses yükleme sırası aynı ≤2 dk kalıbına girmez (ayrı
  ekran/ses kanalı gerekir) ve J-2 sınavı (kendi müziğin, ROADMAP `:934`) ile
  birlikte ayrıca kartlanır. Yerel ini'de `scan_module_sounds = 0` olduğu notu
  yeterli kanıt değildir [İDDİA olarak kalır].
- **K4 — Doku yönü tekrar sorulmaz:** `1−v` doku yönü mevcut BRF görsel kartında
  (`docs/CHECKUP.md:192-197`); bu kartta yalnız doku **adının bulunması** sorulur.
  İki kart birleştirilirken dedupe yapılmaz.
- **K5 — Ortak klasöre çakışma denenmez:** Aynı adlı dokunun module
  `Textures/` ile oyun kökü `Textures/` arasındaki önceliği, kök dosyayı
  **ezerek** denenemez (veri kaybı riski). Oyun kökü önceliği sorusu bu
  turun dışında; gerekirse ikinci turda kopya oyun klasörüyle denenir.
- **K6 — Madde 3 belirsiz çıkarsa ikinci tur:** Dosya adları
  (`z_kirmizi`/`a_mavi` yer değişir) ve aynı `.brf`'in ini'de iki kez
  listelenmesi ancak 3. maddenin renk değiştirmemesi hâlinde koşulur;
  ilk turda istenmez.
- **K7 — Entegratör işi:** sahip kartının `docs/CHECKUP.md`'ye birleştirilmesi,
  bu dosyanın `docs/HARITA.md` satırı ve sonuç gelince `[DENEY]` kaydı
  (`docs/KNOWLEDGE.md`) + `assets.lock` sıra kuralının `slots.lock` kalıbıyla
  testi (SAL-D01 alanı). Bu şerit yalnız bu dosyayı yazdı; kod ve commit yok.

## Kapanış koşulu

P1 paketi Deneme A'yı görünür kılmadan 2. maddeye geçilmez (önce kontrol
sağlanacak). 1–6 maddeleri tamamlanıp 7. madde de yazılınca J0 deneyinin
hükümleri `[DENEY]` olarak dosyalanır ve J1/J6, yorum tablosundaki satırlara
göre yazılır; sonuçlar CHECKUP'tan silinir (`docs/BILGI_DIZINI.md:49`).
