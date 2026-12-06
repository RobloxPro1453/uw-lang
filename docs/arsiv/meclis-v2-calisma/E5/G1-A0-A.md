# Evre 5 · Grup 1 — A0 (Native belleği + Anayasa temizliği) ve A (saha gerçeği)

> Zemin: CATISMA U8–U15, `E2/6-risk.md` (K1/K2, R1–R3, R15–R16), `E3/3-sorgu.md` §0 (D1–D7), `E3/6-sorgu.md`, `E2/7-kirmizi.md` §2A,
> `E4/M1-wait.md` §6 (W1–W5), `E4/M3-ezme.md` §6/§7. Kod yolları bu oturumda `grep` ile doğrulandı. **Kit klasörüne yazılmaz.**
> **Kimlik eşlemesi (A için):** eski A1 başlangıç → **A2**, eski A2 yarış → **A3**, eski A3 değirmen → **A4**, eski A4 gizlilik → **A5**,
> eski A5 deney kuyruğu → **A6**, eski A6 araç → **A1** (öne alındı), eski A7 Qwen → **A7**.

---

## A0 — Native belleği ve Anayasa temizliği (acil; iki şerit, tek kapı)

**Amaç:** UW'nin yazdığı hiçbir slot/yazmaç/kayıt konumu Native'in yazdığı ya da hesapladığı konuma düşmez; derleyici Rust'unda
Native'e ait ad kalmaz. İki şerit: **A0-a** bellek (K1, K2, K3, hardwired eksikleri, olay–tablo eşlemesi; CATISMA U8/U9/U11),
**A0-b** metin (cooldown kalıntısı, `lib.rs:178`, `alt`, mesajlar, kapalı kelime listesi testi; U10/U12).
**Neden şimdi / sıra gerekçesi:** K1 bugün canlı ve kayda gider: `examples/alex/slots.lock` `[troop] uwlist_*` 162..253, oysa
`module_constants.py:950-953` ilişki dizisi `slot_troop_relations_begin = 0` .. `trp_heroes_end` (463) ve Native `troop_set_slot(troop1,
troop2_id + 0, …)` (`module_scripts.py:40387-40394`). K3: `[party] mill = 250` = `slot_town_trade_good_prices_begin` (`module_constants.py:540`);
`lower/mod.rs:1225` `highest_slot` yalnız adlı `slot_<tür>_*` sabitini sayar (party için 249). Testler yeşil çünkü yalnız numara kararlılığını ölçüyorlar.
B (metin/liste/`class` depolaması), C ve D bu durağın depo kuralına dayanır (E2/6 kırmızı çizgi 1: A0 bitmeden yeni depolama yapısı yok).
**Giriş koşulu:** yok (ilk iş). Düzeltilene dek `docs/CHECKUP.md` ACİL maddesi gereği yeni liste/alan eklenmez.

**Tasarım kararları:** U9 (bellek kuralı: (a) UW verisi → `uwstore_<n>` gizli askerleri, sütun düzeni, slot 0'dan, Native'in son kaydından sonra; (b) gerçek
nesne alanı → `kit-meta/slot_bases.toml` tabanı; (c) "UW ataması Native aralığına düşmez" testi) · U8 (yazmaç: `s64-67`, `pos63` her durumda yasak;
önce Deney 14) · U10 (iki şerit, ortak kapı) · U11 (olay–tablo eşlemesi) · U12 (kapalı kelime listesi) · U13/R15 (`.lock` yok + önceki derleme = hata) ·
K1 tavanı = `trp_heroes_end` (E3/3 D2), asker sayısı DEĞİL (6'nın "max(kit, asker sayısı)" önerisi reddedildi, kayıt şişer). Depo askerinin Native'e
çarpmaması: Native asker döngüleri adlı `*_end` işaretlerinde biter (E3/3 D4), `[new_troops]` zaten Native'in son kaydından sonradır.

**Adımlar**
- [ ] **A0.1 Kit tarayıcı (veri üretici).** Yeni `py/slot_bases.py` (kitin staging kopyasında `-B -E -s`; `py/atlas_dump.py` kalıbı) → `kit-meta/slot_bases.toml`:
      tür → dolu slot aralıkları = adlı `slot_<tür>_*` sabitleri ∪ her `<begin> + ofset` dizisi (`store_add/val_add … slot_*_begin`, ofset aralığı kitten:
      eşya → `trade_goods_begin..end`, asker → `..heroes_end`, faction → `kingdoms_begin..end`); town/center/village = party. Elle düzenlenmez.
      Test: `crates/uw_core/tests/slot_bases.rs` (party için taban ≥ `slot_town_trade_good_productions_begin (500) + mal sayısı`; troop için ≥ 463; dosya iki kez üretilince bayt aynı).
- [ ] **A0.2 `highest_slot` veriden.** `crates/uw_core/src/lower/mod.rs:1225` `slot_bases.toml` okur, önek sayımı silinir (`E3/6` 7 §2A #6-7). `above_kit` (`:538`) yeni tabanla.
      Test: `crates/uw_core/tests/slots_lock.rs` genişler ("party alanı 250'ye düşmez", "troop alanı < 464'e düşmez").
- [ ] **A0.3 Depo (`uwstore_<n>`).** `lower/mod.rs:793-824` (`list_holder` = kitin ilk askeri `trp_player`) kalkar; listeler `[new_troops] uwstore_<n>` gizli askerinde
      (`tf_hero|tf_inactive`, kitin `temp_array_*` kalıbı `module_troops.py:1788-1791`), sütun düzeni, slot 0'dan; depo başına sütun sınırı derleyici sabiti (ön değer 256;
      Deney 13 büyüğünü kanıtlarsa artar), dolunca yeni depo askeri. Mevcut `uwtext_*` (`:3846`) aynı şemaya. Test: `crates/uw_core/tests/lists.rs` (indeks taşması, çok liste),
      altın test `list_store` (üretilen `module_troops.py` + `troop_set_slot` hedefi `trp_uwstore_0`).
- [ ] **A0.4 Kit tarama kapısı.** `crates/uw_core/tests/native_ranges.rs`: alex + her nesne türünde alan/liste/metin içeren fixture derlenir; üretilen her slot numarası `slot_bases.toml` kümesinde
      DEĞİL ve her depo askeri id'si `native.baseline.json` son asker id'sinin üstünde (**"UW ataması Native aralığında = 0"**). Tüm 27 tablo için tür başına bir satır.
- [ ] **A0.5 Kilit göçü ve R15.** Çakışan eski satırlar (`examples/alex/slots.lock`: 12 liste + `[party] mill`) bir kez yeniden numaralanır: `uw build --relock-native` (açık bayrak; bayraksız derleme hata
      verir, hangi satırların kayda zarar verdiği listelenir, "KAYIT KIRAR" raporu); eski satır `retired = true` kalır. `.lock` yok ama `target/uw-build/<ad>/staging` önceki derlemeyi gösteriyorsa
      derleme **hatası** (`crates/uw_cli/src/core_build.rs`). Test: `crates/uw_cli/tests/golden` yeni `lock_missing_error`, `lock_conflict_report`; `slots_lock.rs` "yalnız büyür" kalır.
- [ ] **A0.6 Yazmaç ölçümü (Deney 14 sonrası).** `py/registers.py` → `kit-meta/registers.toml` (kitin hiç yazmadığı/okumadığı `s`/`pos`/`reg`); `lower/mod.rs:455,3075` (`s60..s67`) ve `:3004-3007`
      (`pos56..63`) havuz sabitleri buradan okunur. **Deney 14** (`s68`/`pos64` yaz-oku): *olumluysa* havuz `s68+/pos64+` (sakla/geri yükle yok); *olumsuzsa* ölçülmüş havuz + çağrı grafiği statik pencere,
      yalnız Native ortasında koşan koddan önce `str_store_string_reg`/`copy_position` ile sakla/geri yükle (K9, `M3` §1). `s64-67`, `pos63` her iki dalda yasak; havuz taşarsa derleme hatası.
      Test: golden `register_pool_native_free` (diyalog `talk` satırında `{s65}` korunur), `native_ranges.rs` yazmaç kolu.
- [ ] **A0.7 Hardwired eksikleri.** `kit-meta/hardwired.toml` + `crates/uw_decomp/tests/hardwired_t122.rs`: menü 1 `start_phase_2` (E2/3 G16), 15 sabit diyalog durumu (`process_dialogs.py:68`),
      animasyonlar (`module_animations.py:77`; tablo düzeyi `fill = "kit"`), faction 3 (`module_factions.py:24`). Test: kit ID dosyasıyla konum eşit (M3 §7.1 ile aynı iş, burada veri).
- [ ] **A0.8 Olay–tablo eşlemesi (U11).** `py/hooks_meta.py` yanına `header_triggers.py` "can only be used in" yorumunu ayrıştıran üretici → `kit-meta/event_tables.toml`; `lower/mod.rs` `on <olay>`
      yanlış tabloda → derleme hatası + doğru tablo önerisi. Test: golden `error_event_wrong_table`; `crates/uw_core/tests/events.rs` (her kit olayı için tablo var).
- [ ] **A0.9 Rust'ta Native adı = 0.** `crates/uw_cli/src/core_build.rs:35,217-233` `MULTIPLAYER_PREFIX` → hedef şablon kit verisinden (şablon bayrak/giriş alanı ya da `kit-meta/core/targets.toml`
      `base = native` varsayılanı); `lower/mod.rs:968-1000` `player_aspect` üç yönü `kit-meta/core/aspects.toml`; `record_ref` yoksa sessiz atlama yerine uyarı (E2/7 #6-7).
      Test: `crates/uw_core/tests/no_native_names.rs` (Rust kaynağı `native.baseline.json` kimliklerini + `multiplayer_`, `main_party`, `trp_player` sözlüğünü içermez; test dosyaları ve `kit-meta/` hariç).
- [ ] **A0.10 Anayasa metin temizliği (A0-b).** (1) `cooldown`: `ast.rs:87-88,105-107`, `parse.rs:534-559`, `lower/mod.rs:174,1366-1373` silinir (sıradan tanımlayıcı olur; `var x cooldown` genel "bilinmeyen sözcük");
      (2) `lower/mod.rs:2176-2177` mesaj "use a ready-time variable (`mission.time + 2 seconds`) or `every`"; `lower/time.rs:160` yorum; `tests/time.rs:207-220` ve `lower_core.rs:139` güncellenir;
      (3) `lib.rs:178` `overrides` belgesi `disable(native.character_creation)` örneğinden arındırılır (alan M3 §7.7'de kalkar; bugün yorum "bir menüyü yerinde değiştirir/kapatır" biçimine);
      (4) `kit-meta/core/properties.toml:43-53` `alt` takma adı kalkar, `left_alt`/`right_alt` kit adı kalır (örnekler `examples/alex/features/sprint.uw` okunur, **değiştirilmez**: sahibi dosyası,
      uyarı notu DEVIR'e); (5) `lower/ui.rs:308`, `uw_cli/src/main.rs:50,66,80`, `tui.rs:328` örnek metinleri mekanik adı öğretmez ("label text").
      Test: `cargo test -p uw_core` (cooldown artık genel hata), `docs_map`.
- [ ] **A0.11 Kapalı kelime listesi (U12) + belirlenimcilik (R16).** `kit-meta/core/words.toml` (bugünkü `parse.rs` `at_word`/`match` kelimeleri; `screen/menu/talk/reply/extend/new` "geçici/takma" sütunuyla) +
      `crates/uw_core/tests/word_contract.rs` (`parse.rs`'te listede olmayan kelime dalı = kırılır; dil kelimesi kit adıyla çakışamaz = mevcut `kit_vocab.rs`). `crates/uw_cli/tests/determinism.rs`:
      alex iki kez derlenir, staging bayt aynı. **Not:** kelime listesi B0 (kelime ekleme/çıkarma) ve M1/M3 kararlarıyla güncellenir; bu adım bugünkü kümeyi dondurur.

**Oyun sınavı (E3/6 birleştirme, koltuk 8): A0-1 "Native belleği"** (tuş/yer): yeni oyun `alex` → Praven meyhanesinde yoldaş kirala (npc1) → yoldaşla diyalogda ilişkiyi değiştir (kit betiği
`script_troop_change_relation_with_troop`; geçici `features/relcheck.uw` sınav dosyası ilişkiyi mesajla gösterir) → **J** (sıralama listesi) ile `uwlist_sort_nums` yaz → kaydet-yükle → ilişki mesajı ve J listesi aynı
çıkmalı. İkinci adım (K3): köyde ilk ticaret malının fiyatını gör, değirmen kur, fiyat değişmemeli; kaydet-yükle → aynı. Üçüncü (K2): bir köy büyüğüne `talk` satırı ekli diyalogda "Yes, {s65}." hitabı bozulmamalı.

**Kayıt uyumu:** bilinçli **kırıcı** (VISION :71 izin verir; kayıtlar biriktikten sonra taşımak pahalı): `slots.lock` liste/`mill` satırları yeniden numaralanır, eski `.sav` içindeki liste/değirmen değerleri kaybolur
(rapor "KAYIT KIRAR"). `variables.lock`, `quick_strings.lock` dokunulmaz. Sonraki her durak için: alan eklemek yalnız büyür.

**Riskler:** depo askeri Native döngüsüne girerse → A0.4 testi + Deney 13 (`troop_set_slot x 5000` .sav boyu) · `s68+` yoksa havuz küçük → Deney 14, taşarsa derleme hatası (sessiz düşme yok) ·
Native `pos63`'ü bloklar arası tutar (`module_scripts.py:18580`) → yasak, test · `slot_bases.toml` bayatlar (kit sürümü) → üretici testi + kit hash'i dosya başında ·
alex kayıtları kırılır → sahibine sade açıklama, yalnız bayrakla.

**Bitti ölçüsü:** `cargo test -p uw_core --test native_ranges --test slot_bases --test no_native_names --test word_contract` yeşil; `cargo test -p uw_cli --test determinism --test golden` yeşil;
`cargo test --workspace` yeşil; `grep -rn "cooldown" crates --include=*.rs` yalnız test/yorum dışı 0; sınav A0-1 oyunda 1/1. Kapsam sayısı tek rakam yazılmaz (R13: adlandırılan / lower edilen / altın / oyunda).
**Bilerek yapılmayan:** `triggers.lock` (Deney 8 sonucu E'ye; basit tetik durum tutmaz, `module_simple_triggers.py:13`) · satır-şeridi (stride) düzeni (reddedildi) · `override`/`wrap` (E) ·
`ui.bar` std'ye taşıma (C) · `uw_syntax` emekliliği (E son adım). **İş tahmini:** 3 oturum (A0.1-A0.5: 1,5; A0.6-A0.9: 1; A0.10-A0.11: 0,5).

---

## A — Saha gerçeği: oyunda görülen her şey çalışsın ya da nedeni bilinsin

**Amaç:** Önce hatayı görmeye yarayan araç; sonra sahibin bulduğu 5 sorunun kök nedeni (genel çözümle) ve oyunda bekleyen her sınav kapanır; motor davranış deneyleri tek turda ölçülür ki sonraki duraklar ölçülü motor
bilgisine dayansın. Yeni dil yapısı yok (yalnız hata düzeltmesi, araç ve ölçüm).
**Neden şimdi / sıra gerekçesi:** 9 sınav oyunda denenmeden yeni kat çıkmak kum üstüne bina. "Seçenek neden yok" sorusu elle teşhisle 3 oturum yedi (`E2/5` §2.9): araç **A'nın ilk adımı**; her sonraki durak bununla ucuzlar.
A0 önce çünkü A6 deney turundaki liste/alan sınavları K1'den etkilenir. **Giriş koşulu:** A0 bitti (A0.4 kapısı yeşil, A0-1 oyunda geçti).

**Tasarım kararları:** U15 (`uw build --debug` çekirdekte, koşul parçalama yalnız yan etkisiz ifadede, `uw log`) · U14 (altın test + kit derlemesi; `uw_sim` B0'da, burada yok) · U8 (deney 14) · U13 (kayıt etkisi) ·
M1 §6 W1–W4 ve M3 §6 deneyleri bu durağın deney turuna alınır. **Değirmen bulgusu:** üretilen koşul DOĞRU (`target/uw-build/alex/staging/module_game_menus.py:77-93`: `store_troop_gold` → `val_mul 1000` → `ge 500000`,
sonra `call_script script_uw_mill_has_mill` → `eq 0`; seçenek `village` menüsünün sonuna `add_option`); sınav kendi koşuluna uymuyor: `examples/alex/main.uw:20` `player.add_gold(400)` ama `features/mill.uw:19` `>= 500` (bina 400 altınla
**hiç** görünmez; CHECKUP "500+ altın varken" diyor, sahibin gerçek altını belirsiz). Bu yüzden eski A3.1 "derleyici şüphelisi" büyük olasılıkla yanlış; yine de A1 aracı bunu yeniden gösterir (adım A4.1). `examples/alex` bu durakta **okunur, değiştirilmez**
(düzeltme sahibinin dosyalarında sahibinin onayıyla; derleyici kodunda değil).

**A1 Araç (ilk adım)**
- [ ] **A1.1** `--debug` çekirdekte: `crates/uw_cli/src/build.rs:25` `debug` bayrağı `crates/uw_core/src/lib.rs` `LowerOptions`'a geçer (bugün yalnız menü kimliği basıyor, `main.rs:41`).
      Her `menu` seçeneği, `talk` satırı ve `when`'li `on`/`every` için koşul `and`/`or` zincirinde **parçalanır** (yalnız yan etkisiz ifade ve yan etkisiz `fn`; yan etkili çağrı bulunursa
      parçalanmaz + derleme notu). Üretilen: menüde `menu enter`'da bir kez, olayda 2 sn'de bir (gizli global, `variables.lock`'a girer) şu satır: `[uw mill.uw:20] village/build_mill hidden: player.gold >= 500 NO (400); has_mill(current_town) == 0 yes`.
      Normal derlemede sıfır maliyet (altın test: bayraksız çıktı değişmez). Test: golden `debug_menus` yanına `debug_option_split`, `debug_when_split`, `debug_impure_not_split`.
- [ ] **A1.2** Derleme hata biçimi (`crates/uw_diag`): `dosya:satır:sütun`, kaynak satırı, işaret, "ne yapmalı" cümlesi (E2/5 §2.9 örneği). Test: `crates/uw_cli/tests/golden` `error_*` çıktıları yeni biçimle güncellenir.
- [ ] **A1.3** `uw log`: Warband'ın `rgl_log.txt` dosyasını (Warband klasörü; `--modules` yolundan türetilir) okur, son oturumun betik hatalarını `script_uw_<özellik>_<ad>` → `dosya:satır` eşler
      (derleme `target/uw/sourcemap.json` yazar), LLM'e yapıştırılacak kısa paket basar. **Biçim kitten bilinmiyor:** önce A1.4'ün bilerek hatalı modu gerçek bir `rgl_log.txt` üretir; fixture oradan alınır.
      Test: `crates/uw_cli/tests/fixtures/rgl_log_sample.txt` ile altın test.
- [ ] **A1.4** Bilerek hatalı mini mod (`examples/log_probe/`, UW dosyası: liste dışı indeks + var olmayan betik çağrısı): sahibi bir kez açar → `rgl_log.txt` kopyası fixture olur. Oyun adımı: yeni oyun, görülen satırı sahibi yapıştırır.

**A2 Başlangıç akışı + C ekranında ad (sahibin 1. ve 5. maddesi; büyük olasılıkla tek kök)**
- [ ] **A2.1** Araştırma: 17 modda `start_game_0`, `start_phase_2`, yaratmasız başlayan modlar; motorun "yaratma bitti" koşulu. Kanıt `docs/bilgi/baslangic-akisi.md`'ye [KİT]/[DERLEM] etiketiyle.
- [ ] **A2.2** Deney 1 (`set_player_troop` ile önceden hazır birliğe geç, sonra `change_screen_map`; E2/3 §7.1) + menü 0 `change_screen_map` + statları `game.start`'ta verme: tek küçük UW programı, A6 turuna.
      Sonuç ya genel dil yolu (kit kelimeleriyle; yeni kelime yok) ya da kanıtlı **motor sınırı** (KNOWLEDGE [DENEY], VISION bitiş çizgisi notu).
- [ ] **A2.3** Test: `crates/uw_core/tests/start_flow.rs` ve `examples/alex` altın derleme testi başlangıç menü satırlarını sabitler. Oyun sınavı A-1 (aşağıda).

**A3 Yarış bayrakları yere otursun:** [ ] A3.1 `features/race.uw` bayrak konumu `pos.z_to_ground_level` ile (derleyici değişmez; dosya sahibin onayıyla). [ ] A3.2 `docs/UW_KILAVUZU.md` konum bölümüne "nesneyi yere indir" örneği.
**A4 Değirmen:** [ ] A4.1 A1.1 aracı çalışınca sahibin alex'ine bir kez oyunda bak: `--debug` satırı altın 400 olduğunu gösterir (beklenen) → düzeltme `mill.uw` 500 → 300/400 (sınav kendi ön koşulunu kurar, E2/8 §2) ya da `main.uw` başlangıç altını 500+.
      [ ] A4.2 Seçenek yine yoksa (altın yeterken): Native `village` menüsünde 21+ seçenek sınırı [HİPOTEZ] — derlemde en çok seçenekli menü ve motor sınırı tek deney (A6 #17); `$current_town` köyde dolu mu (`uw explain`).
      [ ] A4.3 Test: golden `menu_option_fn_cond` (koşul `and` + kullanıcı `fn`, bugünkü doğru çıktıyı sabitler; hatayı DEĞİL doğruluğu kanıtlar).
**A5 Gizlilik kütüphane gibi:** [ ] A5.1 `stealth.uw` → `lib/sight.uw` `fn sees(watcher, target) -> number` (mesafe, görüş hattı, eğilme; düşman = kit takım kelimeleri, `not is_ally` değil), sistem kendiliğinden çalışmaz.
      [ ] A5.2 Kullanım örneği bugünkü dille: yalnız `mission_template` koşulunda `if` ile (koşullu sistem `when` C'de). [ ] A5.3 Sınav A-4.

**A6 Deney turu (tek sıralı sayfa; her deney ≤5 dk, tek gözlem; `docs/CHECKUP.md`)**
- [ ] **A6.0** Çekirdekte yazılamayan deneyler (5, W-wait, 8, 15, I1) için tek kullanımlık ham yama yükleyici: `uw build --experiment <dosya.py>` staging'de UW çıktısından sonra `uw_runtime.py` işlevlerini (`replace_body/prepend_ops/append_ops`) uygular;
      rapora "DENEY YAMASI" basar; üretim derlemesinde bayrak yok. Test: golden `experiment_patch`.
- [ ] **A6.1** Sayfa şu sırada (tüm kaynak: E2/3 §7 deney 1-12, E3/3 13-15, M1 W1-W4, M3 §6, S1, I1; kopyalar birleştirildi): her satır "ne gözlenir → sonuca göre ne"; sonuç `docs/bilgi/`'ye [DENEY], satır CHECKUP'tan silinir.

| # | Deney | Kod | Sonuç → karar |
|---|---|---|---|
| 1 | A0-1 Native belleği (yoldaş ilişkisi + liste + köy fiyatı) | alex | geçmezse A0.3/A0.2 kökü |
| 2 | Deney 14: `s68`/`pos64` yaz-oku | çekirdek | olumlu → havuz üst bölge (A0.6); olumsuz → ölçülmüş havuz |
| 3 | Deney 13: `troop_set_slot <depo> 5000`, .sav boyu, yükleme | çekirdek | büyük slot kayda giriyor/şişiyorsa depo sütun sınırı küçülür |
| 4 | Deney 4/K9-oyun: köy büyüğü + `{s64}` metni, sonra "my Lord" | çekirdek | hitap bozulursa atlas canlılık ölçüsü genişler |
| 5 | Deney 1: `set_player_troop` + `change_screen_map` | çekirdek | A2 çözümü |
| 6 | Deney 2/W2: haritada aralık 0 basit tetik sayacı; duraklamada/menüde | çekirdek | M1 harita adımlayıcısı biçimi |
| 7 | W1/Deney 12: görevde 60 sn sonra `store_current_hours` | çekirdek | değişiyorsa E-M1 uyarısı kalkar |
| 8 | W3: aralık 0 haritada 16×5 durum, harita FPS düşüşü | çekirdek | >%2 ise saatlik dağıtıcıya katla |
| 9 | Deney 7/W4: `wait`'li kayıt (haritada 2 gün; görevde 30 sn) | ham yama (A6.0) | kalan süre; kuşak iptali günlüğü |
| 10 | Deney 3: `start_background_presentation A` + `start_presentation B` | çekirdek | HUD menü ekranında kalır mı |
| 11 | Deney 5: `game_get_troop_wage` yalnız `reg0` / yalnız `trigger_result` / ikisi / iki kez | ham yama | `hooks.toml` kanalı daralır mı, son yazan kazanır mı (M3 K5) |
| 12 | Deney 6: yeni `"@…"` metni öne ekle, eski kaydı yükle | çekirdek | quick string kayıtta mı (B1.8) |
| 13 | Deney 8: eski tip `triggers` `ti_once`, kaydet, tetiği kaydır, yükle | ham yama | `triggers.lock` gerekir mi |
| 14 | Deney 9: `menu_demo` (eski ön yüz `override/change option/remove option`) | eski ön yüz | M3 §7.10 görünüm eşitliği |
| 15 | Deney 10: `try_for_range 0..N` N=1e5/1e6/1e7 donma süresi | çekirdek | `while c max N` varsayılan sınırı (U3) |
| 16 | Deney 11/S1: derle, kaydet; alan+liste+asker ekle, derle; eski kaydı yükle | çekirdek | "kayıtlar çalışıyor" cümlesinin önkoşulu; gerileme setinin 6. adımı |
| 17 | Deney 15 + E-3: boş gövdeli `game_*` ya da eksik betik; kit kaydı elle değişti → parmak izi | ham yama | I1 `required = true` listesi; M3 K7 |
| 18 | I1 kodsuz: boş taban (`base empty`, dil kodu yok) → yeni oyun, savaş, kasaba, ücret | ham yama (kit boş modül) | hangi hardwired/`game_*` gerekir (M3 K11/K12) |
| 19 | Menü seçenek sınırı: `village` menüsüne 25. seçenek | çekirdek | A4.2 hipotezi |
| 20 | Eski kuyruk: telefon, notlar, kamp, sinematik, VN, dost selamı, yeni asker, ağaç, hesap makinesi, Excel, sıralama, envanter, ekran X/Esc | alex (tuş/yer CHECKUP'ta) | her geçmeyen için kök + altın test |
- [ ] **A6.2** Sahibi oynar; geçmeyen her madde için kök neden + düzeltme + altın test (mod koduysa mod kodu). **A6.3** Sonuçlar KNOWLEDGE/`docs/bilgi/`'ye [DENEY]; sınav listesi işaretlenir.

**A7 Qwen kalanları:** [ ] A7.1 P4 `kit-meta/aciklama` fiil karşıtlığı testi (`add/remove`, `get/set`, `enable/disable`). [ ] A7.2 P5 metin sayı yazmacı ifade başına 52'den (`quick_strings.lock` büyümesi durur). [ ] A7.3 P6 `and_or_not`,
`if_else_chain` altın testleri çekirdek dilde de. [ ] A7.4 `cond_not` çok koşulda `this_or_next` gözden geçirme (`lower/mod.rs:3530-3554`). [ ] A7.5 `const` süre ifadede (`mission.time + REST`).

**Oyun sınavı** (E2/8 §3): **A-1 Alex** (yaratma yok ya da kanıtlı sınır → Praven sokağı, ad/yüz sabit, Alt ile koş, çubuk; kaydet-yükle → C ekranında "Alex"; `L` ile `uw log` 0 hata) · **A-2 At yarışı** (numpad 4: 3 bayrak yerde, sırayla, süre; numpad 5 en iyi beş; yükle → aynı) ·
**A-3 Değirmen** (köyde seçenek → altın düşer → ertesi gün +20; yükle → o köyde seçenek yok) · **A-4 Görme tek yer** (yalnız seçilen sahnede uyarı, sokakta sessiz) · **A0-1** (yukarıda).
**Kayıt uyumu:** A'da yeni kalıcı yapı yok; A1.1 debug'ın 2 sn global'i `variables.lock`'a yalnız ekler; A4 `party.mill` yeni taban (A0.5). **S1 (Deney 16)** burada ilk kez ölçülür ve gerileme setinin kalıcı 6. adımı olur (derle-değiştir-yükle).
**Riskler:** `rgl_log` biçimi bilinmiyor → A1.4 fixture önce · `--debug` mesajı karede spam → 2 sn kısıtı + yalnız menü girişinde · sahibin deney hızı (R17) → tek sayfa, ≤5 dk, 20 satır · sınav dosyalarını düzeltmek `examples/alex`'e dokunur → sahibin onayı, derleyici kodu ayrı.
**Bitti ölçüsü:** `cargo test --workspace` yeşil; `uw build examples/alex --debug` değirmen satırını basar (golden); A6 sayfasındaki 20 satırın hepsi "geçti / kanıtlı motor sınırı / kökü düzeltilip geçti"; `uw log` sahibin bir gerçek hatasında işe yaradı;
sınav A-1…A-4 + A0-1 oyunda x/5; A6 sonuçları KNOWLEDGE'ta [DENEY]. **Bilerek yapılmayan:** yeni dil yapısı (`when`, `wait`, `override`) · `uw_sim` (B0) · krallık sınavı (E) · `uw why` (E2/5'te ayrı öneri, A dışı).
**İş tahmini:** 4-5 oturum kod (A1: 1,5; A2-A5: 1,5; A6.0: 0,5; A7: 1) + sahibi ile 2 oyun seansı (A1.4 ve A6 turu, her biri ~1 saat).
