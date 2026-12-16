# İlerleme yüzdesi standardı — ağırlıklı model, kısmi kredi merdiveni, bugünkü ölçüm

**Durum: GEÇERLİ STANDART (2026-12-11'de benimsendi).** Kararname metni `.evrim/otonom/KARARNAMELER.md`'de
durur; tek ölçüm kaydı bu belgenin §6'sıdır (son resmî satır: **%57,1**, 2026-12-16 yeniden ölçümü, taban `6b8e997e`; %55,0 ve öncekiler bayatladı). Hazırlanış: şerit W5-14, taban `b652198` (2026-12-10).

> Sahibinin istemi (özet): **her adım eşit değildir; başka adımlar da olabilir.** Kutucuk saymak
> (%32 gibi tek ham oran) yanlıştır. Aşağıdaki model her durağa iş büyüklüğü payı verir, kutucuğu
> kanıt seviyesiyle tartar ve sayıyı komut çıktısından üretir.

---

## 1. Tanım: yüzde neyin yüzdesi?

Başlık sayısının paydası **v1 yeteneği**dir:

- `docs/VISION.md:205-206`: "v1 bitti demek: Module System ile yapılabilecek her şeyi yapabilmek =
  şimdiye kadar yapılmış bütün modları **saf UW ile** yazabilecek kapasite. Ölçü: açık kaynak mod
  derlemi taraması (`uw corpus`/`uw roundtrip`)."
- `docs/ROADMAP.md:12-13`: "Sahibinin aklına gelen her şeyi derleyiciye dokunmadan yalnız UW
  yazarak yapabildiği an" ve ölçülebilir hâli O durağının kapısıdır (O0.1–O0.5, `ROADMAP.md:1097-1104`).
- `README.md:15`: "The goal of v1: everything the Module System can do, without having to know the
  Module System."

**Ayrım (bilinçli karar, bkz. Açık hüküm çağrıları #1):** `VISION.md:173` "v1'in bitişi = sağlam
derleyici + Codex" der; Codex (R durağı) yetenek değil dokümantasyondur ve bu modelde başlık
paydasına **girmez** (ağırlık 0). Aynı gerekçeyle P (kör sınav) ve Q (meclis) de 0'dır (§2).
Başlık sayısı bu yüzden "v1 yeteneğinin % kaçı kanıtlı" sorusunun cevabıdır; "v1 bitişine"
(Codex dahil) ayrıca bakmak istenirse ayrı bir endeks gerekir, bu belge onu üretmez.

Mevcut iki sayı (çekirdek / v1) bu modelde de korunur: **çekirdek** = S–D durakları (kullanılabilir
dil), **başlık** = S–O tamamı (100 puan). P/Q/R çekirdeğe de, başlığa da girmez.

## 2. Ağırlık modeli (toplam 100)

**İlke:** Ağırlık = durağın, v1 yeteneğine ulaşmak için gereken **toplam iş içindeki payı**
(çaba + risk + bağımlılık). Ağırlık ≠ önem: O kapısı %100 engelleyicidir ama işi küçüktür (%2);
S meclisi kritiktir ama işi küçüktür (%1). Ölçü birimi kalibrasyonu: ROADMAP'teki "İş tahmini"
satırları (oturum) toplamı S–O için ~102 oturumdur; ağırlıklar bu tahminlerle orantılı kuruldu
(1 puan ≈ 1 oturum-eşdeğeri), ±1–2 puan sapmalar risk/bağımlılık gerekçeli ve tabloda yazılı.
Böylece ağırlık uydurma değil, belgeli tahminin normalize edilmiş hâlidir.

| Durak | Ağırlık | Gerekçe (tek cümle) | Kanıt (ROADMAP satırı) |
|---|---:|---|---|
| S | 1 | Kod yok, tek meclis + ikinci düzeltme turu; etkisi büyük ama çabası bir pencere. | İş tahmini 1 pencere (`:119-120`) |
| A0 | 3 | 11 maddelik dar, riskli bellek düzeltmesi; tahminin kendisi 3 oturumdu ve bitti. | `arsiv/roadmap-*.md:77` (3 oturum) |
| A | 4 | Yeni dil yok; 30 madde sahada oyun-deney turu, sahibi saati bağlayıcıdır. | 4–5 oturum + 2 oyun seansı (`:381`) |
| B0 | 4 | `ty/check/UIR/regalloc/uw_sim` iskeleti; sonrası her şeyin üstüne biner (bağımlılık yüksek). | 4 oturum (`:417`) |
| B | 8 | Ölçek+metin+liste+konum+demet+fn depo bu durakta; sınavların çoğu burada takıldı, 7 oturum tahmin + depo riski. | 7 oturum (`:471`); B-1…B-4 takılma yeri (`:427`) |
| C | 6 | `when`/`class`/kayıt literal'i; B'nin depo işinin üstüne oturduğu için tahminin üstünde tutuldu. | 6 oturum (`:528`) |
| E | 11 | 27 tabloya `override` + 49+6 kanca + eski ön yüz emekliliği; en geniş yüzey, ~10–12 oturum. | `:643` |
| D | 8 | `wait` durum makinesi + `flows.lock` + kuşak; küçük yüzey, yüksek kayıt riski. | 7–9 oturum, D1–D3: 3 (`:712`) |
| F | 6 | Görünüm ≥%95; iş, Native op dağılımında iki büyük dilimde (akış %35,6 + atama %20,9). | 6–8 oturum (`:758`, `:722`) |
| G | 9 | Decomp'u çekirdek sözdizimine çevirme + karışık kip + eski ön yüz silme; 80+ beklenen çıktı, patlama yarıçapı geniş. | 8–10 oturum (`:802`) |
| H | 8 | 1060 işlemin kuyruğu + 45 `ti_*` + presentation + `ms{}` tamamlama; uzun kuyruk riski tahminin üstünde. | 6–8 oturum (`:840`) |
| I | 8 | `base: empty`; I1 deneyinin bilinmeyeni (çökme/required listesi) bütün tahmini taşır. | 7–9 oturum (`:884`) |
| J | 4 | Varlık/harita yalnız kopyalama+kayıt (`assets.lock`); 3B yazarlık bilinçli kapsam dışı, dar iş. | 3–4 oturum + 1 deney (`:909`) |
| K | 4 | Std yalnız genel parçalar; büyüklüğü bileşen listesiyle sınırlı, Rust işi yok. | 4–5 oturum (`:968`) |
| L | 5 | LSP/VS Code/report/why/graph; geniş ama çekirdek üstüne sarıcı iş. | 5–6 oturum (`:1008`) |
| M | 5 | Kayıt uyumu + belirlenimcilik + fuzz; yüzey yok, doğrulama derinliği var (risk ağırlığı). | 5–6 oturum (`:1044`, `:1059`) |
| N | 4 | Pilot dilim + öğretim + paket; sahibi saati bağlayıcı, kodu küçük. | 4–5 oturum + sahibi (`:1078`) |
| O | 2 | Kapı/dondurma/yayın kontrol listesi; engelleyiciliği %100, çabası ~3 oturumun altı (ölçü komutları yukarıda kuruldu). | 3 oturum (`:1128`) |
| P | **0** | Kör sınav **ürün değil ölçüdür**; sınavlar her durağın içinde zaten var, ayrıca puan vermek aynı işi çift sayar. P başarısızlığı kredi **geri alır** (§3 kural 6), puan vermez. | `ROADMAP.md:1142-1158` |
| Q | **0** | Meclis karar sürecidir; ürettiği iş, sahibi-duraklarda **yeniden açılan maddeler** olarak ağırlığıyla geri girer — Q'ya puan çift sayım olur. | `ROADMAP.md:1160-1166` |
| R | **0** | Codex yetenek tanımının parçası değil (`VISION.md:173` bitiş; başlık tanımı §1 yetenek). Bitiş endeksi istenirse ayrı kurulur. | `ROADMAP.md:1168-1176` |
| Bekleyen havuz | **0** | Durak değildir; madde durağa yerleşince o durağın ağırlığıyla sayılır, yerleşmeden sayılırsa tanımsız iş puanlanır. | `ROADMAP.md:1187-1189` |
| MADEN hattı | **0** | Ayrı deliverable değil kanıt kaynağı; çıktıları durak sınavlarının içinde sayılır. | `ROADMAP.md:1180-1185` |
| Yapılmayacaklar | **0** | Kapsam dışı listesi; puanlanacak iş değildir. | `ROADMAP.md:1226-1236` |
| **Toplam** | **100** | Çekirdek (S–D) 45 + v1-geniş (F–O) 55. | — |

## 3. Kısmi kredi merdiveni ve oyun-önleme kuralları

Projenin gerçek kapıları: birim test, **golden** (`crates/*/tests/golden`), **kit derlemesi**
(gerçek kit testleri örn. `values_kit.rs`, `kit_identity.rs`), **belirlenimcilik** (iki derleme
bayt-aynı, `determinism.rs`), `docs_map`, ve oyunda sınav (**CHECKUP**, `uw tries`). Merdiven
bunlara göre kuruldu; bir maddenin kredisi **en yüksek kanıtlı basamağı** geçemez:

| Basamak | Kredi | Kanıt (dosyadan gösterilebilir) | Örnek bu turda |
|---|---:|---|---|
| L0 yok | 0,00 | Hiçbir şey yok; yalnız ROADMAP'te adım adı geçiyor. | I2–I11, J1 (dosyası yok) |
| L1 tasarlandı/audit | 0,10 | Envanter/audit belgesi ya da tasarım kararı dosyası var, kod yok. | E12.1 krallık araştırması belgesi (`docs/bilgi/krallik-araligi.md`) |
| L2 iskelet + birim test | 0,30 | Kod iskeleti var, kendine ait birim testleri var; derleme yoluna bağlı olmayabilir ya da kısmi. | B0.4 `ty.rs`+`check.rs` iskeleti (yoluna bağlı değil, `DEVIR.md:7`) |
| L3 golden kanıtlı | 0,60 | Golden test (girdi+beklenen) ya da `uw_sim` senaryosu geçiyor; davranış uçtan uca sabitlenmiş. | B2.2 `lock_text_single` golden'ı; D3k.2 `flow_wait_call` |
| L4 kit derlemesiyle kanıtlı | 0,80 | Gerçek kitle derleme testi yeşil (`values_kit`, `override_tables` 27 tablo) + gerektiğinde iki-derleme bayt eşitliği. | B2.5k (`values_kit.rs`, `ROADMAP.md:449`) |
| L5 oyunda kanıtlı | 1,00 | CHECKUP oyun sınavı geçildi ve kaydı var (KNOWLEDGE [DENEY] / CHECKUP imzalı satır); kayıt-yükle gerekiyorsa o da. | E10.1/E10.2 kancaları "oyunda kanıtlı" (`ROADMAP.md:569-570`); D3k.1 sahnede `wait` (`:674`) |

**Madde-bitti kuralı:** Kutu `[x]` yalnız maddenin **kendi satırında yazan kapı** dolunca kapanır
("Test: X" diyen madde L3/L4'te kapanabilir; "oyunda" diyen sınav maddesi L5'te). Merdivendeki
yüksek basamak, maddenin kapısını büyütemez; düşük basamak da maddeyi erken kapatamaz.
Durak içi `[x]`, madde kapısı dolduysa 1,00 sayılır — L5 zorunluluğu madde kapısına yazılmamışsa
istenemez (aksi, mevcut kapıları sessizce ağırlaştırır).

**Oyun-önleme kuralları (bağlayıcı öneri):**

1. **Metin ≠ kanıt.** Madde metninde "Test: x" geçmesi kanıt değildir; test dosyasının varlığı
   kanıttır. (Mevcut `make-progress.ps1` bu ayrımı yapmaz: `:46` yalnız metin taramasıdır;
   bu yüzden "Test:" planı yazan açık madde bile "test edilmiş" bayrağı taşır. §5 göç listesi.)
2. **İkincil iş ana durağa yazılamaz.** Araçlar (L), kapılar (`docs_map`, determinism koşumu),
   ölçü komutları kendi durağında sayılır; `uw coverage`'ın varlığı H/E maddesini ilerletmez,
   golden koşumunun yeşil olması dil maddesini kapatmaz. İstisna: madde kendi durağına yazılıysa
   (örn. M5 belirlenimcilik testi M'de sayılır) — ama aynı test iki durağa birden yazılamaz.
3. **İlk geçen durak sahibi.** Aynı iş iki durakta geçiyorsa yalnız ilkine yazılır
   (`ROADMAP.md:78-82`); arşive taşınan kutu yeniden puanlanmaz.
4. **Bayat iddia.** `[x]` maddesinin kanıt dosyası (test/golden/belge yolu) gösterilemiyorsa
   ölçümde kredi **0,30 tavanına** iner (kutu silinmez, sahiplenilmez; kanıt eklenince tam kredisi
   geri gelir). Tarihsiz yüzde, son dalga birleşiminden eski yüzde **bayattır**: yüzde her zaman
   ölçüm tarihiyle ve taban commit'le yazılır.
5. **"Oyunda denenmedi" tavanı.** Madde metni bunu söylüyorsa kredi ≤ **0,80** (L4), metin
   "oyunda çalıştı" diyorsa 1,00'a çıkabilir; ikisi de metin beyanı + CHECKUP/KNOWLEDGE kaydı ister.
6. **Kapı geri alır, puan vermez.** P kör sınavı bir maddeyi geçemez bulursa o madde, sahibi
   durağında yeniden açılır (kredisi 0'a iner); Q'nun ürettiği düzeltme o maddede yeniden sayılır.
   P/Q/R'ye ağırlık verilmemesinin bedeli budur, kazancı çift sayımın yokluğudur.
7. **Bölmek puan artırmaz.** `<ID>k Kalan` bölmeleri ebeveyn grubunda sayılır (mevcut kural,
   `docs/ILERLEME.md:12`); `[~]` satırı grup sayısının dışında bırakılamaz — kısmi kredi
   §4'teki gibi açıkça yazılır.

**Kapsama ekseni (ayrı, toplanmaz):** `uw coverage` hücreleri (tablo×eylem, `ti_*`, `game_*`,
op; `crates/uw_cli/src/coverage.rs:1-15,317` ağırlığı 0,5/0,3/0,2) bu modelin **içine puan
olarak girmez**; E/H maddelerinin L3 kanıtı için çapraz kontroldür. Hücre altın (oyunda) ancak
hem golden'la dolu hem `docs/coverage-gold.txt`'de listeliyse sayılır (`coverage.rs:295-304,753-766`);
dosya bugün boştur (§4.4).

## 4. Bugünkü ölçüm (taban `b652198`, dosya kanıtından)

Ölçüm, HEAD ağacından yapıldı (`git ls-tree`/`git show HEAD:`); paralel şeritlerin commit'siz
çalışma-ağacı değişiklikleri sayılmadı. Ham sayımlar Ek A'dadır.

### 4.1 Üç ham sayı ve neden hiçbiri başlık değildir

| Ölçüm | Değer | Neden başlık değil |
|---|---:|---|
| Yalnız `docs/ROADMAP.md`, satır-başı kutu | 38/119 = **%31,9** | Arşive taşınmış 53 kapanan kutuyu görmez; maddesiz F–O duraklarını paydaya hiç almaz. |
| ROADMAP + arşiv, satır-başı kutu | 91/172 = **%52,9** | Bu kez maddesiz duraklar hâlâ paydada yok: bitmiş işin oranı, kalanın değil. |
| Mevcut ağırlıklı betik (eski ağırlıklar, P/Q/R dahil) | iddia %24,7 / test %22,8 | Ağırlıklar normalize edilmemiş (Σ=109,5), "test" bayrağı metin taraması (kural 1 ihlali), `[~]` ve yazılmamış duraklardaki başlamış iş yok. |

### 4.2 Durak tamamlama (bu model)

Kutu grupları mevcut betiğin tanımıyla sayıldı (kimlik grubu, arşiv birleşik; Ek A) ve §3
merdiveniyle düzeltildi. Düzeltmeler (hepsi dosya satırıyla):

- **A0 −0,10:** 11/11 kutu kapalı ama "A0-1 oyun sınavının sonuç kaydı henüz yok" (`ROADMAP.md:63`)
  → durak 0,90 (pesimist 0,80 = L4 tavanı, optimist 1,00).
- **A:** Kapanan 9 gruptan testsiz-anılan 3'ü (A2.1, A2.2, arşiv satırı) 0,30'la; sayılmayan
  `[~] A1.4` 31. grup olarak 0,30'la (probe kuruldu, oyun adımı bekliyor, `ROADMAP.md:148`;
  `examples/log_probe/` HEAD'de var) → (6×1,0 + 3×0,3 + 0,3)/31 = **0,232**.
- **B0:** B0.4 açık gruba L2 kısmi kredi 0,30 (`ty.rs`/`check.rs` HEAD'de var, yoluna bağlı
  değil) → (5 + 0,3)/9 = **0,589**.
- **B:** B1.2 açık gruba 0,10 (ölçek/tür verisi üretildi: B1.1 metni, `ROADMAP.md:433-436`;
  tüketim `check.rs` işi açık) → 15,6/22 = **0,709**. Kalan parçaları (B2.1k vb.) grup kesriyle
  zaten sayıldı.
- **E:** E8k.2 (`:593`) ve E11.1 (`:598`) "oyunda denenmedi" diyor → her biri 0,80 tavanı;
  E12.1 araştırma belgesi HEAD'de var (audit kapısı) → 17,6/27 = **0,652**.
- **D:** D3k.4 (`:677`) ve D5.1 (`:680`) "oyunda denenmedi" → 0,80 tavanı; D3k.1 (`:674`)
  oyunda çalıştı beyanlı → tam → 9,6/19 = **0,505**.
- **L:** L3k kapalı, testsiz-anılan → 0,30; L5 açık ama `uw why` HEAD'de var
  (`crates/uw_cli/src/main.rs:166`, `crates/uw_cli/src/why.rs`) → gruba 0,40 → 0,7/10 = **0,070**.
- **Yazılmamış duraklara (kutusu olmayan) yalnız adlandırılmış artifacts için kredi:**
  F 0,10 (`uw view` komutu `cli/src/main.rs:182`, `measure()` `cli/src/view.rs:46`; F11 külliyat
  doğrulaması yok), G 0,12 (eski biçim dökücü + `ms{}` çekirdeği `lower/ms.rs:34` HEAD'de var;
  hedef-biçim yazıcılar yok, `uw_decomp/src/project/mod.rs:3`), H 0,08 (kapsam envanteri/probe
  + `ms` doğrulaması; işlem-başına kanıt yok), I 0,00 (I1 deneyi açık, `docs/bilgi/bos-taban.md`
  yok), J 0,02 (`uw_studio/src/brf.rs` öncüsü var, J adımları yok), K 0,00 (`std/ui.uw`+`math.uw`
  C/B altında sayıldı, kural 2), M 0,00 (`determinism.rs` E7 altında sayıldı, kural 2),
  N 0,00 (pilot iskeleti yok), O 0,03 (ölçü komutları kısmen var; O0.1–O0.5 kapıları açık).

### 4.3 Başlık hesabı (merkezi senaryo)

| Durak | Ağırlık | Tamamlama | Katkı (ağırlık × tamamlama) |
|---|---:|---:|---:|
| S | 1 | 0,500 | 0,50 |
| A0 | 3 | 0,900 | 2,70 |
| A | 4 | 0,232 | 0,93 |
| B0 | 4 | 0,589 | 2,36 |
| B | 8 | 0,709 | 5,67 |
| C | 6 | 0,458 | 2,75 |
| E | 11 | 0,652 | 7,17 |
| D | 8 | 0,505 | 4,04 |
| **Çekirdek alt toplam** | **45** | — | **26,12 → çekirdek %58,0** |
| F | 6 | 0,100 | 0,60 |
| G | 9 | 0,120 | 1,08 |
| H | 8 | 0,080 | 0,64 |
| I | 8 | 0,000 | 0,00 |
| J | 4 | 0,020 | 0,08 |
| K | 4 | 0,000 | 0,00 |
| L | 5 | 0,070 | 0,35 |
| M | 5 | 0,000 | 0,00 |
| N | 4 | 0,000 | 0,00 |
| O | 2 | 0,030 | 0,06 |
| P / Q / R | 0 | — | 0,00 |
| **TOPLAM** | **100** | — | **28,93** |

**Başlık (merkezi): %28,9** (28,93; çekirdek %58,0). Aritmetik toplamı: çekirdek katkıları
0,50+2,70+0,93+2,36+5,67+2,75+7,17+4,04 = 26,12; geniş katkılar 0,60+1,08+0,64+0,08+0,35+0,06 =
2,81; 26,12+2,81 = 28,93. ✓

**Aralık (hüküm çağrıları): %25,1 – %34,2.**

- *Pesimist %25,1:* betiğin "test edilmiş" bazı (testsiz-anılan kapanış 0), A0 tavanı 0,80,
  D/E oyun tavanları, yazılmamış duraklar ve açık-grup kısmi kredileri **0**.
- *Optimist %34,2:* betiğin "iddia" bazı (bütün kapanışlar 1,00), A1.4'e 0,50, B0.4+B0.6'ya
  L2 (0,30), B1.2'ye 0,30, C5.3'e 0,30, yazılmamış duraklara L1-tasarım tavanları
  (F 0,20, G 0,18, H 0,15, I 0,05, J 0,10, K 0,05, M 0,10, N 0,05, O 0,10, L 0,18).

**Köprü (yeniden tanımlama şişirmesi var mı?):** Eski ağırlıklar P/Q/R'siz yeniden normalize
edilip iddia bazıyla hesaplanırsa %26,2 (test bazıyla %24,1) bulunur. Yeni başlık %28,9'un
eskiye göre farkı: (a) bitmiş çekirdek durakların ağırlık artışı (B, D, E), (b) F/G/H/L'ye
yazılan kanıtlı kısmi krediler (+~2,3 puan), (c) A/A0/D/E tavanları (−~0,5 puan). Yani sayı
büyüklük mertebesi olarak eskiyle uyumlu; farkı açıklanabilir ve yukarıdaki hüküm çağrısı #4
sahibine aittir.

### 4.4 Kapsama ekseni (çapraz kontrol, `uw coverage` koşulmadı)

Dosyadan statik sayım (koşul yasağı gereği `uw coverage` çalıştırılmadı): golden girdilerinde
28 ayrı `// covers:` etiketi var (14 op, 3 `ti_*` hook, 1 `game_*` hook, 10 tablo-eylem hücresi).
Etiket, beklenen çıktıda kanıtlanmadan sayılmaz (`coverage.rs:287-293`); bu yüzden bu bir
**üst sınır**dır: tablolar ≤10/135 (%7,4), kancalar ≤4/94 (%4,3), op'lar ≤14/1060 (%1,3) →
`coverage.rs:317` ağırlığıyla overall **≤ %5,2** (gerçek değer `uw coverage` çıktısıyla
ölçülür; etiketlerin bir kısmı "tags without proof" olabilir). `docs/coverage-gold.txt`:
yorum satırları dışında **0 hücre** → altın (oyunda kanıtlı) kapsama hücresi bugün **0**;
bu, "oyunda hiç kanıt yok" demek değildir (E10 vb. madde metinleri oyun kanıtı söyler) ama
kapsama-altın eksenine yazılabilecek kayıtlı hücre yoktur — kayıt disiplini eksikliği (§3 kural 4).

### 4.5 Mevcut sayıların bayatlık denetimi

| İddia | Kaynak | Bugünkü dosya durumu |
|---|---|---|
| v1 %22 test / %24 iddia; çekirdek %54 / %58 | `README.md:136` (alt metin, grafik) | Betik bugün %22,8/%24,7 ve %55,4/%59,0 basıyor → **bayat** (grafik bir önceki dalgada üretilmiş). |
| A 9/30; B0 4/9; B 12/22; C 10/24; E 18/27; D 10/19 | `README.md:148-155` | A/E/D doğru; B0 grup 5/9, B grup 14/22 → B0 ve B satırları **bayat**. |
| "1050 tests pass" | `README.md:159` | `DEVIR.md:8`: 1392 passed, 1 failed (bilinen `kit_identity`) → **bayat**. |
| Kapsam 1013/663/7/0 (1060'tan), `uw view` %10,6 | `ROADMAP.md:17-18` | Tarihi yazılı (2026-11-29) — doğru biçim, eski değer; yeniden ölçüm borcu var. |
| "27/100 adım; v1 %8, çekirdek %19" | `ROADMAP.md:70-71` | Ölçüm tarihi 2026-12-05 yazılı ama sonraki dalgalar yazılmamış → **bayat**. |

## 5. Standart işlem (ne zaman, kim, nereye, hangi komutla)

1. **Ne zaman:** Her dalga birleşiminde (entegratör birleştirirken) ve her durak kapanışında.
   Ara ölçüm yazılmaz; yazılırsa tarih+taban ister (kural 4).
2. **Kim:** Birleşimi yapan **entegratör**. Şerit ajanları sayı üretmez, yalnız madde kanıtı ekler.
3. **Nereye:** (a) bu dosyanın §6 ölçüm günlüğüne bir satır, (b) `DEVIR.md`'ye tek satır,
   (c) `README.md` badging satırı (grafik alt metni, `:136`) + durak tablosu (`:148-157`)
   betik çıktısıyla yenilenir. ROADMAP'teki `ağırlık=` yorumları yalnız ağırlık değişirse
   (sahip onayıyla) güncellenir.
4. **Komutlar (bugün çalışan hâli):**
   - Durak tablosu + eski-model yüzdeler: `pwsh assets/readme/make-progress.ps1`
     (grafiği de yeniler: aynı komut `-Svg` ile; `docs/ILERLEME.md:7-8`).
   - Ham kutu sayımları: Ek B1'deki python bloğu (dosyaya kaydedip koşun) ya da
     `git grep -c '^- \[x\]' HEAD -- docs/ROADMAP.md` ve `docs/arsiv/roadmap-2026-12-*.md` için aynısı.
   - Kapsama çaprazı: `uw coverage` (kitli çalışma; bu turda koşulmadı, §4.4 üst sınırı dosyadan).
5. **Göç listesi (entegratör, bu turda yapılmadı):** (i) §7 kararnamesini KARARNAMELER'e yapıştır +
   ETKİN ÖZET'e tek satır; (ii) HARITA.md'ye bu dosyanın satırı (`docs_map` için şart);
   (iii) ROADMAP `ağırlık=` yorumlarını §2'ye çevir, P/Q/R yorumlarını sil (ağırlık 0);
   (iv) `make-progress.ps1` v3: `[~]` sayımı, "oyunda denenmedi" tavanı, test-varlığı denetimi
   (metin taraması yerine dosya varlığı), yazılmamış durak kısmi-kredi tablosu (kanıt satırıyla,
   süresi dolan kredi düşer); (v) README grafik/tablo yenileme.

## 6. Ölçüm günlüğü

| Tarih | Taban | Başlık (merkezi) | Aralık | Çekirdek | Kaydeden | Not |
|---|---|---:|---|---:|---|---|
| 2026-12-10 | `b652198` | **%28,9** | %25,1–%34,2 | %58,0 | W5-14 şeridi (taslak standart) | İlk ölçüm; eski model %22,8/%24,7 idi (köprü §4.3). |
| 2026-12-11 | dalga-5 birleşimi | **%32,9** | %29–%38 | %61,3 | Entegratör (güncelleme) | Ham kutu 43/119 (%36,1); betik ham modeli v1 %24,5 test / %26,5 iddia, çekirdek %57,2/%60,8. Kısmi kredi artışları: B0 0,589→0,62, B 0,709→0,73, C 0,458→0,52, D 0,505→0,58, E 0,652→0,67, G 0,12→0,20, H 0,08→0,12, J 0,02→0,10, L 0,07→0,30 (kapananlar: C2.3, C2.4k, D6, L6, L7). |
| 2026-12-10 | dalga-6+7 birleşimi (taban `c5f6ce3`, 50 şerit) | **%32,9** (yeniden teyit) | %29–%38 | %61,3 | Entegratör | Ham kutu değişmedi (43/119; betik v1 %24,5 test / %26,5 iddia, çekirdek %57,2/%60,8) — yeni kutu kapanmadı, kanıt derinleşti: X5 bayt kapısı 31/32→**32/32** (item_kinds1 1-bayt kaybı kapandı), altın hücre 0→**3** (menus.new, ti_on_agent_spawn, display_message), checker `uw build` yolunda, tek hata kataloğu (E030x), keep-alive 49 Native sunumuna erteliyor, sim 101→128 op, slots/atlas/syntax/experiment/uw_easy sertleştirmede 15+ gerçek hata. Başlık %32,9 kanıt-seviyesi yeniden denetimi (durak bazında seviye artışları) yapılmadan değiştirilmedi; denetim borcu açık. |
| 2026-12-10 | `2686219` | **%34,6** | %30,4–%38,7 | %64,1 | W8-7 şeridi (kanıt-seviyesi yeniden denetimi) | Dalga 6-7 borcu kapatıldı: ağırlıklar §2, merdiven §3 (altın .60 / kit .80 / oyun 1,00; oyunda-denenmedi tavanı .80, kanıtsız `[x]` tavanı .30), yalnız repo kanıtı (altın dizini, test dosyası, CHECKUP Sonuç satırı, kod yolu); belirsiz her madde alt basamaktan. Ham kutu değişmedi (43/119; betik v1 %24,5/%26,5, çekirdek %57,2/%60,8 — 2026-12-10 koşusu, ham eksenler aynen). Yeni kısmi kredi: B0 .62→.656 (checker build'de + E030x kataloğu + canlılık regalloc, her biri .30; `x1000_*` altınları yok ve `Scaled` duruyor → .60 değil), B .73→.780 (B1.2 scale altınları+sim hp .60, B1.4 `lock_v1_to_v2` .60, B2.1k/B2.3k/B2.4k .30), C .52→.642 (C4.1/C4.2/C5.2/C5.3/C5.4/C6.2 .30, C8 Diplomacy altın+sim .60), D .58→.600 (key-wait testleri D5k .30, farewell D9 .30, D4k/D8 .10), A .232→.242 (A6.0 experiment yükleyici .30), G .20→.25 (X5 32/32 + core-spellings + `uw_patch` dilimi; ±.05 hüküm). Tavanlar geri: E .67→.652 (E8k.2/E11.1 .80; `menus.override` altın değil — `menus.new` kapsam ekseninde, başlığa toplanmaz), L .30→.290 (L3k .30 tavan; L5/L3 .30). Değişiklik yok: S/A0/F/H/I/J/K/M/N/O — sim 128 op kapalı B0.7'yi derinleştirir (H5 `sim --list` yok, D7 akış testi yok → 0), BRF testleri Studio izleyicisindedir (J'nin `assets.rs`/`assets.lock` yolu değil → 0 artış), editör çakışma store katmanı v1-dışı kendi editörüdür (L kredisi yok), keep-alive C6.2'de sayıldı (K'ya değil). Aralık uçları: alt = grup kesri+tavanlar, açık kısmi kredi yok (%30,4); üst = işaretli her belirsizlik bir basamak yukarı (%38,7). |
| 2026-12-11 (akşam) | `067b762` (Tur 10 sonu) | **%37,5** | %35,8–%40,9 | %64,8 | Bağımsız denetim şeridi (Tur 5–10 sonrası, aynı §2 ağırlıklar + §3 merdiven) | +2,9 puan tamamen kısmi-kredi derinleşmesi; **tek kutu kapanmadı** (ham kutu 43/119 aynen, bugün sayıldı). Hareket: I 0→.20 (boş taban: `uw new --empty` + base-list replacement + **2.070 tohumlu konum** — strings 4, skills 37, factions 34, items 620, troops 1072, parties 240, party_templates 63; tavan: oyun kanıtı sıfır, tabloların çoğu hâlâ Native tabanlı), G .25→.33 (28 legacy kasadan 21'i core golden'a taşındı, 4 emekli, 3 karar bekler; legacy hat hâlâ canlı → tam kredi yok), B0 .656→.686 (`Error.code` + E4/E5/E6/E7 kodlu üreteçler; checker'da E0306 üreteci hâlâ yok), B .780→.790 (`str_is_empty` sınıflandırma düzeltmesi), D .600→.615 (E5 text-after-wait kodlandı), H .120→.140 (1 işlem yeniden sınıflandı bool 115→116), J .100→.140 (`assets.lock` core hatta). Değişiklik yok: S/A0/A/C/E/F/K/L/M/N/O (oyun kanıtı 4/63 aynen, Studio'ya Tur 5–10'da iş yok, amiral gemisi başlamadı). %34,6'nın üç hatası düzeltildi: kapsama sayımı bayattı (57 hücre, üst sınır ~%14,2; altın hücre 3 aynen), I=0 Tur 2 birleşiminde bayatlamıştı, SAL taslağı %47,1 standart dışı (alt ucu %35,3; merkez bu aralığın içinde). Çekirdek %64,1→%64,8 (aralık %64,1–%66,8). |
| 2026-12-11 (Tur20-Z1) | `453890a` sonrası | başlık değişmedi (%37,5) | — | — | Kapsam ekseni tazeleme (`uw coverage` koşusu) | Kapsam ekseni (başlığa toplanmaz, §3 kural 3): tablolar 10/135 (%7,4, altın 1), kancalar 32/45 (%71,1, altın 1), game kancaları 1/49 (%2,0), işlemler 14/1060 (%1,3, altın 1); genel (0,5 tablo + 0,3 kanca + 0,2 op) **%14,5**. Denetimdeki ~%14,2 tahminiyle tutarlı; altın hücre toplamı 3 aynen (menus.new, ti_on_agent_spawn, op.display_message). |

| 2026-12-13 | `6ae5cc54` | **%44,5** | %40,2–%48,6 | %67,1 | Entegratör (tek-yürütücü turu, §5 yeniden ölçümü) | Ham kutu değişmedi (ana dosya 43x/76 açık/1 `[~]`, arşiv 53/53; betik v1 %24,5 test / %26,5 iddia, çekirdek %57,2/%60,8 — 2026-12-13 koşusu, Ek A biçimi). +7,0 puan tamamen kanıt derinleşmesi: **H .140→.400** (işlem kuyruğu kapandı: 1055/1060 erişilebilir, 5 nedenli boş; `ti_*` 45/45 dolu + `ti_g1–g3` altınları; tavanlar: `ms{}` sınırlı, `uw sim --list` yok), **I .20→.450** (boş taban kit derlemesiyle kanıtlı: ref_tag'siz 6 tabloda sıfırdan `new` + like-none köprüsü + açılış engeli düzeltmeleri; oyun kanıtı CHECKUP'ta → L5 yok), **G .33→.500** (`uw roundtrip` ölçümü: 9113/9113 blok structured %100, 12815/12815 kayıt exact, 0 failed; legacy hat hâlâ canlı tavanı), **F .10→.150** (`uw view` %48,1 ölçüldü; ≥%95 kapısı dolmadı), **E .652→.720** (kayıt tetikleri item/map_icon + tablo `new` kapanışı; yazılabilir hücrelerin tamamı dolu), **B .790→.810** (fn-dilim 1 altın+kit derlemesi; B-fnv oyunu bekler → ilgili maddelerde .80 tavanı), B0 .686→.695, C .642→.650, D .615→.620 (CodeRabbit turu küçük düzeltmeleri). Değişiklik yok: S/A0/A/J/K/L/M/N/O. Aralık: alt %40,2 (işaretli belirsizlikler bir basamak aşağı: H .30, I .30, G .40, F .10, E .65), üst %48,6 (bir basamak yukarı: H .50, I .55, G .58, F .20, E .76). Çekirdek %64,8→%67,1. Kapsama ekseni (ayrı) aynı gün: genel %78,1, işlemler 1055/1060, tablolar 76/135, `ti_*` 45/45, `game_*` 49/49, altın hücre 3. |
| 2026-12-14 | `5933cf43` | **%45,1** | %40,5–%49,6 | %67,8 | Entegratör (tek-yürütücü, §5 yeniden ölçümü) | Ham kutu değişmedi (ana dosya 43x/76 açık/1 `[~]`, arşiv 53/53; betik v1 %24,5 test / %26,5 iddia, çekirdek %57,2/%60,8 — 2026-12-14 koşusu). +0,6 puan tamamen kanıt derinleşmesi: **B .810→.830** (fn-dilim 1 oyunda PASS → fn maddelerindeki .80 tavanları kalktı; K-D3 anonim fn indi — golden `fn_value_anon` + kit derlemesi), **B0 .695→.710** (sim desteklenen adlar 193→325 + sınıflar 12→16; H5 `uw sim --list` indi), **C .650→.660** (alex C-ui oyunda PASS → C6.1 deney tavanı kalktı), **G .500→.520** (L&D gerçek-mod geri-derleme kanıtı: işlem blokları 11306/11306 + kayıtlar 16030/16030 exact, `uw roundtrip --txt`; legacy hat tavanı sürer), **H .400→.420** (tavan gerekçelerinden `uw sim --list yok` kalktı; `ms{}` tavanı sürer). Değişiklik yok: S/A0/A/D/E/F/I/J/K/L/M/N/O (boş taban açılışı + BRF görseli oyunda hâlâ sahibinde → I/J tavanları sürer; LSP yok → L sürer). Aralık: alt %40,5 (önceki alt %40,2 + yeni deltaların kötümser yarısı), üst %49,6 (önceki üst %48,6 + iyimser deltalar: B0 +.035, B +.040, C +.030, G +.020, H +.020). Çekirdek %67,1→%67,8 (eski merkez tablo 44,478 vererek doğrulandı). Kapsama ekseni (ayrı) aynı gün yeniden koşuldu: genel %78,1 aynen, işlemler 1055/1060, tablolar 76/135, `ti_*` 45/45, `game_*` 49/49, altın hücre 3. |
| 2026-12-14 (akşam) | `4f94b315` | **%45,5** | %40,7–%50,3 | %67,8 | Entegratör (tek-yürütücü, §5 yeniden ölçümü) | Ham kutu 43x→**45x**/74 açık/1 `[~]` (L1+L2 kapandı; arşiv 53/53; betik v1 %24,5→%25,5 test / %27,5 iddia, çekirdek %57,2/%60,8 aynen — 2026-12-14 koşusu). +0,4 puan kanıt derinleşmesi: **H .420→.450** (`ms{}` tamamlandı: hesaplanan argümanlar + register sayımı; tavan gerekçesi kalktı), **L .290→.330** (L1 diagnostik + L2 hover/tamamlama kutuları kapandı, `uw lsp` üçlüsü). Değişiklik yok: S/A0/A/B0/B/C/D/E/F/G/I/J/K/M/N/O (çekirdek %67,8 aynen — hareket geniş duraklarda). Aralık: alt %40,7 (önceki alt + deltaların kötümser yarısı), üst %50,3 (önceki üst + iyimser deltalar: H +.050, L +.060). Kapsama ekseni (ayrı) aynı gün yeniden koşuldu: genel %78,1 aynen, işlemler 1055/1060, tablolar 76/135, `ti_*` 45/45, `game_*` 49/49, altın hücre 3. |
| 2026-12-14 (gece) | `4c5745f0` | **%45,8** | %40,8–%51,0 | %67,9 | Entegratör (tek-yürütücü, §5 yeniden ölçümü) | Ham kutu aynen (ana dosya 45x/74 açık/1 `[~]`, arşiv 53/53; betik v1 %25,5 test / %27,5 iddia, çekirdek %57,2/%60,8 — 2026-12-14 koşusu; eski merkez tablo 45,538 vererek doğrulandı). +0,3 puan tamamen kanıt derinleşmesi: **F .150→.180** (viewer blok sadakati: koşulsuz try `attempt` + gövde koşulları `require` + slot_eq/ge karşılaştırmaları + let-form satırlar + K1 binde render + text-store dest düşürme — hepsi pinli geri-derleme testleriyle; `uw view` satır ölçüsü %48,1→%48,3, verify örnekleminde tam yazılan blok 46→63 ve birebir aynı işlem 2394→2661; ≥%95 kapısı hâlâ uzak → tavan sürer), **B .830→.835** (paylaşımlı slot aileleri çıplak adla okunup yazılıyor: `party.town_6.lord` iki yönde de pinli), **B0 .710→.715** (sim desteklenen adlar 325→327, parti-AI current çifti kayıtlı dispatch'ten). Değişiklik yok: S/A0/A/C/D/E/G/H/I/J/K/L/M/N/O (boş taban açılışı + BRF görseli oyunda hâlâ sahibinde → I/J tavanları sürer). Aralık: alt %40,8 (önceki alt + deltaların kötümser yarısı), üst %51,0 (önceki üst + iyimser basamaklar: F .220, B .850, B0 .730). Kapsama ekseni (ayrı) aynı gün yeniden koşuldu: genel %78,1 aynen, işlemler 1055/1060, tablolar 76/135, `ti_*` 45/45, `game_*` 49/49, altın hücre 3. |
| 2026-12-16 | `e643dc70` | **%55,0** | %50,2–%60,4 | %69,4 | Entegratör (§2 ağırlık + §3 merdiven yeniden ölçümü) | +9,2 puan (6 yeni kapalı kutu: F2, K1, K3, K5, K6, L3, L8 + O0.2 `[~]`): **F .180→.800** (+3,72: `uw view` canlı Native **81.416/85.308 op %95,4** ≥%95 v1 kapısı geçildi, tam blok **8.002/9.113 %87,8**, tüm çalıştırılabilir Native tabloları `render_target`; L4 tavanı: F-1 sahibi deneyi + tam külliyat `--verify` açık), **K .000→.650** (+2,60: `build.rs` otomatik `std/` K6 + 10 saf UW modül: `list` K1+üst-düzey `fn`, `time` K3 `Timer`/`cooldown`, `settings` K5 `ModOption`, `geo`, `rand`, `curve`, `debug`; `std_dir` 2/2, `std_geo` 3/3, `std_stdlib` 5/5 `uw_sim` VM kanıtlı), **L .330→.680** (+1,75: `uw lsp` v2 `definition`/`documentSymbol`/`references` 11/11, Studio Monaco IntelliSense, içi-süreç `uw view` Native Gezgini + tek tık `override`, `std/debug.uw` L8), **E .720→.780** (+0,66: +16 yeni tablo hücresi, strict kapsam **%84,0**, tablolar 92/135; oyun tavanı sürer), **O .000→.250** (+0,50: O0.2 3/3 gerçek mod paritesi `parite_1` Diplomacy + `parite_2` Freelancer + `parite_3` Floris/Bannerpage `parity_suite` 3/3 `uw_sim` VM kanıtlı, UW/MS satır oranı 0,28–0,58). Değişiklik yok: S/A0/A/B0/B/C/D/G/H/I/J/M/N. Çekirdek %67,9→**%69,4**. |
| 2026-12-16 (tur 2) | `6b8e997e` | **%57,1** | %52,1–%62,6 | %69,4 | Entegratör (§2 ağırlık + §3 merdiven yeniden ölçümü) | +2,1 puan (6 yeni kapalı kutu: I2, I3, I4, I5, I6, I10): **I .450→.680** (+1,84: `core_build_empty` 12/12 + `uw check` `base.lock`/`native()`/W2 kanca denetimi bağlantısı, `core_build_hardwired` 22/22 61 yer tutucu, `core_build_native_empty` 10/10 + `empty_hooks` 3/3, `records_raw_count` 1/1 40 raw pinli, `new_all_tables` 1/1 27/27 tablo `like`'sız sıfırdan + `track`/`music` eşlemesi, `uw new --preset native\|empty` + `presets` 2/2; I1/I-1 oyun kanıtı tavanı sürer), **L .680→.740** (+0,30: Studio Monaco `editor.all.js` gerçek Hover/Suggest/SignatureHelp/Definition + bağlam-duyarlı kayıt alanı tamamlaması + Explorer canlı dosya senkronu + Photoshop tarzı Katmanlı Harita Editörü & Görsel Yerleşim Düzenleyicisi). Çekirdek %69,4 aynen. |

## 7. Kararname taslağı (entegratör yapıştıracak — TASLAK)

```markdown
## [2026-12-10] [yontem] İlerleme yüzdesi: ağırlıklı durak payı + kanıt merdiveni (sahibi istemi: "her adım eşit değil")
- **Bulgu:** Ham kutu oranı üç farklı cevap veriyor (%31,9 yalnız ana dosya / %52,9 arşivli / %24,7 ağırlıklı iddia); mevcut betiğin "test edilmiş"i metin taraması, `[~]` sayılmıyor, yazılmamış duraklardaki başlamış iş 0. Adımlar eşit değil ve kanıtları eşit değil.
- **Karar:** (1) Başlık = v1 **yeteneği** (VISION 2026-12-06 ölçüsü): S–O ağırlıkları toplamı 100 (S1 A0 3 A4 B0 4 B8 C6 E11 D8 F6 G9 H8 I8 J4 K4 L5 M5 N4 O2); P/Q/R, Bekleyen havuz ve MADEN hattı 0 — P sınavdır (kredi geri alır), Q meclis işi sahibi durakta yeniden açılır, R Codex yeteneğin parçası değildir. Ağırlık = iş payı (~oturum tahmini), önem değil; değişmesi sahip onayıyla olur. (2) Kredi merdiveni: yok 0 / audit 0,10 / iskelet+birim 0,30 / golden 0,60 / kit derlemesi 0,80 / oyunda (CHECKUP kaydı) 1,00; kutu yalnız maddenin kendi kapısı dolunca kapanır; "oyunda denenmedi" tavanı 0,80; kanıtsız `[x]` ölçümde 0,30 tavan; ikincil iş (araç/kapı/ölçü komutu) ana durağa yazılamaz; ilk geçen durak sahibi, bölme puan artırmaz, `[~]` sayılır. (3) `uw coverage` ayrı eksendir, başlığa toplanmaz; altın yalnız golden+doluluk+`coverage-gold.txt` üçlüsüyle. (4) Ölçüm yalnız dalga birleşiminde entegratörce; kayıt `docs/bilgi/ilerleme-yuzdesi.md` günlüğü + DEVIR tek satır + README badging satırı; tarihsiz/eski yüzde bayattır. Ayrıntı (gerekçeler, göç listesi, komutlar): `docs/bilgi/ilerleme-yuzdesi.md`.
- **Beklenen etki:** Tek sayı herkes için aynı çıkar; şişirme yolları (bölme, testsiz kutu, ikincil işi ana durağa yazma, bayat iddia) kapalı; P'nin bulgusu puan değil kredi geri alma olarak sisteme girer.
```

## Açık hüküm çağrıları (sahibi/entegratör için)

1. **Başlık tanımı:** Bu model başlığı *yetenek* (S–O) sayar. Sahibi, `VISION.md:173`'teki
   "sağlam derleyici + Codex = v1 bitişi"ni başlık yapmak isterse R'ye (ve N/K'ye) ağırlık
   aktarılır; sayı düşer, tanım değişir. **Karar sahibiyle.**
2. **P'nin geri-alma gücü:** P bir maddeyi geçemez bulursa kredinin 0'a inmesi (§3 kural 6)
   sert bir kural; isterse yalnız o durak bir sonraki ölçümde dondurulur.
3. **Tavanların şiddeti:** A0'ın −0,10 sınav-kayıt indirimi ve E/D'de 0,80 oyun tavanları
   hüküm çağrısıdır (aralık bunları kapsar).
4. **Ağırlık kayması:** B/D/E'nin eski ağırlıklara göre artması başlığı ~+2 puan büyüttü
   (köprü §4.3). Saf oturum-tahmini ağırlığı istenirse eski oranlar normalize edilir (%26,2 iddia bazı).
5. **Yazılmamış durak kredileri:** F/G/H'ye verilen 0,10/0,12/0,08 kanıt-seçimine dayanır;
   "kutusu olmayan durağa kredi yok" kuralı istenirse başlık ~%2,3 düşer (pesimist senaryo).
6. **A paydası:** A8'deki numaralı sınav-düzeltme kutuları (`[x] uygulandı, oyunda bekliyor`)
   adım sayısına girmez, A6 sınav ekseninde sayılır; `[~] A1.4` 31. adım sayılır. İki seçim de §4.2'de açık.

---

## Ek A — Yeniden sayım çıktıları (2026-12-10, `b652198` ağacı)

**Ham satır-başı kutu sayımı (bu turda koşuldu):**

```
docs/ROADMAP.md lineStart x=38 open=81 tilde=1   → 38/(38+81) = %31,9
docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md lineStart x=53 open=0 tilde=0
birleşik: 91x / 81 açık / 1 tilde → 91/172 = %52,9 (paydada maddesiz durak yok)
```

**Mevcut betik (`pwsh assets/readme/make-progress.ps1`, grafik yazmadan) çıktısı:**

```
Durak  Ağırlık  Biten/Toplam grup  Test%  İddia%
S          1.5      2/4          0.0    50.0  (çekirdek)
A0           3     11/11       100.0   100.0  (çekirdek)
A          4.5      9/30        20.0    30.0  (çekirdek)
B0           4      5/9         55.6    55.6  (çekirdek)
B            7     14/22        70.5    70.5  (çekirdek)
C            6     10/24        45.8    45.8  (çekirdek)
E           11     18/27        63.0    66.7  (çekirdek)
D            8     10/19        52.6    52.6  (çekirdek)
F            7      0/0          0.0     0.0
G            9      0/0          0.0     0.0
H            7      0/0          0.0     0.0
I            8      0/0          0.0     0.0
J          4.5      0/0          0.0     0.0
K          4.5      0/0          0.0     0.0
L          5.5      1/10         0.0    10.0
M          5.5      0/0          0.0     0.0
N          4.5      0/0          0.0     0.0
O            3      0/5          0.0     0.0
P            3      0/0          0.0     0.0
Q          1.5      0/0          0.0     0.0
R          1.5      0/0          0.0     0.0
v1 = %22.8 (iddia %24.7)   çekirdek = %55.4 (iddia %59.0)   kapsam: %48.9 ağırlık maddeye dökülmüş
```

**Kapsama statik sayımı (dosyadan, `uw coverage` koşulmadan):** 28 ayrı `covers:` etiketi
(14 op / 3 ti-hook / 1 game-hook / 10 tablo hücresi); `coverage-gold.txt` yorum dışı 0 satır.

## Ek B — Yeniden sayım komutları (birebir)

B1. Ham kutu + grup sayımı için aşağıdaki bloğu bir `.py` dosyası olarak kaydedip repo kökünden
koşun (bu turda koşulan bloğun aynısıdır; çıktı Ek A):

```python
import pathlib, re
for p in ['docs/ROADMAP.md', 'docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md']:
    ls = pathlib.Path(p).read_text(encoding='utf-8').splitlines()
    print(p, 'x=', sum(1 for l in ls if l.startswith('- [x]')),
          'open=', sum(1 for l in ls if l.startswith('- [ ]')),
          'tilde=', sum(1 for l in ls if l.startswith('- [~]')))
```

B2. Ana ölçüm: `pwsh assets/readme/make-progress.ps1` (çıkış Ek A). Bu modelin merkezi
tamamlama değerleri §4.2'deki düzeltme listesiyle bu çıktıdan türer; düzeltmeler değişirse
§4.3 tablosu yeniden toplanır ve §6'ya satır eklenir.

B3. Kapsama etiketi sayımı: `git grep -h 'covers:' HEAD -- 'crates/uw_cli/tests/golden/*/input.uw' 'crates/uw_core/tests/golden/*/input.uw'`
satırlarını ayrı hücrelere bölüp tekilleştirin; altın için `docs/coverage-gold.txt` yorum-dışı
satır sayısını alın. Asıl sayı için kitli makinede `uw coverage` koşulur.
