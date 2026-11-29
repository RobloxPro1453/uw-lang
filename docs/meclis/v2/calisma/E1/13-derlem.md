# E1 / Tema 13: Derlem (17 mod) -> dilde ve yol haritasında olmayan genel yetenekler

Yöntem: `docs/bilgi/maden/*.md` tablolarının kanıt sütunu + kaynak dosyalarda yerinde doğrulama.
Yol: `mods/...` = `warband-opensource-mods/mods/...`. Mod no: 01 1257AD, 02 Totsk, 03 Tainted Paths, 04 Medieval Conquests,
05 PW, 06 TLD, 07 Brytenwalda, 08 Money&Honour, 09 Between Empires, 10 PK, 11 Diplado, 12 Beggars, 13 Catplomacy,
14 Dickplomacy, 15 Economy, 16 AI-chat, 17 NMC.
UW durumu: `docs/dil/CORE-v0.md` (CV0) ve `docs/ROADMAP.md` (RM). "Yok" = CV0 §3-4 ve RM'de karşılığı bulunmadı (grep).

## 0. Üç yönetici bulgu

1. **Derleme-zamanı kod / makro en büyük eksik.** Python üretimi 17 modun kemik yapısı. UW'de ne `macro`, ne `const fn`, ne
   derleme-zamanı `for` var: CV0 §3 gramerinde `const` yalnız `NAME = expr`; RM'de "macro / inline / derleme zamanı" araması
   boş. Modlarda: yardımcı = makro (5 mod, N2), `for` ile op/kayıt üretimi (N1, N4), şablonla menü sayfalama (4 mod, N5).
2. **Kayıt yüklenince göç için motorda kanca YOK.** Vanilla'da yalnız `game_start` ve `game_quick_start` var; ikincisi yükleme
   için değil (`Module_system 1.171/module_scripts.py:987-992`). TLD kendi sürüm global'i + yoklamayla çözer (N10, Bölüm 3).
   RM'de yalnız M1/M5 (genel uyum); göç mekanizması adım değil.
3. **RM "değer, modül, akış, Native" üstüne kurulu; derlemin sürekli kullandığı "tablo -> çok kayıt" üretimi** (troop ağacı, parti
   şablonu, ilişki matrisi, çok sayfalı menü) ve **kullanıcı `fn`'in tam kimliği** (bool/cf, fn değeri, çok dönüş) planda yok.

## 1. İhtiyaçlar (genel ad | kanıt | UW | RM | önerilen genel yapı)

### N1. Derleme-zamanı yineleme (op/kayıt listesi üretmek için `for` + sabit tablo)
- Kanıt: 05 `module_generated_scripts.py:27-35` (`for item_id, item in enumerate(items)` -> `item_set_slot` op'ları);
  06 `ModuleSystem/module_constants.py:2472`, `module_simple_triggers.py:2477-2484`; 04 `src/autoresolve.py:246`;
  01 `autoresolve.py:8-26` (digest scripts-style #12, data-modeling #11).
- UW: yok. CV0 `for` yalnız çalışma-zamanı döngüsü (CV0:121-126); `const` tek ifade (CV0 §3).
- RM: yok. Yakın: K1 (çalışma-zamanı liste), E3.
- Öneri: **derleme-zamanı `for`** (`comptime for t in [..] { ... }`): gövde her yinelemede kodu çoğaltır, yineleme değişkeni sabit.
  Aynı yapı kayıt (`new ...`) çoğaltmaya da açılır (N4). Konum: B ile C arasında yeni adım ("derleme zamanı").

### N2. Op-listesi döndüren yardımcı = makro (yerinde genişler, gizli geçici derleyicide)
- Kanıt: 13 `plugin_ms_extension.py:344-350` (`push_value(value, *argl)` -> op listesi, `l._cached_` gizli yerel);
  09 `SourceCode/compiler.py:797-799` (genişletme kaydı); 11, 12, 14 aynı kalıp (python-tooling #11, 5 mod).
- UW: yok. `fn` = `call_script` (+ `reg0`), 15 argüman sınırı (CV0 §4 "User functions ... lower to script_uw_...").
- RM: yok (B2 yalnız tür/erken dönüş; H4 `ms { }` yalnız ham op).
- Öneri: **`inline fn` / `macro`**: tür denetimli, çağrı yerinde genişler. Kazanç: `call_script` maliyeti yok, 15 argüman sınırı yok,
  çağıranın koşul zincirine katılır (N3'ün ön koşulu). Risk: bağlam-paylaşımı (A3.1 şüphesi, RM:83) makroda doğal çözülür.

### N3. Başarısız olabilen fn = koşul (`cf_` betikleri)
- Kanıt: 07 `source/caravans/trade.py:82` (`script_cf_select_most_profitable_town...` doğrudan koşulda); 06 `module_scripts_form.py:5879`
  (`cf_valid_formation_member`); 12 `source/ID_scripts.py:91`; digest 8/17 (scripts-style #5); 17 `header files/header_operations.py:1629`
  (`can_fail_operations` listesi; derleyici bu bilgiyi tutuyor).
- UW: kısmi. Kullanıcı `fn` koşulda `== 0` ile (A3.1 şüphesi); "başarısız olabilir" kavramı yok.
- RM: yok ("cf_" araması boş; A3.1 yalnız bir hata kovalar).
- Öneri: **`bool` dönüşlü / başarısız olabilir fn**: koşul konumunda `try_begin` bayrağına çevrilir; deyim konumunda hata.

### N4. Tablo-yönlendirmeli kayıt üretimi (troop ağacı, depo, parti şablonu)
- Kanıt: 14 `source/cstm_troop_trees.py:40-42,67,93` (her skin x dal x kademe için kukla asker kimliği `"cstm_custom_troop_%s_%d_%d_%d_dummy"`);
  10 `generate_stockpiles_from_items.py:10,46`; 01 `tom_name_change.py:7`; 08 `src/KAOSPolitical_troops.py:7` (kopyala-yapıştır dolgu,
  "döngü yeterdi"); digest records-authoring #4, #5, #6, #10, #13, #20.
- UW: kısmi. `new <kind> <id> like <record> { ... }` tek kayıt (CV0:230).
- RM: kısmi (I3 "kültür -> asker ağacı" ilişki; üretim yok).
- Öneri: N1'in `comptime for` yapısı `new` bloğunu çoğaltsın (kimlik şablonlu); **ileri başvuru** serbest (yükseltme yolu sonradan çözülür:
  "post-insert fix-up", 14 `cstm_troop_trees.py:82`), kayıt ağacı ilişkisi bir veri alanı (kit şeması).

### N5. Koleksiyondan sayfalı menü
- Kanıt: 01 `template_tools.py:33-43,82-98` (`generate_menus(list, pagelen=13)`; 16 seçenek sınırı, 3 gezinti); 02 `module_game_menus.py:15126-15137`;
  06, 14 (python-tooling #18, 4 mod).
- UW: kısmi. `menu NAME { option ... }` el yazımı (CV0:205).
- RM: yok (K4 liste bileşeni presentation içindir, menü değil).
- Öneri: `option for x in <koleksiyon> where ... { ... }` + derleyicide sayfalama (kit sınırı kitten); N1'in özel hâli.

### N6. Motor-tekrarlı seçenek (diyalog `repeat_for_*`)
- Kanıt: 02 `module_dialogs.py:317,428` (`repeat_for_troops` + `store_repeat_object`); 07 `source/companions/questions.py:25`; 7 mod (dialogs #5).
- UW: yok. `talk`/`reply` var (CV0:220), tekrar yok.
- RM: yok.
- Öneri: `reply for x in troop where cond { "... {x.name}" }`: genel `for` sözdiziminin diyalogta kullanımı, kit bayrağına inen derleme. Yeni kelime yok.

### N7. Dilimli yineleme ("tek tick'te bir öğe", olasılık kapısı)
- Kanıt: 02 `module_simple_triggers.py:1025-1029` (`$g_lord_long_term_count` sarılır); 15 `Module_system 1.134/module_simple_triggers.py:950`;
  09 `SourceCode/module_simple_triggers.py:856` (world-simulation #1, 10/17); olasılık: 07 `source/economy/__init__.py:171`,
  11 `source/module_simple_triggers.py:850` (#7); saat kaydırma 07 `source/economy/traders.py:10` (#15).
- UW: kısmi. `every D {}` aynı kadansları dağıtır (CV0 §4 "three `every 1 day` blocks ... hours 0, 8, 16"); "tek tick'te tek öğe" yok.
- RM: yok (M2 yalnız maliyet uyarısı).
- Öneri: **`for x in kind spread over 24 hours { ... }`**: derleyici sayaç slotu + sarma üretir; modcu algoritmayı bilmez (genel "yinelemeyi zamana yay").

### N8. Nesne-indeksli iki boyutlu tablo (faction x faction)
- Kanıt: 05 `module_constants.py:341`, `module_scripts.py:3456`; 07 `source/multiplayer/scripts.py:6066-6068`
  (`slot = begin + (diğer_id - diğer_begin)`); diplomasi sayaçları 01/02/07 (world-simulation #2); data-modeling #16.
- UW: kısmi. `list[N]` 1 boyutlu (CV0:127); başka kaydın kimliğiyle indeksleme kuralı yok.
- RM: yok (I3 bağ denetimi, matris değil).
- Öneri: `var relation: table[faction, faction]`; derleyici düzleştirme + `slots.lock` bloğunu yönetir; boyutlar kitin `*_begin/_end` sınırlarından.

### N9. Anahtarlı dize tablosu / yerelleştirme
- Kanıt: 14/17 mod `module_strings.py` (strings-text #1); 06 `Languages/_list_used_glyphs.py:33,54`; 11 `source/compile.py:67`;
  03 `src/module_strings.py:6` (kodlama bildirimi), `:14206` (çeviri notu yorum olarak, #23).
- UW: kısmi. Satıriçi `"..{x}.."` (CV0:293); anahtar tablosu, dil dosyası yok.
- RM: yalnız havuzda: "Modun çok dilli olması -> J ya da N" (RM:407), adım yok.
- Öneri: `strings tr { greeting = "Merhaba {name}" }` + eksik anahtar uyarısı + yedek dil; kitin `Languages/<lang>/*.csv` biçimine iner.

### N10. Kayıt göçü (`migrate`) - Bölüm 3'e bakın
- Kanıt: 06 `ModuleSystem/module_scripts.py:2284-2285` (`$savegame_version`), `:26735-26852` (zincir `le $savegame_version N` -> yama -> `assign N+1`);
  çağrı yerleri `module_simple_triggers.py:375,1460`, `module_game_menus.py:4012,9327-9328,12414`, `module_map_icons.py:202`,
  `module_presentations.py:5083`; 01 `module_simple_triggers.py:1422-1424` ("savegame compatibility -- if zero is in the slot", data-modeling #19),
  02 `module_game_menus.py:5424`; 03 `src/module_scripts.py:42818-42820` (`script_wse_savegame_loaded`, yalnız WSE).
- UW: yok. CV0:79-83 `slots.lock` yalnız numara korur; sürüm sayacı yok.
- RM: kısmi M1 "kayıt uyumu kuralları", M5 "v(A) kaydı açılıyor" (RM:363-367); göç betiği adım değil.
- Öneri: **`migrate N { ... }` blokları**, derleyici `$uw_version` global'i + gizli yoklayıcı + "eski kayıtta slot 0" ayrımı (-1 kuralı).

### N11. Ağırlıklı seçim (rulet)
- Kanıt: 06 `module_scripts_ai.py:154,667` (olasılıkları topla, rastgele sayı, sırayla düş; world-simulation #16); 07/11 olasılık kapıları.
- UW: yok (kit `store_random_in_range` işlem olarak mevcut, idiom modcunun).
- RM: kısmi K1 "karıştır" (RM:334); ağırlıklı seçim yok.
- Öneri: dil değil `std` (K1'e "ağırlıklı seç"); N1/N2 olmadan zor yazılır.

### N12. Dinamik dizi, sıralama, özyineleme, yığın
- Kanıt: 14 `source/array_scripts.py:33,65` (parti slotları dinamik dizi; özyinelemeli birleştirme sıralaması); 06
  `module_scripts_common_warp.py:33-36,46-51,414-425,475` (`_aux` özyineleme); 08 `src/yael_util.py:36`; 13 `plugin_ms_extension.py:344-350` (yığın).
- UW: kısmi. Sabit boyutlu `list[N]` (CV0:127).
- RM: K1 sırala/ara/karıştır/süz VAR (RM:334); ön koşullar eksik: özyineleme yalnız "denetim" (B2.3), dinamik uzunluk yok, fn değeri yok (N13).
- Öneri: **kapasiteli liste** (`len` alanı, `push/pop`), özyinelemeli `fn` için derleyici yığın çerçevesi (06'nın elle `reg0` yedeği = scripts-style #17).

### N13. Betik değeri geçirmek (geri çağrım, karşılaştırıcı)
- Kanıt: 05 `module_scripts.py:6452`, 06 `module_scripts_common_warp.py:494`, 01 `module_mission_templates.py:2193` (scripts-style #1, 13/17).
- UW: yok. RM: yok.
- Öneri: **fn türü**: `fn apply(f: fn(agent), a: agent)`; dolaylı `call_script`, tür denetimi, `-1/0 = yok`. Sıralama (N12) ve efekt kancaları için temel.

### N14. Çok dönüşlü kullanıcı fn
- Kanıt: 05 `module_scripts.py:1725`, 04 `src/autoresolve.py:323` (reg0, reg1... birden çok sonuç; scripts-style #6); 14 `source/cstm_scripts.py:126` (`..._to_s0`, #7).
- UW: yok (CV0 §4: tek `reg0`). RM: B3.1 `let (x, y) = ...` yalnız kit işlemleri; kullanıcı `fn` çok değer dönüşü planda yok.
- Öneri: B3 demet ataması kullanıcı `fn`'e de açılsın.

### N15. Derleme-zamanı `if` / hedef profili / hata ayıklama
- Kanıt: 06 `module_scripts_form.py:5824` (`(is_a_wb_script==1 and [...] or [])`, scripts-style #16); 06 `module_info.py:13-17` (hedef sürüm);
  03/04/07/14 WSE sürüm kapısı (engine-quirks #9); 06 `module_game_menus.py:5178` ("debug: Original savegame version").
- UW: yok. RM: L3 yalnız oyun içi menü (RM:351), A6.2 `--debug`; "WSE2 isteğe bağlı hedef profili" RM:413 yapılmayacaklarda.
- Öneri: `comptime if debug { }` + `uw build --define debug`; N1 ailesi.

### N16. Üretici kanca (`generate_<ad>`)
- Kanıt: 05 `process_scripts.py:6-11` (`generate_` önekli işlev -> `script_<ad>` gövdesi), `module_generated_strings.py:1-4`.
- UW: yok (üretim yalnız derleyicinin, CV0 §5). RM: yok.
- Öneri: N1 ile erir (`fn init() { comptime for ... }`); ayrı kanca gerekmez.

### N17. Tamsayı bit işlemi / bayrak sabiti
- Kanıt: 06 `module_constants.py:2507-2513`; 03 `src/header_skills.py:551-560` (`value << (skill << 2)`); 01 `header_dialogs.py:15-29` (konuşmacı bit maskesi).
- UW: kısmi. Kit bayrakları kitten (CV0:142), kullanıcı bit işlemi yok (CV0 §3 `expr` yalnız `or/and/not`, `+ - * /`).
- RM: yok (H1 yalnız kit işlemleri).
- Öneri: `a | b`, `a & b`, `<<`; `flags { }` kullanıcı sabiti.

### N18. Konum-bilinçli ekleme
- Kanıt: 08 `src/freelancer_dialogs.py:177` ve 14 `cstmmerge_dialogs.py:120`, `sort_dialogs.py:85` (dialogs #17); 08 `src/modmerger.py:88-97` (`FindLine`/`InsertBefore`).
- UW: kısmi. `import` (CV0:13), `override` taslağı (RM E1-E3). RM: E3 diyalog satırı kısmi.
- Öneri: `reply ... before/after <ad>` (sıralı listeye bağlama); E3'e adım.

### N19. Adlı aralık / küme
- Kanıt: 07 `source/module_game_menus.py:19937,19944`; 05 `header_lazy_evaluation.py:5`; data-modeling #6, #10 (`_begin/_end`, `is_between`, 7+4 mod).
- UW: kısmi. `for t in troop` tüm tablo (CV0:125); alt küme ve `x in küme` yok. RM: yok.
- Öneri: `group heroes = troop.a..troop.b`, `x in heroes`, `for x in heroes`; sınırlar kitten.

### N20. Kimlik sabitleme ve kullanılmayan-kayıt raporu (ihtiyaç karşılanmış)
- Kanıt: 05 `process_operations.py:96,109`, 01 `process_operations.py:327` (quick_strings.txt); 17 `process files/process_tags_unused.py:6-7` (python-tooling #3-5, 12-14 mod).
- UW: VAR (`slots.lock`, `quick_strings.lock`; RM A7.2). RM: A7.2, K5 VAR. Eksik değil; N4 çoğaltmasından sonra rapor kapsamı genişlesin.

## 2. Özet tablo

| # | Genel yetenek | UW | RM | Öncelik |
|---|---|---|---|---|
| N1 | derleme-zamanı `for` | yok | yok | Çok yüksek |
| N2 | `inline fn` / makro | yok | yok | Çok yüksek |
| N3 | başarısız olabilen fn | yok | yok | Yüksek |
| N4 | tablodan kayıt üretimi | kısmi | I3 kısmi | Yüksek |
| N5 | koleksiyondan sayfalı menü | yok | yok | Orta |
| N6 | diyalog `reply for` | yok | yok | Orta |
| N7 | dilimli yineleme | kısmi | M2 uyarı | Orta |
| N8 | iki indeksli tablo | yok | yok | Yüksek |
| N9 | dil sözlüğü | kısmi | havuz | Orta |
| N10 | kayıt göçü | yok | M1/M5 genel | Yüksek |
| N11 | ağırlıklı seçim | yok | K1 kısmi | Düşük (std) |
| N12 | dinamik liste, özyineleme | kısmi | K1+B2.3 kısmi | Orta |
| N13 | fn değeri | yok | yok | Orta |
| N14 | çok dönüşlü fn | yok | B3.1 yalnız kit | Orta |
| N15 | derleme-zamanı `if` | yok | yok | Orta |
| N16 | üretici kanca | yok | yok | (N1 ile erir) |
| N17 | bit işlemi | yok | yok | Orta |
| N18 | konum-bilinçli ekleme | kısmi | E3 kısmi | Düşük |
| N19 | adlı küme | yok | yok | Orta |
| N20 | kimlik sabitleme | VAR | A7.2, K5 | -- |

## 3. Kayıt yükleme kancası sorusu

- Vanilla 1.171: `script_game_start` `Module_system 1.171/module_scripts.py:28-31`; `script_game_quick_start` `:987-993`
  ("initializing the global variables for tutorial, multiplayer and custom battle modes"): yüklemeyle ilgisiz. Kayıt yüklemesine özgü
  betik kancası bu dosyada bulunmadı (grep `game_quick_start|game_start|on_load|version` yalnız bu iki kanca ve ilgisiz satırlar).
- WSE'de gerçek kanca var (03 `src/module_scripts.py:42818-42820` "Called each time after savegame is loaded"), UW hedefi dışı (RM:413).
- Mod çözümü: **sürüm global'i + sezme.** 06 `$savegame_version` (`module_scripts.py:2284`), `script_update_savegame` menü giriş
  bloklarından, saatlik tetikten (`module_simple_triggers.py:375,1460`) ve harita simgesinden (`module_map_icons.py:202`) çağrılır; 01 "slot 0 = atanmadı"
  için `-1` + `this_or_next` (`module_simple_triggers.py:1422-1424`).
- Sonuç: yükleme anı sezilir, bildirilmez. Öneri (N10): derleyici `$uw_version` + gizli yoklayıcı + `migrate N {}`.
  Motor kanıtı gerek: [DENEY] "yüklemede ilk tetik/kanca hangisi" (CHECKUP/M5 kuyruğu).

## 4. Diğer gözlemler

- Troop ağacı/yükseltme: 14 `cstm_troop_trees.py:40-93`, 17 `util_wrappers.py:202`; UW `new like` + N4 yeter.
- Parti şablonu/eşya: records-authoring #3, #4, #18: 05 `module_items.py:74,1075` (fabrika fonksiyon), 16 `mod_src/module_items.py:23`
  (isteğe bağlı sondaki alanlar), 04 `src/module_parties.py:46,86`; UW `like` + alan adı (CV0:230) çözer; N1 çoğaltma.
- Oyun hızına bölme (09 `SourceCode/module_simple_triggers.py:4312`): modcu kodu, dil işi değil.
- İmleç/UI engine-quirks (#6, 11 mod): mod kodu. Ses/müzik: derlemde ayırt edici desen yok (J3).

## 5. Meclise net öneri: 4 genel yapı

1. **Derleme zamanı (N1, N2, N15, N16, N17, N19):** `comptime for/if`, `inline fn`, bit işlemi, adlı küme. Tek mekanizma 6 ihtiyacı kapar.
2. **`fn`'in tam kimliği (N3, N13, N14):** bool/cf fn, fn türü, çok dönüş. B2/B3'e adım.
3. **Tablo/koleksiyon (N4, N5, N6, N8, N12):** koleksiyondan seçenek/diyalog, iki indeksli tablo, tablodan kayıt. C2 `class` ile birlikte.
4. **Dünya kalıcılığı (N10, N9):** `migrate` + sürüm global'i, dil sözlüğü; M1 öncesi ya da C5 ile.

Doğrulama notu: kanıt yolları digest tablolarından alındı; N2 (13 `plugin_ms_extension.py:344-350`), N1 (05 `module_generated_scripts.py:27-35`),
N5 (01 `template_tools.py:33-43`), N7 (02 `module_simple_triggers.py:1025-1029`), N10 (06 `module_simple_triggers.py:1455-1460`),
N12 (14 `array_scripts.py:33`), N16 (05 `process_scripts.py:6-11`) kaynakta açılıp okundu. Kalanı digest'e dayanır.
