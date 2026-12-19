# process_game_menus.py — menus.txt (giriş bloğu + seçenekler) ve ID_menus.py

**Kapsam:** `build_module.bat` 25. adım (1,888 s; `DERLEME_SURESI.md:89`).
**Kaynak:** `Module_system 1.171/process_game_menus.py:1-50`.

## Görev ve amaç
`module_game_menus.game_menus` listesini `out/menus.txt` ve `./ID_menus.py` olarak yazar (`:21-39`); her menü giriş
bloğunu, seçenekleri (`mno_<id>`, koşul bloğu, metin, sonuç bloğu, `door` alanı) yazar. `process_operations` importu
nedeniyle 1,89 s sürer.

## Girdi ve çıktılar
- **Girdi:** `module_game_menus.game_menus` — kayıt düzeni `(id[0], flags[1], metin[2], mesh[3], giriş_bloğu[4], seçenekler[5])`;
  seçenek `(id[0], koşul_bloğu[1], metin[2], sonuç_bloğu[3], [door[4]])` (kit yorumu `module_game_menus.py:11-28`).
- **Çıktı 1:** `out/menus.txt` (`:21-33`):
  - `menusfile version 1\n`, `" %d\n"` `len(game_menus)` (baştaki boşluk, `:23-24`);
  - her menü: `"menu_%s %d %s %s"` = ham id (dönüştürme yok!), flags, `string.replace(metin, " ", "_")`,
    mesh dizesi (`:26`; genelde `"none"` veya sabit ad); hemen `save_statement_block(game_menu[4])` (`" %d "` + ops);
    sonra `"%d\n"` `len(menu_items)` (bloğun son operand boşluğuna yapışık, `:29`);
  - her seçenek (`save_game_menu_item`, `:10-19`): `" mno_%s "` ham id (`:11`), koşul bloğu (`:12`),
    `" %s "` `string.replace(ekran_metni, " ", "_")` (`:13`), sonuç bloğu (`:14`),
    `door_name` = `"."` (len ≤ 4 ise) ya da `menu_item[4]` (`:15-17`); `" %s "` `string.replace(door_name, " ", "_")` (`:18`);
    **seçenek sonunda satır sonu yok** → aynı menünün tüm seçenekleri tek satırda yan yana,
    her biri `" mno_<id> <blok> <metin> <blok> <door> "` biçiminde (blok başı `" %d "` olduğu için çift boşluklar);
  - menü döngüsü sonunda bir kez `"\n"` (`:32`) → tüm seçeneklerden sonra tek satır sonu; sonraki menü yeni satırda.
- **Çıktı 2:** `./ID_menus.py`: `"menu_%s = %d\n"%(game_menus[i][0], i)` (`:35-39`; **ham ad**, `convert_to_identifier` yok;
  dosya sonu ek boş satır yok).
- **Yan dosyalar:** variables/tag_uses/quick_strings okunur, üçü de yazılır (`:43-50`).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/menus.txt`); Native 301.236 bayt (`decompile-x5-rapor.md:54`).
  Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → üç `load_*` → `save_game_menus(...)` → üç `save_*` (`:41-50`).
Menü seçenekleri `save_statement_block(..., statement_name=0, can_fail=1, ...)` ile çağrılır (`:12,14,27`).

## Dönüşümler ve kritik kurallar
- **Boşluk kaçışı:** menü metni, seçenek metni ve `door` alanında yalnız ASCII boşluk `"_"` olur
  (`string.replace(..., " ", "_")`); sekme/küçültme/`-` dönüşümü yok. `door` varsayılanı tek nokta `"."` (boşluk değil).
- **ID'ler:** `menu_` ve `mno_` önekleri ham `id` ile; `convert_to_identifier` **çağrılmaz** (kit verisi zaten geçerli
  küçük harf alt çizgili adlar taşır).
- **Blok biçimi:** `save_statement_block` baştaki `" %d "` ve son operand sonrası boşluk; menü başlığında mesh'ten sonra
  boşluk yok, blok kendi baştaki boşluğunu getirir (`... %s %d ` gibi görünür). Seçenek sayısı blok sonuna yapışık.
- **Eksik/None:** seçenekte 5. alan yoksa `door_name="."` (`:15-17`); 6 alandan kısa menü/seçenek `IndexError`
  (try/except yok). Boş seçenek listesi: menü `"menu_... 0\n"` + `"\n"` (yine bir boş satır).
- **Hata durumu:** operand çözüm hataları `process_operations` davranışı (mesaj + `-1`); bellek/performans büyük
  `module_game_menus` (637 KB) importundan gelir.
- Windows metin kipi CRLF.

## Header/ortak bağımlılık
`module_game_menus` `header_game_menus`, `header_parties`, `header_items`, `header_mission_templates`, `header_music`,
`header_terrain_types`, `module_constants` import eder (`module_game_menus.py:1-10`). `process_game_menus`:
`module_info`, `module_game_menus`, `process_common`, `process_operations` (`save_statement_block`, sidecar'lar).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/menus.txt` (`kit_identity/alex.txt`); Native 301.236 bayt (`decompile-x5-rapor.md:54`).
Kit girdisi `module_game_menus.py:14+` (`game_menus = [`; `menu_start_game_1` vb. çok seçenekli, `door` alanlı
ve alansız menüler). X5 raporunda menü kayıtları 217 kayıt ve `[ad, bayraklar, metin, mesh, giriş bloğu, seçenekler]`
alanlarıyla okunur (`decompile-x5-rapor.md:110,117`). Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- **Seçenekler arası yeni satır yok:** tüm seçenekler aynı satırda; menü sonunda tek `\n`. Klasik "seçenek başına satır"
  yazımı byte eşitliğini bozar. Seçenek başlangıcı `" mno_"` içindeki baştaki boşluk ve önceki `door` sonu boşluğu korunur.
- `ID_menus.py` ve `.txt` `menu_`/`mno_` kimliklerinde ham `id` (`convert_to_identifier` yok); `module_game_menus.py`
  dosyasındaki `menu_...` değerleri ile birebir aynı olmalıdır.
- `door` varsayılanı `"."`; 4 alanlı seçenekte (door yok) `.` yazılır, 5. alan boş metin ise `"_"` değil ne yazılırsa
  `replace` sonucu yazılır (dikkat boş string → boş token çıktısı).
- `save_statement_block` bloğu başta `" %d "`; menü başlığı satırı seçenek sayısıyla aynı satırda biter.
- `game_menus` sırası ID ve kayıt sırasıdır; seçenek kimlikleri global ID dosyası değil, yalnız `.txt` içi `mno_` adlarıdır.
- Mevcut Rust'ta yazıcı yok; `uw_kitrun` Python adımını koşturur.

**Tahmini maliyet:** 0,7–1,1 gün (tahmin; menü + seçenek biçimi + test; kanıtsız).
