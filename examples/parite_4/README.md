# parite_4 — Kalradya Divanı: saf UW Diplomasi parite modu (K04)

**K04 [Y] P2 — Parite modu: Diplomacy benzeri sistemi saf UW ile yaz.** `examples/parite_4/`
altında, Warband'ın 1.171 Module System kitiyle gerçekten derlenen, kendi kendine yeten bir
diplomasi katmanıdır. Diplomasi ailesinin (Diplomacy 4.3 / Diplado / BeggarsDiplomacy / Diplomacy+)
davranışları yalnız fikir olarak okunmuştur; **tek satır mod kodu, metin ya da çıktı kopyalanmadı**
(o repolarda lisans yok/belirsiz, bkz. `docs/acikkaynakarastirma/repolar/diplado.md`). Bu yüzden
atıf dosyası gerekmez; bütün UW kodu ve metinleri bu örnek için özgün yazılmıştır.

## Kapsama haritası

| Dosya | Satır | Sistem | Saf UW mekanizması |
|---|---:|---|---|
| `main.uw` | 31 | Kabuk | Yaratmayı atlar, `on game.start` ile kampanyayı açar; tüm dinleyicileri içe alır |
| `features/state.uw` | 232 | Dünya belleği | `class DivanWorld max 1` (36 ikili hücre: güven, antlaşma, gün, savaş yorgunluğu), `var faction.divan_*` alanları (slot.lock), tohumlanmış `weather` |
| `features/treaties.uw` | 544 | Antlaşma kuralları | 20/40/60/80 günlük ateşkes→ticaret→savunma→ittifak merdiveni, savaş/barış, kırılgan ateşkes-ticareti bitiren sınır olayı, haraç (iki yön), taziye, oyuncu antlaşmaları, teklif kabul/ret |
| `features/notices.uw` | 112 | Kral mektupları | `class NoticeQueue max 1` + `every 1 hour` kuyruk boşaltma, ittifak/ateşkes/haraç talep menüleri (kabul/ret) |
| `features/envoys.uw` | 238 | Elçi ve kurye | 8 görev (nezaket, ateşkes, ticaret, savunma, ittifak, haraç talep, haraç teklif, taziye), `start envoy_courier()` + `wait 2 days` akışı (`flows.lock`), güvene/günün havasına/persuasion'a göre sonuç, rapor mektubu |
| `features/ai.uw` | 216 | Krallık kararları + günlük olay | `every 1 day` dünya tick'i: 15 çift için savaş ilanı, barış/ateşkes, antlaşma yükseltme, sınır olayı, ortak düşmana karşı ittifak; oyuncuya teklif/tehdit, yas ilanı, `std.settings` ile AI aç/kapat |
| `features/court.uw` | 231 | Oyuncu komutları | Şehir menüsüne "Visit the Divan", divan/audience/ledger/preferences menüleri, 15 çiftin sesli raporu, kamp tercihi |
| `features/dialog.uw` | 42 | Diyaloglar | `lord_talk` ile lord görüşü, `arena_master_talk` ile canlı antlaşma dedikodusu |

Toplam **1.646 satır UW** (yorumlar dahil, kilit dosyaları hariç). Diplado kaynağı ~210 bin satır
Module System'dir; bu örnek onun tamamı değil, diplomasi çekirdeğinin kendi kendine yeten,
uçtan uca çalışan temsili paritesidir.

## Başlangıç durumu (tohumlanmış dünya)

- **Çiftler:** Swadia–Vaegirs **savaş** (yorgunluk 25), Khergits–Sarranids **ittifak** (55 gün),
  Nords–Rhodoks **ateşkes** (12 gün), Swadia–Rhodoks **ticaret** (30 gün), Vaegirs–Khergits
  **savunma** (45 gün); diğer çiftler barış (güven 50). Böylece merdivenin her basamağı ilk günde görünür.
- **Oyuncu:** Swadia ticaret (30 gün, güven 55), Vaegirs savaş (8 gün, güven 30), Khergits barış
  (45), Nords barış + **yas** (4 gün, 50), Rhodoks barış (60), Sarranids barış (40).
- İlk saatte Vaegirs'ten **ateşkes teklifi** mektubu kuyruktan açılır; oyuncu kabul/ret edebilir.

## Oyuncu akışı

1. **Divan:** Herhangi bir şehir menüsünden *Visit the Divan (diplomacy)*. Ana menü 6 krallığın
   durumunu (antlaşma, güven, gün, savaş günü) ve elçi durumunu gösterir.
2. **Audience:** Bir krallık seçilir; o krallığa uygun elçi görevleri (ücretli: nezaket 30, antlaşma
   40, haraç 50, taziye 60 dinar) listelenir. Koşulu tutmayan görev görünmez (ör. savaş yoksa
   ateşkes; yas yoksa taziye; güven 65 altındaysa ittifak).
3. **Elçi yola çıkar:** Ücret düşülür, `envoy_courier` akışı **2 oyun günü** bekler. Süre dolunca
   sonuç hesaplanır: güven + günün deterministik havası + persuasion bonusu eşiği geçerse antlaşma/haraç
   imzalanır; rapor kuryeyle saatlik kuyruğa düşer. Aynı anda tek elçi yoldadır.
4. **Günlük dünya:** Her gün çiftlerin güveni az biçimde kayar; antlaşma günleri işler ve süre bitince
   bir basamak iner (ittifak→savunma→ticaret→ateşkes→barış); savaş yorgunluğu artar; yeterince
   yorgun/ılımlı taraf barış (ateşkes) ister; güven düşükse savaş ilan edilir; ateşkes/ticaret
   çiftlerinde sınır olayı çıkarsa antlaşma yırtılır; savunma paktı iki taraf ortak düşmana sahipse
   ittifaka yükselir.
5. **Haraç:** Savaşta 7+ gün geçmişse hedefe haraç talep edilebilir; başarırsa savaş biter, krallık
   30 gün boyunca günde 25 dinar öder. Oyuncu savaşta haraç teklif ederek de barış satın alabilir
   (15 gün × 25 dinar). Ödeme gününde kasa yetersizse antlaşma bozulur ve savaş ilan edilir.
6. **Taziye:** Yaslı saray (ör. başlangıçta Nords, 4 gün) taziye heyeti kabul eder; güven +12,
   yas biter. Yas süresi geçtikten sonra gelen heyet yalnız +3 güven getirir.
7. **Tercihler ve defter:** Kamp menüsünden *Divan: realm preferences* krallık AI kararlarını
   açıp kapatır (kapalıyken antlaşmalar yaşlanır, haraç işler; karar/herald/yas durur). Defterde
   savaş/ateşkes/ticaret/savunma/ittifak/sınır olayı/haraç/taziye sayaçları; "Hear the state of
   every kingdom pair" 15 çifti tek tek anlatır.
8. **Diyaloglar:** Bir lorda "What does your court say of the Divan's envoys?"; arena ustasına
   "Any word from the courts of Calradia?" (canlı savaş/antlaşma/elçi özeti).

## Derleme, doğrulama ve kayıt uyumu

```
target/debug/uw.exe check examples/parite_4
target/debug/uw.exe build --no-install examples/parite_4
pwsh examples/parite_4/dogrula.ps1   # check + build + kilit/çıktı duman testi
```

- `uw check`: **0 hata, 0 uyarı** (`ok: no errors`).
- `uw build --no-install`: Module System 1.171 kitiyle **32 çıktı dosyası** ~35 sn'de derlenir;
  kit uyarısı yoktur. Çıktı `target/uw-build/parite_4/staging/out/` altındadır.
- **Kayıt/uyum:** `slots.lock` oyuncu-krallık alanlarını (faction slot 185–192) ve `uwstore`
  sınıf sütunlarını kilitler; `flows.lock` `envoy_courier` akışına `fid = 1` verir; `variables.lock`,
  `quick_strings.lock`, `native.lock` (yalnız `game_start` eklentisi) ve `base.lock` (native) yazılır.
  Derleme raporu: **record effect: silent, old saves stay valid** (0 breaking, 0 warning).
  Kaydetme/silme/taşıma akışı yoktur; kilitler `dogrula.ps1` ile denetlenir.

## Kapsam: yapılanlar, yapılmayanlar, neden

**Yapıldı (uçtan uca):** ikili antlaşma tablosu ve güven/yorgunluk; tüm antlaşma merdiveni, savaş,
barış, sınır olayı, haraç (alma/ödeme + ödeme gecikmesi casus belli), yas/taziye; günlük deterministik
krallık AI kararları (ortak düşman şartlı ittifak dahil); saatlik mektup kuyruğu ve kabul/ret menüleri;
8 görevli elçi akışı ve raporları; şehir/kamp menüleri, tercihler, defter, iki diyalog; kilit dosyaları
ve duman testi betiği.

**Yapılmadı / bilinçli sınır (neden):**

- Native motorun savaş/barış betiklerini ezme yok; katman kendi tablosunu tutar, `game.relation` ve
  `script.change_player_relation_with_faction` ile ilişkiyi aynalar. Native AI'nin kendi savaşlarıyla
  tam eşleme oyun denemesi ve ayrı bir override tasarımı ister (K04 kapsamı: saf UW örnek).
- Elçi görsel bir kurye partisi değil, `wait 2 days` akışıdır; mektuplar saatlik tetikte açılır.
- Kral ölümü kancası yok: yas, başlangıç tohumu + günlük olasılıkla başlar; taziye yalnız bu pencerede anlamlıdır.
- Haraç tutarı/süresi sabittir (25 dinar × 30/15 gün); ordu gücü veya kasa ölçümü yerine güven, savaş
  günü ve günün havası kullanılır (saf UW, deterministik ve test edilebilir).
- Oyuncunun kendi krallığını kurması, meclis oylaması, kervan/vergi ekonomisi, sunum HUD'ı ayrı
  örneklerin (parite_1/2/3, company, merchant) işidir; burada diplomasi çekirdeği tutuldu.
- `crates/uw_core/tests/parity_suite.rs` yalnız parite_1–3'ü koşar; görev yazım izni yalnız
  `examples/parite_4/` olduğundan oraya test eklenmedi, duman testi `dogrula.ps1` olarak eklendi.
  `examples/README.md` listesine satır eklenmedi (yazım izni dışı).

## Oyunda denenecek adımlar (sahibi)

1. `uw build examples/parite_4` (kurulumlu) veya çıktıyı `Modules/` altına kopyalayıp yeni oyun başlat.
2. İlk saatte Vaegirs ateşkes teklifi mektubunun açıldığını gör; kabul ya da ret et.
3. Bir şehre gir, menüde *Visit the Divan (diplomacy)* seçeneğini aç; 6 krallık satırını ve
   Vaegirs audience'ında savaş/ateşkes/haraç seçeneklerini kontrol et.
4. Nords'a taziye heyeti gönder (60 dinar); elçi 2 gün sonra dönünce rapor mektubunu ve yasın
   bittiğini doğrula. Ardından haritada/şehirde 2 gün geçirip mektubun saatlik kuyruktan açıldığını gör.
5. Swadia'ya savunma paktı teklif et (güven 55, 40 dinar); 2 gün sonra sonucu oku.
6. Defterden "Hear the state of every kingdom pair" ile 15 çifti oku; kamp tercihinden AI'yı kapatıp
   1 gün sonra kararların durduğunu, antlaşma günlerinin işlediğini doğrula.
7. Bir lordla ve arena ustasıyla Divan diyalog satırlarını dene; kaydet/yükle sonrası güven,
   antlaşma günleri, elçi akışı ve mektup kuyruğunun korunduğunu gör.
