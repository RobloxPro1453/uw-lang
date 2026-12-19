# process_items.py — item_kinds1.txt (bit-paketli statlar) ve ID_items.py

**Kapsam:** `build_module.bat` 12. adım (1,467 s; `DERLEME_SURESI.md:76`).
**Kaynak:** `Module_system 1.171/process_items.py:1-76`.

## Görev ve amaç
`module_items.items` listesini `out/item_kinds1.txt` (sürüm 3) ve `./ID_items.py` olarak yazar; her eşyanın
mesh varyasyonlarını, üç 64-bit/128-bit bayrak alanını, bit-paketli stat kelimesinden `header_items.py`
unpacker'larıyla açılan 13 sayısal alanı, isteğe bağlı faction listesini ve simple trigger'ları yazar (`:17-58`).

## Girdi ve çıktılar
- **Girdi:** `module_items.items` — kayıt listesi/demeti konumları (kit yorumu `module_items.py:9-19`):
  `[0] id, [1] ad, [2] [(mesh_adi, modifier_bits), …], [3] flags, [4] capabilities, [5] değer,
  [6] stats bit-paketi (bignum), [7] modifier_bits, [8] (isteğe bağlı) trigger listesi, [9] (isteğe bağlı) faction listesi`.
  `process_items.py` alan adlarını konumla kullanır (`:22-55`).
- **Çıktı 1:** `out/item_kinds1.txt` (`:17-58`): `itemsfile version 3\n`, `len(items)\n`; her eşya:
  1. `" itm_<convert_to_identifier(item[0])> <replace_spaces(item[1])> <replace_spaces(item[1])> <len(item[2])> "`
     (`:26`) — **görünen ad iki kez** yazılır; ardından her mesh varyasyonu `" <mesh> <modifier_bits> "` (`:28-29`).
  2. `" %d %d %d %d %f %d %d %d %d %d %d %d %d %d %d %d %d\n"` (`:30-44`): sırayla
     `item[3] flags, item[4] capabilities, item[5] değer, item[7] modifier_bits`,
     `get_weight(item[6])` (float `%f`), `get_abundance`, `get_head_armor`, `get_body_armor`, `get_leg_armor`,
     `get_difficulty`, `get_hit_points`, `get_speed_rating`, `get_missile_speed`, `get_weapon_length`,
     `get_max_ammo`, `get_thrust_damage`, `get_swing_damage` (toplam 4 int + 1 float + 12 int).
  3. Faction listesi: `len(item) > 9` ise `" %d\n"` uzunluk, her faction `" %d"` (baştaki boşluksuz) + `"\n"` (`:45-49`);
     değilse `" 0\n"` (`:50-51`). Yani faction yoksa satır `" 0\n"`, varsa `" <n>\n <f1> <f2>\n"`.
  4. Trigger listesi: `len(item) > 8` ise `item[8]`, değilse boş liste; `process_operations.save_simple_triggers`
     yazılır (`:52-55`): sayı satırı `%d\n`, tetik başına `%f ` + blok + `\n`, sonunda ek `\n`.
- **Çıktı 2:** `./ID_items.py`: `itm_<convert_to_identifier(items[i][0])> = <i>\n` (`:11-15`); dosya sonu ek boş satır
  yoktur.
- **Yan dosyalar:** variables/tag_uses/quick_strings okunur ve üçü de geri yazılır (`:68-75`).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/item_kinds1.txt`); Native 99.103 bayt
  (`decompile-x5-rapor.md:51`); X5'te tek 1 baytlık fark bu dosyadadır (mesh adındaki sonda boşluk, `:86-94`).
  Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
Dosyanın yapısı alışılmadıktır: en üstte `process_common` + `module_items` import edilir (`:1-4`), `print` ve
`save_python_header()` çağrılır (`:60-61`), **ancak** `process_operations` hemen sonra (`:63-66`) import edilir;
o andan sonra `load_variables/tag_uses/quick_strings` ve `write_items` koşar (`:68-75`).
- `save_python_header` `module_items` import edildikten sonra ama `ID_items.py`'nin güncel sürümünü yazmadan önce çalışır;
  modül sabitleri import anında kit staging'deki eski `ID_items.py`'ye göre çözülmüş olur. TurboUW Python importu
  yapmayacağı için bu sıralama yalnız "hangi ID'lerin importta çözülmüş sayıldığı" davranışını anlamak için önemlidir.
- `add_tag_use` (`:23-25`) no-op'tir; `get_item_code` tanımlı ama kullanılmaz (`:6-9`).

## Dönüşümler ve kritik kurallar (bit paketleme)
`header_items.py` unpacker'ları (`:165-276`):
- `get_weight`: `(stats >> 24) & 0xff` → `0.25 * alan`; `%f` ile 6 ondalık (ör. `0.25*6=1.500000`). Alandan ters çevirme
  yoktur; `weight(x)` paketlemede `int(4.0*x)` kullanır (`header_items.py:165-172`).
- `get_abundance`: `(stats >> 110) & 0xff`; **alan 0 ise 100 döndürür** (`:266-270`). Yazıcıda bu varsayılan önemlidir.
- `get_head_armor` bits 0, `get_body_armor` bits 8, `get_leg_armor` bits 16, `get_difficulty` bits 32: her biri 8-bit mask `0xff`
  (`:133,137-141,174-196`).
- `get_hit_points`: bits 40, mask `0xffff` (16-bit) (`:143-144,198-202`).
- `get_speed_rating`: bits 80, 8-bit (`:152,204-208`); `get_missile_speed`: bits 90, mask `0x3ff` 10-bit (`:153,210-214`);
  `get_weapon_length`: bits 70, 10-bit (`:151,219-229`); `get_max_ammo`: bits 100, 8-bit (`:155,231-235`).
- `get_thrust_damage`: bits 60, `0x3ff` (`:149,244-249`); `get_swing_damage`: bits 50, `0x3ff` (`:147,237-242`).
  Bu 10-bit değerin 8. ve 9. bitleri **damage type**'tır (`damage_type << 8 | damage & 0xff`); yazıcı bunu ayrıştırmadan
  ham 10-bit sayıyı `%d` basar.
- **Bignum:** `stats` Python 2'de keyfi-precision int'tir; 110+ bit'e kaydırılmış alanlar, `bignum` bayrağı ve
  `itp_kill_info_bits=56` (`header_items.py:106-107,275-276`) 64-bit'e sığmaz. Rust tarafında en az 128-bit işaretsiz tür gerekir.
- `%f` altı ondalık; Windows metin kipi CRLF; `ID_items.py` `convert_to_identifier` kullanır.
- **Hata durumu:** try/except yok; eksik alan/yanlış tip `IndexError`/`TypeError`/`TypeError: %d format` ile durur;
  operand çözüm hataları `process_operations`'taki gibi mesaj + `-1` davranışındadır.

## Header/ortak bağımlılık
`module_items` üzerinden `header_common`, `header_items`, `header_operations`, `header_triggers`, `module_constants`,
`ID_factions`; doğrudan `process_common`, `module_info`, `process_operations` (`save_simple_triggers`, operand durumu).
`itp_merchandise` gibi sabitler `header_items.py:52`.

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/item_kinds1.txt` (`kit_identity/alex.txt`); Native 99.103 bayt
(`decompile-x5-rapor.md:51`). Kit girdisi `module_items.py:50+` örnekleri: `no_item`, `tutorial_spear`,
`tutorial_club`, `tutorial_arrows` (çoklu mesh varyasyonu, `weight(...)`, `abundance(...)`, `swing_damage(...)` birleşimleri).
Slash `item_kinds1` X5 dosya karşılaştırması "tarayıcının son boşluğu token'a katması"ndan doğan tek 1-bayt farkı
belgeler (`decompile-x5-rapor.md:86-94`); TurboUW yazıcı bunu kit gibi üretmelidir. Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- **Görünen ad iki kez** (`:26`) ve her mesh çiftinin sadece ilk üçlüde boşluk deseni: `" itm_..."` baştaki boşluk,
  mesh varyasyonları arasında `" %s %d "`; stats satırı 17 değer tek `\n` ile biter.
- `get_weight` float çarpımı `0.25 * a`: `a` 8-bit tamsayı; `%f` 6 basamak. Rust'ta `a as f64 / 4.0` aynı sonucu verir;
  tamsayı bölme kullanılırsa yanlış olur.
- `abundance` 0 → 100 varsayılanı; swing/thrust 10-bit **tip bitlerini içerir**; `damage_type`'a ayırmak yanlıştır.
- `len(item) > 8` / `> 9` eşikleri: 9 alanlı kayıt (trigger alanı boş liste olmasa?) trigger okunur; 10. alan yoksa
  faction `" 0\n"` yazılır. Faction listesi varsa öğeler tek boşlukla ayrılır (`" %d"`), ardından `\n` (`:47-49`).
- `ID_items.py` dosya sonu `\n` yoktur (diğerlerinden farklı); `convert_to_identifier` kullanır.
- Mevcut Rust'ın `uw_decomp/src/txt/records_*` okuyucusu bu tabloyu ters yönde çözer; yazıcı henüz yok.

**Tahmini maliyet:** 1–1,5 gün (tahmin; bit unpack + iki yan liste + biçim + test; kanıtsız).
