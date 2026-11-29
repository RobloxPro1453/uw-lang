# E3 / Koltuk 3 (motor) — çapraz sorgu: koltuk 4 (sıfırdan) ve koltuk 6 (risk)

> Anayasa: Module System = Assembly, UW = Python; mekanik kelime yok, motor kelimeleri kitten. Etiketler E2/3 ile aynı:
> **[KİT]** dosya:satır (kit = `Module_system 1.171/`), **[DERLEME]** `target/uw-build/alex/staging/`, **[DENEY gerekli]**.

## 0. Kitten doğrulama sonucu (sorgunun dayanağı)

| # | İddia | Sonuç | Kanıt |
|---|---|---|---|
| D1 | 6/K1: `slot_troop_relations_begin = 0`, ilişki slotu = öteki askerin id'si | **DOĞRU** | [KİT] `module_constants.py:953`; `module_scripts.py:40390-40394` (`store_add troop2 + begin` → `troop_set_slot troop1`, iki yönlü) |
| D2 | İlişki dizisinin üst ucu | **`trp_heroes_end` (=463)**, 1074 değil | [KİT] `module_constants.py:950` "`troop_slots_reserved_for_relations_start = 165` … might change", yorum ":952 lords … to around 290"; [DERLEME] `ID_troops.py:464` `trp_heroes_end = 463`. UW `uwlist_*` 162..253 bu aralığın **içinde** ⇒ K1 kesin |
| D3 | **Yeni (K3): parti alanı da çakışıyor** | **CANLI HATA** | `examples/alex/slots.lock` `[party] mill = 250`; [KİT] `module_constants.py:540` `slot_town_trade_good_prices_begin = 250`, `module_scripts.py:3742-3745` slot = 250 + (eşya − `trade_goods_begin`). Köyde değirmen kurmak (`mill = 1`) o köyün **ilk ticaret malının fiyat çarpanını 1 yapar** ve kayda gider. Ayrıca `:479` `…productions_begin = 500` |
| D4 | 6/§2.1: `uwstore_*` gizli asker, slot 0'dan | **Motorda güvenli (şartlı)** | [KİT] `module_troops.py:1788-1791` `temp_array_a/b/c` (`tf_hero|tf_inactive`, "used as arrays") aynı deyim; [DERLEME] `trp_uwtext_notes_*` 1072-1073 zaten bu yolda. Native'in asker döngüleri **adlı uç işaretlerinde** biter (grep: `active_npcs_end` 125, `kingdom_ladies_end` 29, `heroes_end` 17, `merchants_end`…; listenin sonuna giden döngü yok). Native `troop_set_slot`'u yalnız kendi bildiği askerlerde çağırır ⇒ listenin sonundaki depo askerinin slotlarına Native yazmaz |
| D5 | 4/§2.2: hardwired 61 kayıt | **EKSİK** | [KİT] `module_animations.py:77` "**All** of the animations are hardcoded" (HW yalnız `anim_stand`); `process_dialogs.py:68` 15 sabit diyalog durumu (`start`, `close_window`, `party_encounter`…) — 4'ün R4'ünü kapatır: **motor sabiti**; menü 1 `start_phase_2` (E2/3 G16) HW'de yok |
| D6 | 4/§2.6: eksik `game_*` için "en basit geçerli değer" | **KİTTE YOK** | Kitte "eksik betik" davranışı yazmıyor; motor kancayı adla arar (hooks.toml). Uydurma varsayılan = Kesin kural 4 riski [DENEY gerekli: I1] |
| D7 | 6/K2: konum havuzu `pos56-63` | DOĞRU, ağırlaştı | [KİT] `module_scripts.py:18580` "Do not change **pos63** until quest is accepted": Native `pos63`'ü **bloklar arası kalıcı** kullanıyor; UW'nin `pos63`'e yazması görevi bozar |

## 1. Koltuk 6 (risk)

**Kabul**
1. **K1 ve A0 aciliyeti.** D1-D2 doğruladı; D3 ile kapsam büyüdü (troop **ve** party). "Testler yeşil, oyunda sessiz
   veri bozulması" tam isabet: kilit numara kararlılığını ölçüyor, Native ile çakışmayı ölçmüyor. A0'a onay.
2. **`uwstore_*` + sütun (struct-of-arrays) düzeni.** Motorda karşılığı kitin kendi `temp_array_*` deyimi (D4); alan
   eklemek hiçbir slotu kaydırmaz. Benim E2/3 §3.1'deki satır-şeridi (stride) önerim kayıt açısından kötü: bırakıyorum.
3. **`disable` = boşalt, `native.lock` parmak izi, `.lock` kaybı = hata.** G15 (kimlik = sıra) ile birebir; R15
   (lock yoksa ama staging varsa hata) motorun hiçbir kayıt sürüm denetimi olmamasının tek telafisi.

**İtiraz**
1. **Gerçek nesne alanı tabanı "max(kit sabiti, asker sayısı) + yedek" yanlış ölçüt.** İlişki dizisinin ucu asker sayısı
   değil `trp_heroes_end` (D2: 463 ≠ 1074). Asker sayısına çıkarmak her askerin slot dizisini ~1075'e büyütür: ~1075
   asker × 1075 slot; slot dizisi kayda yoğun mu yazılıyor bilinmiyor ⇒ kayıt şişmesi riski [DENEY gerekli: tek askere
   `troop_set_slot x 5000`, .sav boyu]. Ayrıca kural yalnız askerlere bakıyor; D3 partide aynı hatayı gösterdi.
2. **"`highest_slot` yalnız önek sayıyor" orta olasılık değil, kesin (R3 → K3).** `begin + hesaplanan ofset`
   dizileri (`val_add/store_add …, slot_*_begin`) önek taramasıyla görünmez. Tarama, ofsetin **değer aralığını** da
   kitten çıkarmalı (eşya → `trade_goods_begin..end`, asker → `..heroes_end`, faction → `kingdoms_begin..end`).
3. **`triggers.lock` (R8) için deney önceliği düşük.** [KİT] `module_simple_triggers.py:13` "simple triggers don't
   store state"; asıl risk eski tip harita `triggers` (E2/3 G3). Deney 8'i oraya yönelt; basit tetik sırasını kilitlemek
   için A0'ı bekletme.

**Birleştirme (6 ↔ 3)**
- **Bellek kuralı (tek):** (a) UW'nin kendi verisi (liste, `class`, metin, `wait` yerelleri) → `uwstore_<n>` askerleri,
  sütun düzeni, slot 0'dan, kilitli; depo askerleri tablonun **en sonuna**, bütün Native `*_end` işaretlerinin
  arkasına. (b) Gerçek nesne alanı (`var troop.x`, `var party.x`…) → taban = **kit taramasının o nesne türü için
  bulduğu en yüksek "yazılabilir" slot + 1** (adlı sabitler ∪ her `begin + ofset` dizisinin `begin + max ofset`'i;
  ofset aralığı kitten), kilitlenir. (c) Derleme testi: "UW'nin hiçbir ataması bu kümeye düşmez" (6'nın testi, D3
  dahil). (d) Sıfırdan tabanda tarama yalnız içe aktarılan kütüphanelere bakar (Native betiği yoksa ilişki dizisi yok).
- **Yazmaç kuralı:** önce [DENEY] `s68+`/`pos64+` motorda var mı; varsa UW havuzu kitin adlandırmadığı üst bölgeye
  (çakışma sıfır, ölçü gerekmez); yoksa 6'nın canlılık ölçüsü + çağrı sınırında `str_store_string_reg` sakla/geri yükle.
  `pos63` (D7) ve `s64-67` her iki durumda yasak.

## 2. Koltuk 4 (sıfırdan)

**Kabul**
1. **Hardwired yerleri derleyici tutar, modcu ad verir (§2.2).** Motor kaydı sırayla okur (G15); "yer tutucu" fikri
   motorda çalışır: aynı konumda, aynı alan şekliyle bir kayıt olması yeter, adın önemi yok.
2. **`mission_template` tanımı + gövdedeki tetik o şablona (§2.5).** Motor biçimine birebir (kitin giriş demeti,
   `module_mission_templates.py:14-33`); benim §3.3-i "yer" kanalımla aynı iş.
3. **`game_*` için tek kural, kanal hooks.toml'dan (§2.6) ve `like` isteğe bağlı kayıt literal'i (§2.1).** 49 kancayı
   ve 27 tabloyu tablo-özel kod olmadan kapsar; motor açısından yalnız şema alan sırası önemli.

**İtiraz**
1. **Hardwired listesi 61 değil ve "alanları kitin aynı kaydından al" bağımlılık çeker.** D5: bütün animasyonlar
   (`module_animations.py:77`), 15 diyalog durumu (`process_dialogs.py:68`), menü 1, faction 3 (`module_factions.py:24`),
   49 `game_*` betik adı. Ayrıca Native'in `trp_player`'ı `fac_player_faction`'a, eşyalara, sahnelere başvurur ⇒ yer
   tutucuyu Native'den kopyalamak boş tabana Native kayıtlarını sızdırır. Yer tutucu **asgari geçerli kayıt** olmalı
   (alanlar şema `default`'undan, başvurular hardwired kayıtlara), Native kopyası değil.
2. **Eksik `game_*` için "kitin en basit geçerli değeri" uydurmadır (D6).** Motor bir kancanın betiği yoksa ne yapar
   bilinmiyor; varsayılan gövde motorun kendi varsayılanından farklı davranış üretebilir (ör. hız çarpanı 0 = parti
   durur). Kural: I1 deneyine dek eksik kancaya **Native'in gövdesi** konur (kitten, uydurma değil) ve bilgi satırı
   basılır; deney "motor eksik betiği atlıyor" derse hiç yazılmaz.
3. **Native tabanda dönüşlü kancaya `on` = hata, `override` yaz** — yarı doğru. Native'de `game_*` gövdeleri dönüşten
   önce yan etki de yapar; 6 varsayılanı `wrap` diyor, ben `override … native()`. Üç ayrı sözdizimi kalırsa modcu
   hangisinin Native gövdesini sildiğini bilemez. Sentez aşağıda.

**Birleştirme (4 ↔ 3 ↔ 6)**
- **Kanca (tek yapı):** `override game.get_troop_wage(t: troop, p: party) -> int { return native() * 2 }`.
  `native()` = Native gövdesi (ayrı betik; boş tabanda yok ⇒ çağırmak derleme hatası). `return` → hooks.toml'daki
  **bütün** kanallar (G8). `on game.X` yalnız dönüşsüz kancalar (olay gibi; `game.start`) için ve ekler; dönüşlü
  kancaya `on` = hata + `override` önerisi (4). İki özellik aynı kancayı `override` ederse hata (6).
- **Hardwired (tek kaynak):** `kit-meta/hardwired.toml` genişler: menü 1, 15 diyalog durumu, bütün animasyonlar
  (tablo düzeyi "hepsi" kaydı), 49 kanca adı. Boş tabanda derleyici eksik konumu asgari kayıtla doldurur ve bilgi satırı
  basar (4); kanıtı olmayan sınır (eşya 17/125) **[DENEY]** etiketiyle 125'e kadar korunur (güvenli taraf).
- **`group` (§2.3):** motorda `is_between`/`try_for_range` yalnız ardışık kimlikte çalışır; ardışık değilse gizli liste
  ⇒ bu liste 1(a) depo kuralına iner (Native askerinde değil).

## 3. Değiştirdiğim fikirlerim

1. **Bırakıyorum:** `class`/demet için satır-şeridi (E2/3 §3.1). Yerine 6'nın sütun düzeni + `uwstore_*`.
2. **Değiştiriyorum:** A0 "motor kuralı kapısı" kapsamı = G6 + G14 + G16 **+ K1 + K3 (parti) + D5 hardwired eksikleri**;
   tek ortak test: kit taraması (slot dizileri ofset aralığıyla, yazmaç, hardwired konum).
3. **Ekliyorum:** deney listeme 13) `troop_set_slot <depo> 5000` → .sav boyu ve yükleme; 14) `s68`/`pos64` yaz-oku;
   15) boş tabanda bir `game_*` betiği eksik derleme (I1'in parçası). Kanca kanalında `on` yerine `override` olan
   kendi sözdizimimi koruyorum, `on` yalnız dönüşsüzlere.
