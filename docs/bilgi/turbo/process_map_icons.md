# process_map_icons.py — map_icons.txt ve ID_map_icons.py

**Kapsam:** `build_module.bat` 10. adım (1,638 s; `DERLEME_SURESI.md:74`).
**Kaynak:** `Module_system 1.171/process_map_icons.py:1-41`.

## Görev ve amaç
`module_map_icons.map_icons` listesini `out/map_icons.txt` ve `./ID_map_icons.py` olarak yazar; her harita simgesine
isteğe bağlı simple trigger bloğu ekler (`:8-30`). `process_operations` import ettiği için 20+ `module_*.py`
dosyasını yükler (sürenin nedeni budur).

## Girdi ve çıktılar
- **Girdi:** `module_map_icons.map_icons` — iki kayıt biçimi vardır (`:12-21`):
  - **yeni biçim (len ≥ 8):** `[0] id, [1] flags, [2] mesh, [3] ölçek, [4] ses, [5] x, [6] y, [7] z`
    ve `len == 9` ise `[8]` trigger listesi; kit örneği `("player",0,"player",avatar_scale,snd_footstep_grass,0.15,0.173,0)`
    (`module_map_icons.py:24-28`).
  - **eski biçim (len < 8):** ilk 5 alan yazılır, `x=y=z=0` eklenir; `len == 6` ise `[5]` trigger listesi.
  - `len` 7 ise yeni dala girmez, eski dalda `len==6` değil → trigger yok.
- **Çıktı 1:** `out/map_icons.txt` (`:8-24`): `map_icons_file version 1\n`, `len(map_icons)\n`; her simge:
  yeni biçim `"%s %d %s %f %d %f %f %f "` (`:15`; id ham, flags int, mesh ham, ölçek `%f`, ses `%d`, x/y/z `%f`);
  eski biçim `"%s %d %s %f %d 0 0 0 "` (`:19`; aynı ilk 5 alan + üç sıfır sabiti). Hemen ardından
  `process_operations.save_simple_triggers` (`:22`) çalışır: sayı satırı `%d\n`, tetik başına `%f ` + blok + `\n`,
  sonunda ek `\n`; sonra çağıran `"\n"` ekler (`:23`). Yani başlık satırı ile tetik sayısı arasında boşluk var, blok sonu iki boş satır olur.
- **Çıktı 2:** `./ID_map_icons.py`: `icon_<map_icons[i][0]> = <i>\n` (`:26-30`; ad ham, dönüştürme yok).
- **Yan dosyalar:** `load_variables`, `load_tag_uses`, `load_quick_strings` → çalışma sonunda `save_variables`,
  `save_tag_uses`, `save_quick_strings` (`:34-41`). Bu adım `tag_uses.txt` yazan **ilk** adımdır; `process_init`
  sildiği için dosya 26 boş satırla (52 bayt CRLF) yeniden oluşur (`decompile-x5-rapor.md:74`).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/map_icons.txt`); Native 10.444 bayt
  (`decompile-x5-rapor.md:53`). Ayrı fixture yok.

## Çalışma sırası ve bağımlılıklar
`print` → `save_python_header()` → `load_variables(export_dir, variable_uses)` (dosyası varsa oku; `variable_uses`
listesi doldurulur) → `load_tag_uses` / `load_quick_strings` → `save_map_icons(...)` → üç `save_*` (`:32-41`).
`save_map_icons` her simge için trigger listesini boş başlatır; hangi alandan alınacağı biçime göre `:13-21`.

## Dönüşümler ve kritik kurallar
- **`%d` beklenen alan:** `map_icon[4]` (ses) `%d` ile yazılır; eski biçimde de `[4]` `%d` beklenir (float verilirse
  Python `%d` ondalıklı float'ı keser/TypeError davranışına dikkat). Yeni biçimde ölçek `[3]` `%f`, koordinatlar `[5..7]` `%f`.
- **ID/ad kaçışı:** ID `icon_` önek + ham ad; mesh ve ad `replace_spaces`'ten geçmez (`:15,19`). ID dosyası da ham addır.
- **Trigger biçimi:** tetik demeti `(interval_float, [ifadeler])`; `save_simple_triggers` `trigger[0]`'ı `%f`,
  `trigger[1]`'i blok olarak `save_statement_block` ile yazar (`process_operations.py:467-473`). `interval` negatif olabilir
  (`ti_on_init_map_icon=-70.0`, `header_triggers.py:111`).
- **Eksik/None:** trigger alanı yoksa boş liste → yalnız `0\n` ve helper'ın ek `\n`'i. Koordinat/ses eksikse eski dal
  sabit sıfırlar kullanır; kısmi None desteklenmez.
- **Hata durumu:** try/except yok; 5'ten kısa kayıt `IndexError`; operand çözüm hataları `process_operations`'daki gibi
  mesaj basar ve `-1` yazabilir.
- Windows metin kipi CRLF; `save_simple_triggers` sonunda `\n`, ardından çağıran `\n` → bloklar arası boş satırlar.

## Header/ortak bağımlılık
`header_map_icons` (`mcn_no_shadow=1`, `header_map_icons.py:10`), `module_constants`/`header_operations`/`header_triggers`
(simge kayıtlarında ses/trigger sabitleri için `module_map_icons.py:2-5`), `module_info`, `process_common`,
`process_operations` (`save_simple_triggers`, operand durum yöneticileri).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/map_icons.txt` (`kit_identity/alex.txt`); Native 10.444 bayt (`decompile-x5-rapor.md:53`).
Kit girdisi `module_map_icons.py:24+` yeni 8-alanlı kayıtlar ve türetilmiş `avatar_scale`/`banner_scale` float sabitleri
(`module_map_icons.py:19-21`) içerir. Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- Iki kayıt biçimi (len≥8 / len<8) ve trigger indeksleri `[8]` / `[5]`; 7 alanlı kaydın trigger'ının **yok** sayılması.
- Yeni biçimde başlık satırı `" %s %d %s %f %d %f %f %f "` (sonda boşluk) + helper'ın `"%d\n"` sayısı → sayı aynı satıra
  yapışık yazılır; sonra iki `\n` (`process_operations.py:473` + `process_map_icons.py:23`). Biçim satırlarını ayrı satır
  varsaymak byte farkı doğurur.
- Eski biçimde kalan 3 koordinat `"0"` değil `"0 0 0 "` parçası olarak yazılır; ses ve ölçek biçimleri aynıdır.
- Yan dosya yazım sırası ve ilk `tag_uses.txt` yazıcısı olması; `ID_map_icons.py`'de `convert_to_identifier` yokluğu.
- Mevcut Rust'ta yazıcı yok; `uw_kitrun` bu adımı Python'da koşturur, `uw_decomp/src/txt` yalnız okuma yapar.

**Tahmini maliyet:** 0,5–0,8 gün (tahmin; iki biçim + trigger + yan dosya sırası; kanıtsız).
