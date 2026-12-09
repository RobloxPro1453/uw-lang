# `.txt` → UW Yol Haritası (Decompile–Recompile)

> **Durum (2026-12-09): X1–X4 prototipi çalışıyor.** `uw decompile [folder] [--out <dir>]` komutu
> eklendi (`crates/uw_cli/src/decompile.rs`, motoru `crates/uw_decomp/src/txt/`): Native kopyasında
> 9113 bloğun tamamı yapılandırılmış (eski sözdizimi, geri derlenebilir), 20 tabloda 8981 kayıt;
> Light & Darkness kopyasında 685 script dahil tamamı yapılandırılmış, bilinmeyen kod yok, hata yok.
> Çıktı: `<folder>/uw/` altında `<table>.uw` + `records/<table>.uw` + `rawops.json` (GUI-ready
> döküm) + `REPORT.txt`. Kalan boşluklar: op tablolarının (scripts/menus/dialogs/...) kayıt
> gövdelerindeki skaler alanlar (X3c devamı), ses/müzik etiket adlarının kısmi geri kazanımı,
> X5 bayt eşitliği kapısı (decompile çıktısından proje kurup `.txt` karşılaştırma).
>
> **UW Studio (2026-12-10, Tauri):** penceresiz çekirdek `crates/uw_studio` (lib, binary yok);
> masaüstü uygulama `studio/` altında Tauri v2 + React. Decompile tarayıcısı `<mod>/uw/`
> çıktısını okur (`rawops.json`, biçimi `uw-rawops/1` + `<table>.uw` / `records/*.uw`
> metinleri): `engine.rs` saf model+xref (pencere/disk yok), `storage.rs` disk okuma,
> sunum `studio/src/panels/Decompile.tsx` (Tauri kabuğu `studio/src-tauri/`). Blok kimliği
> istikrarlı `label` dizesidir, metin konumu değildir — dil değişimi yalnız
> yükleyici/yazıcıyı etkiler, model aynen kalır. Eski egui kabuğu arşivde:
> `docs/arsiv/uw_studio_egui_kabugu/`.
>
> Durum: canlı plan (2026-12-09, sahibi istedi). Biçim `docs/ROADMAP.md` ile aynıdır (amaç, giriş
> koşulu, adımlar, sınav, kayıt uyumu, riskler, bitti ölçüsü, bilerek yapılmayan, iş tahmini);
> durak harfi **X**'tir. Bu harita ROADMAP'in G durağının `.txt` girişli karşılığıdır; G5'teki bayt
> eşitliği ölçüsünü aynen kullanır, ondan ayrı ölçü icat etmez.
> Sahibi: "bodoslama okyanusa atlamak değil; GPS'li gemiyle çıkmak." Her adımın girdisi, ölçüsü ve
> bitiş şartı önceden yazılıdır; iş yaparken karar verilmez, burada karar verilir.

## 0. Amaç ve kapsam

**Amaç:** Eski Warband modlarının tamamını — kaynağı (`.py`) olanı da yalnız derlenmiş `.txt`'i
olanı da — temiz, düzenlenebilir UW projesine çevirmek; çevrilmiş projeden yeniden derlenen
`.txt`'lerin aslıyla bayt bayt aynı olduğunu kanıtlamak.

**Neden:** Kaynaksız modlar bugün dokunulamaz durumdadır (sayıdan ibaret `.txt`'ler). Kaynaklı
modlar da Module System Python eziyetiyle durur. İkisi de UW'ye geçerse modcu aynı dille
geliştirir, eski modlar yaşar.

**Bitiş ölçüsü (bu haritanın kapısı):**
1. Native + Viking Conquest + 17 kaynaklı modun `.txt` setinde `txt → UW → txt` gidiş-dönüşü:
   dosya bazında bayt eşitliği (farklar sınıflandırılmış, anlam farkı 0).
2. Çevrilmiş Native ile yeni oyun açılır, kayıt atılır/yüklenir (kimlik = sıra kanıtı, X6).
3. Her mod için çevirim raporu: okunan blok/kayıt %, bilinmeyen işlem kodları (her biri nedenli).
4. `docs/HARITA.md` + ROADMAP G çapraz bağı güncel; bu belge X8'de ROADMAP'a durak olarak gömülür.

**Bugünkü zemin (ölçüldü, 2026-12-09):**

| Yol | Bugünkü durum |
|---|---|
| `.py` kaynağı → UW (eski sözdizimi) → geri | Çalışıyor: `uw roundtrip` 9113 blok %100 yapılandırılmış; kayıtlar 12815/12815 birebir |
| Native dökümü → derleme (canlı prob) | 6194 dosya/12815 kayıt, 39 sn; 34 `.txt`'ten 33'ü bayt aynı, `strings.txt` 105 bayt fark (kök nedeni X0'da) |
| Aynı iş çekirdek dilde (`uw view` yazıcısı) | Native işlem satırlarının %10,8'i (9176/85308) güzel çekirdek satırı oluyor |
| `.txt` okuyucu | **Yok** — bu haritanın bütün işi budur |
| Eldeki örnekler | Native (Steam, 34 `.txt`), Viking Conquest (Steam, 35 `.txt`), 17 kaynaklı mod (`.py`'ları duruyor) |

## 1. Dil değişimi analizi (önce bunu oku — roadmapin kilidi budur)

### Değişmeyecekler (donmuş varsayılan)
- **Motor biçimi:** `.txt` formatları Warband'ın kendi biçimidir; UW dili ne olursa olsun aynı
  kalır. Okuyucu bir kez yazılır, bir daha değişmez.
- **DIL_V1 şartnamesi** (`docs/meclis/v2/DIL_V1.md`): motor kelimeleri kitten gelir (§2 kapalı
  liste), `new`/`override` kayıt biçimi (§12), `ms {}` kaçış kapısı (§18), kayıt sözleşmesi
  "kimlik = sıra" (§15). Bunlar meclissiz değişmez.
- **Ara ürün:** `RawOp` listesi (kod + operandlar) ve kayıt değerleri. Sözdiziminden bağımsızdır.

### Değişebilecekler (etkisi ve önlemi)
| Ne değişebilir | Etkisi | Önlem (bu haritada) |
|---|---|---|
| **S3 sadeleştirme meclisi**: kısa yazımlar (`menu`/`talk` takma adı), `troop`/`agent` tek nesne, G4 olay adları, `;` yazımı… (gündem: `docs/meclis/v2/S3_GUNDEM.md`) | Yalnız **yazıcı çıktısının güzelliği** değişir. Kural: takma ad aynı AST'ye iner; anlam değişmez | Okuyucu `RawOp` üretir, metin basmaz. S3 neye karar verirse versin yazıcı yeniden basılır; okunmuş veri aynen kalır |
| **F yazıcı kalıpları** (`uw_core::view` desenleri bugün %10,8) | Çekirdek çıktının kapsadığı satır oranı büyür | X4'te iki çıktılı tasarım: eski sözdizimi (tam) + çekirdek (kısmi, kalan `ms {}`/ham) |
| **G göçü**: eski ön yüzün (`uw_syntax`/`uw_lower`) **silinmesi** (G9) | **En büyük risk:** eski sözdiziminde basılmış UW metinleri bir gün derlenmez olur | Kalıcı arşiv metin **değildir**: kaynak `.txt` + `RawOp` dökümü (atlas-benzeri JSON) + `.lock` dosyaları saklanır. UW metni her zaman yeniden üretilebilir türevdir; çıktının üstüne "hangi yazıcı bastı" etiketi yazılır. G9 kapısında X8 toplu yeniden basım koşulur |
| **H**: `ms {}` bağlama (§18 uygulama), `ti_*` tablo eşlemesi (45 kanca) | Bilinmeyen/her şeye uymayan satırların düşeceği yer kesinleşir | X2/X4 "bilinmeyen satır = işaretli ham" kuralıyla başlar; H bitince aynı satırlar `ms {}` olur, veri değişmez |
| **B/C kalanları**: türler, `class`, `when` sistemi yazımları | Kaydetme eşitliğini etkilemez; çıktı okunabilirliğini etkiler | Eşitlik kapısı (X5) sözdizimi sürümünden bağımsız ölçülür: o günkü yazıcıyla bas, o günkü derleyiciyle bayt karşılaştır |
| **§20 deney sonuçları** (sayı genişliği, `s68+`, `pos` z dönüşü…) | Sayı **yorumları** değişebilir | Okuyucu ham sayıyı korur; yorum yazıcıda yapılır. Yorum kuralı değişirse yalnız yazıcı güncellenir |
| **std** yazımları (`ui.bar` vb.) | Sunum bloklarının basım biçimi | Aynı: yazıcı katmanı |

**Özet:** Dil değişimi *eşitliği* bozamaz, yalnız *güzelliği* etkiler. En tehlikeli değişim
(G9, eski ön yüz silinmesi) bile arşiv kuralıyla etkisizleşir: `.txt` ve `RawOp` dökümü durduğu
sürece her çıktı yeniden basılabilir. Bu yüzden bu harita "bugünün sözdizimine kilitli UW dosyaları
üretmek" değil, **"kaynağı ne olursa olsun aynı ara ürüne inmek"** işidir.

## 2. Tasarım kararları

1. **Kendi kendini çözen paket:** Her tablonun `.txt` sırası = kimlik sırasıdır (kitin
   `find_object` indeksi). `scripts.txt`'deki `script#138`, o dosyanın 138. kaydının başlığıdır.
   `variables.txt` = `$global` sırası, `quick_strings.txt` = `@metin` sırası. Ek sözlük gerekmez;
   atlas yalnız **işlem adı ↔ kod** sözlüğü için kullanılır (kit sözlüğü, moddan bağımsız).
2. **Etiket çözümü:** Operand `etiket << 56 | sıra`. Etiketler kitin `header_common.py` /
   `process_operations.py` tanımıdır; değerleri bizde kayıtlıdır
   (`kit-meta/easy/constants.json`, `tag_*` + `opmask_*` + `op_num_value_bits=56`).
   Canlı doğrulandı (2026-12-09): Native `scripts.txt` ilk işlemleri atlas ile birebir
   (`faction#14` = `fac_player_supporters_faction`, `variable#883` = `$g_player_luck`).
3. **Kayıpsızlık ilkesi:** Bilinmeyen işlem kodu, tanınmayan alan, çözülemeyen operand
   **sessizce atlanmaz**; ham hâliyle ve nedeni raporda işaretli düşer. (Mevcut davranış:
   `decompile.rs` bilinmeyen kodu `unknown operation` yorumu olarak yazar.)
4. **Komut:** `uw import <mod klasörü> [--out <proje>]` (yeni komut; `uw new --from native` kalıbı).
   Çıktı proje düzeni mevcut `uw_decomp/project` ve `build_project` ile aynıdır (kayıtlar
   tablo/tür dosyalarında, `slots.lock`/`variables.lock`/`quick_strings.lock` korunur).
5. **Çevirim raporu:** Her çalıştırmada mod başına insan-okur rapor: okunan blok/kayıt sayısı,
   bilinmeyen kod/girdi listesi (sayı + örnek konum), sürüm farkları, `strings.txt` `_` uyarısı.
6. **İki çıktı aynı ara üründen:** Eski sözdizimi (bugün derlenir) ve çekirdek görünüm (kısmi).
   İkisi de aynı `RawOp` dökümünden basılır; biri öbürünün yerine geçmez.

## 3. Duraklar

### X0 — Envanter, örnek seti ve karşılaştırma altyapısı (giriş: yok, hemen)
- [ ] Örnek seti sabitle: Native (Steam `Modules/Native`, 34 `.txt`) + Viking Conquest
  (35 `.txt`) + `strings.txt` farkının kök nedeni (105 bayt; probda ilk 8 satır aynı — farkı bulup
  sınıflandır: sıra mı, kodlama mı — X3a'da kapanır).
- [ ] Bayt karşılaştırma testi iskeleti: iki `.txt` klasörü → dosya dosya bayt eşitliği + ilk fark
  konumu raporu (G5'teki `native_project` ölçüsünün `.txt` karşılığı).
- [ ] Sürüm tablosu: her dosyanın ilk satırı (`scriptsfile version 1`, `troopsfile version 2`,
  `soundsfile version 3`…) — okuyucu sürüm alanına göre dallanır; eski modların (1.153) sürüm
  farkları örneklerle listelenir.
- **Bitti ölçüsü:** Karşılaştırıcı iki aynı klasörü %100 eşit raporluyor; örnek set hash'leri testte.
- **Tahmin:** 1 oturum.

### X1 — Etiket çözücü + ilk op blok okuyucu (`scripts.txt` pilotu)
- [ ] `save_statement_block` biçimi: blok başı işlem sayısı, sonra `(kod, argüman sayısı, operandlar)*`.
- [ ] Etiket çözümü → `RawOp` (`Str` operandlar isimle: değişken `$ad`, yerel `:l<n>`,
  kayıt `script.<ad>` biçiminde değil, mevcut atlas karşılığıyla — `decompile.rs` bunu zaten basar).
- [ ] `variables.txt` + `quick_strings.txt` eşlemesi ($global adı, @metin içeriği).
- [ ] Test: Native `scripts.txt` → `RawOp` listesi **atlas'taki script bloklarıyla birebir**
  (610 script, karşılaştırma blok bazında; bilinmeyen kod envanteri ayrı listede).
- **Risk:** Blok başındaki sayı yorumu (`675` — uzunluk alanının biçimi `process_operations.py`
  `save_statement_block`'tan kopyalanır, tahmin edilmez).
- **Bitti ölçüsü:** 610 scriptin tamamı çözülür ya da her çözülemeyen tek tek nedenli.
- **Tahmin:** 1–2 oturum.

### X2 — Kalan op tabloları okuyucuları
Her tabloda iş aynıdır: blokları bul, X1 çözücüsüne ver.
- [ ] `menus.txt` (seçenek koşul/sonuç blokları gömülü) → mevcut `extract/menus.rs` karşılığı
- [ ] `conversation.txt` (`dialogsfile version 2`) + `dialog_states.txt` → `extract/dialogs.rs`
- [ ] `simple_triggers.txt`, `triggers.txt` → `extract/triggers.rs`, `extract/presentations.rs`
- [ ] `mission_templates.txt` → `extract/mission_templates.rs` (tetik listeleri iç içe)
- [ ] Test: her tabloda Native `RawOp`'ları atlas ile blok blok eşit; toplam blok sayısı
  `uw roundtrip`'in 9113'lük referansını tutturur **ya da** her eksik blok nedenli listelenir.
- **Bitti ölçüsü:** 9 op-lu tablonun tamamında blok eşitliği (bilinmeyenler nedenli).
- **Tahmin:** 2 oturum.

### X3 — Kayıt tabloları okuyucuları (27 tablo)
Her tablo: `process_<tablo>.py` yazım biçimi birebir okunur; alanlar `kit-meta/records/*.toml`
şemasına bağlanır. Tanınmayan alan **ham-rest** olarak korunur (atlas tarafında bugün de böyle:
örn. troops 9/16 alan tipli — referans oranlar `uw roundtrip` records çıktısındadır).
- [ ] **X3a basit listeler:** `strings`, `skills`, `factions`, `info_pages`, `map_icons`,
  `quests`, `music`, `skins`, `postfx_params`, `sounds` (v3). (`strings.txt`'teki `_` → boşluk
  geri çevirimi + asıl `_` uyarı listesi; X0 farkının kapanışı burada.)
- [ ] **X3b varlıklar:** `troops` (v2), `items`, `parties`, `party_templates`, `scenes`,
  `scene_props`, `meshes`, `particle_systems`, `animations`. Yüz kodu/hex alanlar `bits` olarak
  ham korunur (DIL_V1 §4.3/§12: 256-bit literal; yorum yazıcıda).
- [ ] **X3c kalan kayıtlar:** `scripts`, `menus`, `dialogs` (kayıt alanları), `mission_templates`,
  `presentations`, `simple_triggers`, `triggers`, `tableau_materials` (X2 bloklarıyla birleşir).
- [ ] Test: tablo başına Native kaydı okunur → yazdırılır → atlas değeriyle eşit (mevcut
  `records::roundtrip_table_with_blocks` ölçüsünün `.txt` girdili hâli).
- **Kayıt uyumu:** Sıra olduğu gibi korunur; `.lock` dosyaları `.py` yolundakiyle aynı kuralla
  yazılır (kimlik = sıra hiç değişmez, X6'da oyunda kanıtlanır).
- **Bitti ölçüsü:** 27 tablonun tamamında kayıt eşitliği ya da her alan nedenli ham.
- **Tahmin:** 3–4 oturum (X3b en büyüğü).

### X4 — Yazıcı bağlantısı: ara üründen UW projesine
- [ ] Eski sözdizimi çıktısı: mevcut `decompile.rs` + `records.rs` (X1–X3 çıktısı bunlara girer;
  yeni yazıcı yazılmaz). Çıktı dosyalarına yazıcı sürüm etiketi (`// uw import … eski-biçim` gibi).
- [ ] Çekirdek görünüm çıktısı: `uw_core::view` Viewer'ı ile kısmi basım; yazılamayan satır
  işaretli ham (G2/`ms {}` gelince aynı satır `ms {}` olur — ara ürün değişmez, §1).
- [ ] `uw import <klasör>` komutu + çevirim raporu (§2 madde 5) + boş olmayan hedef klasöre
  yazmama kuralı (mevcut `uw new` davranışı).
- [ ] Test: import edilmiş proje `uw build` ile derleniyor (`.py` kökenli prob zaten kanıt:
  `uw new --from native && uw build`, 39 sn).
- **Bitti ölçüsü:** Native klasörü import edilir, proje derlenir, 27 modül `.txt`'i üretilir.
- **Tahmin:** 1 oturum.

### X5 — Bayt eşitliği kapısı (bu haritanın ana ölçüsü)
- [ ] Native: 34/34 dosya bayt aynı **veya** her fark sınıfı yazılı (sıra/boşluk/anlam; anlam farkı 0 şart).
- [ ] Viking Conquest: aynı ölçüm (gerçek kapalı mod; sürüm farkları çıkarsa §5 karar noktası).
- [ ] 17 kaynaklı mod: `.py → txt` (kitrun) ile `txt → UW → txt` çift yönlü karşılaştırma —
  kaynaklı modlarda `.txt` yolu ikinci doğrulama kaynağı olur.
- [ ] Ölçü tablosu bu belgeye işlenir; ROADMAP G5 ile aynı sayılar kullanılır (tek ölçü, iki kapı).
- **Bitti ölçüsü:** Üç sette de anlam farkı 0; bayt farkları sınıflı ve nedenli.
- **Tahmin:** 1 oturum (+ bulgulara göre düzeltmeler).

### X6 — Oyun sınavları ve kayıt kanıtı (sahibiyle, 2 dakikalık adımlar)
- [ ] Çevrilmiş Native: yeni oyun aç, savaş, kaydet, yükle — eski `.sav` açılır mı (sıra kanıtı).
- [ ] Viking Conquest çevrimi: sahibi 2 dakikalık deneme (CHECKUP'a yazılır: "ne gözlenir →
  sonuca göre ne").
- [ ] Her bulgu `docs/KNOWLEDGE.md`'ye `[DENEY tarih]`; kapanan CHECKUP maddesi silinir.
- **Bitti ölçüsü:** 2/2 sınav (Native `.sav` turu + Viking denemesi).
- **Tahmin:** 1 oturum kod + sahibi denemesi.

### X7 — Toplu çevirim (bütün modlar)
- [ ] `uw import` toplu kip: klasör ağacı tarar, mod başına rapor üretir (başarı %, bilinmeyenler).
- [ ] Eldeki envanter: Steam `Modules/` altındaki derlenmiş modlar + `warband-opensource-mods`
  17 mod (kaynaklılar X5'ten geçtiyse toplu koşu yalnız rapor üretir).
- [ ] Her modda kapanan her bilinmeyen op/kayıt biçimi H1/G listelerine beslenir (sessiz geçme yok).
- **Bitti ölçüsü:** Envanterdeki her mod için yazılı rapor; oranlar bu belgeye işlenir.
- **Tahmin:** 1–2 oturum.

### X8 — Çekirdek çıktıya geçiş (F/G/H ile senkron; bu haritanın son durağı)
Giriş koşulu: G3/G4 (yazıcıların çekirdeğe taşınması) ve F yazıcıları — bu harita onlara
**bağımlı değildir**, onlarla **senkron olur**:
- [ ] Eski ön yüz silinmeden (G9 öncesi) bütün çevrilmiş projeler çekirdek yazıcıyla yeniden
  basılır (ara ürün durduğu için bedava); bayt eşitliği X5 ölçüsüyle yeniden koşulur.
- [ ] Bilinmeyen satırlar `ms {}`'e taşınır. §18 uyarı kuralı (UW karşılığı varken uyar) devrede.
- [ ] Bu belge ROADMAP'a "X" durağı olarak gömülür; buradaki ölçüler G/F kapılarıyla birleşir.
- **Bitti ölçüsü:** Çekirdek çıktıyla da X5 kapısı (anlam farkı 0) yeşil.
- **Tahmin:** G3/G4 işinin içinde; ayrıca 1 oturum.

### X9 — (İsteğe bağlı güzellik turu; kapı değildir)
- Yerel isim kestirimi: `:l0` → bağlamdan ad (`party_get_slot` sonucu `:party` gibi) + kestirim
  raporu (kesin/tahmini ayrımı; tahmin işaretli yazılır, sahibi düzeltir).
- Oyun adı takma adları (mevcut `names.rs` atlas tarafında var; `.txt` tarafında tablodan türer).
- Kayıt başlıklarına Türkçe kısa açıklama (`kit-meta/aciklama` — `.py` yolunda zaten basılıyor).

## 4. Ölçüm tablosu (bugün → hedef)

| Ölçü | Bugün | Hedef | Durak |
|---|---|---|---|
| `.txt` op bloğu okunabilen | 0 (okuyucu yok) | Native'de 9113/9113 blok eşit ya da nedenli | X1–X2 |
| Kayıt tablosu `.txt` okuyucu | 0/27 | 27/27 (alanlar tipli ya da nedenli ham) | X3 |
| Native `.txt → UW → txt` bayt aynı dosya | `.py` yolundan 33/34 | 34/34 ya da farklar sınıflı | X5 |
| Viking Conquest çevirimi | — | Anlam farkı 0 | X5–X6 |
| Çekirdek (güzel) çıktıda yazılan satır | %10,8 | F/G ile büyür; kapı X8'de anlam farkı 0 | X8 |
| Toplu envanter raporu | — | Eldeki her mod için yazılı | X7 |

## 5. Riskler ve karar noktaları

**Riskler**
1. **Eski mod sürümleri:** 1.153 dönemi `.txt` sürüm alanları farklı olabilir → okuyucu sürüm
   alanına göre dallanır (X0 tablosu); bilinmeyen sürüm = hata + rapor, tahmin yok.
2. **WSE / mod uzantısı işlemleri:** Standart dışı kodlar atlas'ta yoktur → işaretli ham düşer,
   X7 raporunda listelenir; anlamlandırma bu haritanın işi değildir (bilerek yapılmayanlar).
3. **≥2⁵⁶ düz sayılar:** Operanddaki büyük düz sayı etiket sanılabilir → ayırt, işlemin atlas
   parametre türüyle yapılır (`ops.json` params); tür "sayı" ise düz sayı kalır.
4. **`strings.txt` `_` belirsizliği:** Boşluk geri çevirimi kayıplıdır (asıl `_` ayırt edilemez)
   → uyarı listesi çıkarılır; bayt eşitliği bu dosyada not olarak sınıflandırılır (X3a).
5. **Eski ön yüze kilitlenme:** §1'deki G9 riski → arşiv kuralı (`.txt` + `RawOp` dökümü + lock)
   en geç X4'te uygulanır; X8'den önce eski biçim tek çıktı değildir.
6. **Sıra bozulursa `.sav` bozulur:** Kimlik = sıra hiç değişmez; X6 oyun sınavı kanıttır,
   varsayım değil.
7. **Büyük mod performansı:** Okuyucu akış okur (satır satır), bütün dosya belleğe alınmaz.

**Karar noktaları (deney → sonuç → seçenek)**
- X1'de Native scriptleri atlas ile tam eşleşmezse → fark sınıfı yazılır, okuyucu kuralı
  `process_operations.py`'dan düzeltilir; eşleşme zorla tutturulmaz.
- Bilinmeyen kod oranı herhangi tabloda %2'yi geçerse → kod listesi H1'e beslenir, o tablo
  "anlamlı" sayılmaz; X5 kapısı o tabloyu ayrıca raporlar.
- X0'da `strings.txt` farkı `_` kodlamasındansa → X3a geri çevirimi + uyarı; başkayasa kök neden
  bulunmadan X5'e geçilmez.
- Viking'de sürüm sürprizi çıkarsa → sürüm dalı eklenir ya da mod "nedenli kısmi" raporlanır;
  ikisi de yazılır, sessiz kısmi yok.

## 6. Sıralama ve ROADMAP ilişkisi

```
X0 → X1 → X2 ┐
        X3 ──┴→ X4 → X5 → X6 → X7 ──→ X8 (F/G/H ile senkron)
                    ▲
        G5 aynı bayt ölçüsü (tek ölçü, iki kapı)
```

- **X0–X4 bağımsız başlar:** F/G/H bitmesini beklemez; çıktı eski sözdizimindedir (derlenir).
- **X8 bağımlıdır:** G3/G4 çekirdek göçü ve F yazıcılarıyla aynı işi paylaşır; ayrı efor yazılmaz.
- ROADMAP'taki G durağı bitince bu haritanın X8'i onunla birleşir; X0–X7 G'den önce de bitmiş olabilir.

## 7. Bilerek yapılmayanlar
- Yerel değişken isimlerinin aslına dönüşü (bilgi `.txt`'te yoktur; X9 kestirim işaretlidir).
- Python kaynağı üretimi (çıktı UW'dir; `.py` geri yazmak amaç değildir).
- WSE/mod uzantısı işlemlerinin anlamlandırılması (ham korunur, raporlanır).
- `languages/` çeviri `.txt`'leri ve `Data/` kopyaları (kod değildir; proje olduğu gibi taşır).
- `map.txt` okuma/yazma (harita motor verisidir; `docs/bilgi/harita.md` ayrı konudur).

## 8. İş tahmini (toplam)
X0: 1 · X1: 1–2 · X2: 2 · X3: 3–4 · X4: 1 · X5: 1 · X6: 1 · X7: 1–2 · X8: G'nin içinde + 1.
**Toplam ≈ 10–13 oturum** (eski-biçim çıktı hedefiyle; çekirdek güzellik F/G/H takvimiyle senkron,
bu haritanın eforu değildir).

## 9. İlk adım (sahibi onaylayınca)
X0: örnek seti sabitleme + karşılaştırıcı iskeleti + `strings.txt` farkının kök nedeni.
Çıktı: ölçü tablosunun ilk satırları dolar; X1 aynı oturumda başlanabilir.
