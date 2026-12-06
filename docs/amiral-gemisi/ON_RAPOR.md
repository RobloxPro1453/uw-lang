# Amiral gemisi mod: ön rapor (2026-12-06)

Durum: **ön rapor**. Sahibinin kaba taslağı (2026-12-06) anlamlandırıldı; ayrıntılı tasarım orta-küçük çaplı bir
**mecliste** yapılacak (aşağıda gündem). Bu belge karar değil, meclisin girdisidir. Sahibinin sözleri "Sahibi:" ile.

## 1. Ne bu mod, neden

- **Amaç:** UW'nin gövde gösterisi. Prototip değil, **gerçek bir mod gibi inşa edilmiş**, her santimetrekaresi işlenmiş,
  akıcı ("smooth") ve **güzel arayüzlü** bir mod. Sahibi: "neredeyse başka bir oyun olacak."
- **Kitle:** bütün topluluk (Discord sunucusuna şimdiden meraklılar geliyor). Bu yüzden kurulum, açıklık, kayıt
  güvenliği ve hatasızlık birinci sınıf gereksinimdir.
- **Dil için anlamı:** mod saf UW ile yazılır (`features/*.uw`); derleyiciye moda özel tek kelime eklenmez
  (Perspektif Anayasası). Modu yazarken çıkan her eksik dilin genel bir eksiğidir → ROADMAP'e (sınav güdümlü ilerleme).
- **Eski test modu:** Free Company (`examples/company`) prototip düzeyindedir; amiral gemisinin yerini tutmaz.

## 2. Sahibinin taslağından okunan çekirdek

| Taslak | Anlamı (öneri) |
|---|---|
| Hearts of Iron gibi; harita belki görünmez bile | Oyunun ana ekranı 3B dünya haritası değil, **masa üstündeki Kalradya haritası** (2B sunum): şehirler, kasabalar, köyler tıklanır; bilgi katmanları (fiyat, yol, tehlike, kervanlar) açılır/kapanır. |
| Masaya oturup haritaya bakmak | Oyuncu bir **ev-ofiste** yaşar; odadaki **masaya** oturunca harita masası (sunum) açılır. Dünya "masadan yönetilir". |
| Bahçeli ev, bomboş olmasın, minik detaylar, olaylar | Ev ve bahçe bir görev sahnesi (scene + scene props): yürünebilir, etkileşimli nesneler (posta kutusu, defter, kasa, bahçıvan, ziyaretçiler), zamanla değişen ayrıntılar, küçük **olaylar** (mektup, misafir, hırsız, hasat…). |
| Çok detaylı ticaret, ama karmaşıklık oyuncuya yansımaz | Arkada derin ekonomi (arz/talep, mevsim, savaşın etkisi, yol güvenliği, vergiler); önde sade kararlar: "al, kervana yükle, yolla, sat". Ayrıntı isteyen oyuncu katmanları açar. |
| Euro Truck Simulator gibi kervan kurma, adam atama | **Kervan şirketi:** kervan kurma, araç/yük hayvanı, kervanbaşı ve muhafız işe alma (yetenek, maaş, sadakat), rota planlama, sigorta/risk. |
| HoI4 gibi ticarette bir şeyler yapma | **Strateji katmanı:** sözleşmeler, tekel denemeleri, depo/şube açma, lonca ve lordlarla ilişki, fiyat savaşları, pazar istihbaratı. |
| Arayüz çok önemli, prototip olmamalı | Tutarlı görsel dil (masa, kâğıt, mürekkep, mühür), animasyonlu geçişler, okunaklı yazı, ses; tüm ekranlar aynı bileşen kitaplığından (UW `std/ui` genişler). |

Not: oyunlar ilham olarak anılıyor; mod onların adını, görselini, içeriğini kopyalamaz, kendi özgün tasarımıdır.

## 3. Oynanış döngüsü (taslak, meclis netleştirir)

1. Sabah evde uyan: posta, haberler (fiyat söylentileri, yol baskınları, lord savaşları).
2. Masaya otur → harita masası: pazarlara bak, fırsat bul, kervan planla, adam ata.
3. Kervanlar zamanla yol alır (harita masasında ilerler); olaylar gelir (baskın, bozulan mal, fırsat) → masadan karar.
4. Kâr → evi/bahçeyi/ofisi geliştir, şube aç, itibar kazan; büyüdükçe yeni sistemler açılır.
5. İsteyen oyuncu kervana kendisi katılabilir (3B dünyaya çıkış) — meclis kararı: zorunlu mu, seçenek mi, hiç mi?

## 4. UW ile yapılabilirlik (bugünkü durum, 2026-12-06)

| İhtiyaç | UW'de bugün | Eksik / risk |
|---|---|---|
| Haritayı gizleyip masa ekranını ana ekran yapmak | `override script.*`, `on game.*` (55 kanca), kendi `screen`; yaratmasız başlangıç kanıtlı | Haritadan tamamen kaçınmak (`change_screen_*` akışı, Esc/duraklatma) deneyle kanıtlanmalı |
| Tıklanır Kalradya haritası (sunum) | `screen`, `ui.button/text/…`, `std/ui`, olaylar | Harita görseli (mesh/doku), çok sayıda tıklanır işaret, kaydırma/yakınlaştırma; varlık (asset) hattı (ROADMAP J) |
| Ev + bahçe sahnesi, etkileşimli nesneler | `on scene_prop.*`, `mission` olayları, `new` kayıtlar | Yeni sahne/sahne nesnesi yaratma ve yerleştirme (ROADMAP J/I), görev şablonu |
| Derin ekonomi, kervanlar, personel | `class`, listeler, `every`/`after`, `wait`/`start` akışları, kalıcı değişkenler | Büyük veri hacmi (slot/uwstore), performans; kayıt uyumu (`migrate`) |
| Native ekonomisini okumak/etkilemek | 25 yeni kit okuyucusu, `override` (betik), kanca cevapları (fiyat çarpanları) | `override` menü/diyalog/kayıt (E11), krallık/şehir aralığı (E12) |
| Güzel, akıcı arayüz | Temel overlay işlemleri | Animasyon/geçiş yardımcıları, bileşen kitaplığı (std), yazı tipi/doku; asıl yük burada |

Sonuç: mod, **E → J (varlıklar) → K (std kitaplık)** duraklarını doğal olarak zorlar. Bu iyi: amiral gemisi yol haritasının
sınavı olur ("sınav güdümlü büyük adımlar").

## 5. Meclis gündemi (orta-küçük meclis, sonra)

1. **Çekirdek fantezi ve kapsam:** oyuncu kim (tüccar ailesi? şirket kurucusu?), 3B dünyaya çıkış var mı, savaş var mı?
2. **Ekonomi modeli:** mallar, fiyat oluşumu (Native ile ilişki: Native'in ticaret sistemi üstüne mi, yerine mi?), olaylar.
3. **Kervan sistemi:** kurma, personel (yetenek/maaş/sadakat), rota, risk, sigorta; haritada gösterim.
4. **Strateji katmanı:** sözleşmeler, şubeler, lonca/lord ilişkileri, rakip tüccarlar (yapay zekâ).
5. **Ev, bahçe, ofis:** sahne listesi, etkileşimli nesneler, olay havuzu, gelişim (ev büyür).
6. **Arayüz dili:** görsel kimlik, bileşen kitaplığı, ekran listesi, akıcılık ölçütleri (açılış süresi, tıklama gecikmesi).
7. **Teknik plan:** hangi UW eksikleri önce kapanır (E11, J, K), dikey dilim (ilk oynanabilir 30 dakika), kayıt uyumu, test planı (oyun denemeleri + otomatik).
8. **Topluluk:** sürüm takvimi, geri bildirim (Discord), belgeler, kurulum.
Koltuklar (öneri): tasarımcı (oynanış), ekonomi, arayüz/görsel, teknik (UW/motor), kırmızı takım (sıkıcılık, karmaşıklık, performans), sahibi (son söz).

## 6. Kalite çıtası (sahibinin isteği, ölçülebilir hâle getirilecek)

- Prototip görünümü yok: her ekran tasarlanmış, boş/yarım ekran yok.
- Akıcılık: menü/ekran geçişi takılmasız; harita masası açılışı hızlı (meclis eşik koyar).
- Hata yok: kayıt-yükle her sistemde güvenli; bilinen hata listesiyle yayın yok.
- Her parça oyunda denenmiş (CHECKUP döngüsü) ve topluluk için belgelenmiş.

## 7. v1 "bitti" ölçütü (sahibi, 2026-12-06)

"Module System ile yapılabilecek her şeyi yapabilmek": **şimdiye kadar yapılmış bütün modları saf UW ile yazabilecek
kapasite.** Ölçü önerisi: 17 açık kaynak mod derlemi (`warband-opensource-mods/`) + `uw corpus`/`uw roundtrip` ile
"bu modun her yapısı UW'de yazılabiliyor mu" taraması; eksik kalan her yapı ROADMAP maddesi olur. Amiral gemisi mod bu
ölçütün oynanabilir vitrini, derlem taraması ise kanıtıdır.
