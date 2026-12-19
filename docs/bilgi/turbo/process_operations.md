# process_operations.py — operatör bloğu yazıcısı ve ortak durum deposu

**Kapsam:** `build_module.bat` adımı **değil**; 15 adım tarafından import edilen ortak çekirdek
(`process_init`, `global_variables`, `global_variables_unused`, `map_icons`, `items`, `scenes`, `scene_props`,
`tableau_materials`, `presentations`, `parties`, `scripts`, `mission_tmps`, `game_menus`,
`simple_triggers`, `dialogs`). **Kaynak:** `Module_system 1.171/process_operations.py:1-473`.

## Görev ve amaç
1. `module_*.py` tablolarını import edip sembol operandlarını (`str_x`, `itm_x`, `trp_x`, `:local`, `$global`,
   `@metin`) sayısal tagged değerlere çözer; ifade bloklarını `opcode argc operands…` biçiminde yazar.
2. `out/variables.txt`, `out/variable_uses.txt`, `out/quick_strings.txt`, `out/tag_uses.txt` yan dosyalarını
   okur/yazar; global/quick-string auto-id numaralandırması yapar.
3. `save_simple_triggers(ofile, triggers, ...)` yardımcısını (`:467-473`) sunar; presentations/items/map_icons/
   scene_props adımları bunu kullanır.

## Girdi ve çıktılar
- **Import edilen modüller:** `process_common`, `header_common`, `header_operations` ve 22 `module_*` adı
  (`:4-29`; `module_scene_props` iki kez `:24-25`). **Yan etki:** her import bütün modül verisini çalıştırır;
  ör. `module_troops` importunda `upgrade()/upgrade2()` listeleri değiştirir (`header_troops.py:256-296`).
- **Yan dosya biçimleri:** `quick_strings.txt` = ilk satır sayı, sonra `id text` (boşlukla tam 2 parça; `load`
  `strip` + `split(' ')` + yalnız `len==2`, `:121-135`; `save` `%d\n` + `%s %s\n`, metne `replace_spaces`, `:137-142`);
  `variables.txt` = satır başına ad; `variable_uses.txt` = satır başına `%d` (`:144-178`);
  `tag_uses.txt` = `tags_end=26` satır; her satır `"tag obje sayac;"` üçlüleri, `save` her satırın sonuna `\n`
  (`:192-220`; `save` döngüsü `len(tag_uses[i])` kadar elemanı yazar).
- **Çıktı dosyaları:** bu modül kendisi açıp kapatmaz; çağıranların `ofile`'ına yazar ve yan dosyaları `save_*` ile yazar.

## Çekirdek algoritmalar ve kritik kurallar
### 1. Kimlik çözümü — `get_id_value` / `get_identifier_value` (`:32-119`)
- Desteklenen 21 tag ve tablo eşlemesi: `str→strings` (3), `itm→items` (4), `trp→troops` (5), `fac→factions` (6),
  `qst→quests` (7), `pt→party_templates` (8), `p→parties` (9), `scn→scenes` (10), `mt→mission_templates` (11),
  `mnu→game_menus` (12), `script→scripts` (13), `psys→particle_systems` (14), `spr→scene_props` (15),
  `prsnt→presentations` (21), `snd→sounds` (16), `icon→map_icons` (18), `skl→skills` (19), `track→tracks` (23),
  `mesh→meshes` (20), `anim→animations` (25), `tableau→tableaus` (24) (`:35-97`). Kalan tag'lere (`register`,
  `variable`, `local`, `quick_string` vb.) kasıtlı olarak girilmez; bu türler operatör sabitleri/maskelerle gelir.
- `find_object` (`header_common.py:414-424`) listeyi baştan tarar, `object[0].lower() == aranan.lower()` ilk eşleşmeyi
  döndürür; yoksa `-1`. `process_param` kimlik operandını `.lower()` ile geçirir (`:380`), bu yüzden büyük/küçük harf duyarsızdır.
- Splitting: `get_identifier_value` **ilk `_`** konumuna bakar; konum `> 0` olmalı; tag ilk parça, id kalan kısımdır
  (id içinde `_` serbesttir) (`:103-119`). Eşleşme yoksa `find_object` `-1` döndürür; sonuç `-1` olarak **senkron yazılır**
  ve hata satırı basılır (`:110-116`).
- Başarılı çözüm: `id_no | (tag_type << 56)` (`:114`, `op_num_value_bits = 24+32 = 56`, `header_common.py:357`).
- `add_tag_use` `pass`'tir (`:186-190`); `tag_uses.txt` içerik sayacı güncellenmez. `process_init` dosyayı sildiği için
  ilk yazıcı (`process_map_icons`) 26 boş satır yazar; gözlemlenen Native boyutu 52 bayt = 26 × CRLF
  (`decompile-x5-rapor.md:74`).

### 2. Operand ve ifade yazımı — `process_param` / `save_statement` (`:365-401`)
- Metin operandında (`types.StringType`, `:367`): `$` → global (önce yerel adlarda aynı ad uyarısı, `:369`),
  `:` → yerel, `@` → `insert_quick_string_with_auto_id(param[1:])`, diğer → `get_identifier_value`.
  Sayısal (int/long) operand olduğu gibi yazılır (`:383-384`).
- `save_statement`: yalnız opcode olan ifadede (`no_variables=1`) `lenstatement=0`; aksi hâlde `len(statement)-1`.
  LHS operatöründe (`is_lhs_operation`, `lhs_operations` listesi `header_operations.py:1431+`) ilk operand `:` yerelse
  `add_variable(local)` çağrılır (`:387-395`). Biçim: `"%d %d "%(opcode,lenstatement)` + her operand `"%d "`
  (yani opcode, argc ve her operanddan sonra bir boşluk; satır sonu yok) (`:398-401`).
- `save_statement_block` (`:416-460`): önce `" %d "%len(block)` (baştaki boşluk çağıranın önceki token'ıyla ayrım içindir),
  sonra ifadeler sırayla `save_statement` ile yazılır. `local_vars`/`local_var_uses` her blok için yeni listelerdir;
  yalnız uyarı amaçlıdır. Derinlik hesabı `[try_begin, try_for_range, try_for_range_backwards, try_for_parties,
  try_for_agents]` artırır, `try_end` azaltır (`:432-439`) — `try_for_prop_instances`/`try_for_players` bu listede yoktur.
- Uyarılar: bloğun tepesinde (`current_depth==0`, `can_fail_statement==0`) `can_fail_operations` veya `cf_` önekli
  `call_script` görülürse ve script adı `cf_` ile başlamıyorsa uyarı (`:444-448`); aynı blokta `store_script_param_1`
  ya da `(store_script_param, …, 1)` birden çok kullanılırsa uyarı (`:440-443, 450-453`); hiç okunmayan yerel ad
  (`unused` önekli değilse) ve 128'den fazla yerel ad uyarısı (`:454-460`).
- Bayrak/not: uyarılar stdout'a gider, çıktı dosyasını değiştirmez; `store_script_param` dalında `statement[2]`
  koşulu yalnız o opcode için değerlendirilir (`:440-443`).

### 3. Global değişkenler — `add_variable`/`get_variable` (`:269-298`)
- `add_variable(ad)`: varsa sayacı `-1`; yoksa listeye ekler ve sayaç `-1` (`:269-278`). Yeni LHS atamasında ad `$` işareti
  olmadan gelir (`:395`, `:414`).
- `get_variable(param)`: listede `param[1:]` ile arar; bulunca sayaç `+1` (`:280-289`). Bulunamazsa `$` ile başlıyorsa
  adı **`$` işaretiyle** ekler ve sayaç `0` + "unassigned global" uyarısı yazar; `:` yerelse `-1` döndürür ve hata basar
  (`:290-298`). Bu `$`'li ekleme davranışı birebir kopyalanmalıdır (aksi hâlde ileride aynı ad tekrar eklenir).

### 4. Quick string auto-id — `insert_quick_string_with_auto_id` / `add_cookie` (`:222-362`)
- `text = convert_to_identifier_with_no_lowercase(sentence)`; `sentence = replace_spaces(sentence)`; ilk aday
  `"qstr_" + text[0:min(20,len)]` (`:329-336`). `search_quick_string_keys` listede **son** eşleşen indeksi döndürür (`:320-325`).
  Metin aynıysa mevcut indeks kullanılır; çakışmada önek bir karakter uzatılarak çakışmayan ad bulunur (`:338-352`);
  hiç bulunamazsa `ad + "1"`, `+ "2"`… denenir (`:353-362`; bu dalda Python 2 `list.has_key` çağrısı vardır, `:356` —
  yalnız aşırı uzun/çakışan metinlerde tetiklenir, davranışı kitin fiilî hatasıdır).
- `add_cookie`/`get_cookie` (`:222-247`) 1.171 akışında kullanılmaz (eski kalıntı).

### 5. Trigger yardımcısı — `save_simple_triggers` (`:467-473`)
Her tetik için sayı satırı `%d\n`, tetik başına `%f ` (interval) + `save_statement_block(trigger[1])` + `\n`;
döngü sonunda ek `\n`. `process_simple_triggers.py` bunu **değil**, kendi aynı adlı fonksiyonunu kullanır.

## Header/ortak bağımlılığı
`header_common`: `op_num_value_bits=56`, `tag_*`, `opmask_variable/local_variable/quick_string`, `find_object`
(`header_common.py:357-424`). `header_operations`: opcode sayıları + `lhs_operations`, `global_lhs_operations`,
`can_fail_operations` (`:1431+`, `:1778+`, `:1789+`). `process_common`: `convert_to_identifier*`, `replace_spaces`.
Modül globalleri: `strings, items, troops, factions, quests, party_templates, parties, scenes, mission_templates,
game_menus, scripts, particle_systems, scene_props, presentations, sounds, map_icons, skills, tracks, meshes,
animations, tableaus` (`process_operations.py:8-29`).

## Entegrasyon testi
Doğrudan dosya çıktısı yoktur; tüm op tabloları bunun üzerinden yazılır. Kanonik golden: `examples/alex` 32 dosya
(`crates/uw_cli/tests/kit_identity/alex.txt`; `out/scripts.txt`, `out/conversation.txt` vb. özetleri). Native bayt
hedefleri `decompile-x5-rapor.md:45-78` (ör. `scripts.txt` 1.163.507 bayt). Ayrı sintetik operand fixture'ı depoda yoktur.

## Rust ile birebir eşleşme tuzakları
- 21 tag eşlemesi, özellikle `tracks` (`module_music.tracks`) ve `tableaus` (`module_tableaux` değil `tableaus`) adları.
- İlk `_` kuralı; boşluk/anormal metinlere sessiz düşüş; hata halinde `-1` operandının yine de yazılması.
- `neg|eq` gibi bayrak önekleri operand değil **opcode** olarak gelir (modül verisinde önceden hazır sayı/sabit olarak);
  operand çözümü onlara dokunmaz.
- 56-bit kaydırma ve Python keyfi-precision tamsayı: operandlar 64-bit işaretli sınırı aşabilir (ör. bignum'lu item/troop
  paketleri), metin `%d` ondalık basılır; Rust'ta `i128/u128` benzeri geniş tür gerekir.
- Blok başındaki `" %d "` boşlukları ve her operand sonrası boşluk, satır sonu olmaması; çağıranın biçim dizgisiyle
  birleşince çift boşluklar oluşur (bkz. triggers/menus/dialogs md'leri).
- `can_fail_operations` ve `lhs_operations` listeleri kit sürümüne bağlıdır; kitteki listelerin aynısı kullanılmalı,
  `header_operations.py` değişirse TurboUW listeleri de güncellenmelidir (1.171 ↔ 1.174 farkı doğrulanmadı,
  `notlar/13-py27-txt.md:46,58`).
- Mevcut Rust'ta operand yazıcı/çözücü yok: `uw_decomp/src/txt` yalnız okuma yönünde çalışır; `uw_emit` Python wrapper üretir.

**Tahmini maliyet:** 2,5–4 gün (tahmin; çekirdek operand çözümü + 4 yan dosya + uyarı kuralları + en kapsamlı test paketi; kanıtsız).
