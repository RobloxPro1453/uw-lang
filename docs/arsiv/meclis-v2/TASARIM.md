# Büyük Meclis 2. aşama — tasarım (2026-11-29 gece, sahibi uyurken 04:25'te başlar)

> **Sahibinin sözü (2026-11-29 gece):** "Görülmüş en büyük meclis olsun. Uyandığımda muazzam bir başyapıt görmek
> istiyorum; roadmap yazımında devrim yapın. Sonucunda bitmiş ürünü göreyim: teorik olarak geriye yalnız uygulama, yalnız
> kod yazmak kalsın. Şimdiye kadarki her şey %100 doğru ya da çalışır değil; eskiyi %100 doğru kabul etme. 5 saatlik
> pencerenin tamamı kullanılabilir (yarım kalmasın diye %85 kuralları geçerli); alt ajan sınırı yok ama 10 Opus'u birden
> açmak limiti saniyede bitirir; gerekirse 5-6 saat sürsün."
>
> **Perspektif Anayasası her koltuğun ilk satırıdır:** Module System = Assembly, UW = Python. Derleyiciye mekanik kelime
> eklenmez; motor kelimeleri kitten gelir; sıfır tavan; hem Native üstü hem sıfırdan dönüşüm (AGENTS.md).

## Amaç ve bitti ölçüsü

Çıktı bir **yol haritası değil, bir yapım kitabı**: dilin tamamı teorik olarak kapanır; her adım "ne yazılacak, hangi
dosyaya, hangi testle, hangi sınavla" düzeyindedir; açık tasarım sorusu kalmaz (kalan her soru adı, seçenekleri, meclisin
önerisi ve hangi deneyle kapanacağıyla yazılır).

Bitti = şunların hepsi `docs/meclis/v2/` altında, HARITA'ya işli, `cargo test --test docs_map -p uw_cli` yeşil, commit + push:

1. `KARAR.md` — 2. aşamanın karar belgesi (koltuklar, çatışmalar, oylar, muhalefet şerhleri).
2. `DIL_V1.md` — **UW v1 dil şartnamesi**: sözdizimi (EBNF düzeyinde), tür/değer modeli, olay/zaman modeli (`wait`),
   modül/import/koşullu sistem, Native ezme/sarma, kayıt (save) uyumu, hata mesajları. Her yapı için P0 gerekçesi
   ("hangi genel ihtiyacı kapsatıyor, neden mekanik kelime değil").
3. Yeni `docs/ROADMAP.md` — A–O temel alınır, sınanır, gerekirse yeniden kurulur; her durakta: amaç, giriş koşulu,
   tasarım kararları (DIL_V1'e bağlı), alt adımlar (dosya/crate düzeyinde), test, oyun sınavı, risk, kayıt uyumu,
   bitti ölçüsü (komutla ölçülür), bağımlılık grafiği.
4. `SINAVLAR.md` — en az 6 **gerçek UW programı** v1 sözdizimiyle tam yazılmış (Alex başlangıcı, at yarışı, değirmen,
   gizlilik kütüphanesi, sinematik/VN `wait` ile, sıfırdan küçük tam dönüşüm). Programın yazılamadığı her yer = dilde
   boşluk = şartnameye geri döner.
5. `ESKI_DENETIM.md` — "doğru sanılan ama yanlış/yarım" bulguları (kod, belge, eski kararlar), her biri dosya:satır kanıtlı.
6. `.evrim/otonom/KARARNAMELER.md` güncellemesi; `docs/meclis/DEVIR.md` baştan; `docs/PROGRESS.md` tek kayıt.
7. Sahibine sade Türkçe sabah özeti (`docs/meclis/v2/SABAH.md`, 1 sayfa).

## Model ve tempo kuralı

- **Ana oturum (Opus) = başkan.** Gündemi kurar, dalgaları açar, sentezi ve son metni kendisi yazar.
- **Kanıt toplayıcılar = Sonnet** (ucuz, çok okur). **Koltuklar ve masalar = Opus** (düşünce kalitesi). **Biçim/çapraz
  kontrol = Haiku** (bağlantı, HARITA, tutarlılık).
- **Sıkı kota yönetimi (sahibi: "8 Opus 15 Sonnet ocağımıza incir ağacı diker"):** aynı anda **en çok 2 Opus + 3
  Sonnet**; her ajan bitince `get_usage` bakılır. Evre bütçeleri (5 saatlik pencerenin %'si): E0 5, E1 15, E2 15, E3 10,
  E4 10, E5 10, E6 10, E7 5. Bir evre bütçesini aşarsa sonrakiler küçültülür (koltuk 8→5, durak masası 15→5 grup, Opus
  yerine Sonnet); sayı değil kalite korunur. Alt ajan istemleri dar ve dosya yollu, dönüşler kısa. Haftalık kota %75'i
  geçerse yeni pencereye devam görevi kurulmaz, kalan iş DURUM.md'ye yazılır.
- **Eşikler:** %75 → yalnız açık evreyi bitir; %80 → yeni ajan yok; %85 → kapan (aşağıda). Tahmin: bir sonraki ajan
  pencereyi %85'in üstüne çıkaracaksa açılmaz.
- **Her dalga çıktısını diske yazar** (`docs/meclis/v2/calisma/<evre>/<ad>.md`) ve evre bitince commit edilir. Böylece
  pencere biterse hiçbir şey kaybolmaz.
- **%85 kuralı:** 5 saatlik pencere %85'i geçince yeni dalga açılmaz; açık ajanlar bitirilir, `calisma/DURUM.md`'ye
  "hangi evrede, sıradaki ne" yazılır, commit + push, ve **bir sonraki pencere yenilenince devam eden tek seferlik
  zamanlanmış görev** kurulur (aynı istem, "DURUM.md'den devam et"). %90 çıkış çizgisi.
- Alt ajanlar kısa özet döndürür (≤40 satır); uzun metin dosyada kalır. Başkan dosyaları gerektiğinde okur.

## Evreler

### Evre 0 — Gündem (başkan, ~%5)
Girdileri oku (DEVIR, `v1/KARAR.md`, ROADMAP, VISION, `dil/CORE-v0.md`, `dil/DIL_TAMAMLAMA_TEFTISI.md`, CHECKUP üstü,
`.evrim/otonom/NOTLAR.md` ve KARARNAMELER). `calisma/GUNDEM.md`: ~14 tema, her temaya soru listesi ve kanıt kaynakları.

### Evre 1 — Kanıt dalgası (14 Sonnet, 3 dalga; ~%20)
Her tema bir ajan; **teori yok, yalnız dosyadan kanıt** (dosya:satır). Her biri: "bugün gerçekte ne var", "belgede
söylenip kodda olmayan", "kodda olup yanlış/yarım olan", "17 modda bu konu nasıl çözülmüş (en az 3 örnek)".
Temalar: (1) `uw_core` sözdizimi/ayrıştırıcı, (2) tür/değer/ifade modeli ve sabit nokta, (3) olay/tetik/kanca ve
zaman, (4) 28 tablo ve kayıt şemaları, (5) Native ezme/birleştirme/staging, (6) decomp + `uw view`, (7) kapsam iddiası
(1013/1060 gerçekten kullanılabilir mi), (8) sunumlar/UI, (9) menü/diyalog, (10) savaş: mission template/agent/takım,
(11) kayıt (save), slot, veri yapıları (liste/sözlük), (12) araçlar: CLI, hata mesajı, VS Code, log, (13) 17 mod derlemi:
gerçek modların ihtiyacı olup yol haritasında olmayanlar, (14) CHECKUP oyun sonuçları + Qwen bulguları + eski sınavlar.

### Evre 2 — Koltuklar, 1. tur: körlemesine öneri (8 Opus, 2 dalga × 4; ~%20)
Her koltuk bütün kanıt özetlerini + ROADMAP'i okur, **ötekileri görmeden** kendi tam önerisini yazar (dil + yol):
1. Dil mimarı (Python/C++ benzetmesi, genellik)  2. Derleyici mühendisi (IR, durum makinesi, `wait` derlemesi)
3. Motor uzmanı (Warband davranışı, kitten kanıt)  4. Sıfırdan tam dönüşüm modcusu
5. Native üstü küçük mod yazan sahibi (kolaylık, "oh be" ölçüsü)  6. Risk ve veri kaybı (save uyumu, Native bozma)
7. Kırmızı takım: Anayasa ihlali avcısı (gizli mekanik kelime, uydurma ad)  8. Sınav tasarımcısı (her durağa program)

### Evre 3 — Çapraz sorgu (8 Opus, 2 dalga; ~%15)
Her koltuk iki başka koltuğun önerisini okur (çember: 1→2,3 … 8→1,2) ve **itiraz + kabul + birleştirme önerisi** yazar.
Başkan çatışma tablosunu çıkarır (`calisma/CATISMA.md`): her çatışmada iki taraf, kanıt, açık soru.

### Evre 4 — Uzlaşma masaları (5–6 Opus/Sonnet karışık; ~%10)
Her büyük çatışma için ayrı masa (ör. `wait` modeli, koşullu sistem, Native ezme, tür modeli, durak sırası): taraf
koltuklar + kırmızı takım; çıktı tek karar + muhalefet şerhi. Başkan `DIL_V1.md` taslağını yazar.

### Evre 5 — Durak masaları (15 Sonnet, A–O, 4 dalga; ~%15)
Her durak bir ajan: DIL_V1 taslağına bağlı tam ayrıntı (amaç, alt adımlar dosya/crate düzeyinde, test, sınav, risk, save
uyumu, ölçü, bağımlılık). Başkan birleştirir → yeni ROADMAP taslağı.

### Evre 6 — Karşı sınav (4 Opus + 2 Haiku; ~%10)
- **Sınav yazarları (2 Opus):** `SINAVLAR.md`'deki 6 programı v1 sözdizimiyle baştan sona yazar; yazılamayan her satır →
  boşluk listesi → başkan şartnameyi düzeltir (en çok 2 döngü).
- **Uygulanabilirlik denetçisi (1 Opus):** her ROADMAP adımı "yalnız kod işi" mi? Açık tasarım sorusu kaldıysa işaretler.
- **Kanıt denetçisi (1 Opus):** KARAR ve ROADMAP'teki iddiaları rastgele örnekleyip dosyadan doğrular.
- **Haiku ×2:** bağlantılar, HARITA, terim tutarlılığı, Türkçe sadelik.

### Evre 7 — Son oy ve yazım (başkan + 8 koltuktan kısa oy; ~%5)
Her koltuk tek paragraf: kabul / şerhli kabul / ret + neden. Başkan son metinleri yazar, kararnameleri işler,
`docs_map` testi, commit, `git push origin master:main`, `SABAH.md`.

## Sahibinin sabah göreceği

- `docs/meclis/v2/SABAH.md`: bir sayfalık sade özet — ne kararlaştırıldı, dil v1'de neler olacak, yol haritası kaç
  durak/adım, hangi eski şeylerin yanlış çıktığı, sahibine kalan tek tük karar (varsa), ilk kod turu ne olacak.
- Yanında tam metinler: `DIL_V1.md`, yeni `ROADMAP.md`, `SINAVLAR.md`, `KARAR.md`, `ESKI_DENETIM.md`.
- Pencere yetmediyse: `calisma/DURUM.md` hangi evrede kalındığını söyler ve devam görevi kurulmuş olur (09:20 sonrası).

## Bilgisayarı kapatma (sahibinin isteği)

**Güncel kural (sahibi, gece):** iki görev var (04:25 ve 09:25 devam). İlk görev yalnız meclis bittiyse kapatır; devam
görevi ise **her durumda, saat ne olursa olsun, en son adım olarak** kapatır (iş önce commit + push). Aşağıdaki eski metin
yalnız ilk görev için geçerlidir.

Meclis **tamamen bitince** (bitti listesinin hepsi, test yeşil, commit + push başarılı, `git status` bu işin dosyalarında
temiz): `shutdown /s /t 300 /c "UW meclis bitti"` ile bilgisayar 5 dakika sonra kapatılır. Meclis yarıda kaldıysa ve bir
devam görevi kurulduysa **kapatılmaz** (devam görevi açık bilgisayar ister). Devam görevi kurulamadıysa iş DURUM.md'ye
yazılır, push edilir ve bilgisayar yine kapatılır.
