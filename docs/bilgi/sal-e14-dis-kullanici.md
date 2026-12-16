# SAL-E14 — Dış kullanıcı görevi paketi (N6 prep, 1 saat)

**Durum:** Hazırlık paketi (prep). Bu turda koşum yapılmadı; paket, dışarıdan bir
kullanıcının (ya da LLM'in) **1 saatte** verilecek görevi tek başına yapıp yapamadığını
ölçmek için hazırdır. Taban: `6db0324` (2026-12-10). Plan: `docs/bilgi/v1-yuzde50-saldiri-plani.md`
§8, SAL-E14 (N durağı, hedef kanıt: audit .10 — prep'in kendisi; koşumun sonucu ayrıca sayılır).
Paralel şeritlerin commit'siz çalışma-ağacı işleri bu pakete kanıt sayılmadı (taban ağacı esas).
Ölçü kaynağı: `docs/ROADMAP.md:1088` (N6) + `:1076` (N-K1 sayımları).

Bu dosyanın **§1'i dışarıya aynen verilir**; §2–§7 gözetmenin (görevi veren kişinin) bölümüdür.

---

## 1. Görev metni (dış kullanıcıya verilecek kısım)

> **Süre: 1 saat** (kurulum kapısı geçtikten sonra başlar, §2). Süre dolunca ne
> yazdıysan teslim et; bitmediysen kaldığın yerden de puan alırsın (§3).
>
> UW ile küçük bir mod yazacaksın: oyuncu yeni oyuna karakter yaratma ekranı
> görmeden, doğrudan haritada başlasın; bir köye **değirmen** kurabilsin ve
> değirmen her gün gelir getirsin. Başka hiçbir şey istenmiyor.
>
> Dil rehberi: `docs/guide.md` (İngilizce) ya da `docs/kilavuz/UW_KILAVUZU.md`
> (Türkçe). Örnek modlar: `examples/merchant/` (çalışan çekirdek dili örneği),
> `examples/probes/start_probe/` (karakter yaratmasız başlangıç). Bu örneklerden
> yazım biçimi öğrenebilirsin; hazır kodu aynen kopyalamak serbest ama sonuç
> davranışla ölçülür — kendi modunun adları ve sayıları aşağıdakilerdir.
>
> **Adımlar**
>
> 1. `uw create sinav_modu` ile boş mod iskeletini çıkar; `main.uw` + `features/`
>    altına yaz, `import` ile bağla. Modül sistemi (Module System) bilmen gerekmiyor;
>    motor kelimelerini rehberden ve `uw words` çıktısından bul. Ad uydurma:
>    emin olmadığın adı `uw words` / `uw explain` ile doğrula.
> 2. **Başlangıç:** Yeni oyun karakter yaratma ve yüz editörünü atlar; oyuncu
>    haritada Praven (`party.town_6`) yakınında başlar. Oyuncunun adı **"Deniz"**,
>    parası **600 dinar**, envanterinde **1 adet `item.smoked_fish`** vardır.
> 3. **Değirmen seçeneği:** Köy menüsünde (`menu.village`) yeni bir seçenek çıkar:
>    yazısı **"Değirmen kur (400 dinar)"**. Seçenek yalnız şu üç koşul birlikteyken
>    görünür: bir köyde bulunuyorsun, o köyde değirmen yok, paran ≥ 400.
>    Seçince: para 400 azalır, değirmen o köyde **kalıcı** işaretlenir
>    (kaydet-yükle sonrası da durur), ekrana değirmenin kurulduğunu yazan bir mesaj çıkar.
> 4. **Günlük gelir:** Her gün, kurulmuş her değirmen için oyuncuya **35 dinar**
>    ödenir ve ekrana kaç değirmen için kaç dinar alındığını yazan tek mesaj çıkar.
>    Değirmen yoksa mesaj da ödeme de yoktur.
> 5. **Kaydet-yükle:** Değirmen kurduktan sonra kaydedip yükle; değirmen ve para
>    aynen durmalı, seçenek aynı köyde tekrar görünmemelidir.
>
> **Yasaklar:** Derleyiciye dokunma (Rust kodu, `crates/`). Oyuncu olmayan
> sistemler kurma; kapsam yukarıdaki 4 davranış. Takıldığın her yeri forma yaz (§4):
> ne denediğin, ne hata aldığın, hangi belgeye baktığın. Yardım istemek serbest;
> ne zaman ve ne sorduğun forma işlenir.

## 2. Önkoşullar ve kurulum kapısı (saat işlemez)

Görevin 1 saatlik kısmı **yazma** süresidir. Kurulum kapısı geçmeden saat başlamaz;
kapıda harcanan süre ayrıca kaydedilir ama 1 saate girmez (dürüstlük: ilk derleme
kit indirir — aşağıda).

| # | Kapı | Kanıt | Kaynak |
|---|---|---|---|
| P1 | Windows + Warband **1.174** kurulu | sürüm bilgisi | `README.md:100-102` |
| P2 | `uw` ikilisi çalışıyor; `uw --help` çıktısı saklandı | çıktı dosyası | §7 K2 (sürüm farkı!) |
| P3 | `uw create kapimodu` + `uw check kapimodu` → 0 hata | terminal çıktısı | bu turda prob: şablon `main.uw` 6 satır, check exit 0 (yerel debug ikilisi, `6db0324`) |
| P4 | Şablonun ilk `uw build kapimodu --no-install` derlemesi başarılı (kit + Python 2.7 zinciri hazır) | terminal çıktısı | `README.md:118` (ilk derleme Module System'i TaleWorlds'ten indirir — internet gerekir) |
| P5 | Boş mod oyunda açılıyor (launcher'da mod seçilebilir, yeni oyun haritada başlar) | gözetmen onayı | — |

Kapı geçilince **T0** = gözetmenin "başla" dediği andır ve forma yazılır.
Kaynaktan kurulum (Rust) dış kullanıcıya **önerilmez**; paket ikilisi verilir
(`README.md:100-108` zip yolu). VS Code eklentisi gerekmez.

Dış kullanıcı profili: programlama bilen, Module System bilmeyen biri
(`docs/VISION.md:58` birincil kullanıcı ölçüsü). LLM koşusunda aynı paket verilir;
LLM yalnız `.uw` yazar, derleyiciye dokunmaz, hangi dosyaları okuduğu forma işlenir.

## 3. Başarı ölçütleri

Puan davranışla verilir; kod biçimi puan değildir. Her madde gözlemlenebilir olmalı.

| Seviye | Ölçüt | Kanıt |
|---|---|---|
| **Kısmi — derleme** | `uw check sinav_modu` 0 hata **ve** `uw build sinav_modu` başarılı (kit derlemesi geçti) | terminal çıktısı (exit kodu görünür) |
| **Tam — oyun** | Dört davranışın hepsi oyunda gözlendi: (a) yaratmasız başlangıç Praven yakınında, ad/parası/eşyası doğru; (b) seçenek yalnız koşulları tutarken görünür, kurulum parayı düşürür + mesaj çıkar; (c) ertesi gün +35 × değirmen ve tek mesaj; (d) kaydet-yükle sonrası değirmen/parası kalıcı, seçenek tekrar yok | gözetmenin/kullanıcının Sonuç satırları (CHECKUP biçimi) + ekran görüntüsü varsa ek |
| **Temiz kapanış** | Oyun sonrası `uw log sinav_modu` günlükte betik hatası göstermez | `uw log` çıktısı |

Süreye göre not düşülmez; **hangi seviyeye kaç dakikada ulaşıldığı** kaydedilir
(§4). 1 saat dolduğunda eldeki seviye neyse o yazılır — "bitti" demek yok,
kanıt gösterilir. Ölçü sorunun cevabı: *derlenen sınav sayısı* (ROADMAP N6):
bu paket bir koşuda 0 ya da 1 verir; çoklu koşum için aynı paket tekrar kullanılır.

Dil boşluğu bulunan her madde (bir davranış hiçbiriyle yazılamıyorsa) N2 kuralıyla
sınıflanır: **dilde eksik / araçta eksik / öğretimde eksik / kurulum** — koşum
sonrası `docs/CHECKUP.md`'ye bu sınıfla yazılır (`ROADMAP.md:1084`).

## 4. Süre ve kanıt yakalama (form)

Kullanıcı bu tabloyu doldurur; boşluk = "yapılmadı" demektir, uydurulmaz.

| Alan | Değer |
|---|---|
| Kullanıcı tipi / adı (takma ad yeterli) | |
| İkili kaynağı (`uw --version`, P2 çıktısı) | |
| Kurulum kapısı bitiş saati (T0) | |
| İlk yeşil `uw check` (saat:dk) | |
| İlk başarılı `uw build` (saat:dk) | |
| Oyunda ilk gözlem (saat:dk) | |
| Kaydet-yükle testi bitişi (saat:dk) | |
| **Toplam aktif süre** (molalar düşülerek) | |
| Yazılan `.uw` satır sayısı (`main.uw` + `features/`) | |
| `uw check`/`uw build` hata sayısı (toplam deneme) | |
| `uw why` / `uw tries` / `uw log` / `uw report` çağrı sayısı | |
| Baktığı belgeler (dosya adı başına kaç kez) | |
| Yardım istekleri (saat + soru + cevap özeti) | |

**Takılma günlüğü** (her tıkanmada bir satır):

| Saat | Denediğim | Aldığım hata / gördüğüm (aynen) | Baktığım yer | Sonuç |
|---|---|---|---|---|
| | | | | |

Notlar: `uw report` çıktısı (varsa) ve check/build terminal çıktıları teslimin
parçasıdır — ROADMAP N6 ölçüsü ("takıldığı yer, `uw report` paketleri") bunlardan
okunur. Kişisel yol/kullanıcı adı içeren satırlar teslimden önce karalanır.

## 5. Gözetmen notları

- Koşum sırasında **ipucu yok**; soru sorulursa saat ve soru forma işlenir, cevap
  kısa verilir. Derleyici hatasıysa kullanıcı kendi başına bırakılır (o, ölçünün parçası).
- Görev bitiminde §3 seviyesi kanıtlarıyla işaretlenir; kanıtı olmayan davranış
  "gözlenmedi" yazılır.
- Teslim paketi: `sinav_modu/` klasörü (yalnız `.uw` + `.lock` dosyaları,
  `target/` ve staging hariç), bu form (§4), terminal çıktıları, varsa ekran görüntüsü.
- Sonuç, sınıflamasıyla `docs/CHECKUP.md`'ye işlenir; başlık yüzdesine etkisi
  `docs/bilgi/ilerleme-yuzdesi.md` standardıyla ayrıca yazılır (tarihsiz yüzde yok).

## 6. Bilinen boşluklar — dürüst liste (repo kanıtıyla)

Görev, istenen kolaylıkta **değildir**; aşağıdaki sınırlar görev tasarımında
gözetildi, kullanıcıya gizlenmez:

| # | Boşluk | Kanıt | Göreve etkisi |
|---|---|---|---|
| G1 | Öğretici klasörü yok: `docs/ogretici/` (N4, 8 kavram) tabanda yok, henüz yazılmadı | klasör yok; plan SAL-E11/E12 | Öğretim = `docs/guide.md` + `docs/kilavuz/UW_KILAVUZU.md` + örnek modlar. Görev metni bunu söyler. |
| G2 | Pilot iskelet: `examples/pilot/` (N1) tabanda yok | klasör yok; `ROADMAP.md:1083` | Görev `uw create` şablonundan başlar (probe'da check yeşil). |
| G3 | Paket/`[deps]` çözümü tabanda yok | `crates/uw_cli/src/deps.rs` tabanda yok; SAL-E13 planlı | Tek klasörlü mod; paket paylaşımı görev dışı. |
| G4 | `base: empty` (boş taban) yok | `docs/bilgi/ilerleme-yuzdesi.md` I kredisi 0,000 | Görev Native tabanı üstüne `extend` ile yazılır. |
| G5 | Native'i okunur yazıya dökme zayıf: `uw view` %10,6 (2026-11-29 ölçümü) | `ROADMAP.md:18` | Görevde "Native kaynağını okuyup çevirme" adımı deliberately yok. |
| G6 | Kapsama kısmi: adlandırılan 1038/1060 ama indirilen 689/701 çekirdek kelime, altın (oyunda kanıtlı) hücre 3 | `ROADMAP.md:17` | Görev yalnız rehberde yazılı yapıları kullanır (`extend menu.village`, `when`, `every 1 day`, `var party.*`); rehber dışı deneme puan dışıdır. |
| G7 | `override` metin cevapları oyunda **çalışmadı**; override menü metni kısmen yanlış | `docs/CHECKUP.md:34` (para metni), `:28` (resume metni) | Görev `override` kullanmaz; `extend menu.*` kullanır (merchant'te oyunda çalıştı, `CHECKUP.md:52`). Ücret override'ı rehberde oyunda kanıtlı sayılır (`docs/guide.md:345`) ama görev riski artırmamak için dışarıda bırakıldı (istenirse ek puan maddesi). |
| G8 | `global.current_town.<alan>` doğrudan erişimi "unknown name" verir | `docs/CHECKUP.md:86-89` | Görev metni köy alanını şart koşar ama biçimi serbest bırakır; bilinen işleyiş `fn(v: party)` parametresiyle geçmek (README değirmen örneği bu biçimde). Takılan kullanıcı bunu günlüğe yazar — ölçünün parçası. |
| G9 | Çalışma alanının kapısı tam yeşil değil: bilinen kırmızı `kit_identity` | `docs/meclis/DEVIR.md:10-11` | Dış kullanıcıdan `cargo test` koşması **istenmez**; ölçüt yalnız kendi modunun check/build/log çıktısı. |
| G10 | Sürüm ikilisi ile bu taban (`6db0324`) aynı olmayabilir: `uw report/why/tries` komutlarının varlığı yerel debug ikilisinde doğrulandı, v0.2.0 zip'inde doğrulanmadı | `crates/uw_cli/src/main.rs:172-180` (kaynak); prob çıktısı §2 P3 | Kapı P2 bunu yakalar: komut yoksa formdaki o satırlara "komut yok" yazılır, saat durmaz ama eksik kaydedilir. |
| G11 | `examples/praven_start` eski ön yüzdedir (`mod` sözdizimi) — çekirdek dil örneği değildir | dosya başı `mod praven_start` | Örnek listesine konmadı; çekirdek örnekler: `examples/merchant`, `examples/probes/start_probe`. |
| G12 | `wait`'li akışlarda kaydet-yükle davranışı oyunda hâlâ açık (CHECKUP'ta Sonuç boş maddeler var) | `docs/CHECKUP.md:209-215` (company after'ları) | Görevde `wait` yoktur; kalıcılık `var` alanı + `every` üzerinden ölçülür (merchant'te oyunda çalıştı). |
| G13 | İlk derleme süresi dış makinede ölçülmedi (kit indirir) | `README.md:118` | Bu yüzden süre kapıdan (P4) sonra başlar; kapı süresi forma ayrıca yazılır. |

## 7. K-kalemleri (bu prep'in dışında kalan işler — entegratör/sahibi)

| # | Kalem | Neden / nerede |
|---|---|---|
| K1 | `docs/HARITA.md`'ye bu dosyanın satırı eklenecek | Kural: haritasız belge `docs_map` testini kırar (`docs/HARITA.md:3-5`). Bu şerit yalnız bu dosyayı yazdı; satır entegratörde. |
| K2 | Dışarıya verilecek ikili sürümü sabitlenecek (`uw --version` + `--help` çıktısı pakete eklenecek) | G10'u kapatır; hangi komutların var olduğu koşumdan anlaşılır. |
| K3 | SAL-E11/E12 öğreticileri bitince §1'deki "rehber" listesine `docs/ogretici/` linkleri eklenecek | G1'i kapatır; görev metni güncellemesi gerekir. |
| K4 | Koşum yapılacaksa tarih/saat ve gözetmen atanacak; sonuç `docs/CHECKUP.md`'ye Sonuç satırıyla, ölçü `docs/bilgi/ilerleme-yuzdesi.md` günlüğüne yazılacak | N6'nın "bitti" ölçüsü koşum kanıtıdır (`ROADMAP.md:1093`); bu prep kanıt üretmez. |
| K5 | İstenirse ek puan maddesi: asker ücretini override ile kahramanlara 0 yapmak | Rehberde oyunda kanıtlı (`docs/guide.md:345-351`); G7 kaydı metin kancaları için geçerli, ücret için değil — ama görev süresini uzatır, kararı gözetmen verir. |
